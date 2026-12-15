"""DuckDB: tamanho do arquivo da mesma base e tempo de uma consulta por CEP (em processo).

Chamado pelo colunares.sh dentro de um contêiner python com duckdb instalado:
  python3 -I colunares_duckdb.py <pasta com base.csv e ceps.txt>
"""

import json
import os
import statistics
import sys
import time

import duckdb

pasta = sys.argv[1]
saida = {"versao": duckdb.__version__}
for nome, ddl in [
    ("semIndice", "CREATE TABLE ceps AS SELECT * FROM t ORDER BY cep"),
    ("comChavePrimaria", "CREATE TABLE ceps (cep INTEGER PRIMARY KEY, logradouro VARCHAR, complemento VARCHAR, "
                         "bairro VARCHAR, cidade VARCHAR, uf VARCHAR); INSERT INTO ceps SELECT * FROM t ORDER BY cep"),
]:
    arq = f"/tmp/ceps-{nome}.duckdb"
    con = duckdb.connect(arq)
    con.execute(f"""CREATE TEMP TABLE t AS SELECT * FROM read_csv('{pasta}/base.csv', delim=';', header=true,
        columns={{'cep':'INTEGER','logradouro':'VARCHAR','complemento':'VARCHAR','bairro':'VARCHAR',
                  'cidade':'VARCHAR','uf':'VARCHAR'}})""")
    con.execute(ddl)
    con.execute("DROP TABLE t")
    con.execute("CHECKPOINT")
    con.close()
    con = duckdb.connect(arq)
    tam = os.path.getsize(arq)
    ceps = [int(l) for l in open(f"{pasta}/ceps.txt").read().split()]
    q = "SELECT logradouro, complemento, bairro, cidade, uf FROM ceps WHERE cep = ?"
    for c in ceps[:2000]:
        con.execute(q, [c]).fetchone()
    tempos = []
    for c in ceps[2000:]:
        t0 = time.perf_counter_ns()
        con.execute(q, [c]).fetchone()
        tempos.append(time.perf_counter_ns() - t0)
    tempos.sort()
    saida[nome] = {"bytes": tam, "consultas": len(tempos), "p50Ns": tempos[len(tempos) // 2],
                   "p99Ns": tempos[int(len(tempos) * 0.99)], "mediaNs": int(statistics.mean(tempos))}
    con.close()
print(json.dumps(saida))
