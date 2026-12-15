#!/usr/bin/env bash
# Mede a mesma base (base.csv, gerado pelo medir.sh) em bancos de dados: PostgreSQL 17 (linhas,
# com a anatomia do espaço), DuckDB e ClickHouse (colunares). Para a comparação da apresentação.
#
#   DADOS=./dados-opencep motor/scripts/bench/colunares.sh
#
# Precisa de Docker. Grava docs/evidencias/<data>-bancos-colunares.json (ou $EVID/...).
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/../../.." && pwd)"
DADOS="${DADOS:?defina DADOS, a pasta com saida/base.csv}"
CSV="$DADOS/saida/base.csv"
EVID="${EVID:-$RAIZ/docs/evidencias}"
HOJE="$(date +%F)"
TMP="$(mktemp -d)"
trap 'docker rm -f cep-col-pg cep-col-ch >/dev/null 2>&1 || true; rm -rf "$TMP"' EXIT
cp "$CSV" "$TMP/base.csv"
cp "$RAIZ/motor/scripts/bench/colunares_duckdb.py" "$TMP/"
# 20 mil CEPs sorteados (semente fixa), os mesmos para os bancos que medem tempo.
python3 -I - "$TMP/base.csv" "$TMP/ceps.txt" <<'EOF'
import random, sys
ceps = [l[:8] for l in open(sys.argv[1], encoding="utf-8").read().splitlines()[1:]]
random.seed(11)
open(sys.argv[2], "w").write("\n".join(random.choice(ceps) for _ in range(20000)) + "\n")
EOF

echo "== repetição dos textos no CSV"
python3 -I - "$TMP/base.csv" > "$TMP/repeticao.json" <<'EOF'
import json, sys, collections
linhas = [l.split(";") for l in open(sys.argv[1], encoding="utf-8").read().splitlines()[1:]]
cols = ["logradouro", "complemento", "bairro", "cidade", "uf"]
saida = {"linhas": len(linhas), "colunas": {}}
for i, c in enumerate(cols, start=1):
    vals = [l[i] for l in linhas]
    cont = collections.Counter(vals)
    total = sum(len(v.encode()) for v in vals)
    distintos = sum(len(v.encode()) for v in cont)
    mais, vezes = cont.most_common(1)[0]
    saida["colunas"][c] = {"bytesTotal": total, "bytesDistintos": distintos, "distintos": len(cont),
                           "maisRepetido": mais, "vezes": vezes}
cid = collections.Counter((l[5], l[4]) for l in linhas)
saida["cidadesMT"] = sum(v for (uf, _), v in cid.items() if uf == "MT")
saida["saoPaulo"] = cid[("SP", "São Paulo")]
print(json.dumps(saida, ensure_ascii=False))
EOF

echo "== PostgreSQL 17 (anatomia do espaço)"
docker run -d --name cep-col-pg -e POSTGRES_PASSWORD=cep -v "$TMP":/b postgres:17 >/dev/null
for _ in $(seq 1 60); do docker exec cep-col-pg pg_isready -U postgres -h 127.0.0.1 >/dev/null 2>&1 && break; sleep 1; done
sleep 2
docker exec -i cep-col-pg psql -qAt -U postgres > "$TMP/pg.txt" <<'EOF'
CREATE TABLE ceps (cep integer PRIMARY KEY, logradouro text, complemento text, bairro text, cidade text, uf char(2));
\copy ceps FROM '/b/base.csv' (FORMAT csv, DELIMITER ';', HEADER true)
VACUUM ANALYZE ceps;
SELECT json_build_object(
  'versao', current_setting('server_version'),
  'total', pg_total_relation_size('ceps'),
  'tabela', pg_relation_size('ceps'),
  'indice', pg_indexes_size('ceps'),
  'paginas', (SELECT relpages FROM pg_class WHERE relname = 'ceps'),
  'mediaLinhaBytes', (SELECT avg(pg_column_size(c.*))::int FROM ceps c),
  'mediaDadosBytes', (SELECT avg(coalesce(pg_column_size(logradouro),0) + coalesce(pg_column_size(complemento),0)
        + coalesce(pg_column_size(bairro),0) + coalesce(pg_column_size(cidade),0) + pg_column_size(uf) + 4)::int FROM ceps));
EOF

echo "== DuckDB"
docker run --rm -v "$TMP":/b python:3.12-slim bash -c \
  'pip install -q --root-user-action=ignore duckdb >/dev/null 2>&1 && python3 -I /b/colunares_duckdb.py /b' > "$TMP/duckdb.json"

echo "== ClickHouse"
docker run -d --name cep-col-ch --ulimit nofile=262144:262144 -e CLICKHOUSE_SKIP_USER_SETUP=1 -v "$TMP":/b clickhouse/clickhouse-server:25.8 >/dev/null
for _ in $(seq 1 60); do docker exec cep-col-ch clickhouse-client -q "SELECT 1" >/dev/null 2>&1 && break; sleep 1; done
CH() { docker exec -i cep-col-ch clickhouse-client "$@"; }
CH -n <<'EOF'
CREATE TABLE ceps (cep UInt32, logradouro String, complemento String, bairro String, cidade String, uf FixedString(2))
  ENGINE = MergeTree ORDER BY cep;
CREATE TABLE ceps_lc (cep UInt32, logradouro String, complemento LowCardinality(String), bairro LowCardinality(String),
  cidade LowCardinality(String), uf LowCardinality(FixedString(2))) ENGINE = MergeTree ORDER BY cep
  SETTINGS index_granularity = 256;
EOF
CH --format_csv_delimiter=';' -q "INSERT INTO ceps FORMAT CSVWithNames" < "$TMP/base.csv"
CH -q "INSERT INTO ceps_lc SELECT * FROM ceps"
CH -q "OPTIMIZE TABLE ceps FINAL"; CH -q "OPTIMIZE TABLE ceps_lc FINAL"
CH -q "SELECT table, sum(rows), sum(bytes_on_disk), sum(data_compressed_bytes), sum(data_uncompressed_bytes) FROM system.parts WHERE active AND table IN ('ceps','ceps_lc') GROUP BY table FORMAT JSONCompact" > "$TMP/ch_tam.json"
CH -q "SELECT version()" > "$TMP/ch_versao.txt"
# Tempo de uma consulta por CEP, uma por vez, pelo clickhouse-benchmark (protocolo nativo, na mesma máquina).
sed 's/.*/SELECT logradouro, complemento, bairro, cidade, uf FROM ceps WHERE cep = &/' "$TMP/ceps.txt" | sed 's/= 0*\([0-9]\)/= \1/' > "$TMP/ch_q.sql"
docker exec cep-col-ch bash -c 'clickhouse-benchmark --concurrency 1 --iterations 5000 < /b/ch_q.sql' > "$TMP/ch_bench.txt" 2>&1

python3 -I - "$TMP" "$EVID/$HOJE-bancos-colunares.json" "$(git -C "$RAIZ" rev-parse --short HEAD)" <<'EOF'
import json, sys, pathlib
t = pathlib.Path(sys.argv[1])
ch = {r[0]: {"linhas": int(r[1]), "bytesNoDisco": int(r[2]), "comprimido": int(r[3]), "descomprimido": int(r[4])}
      for r in json.loads((t / "ch_tam.json").read_text())["data"]}
import re
txt = (t / "ch_bench.txt").read_text()
qps = float(re.findall(r"QPS: ([0-9.]+)", txt)[-1])
pct = dict(re.findall(r"^([0-9.]+)%\s+([0-9.]+) sec", txt, re.M)[-14:])
# O clickhouse-benchmark arredonda os percentis em 1 ms; a média sai do QPS com uma consulta por vez.
bench = {"consultas": 5000, "qps": qps, "mediaNs": int(1e9 / qps),
         "p50Ns": int(float(pct["50"]) * 1e9), "p99Ns": int(float(pct["99"]) * 1e9), "resolucaoPercentis": "1 ms"}
out = {
    "data": __import__("datetime").date.today().isoformat(),
    "commit": sys.argv[3],
    "comando": "motor/scripts/bench/colunares.sh",
    "maquina": "Apple M4 (Mac16,10), Docker (OrbStack); mesmo CSV do medir.sh",
    "repeticao": json.loads((t / "repeticao.json").read_text()),
    "postgres": json.loads((t / "pg.txt").read_text().strip().splitlines()[-1]),
    "duckdb": json.loads((t / "duckdb.json").read_text()),
    "clickhouse": {"versao": (t / "ch_versao.txt").read_text().strip(), "tabelas": ch, "benchmark": bench},
}
pathlib.Path(sys.argv[2]).write_text(json.dumps(out, ensure_ascii=False, indent=2) + "\n")
print(json.dumps(out, ensure_ascii=False, indent=2))
EOF
