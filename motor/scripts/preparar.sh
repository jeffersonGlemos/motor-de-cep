#!/usr/bin/env bash
# Prepara a base de CEPs a partir do CNEFE do Censo 2022 (IBGE, dados abertos).
#
# Entrada: zips por UF em $DADOS/uf e municipios.json (API de localidades do IBGE).
# Saída:   $DADOS/ceps.tsv     cep, logradouro, bairro, municipio_id, geral (0/1), enderecos
#          $DADOS/municipios.tsv  id, nome, uf
#
# Regra de consolidação (um registro por CEP):
#   - logradouro = TIPO + TÍTULO + NOME mais frequente entre os endereços do CEP;
#   - bairro     = DSC_LOCALIDADE mais frequente; município = o mais frequente;
#   - geral = 1 quando o CEP termina em 000 e nenhum logradouro tem metade dos endereços
#     (CEP geral de localidade: vira só faixa de município no motor).
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
DADOS="${DADOS:-$RAIZ/dados-cnefe2022}"
TMP="$DADOS/tmp"; PARCIAL="$DADOS/parcial"
mkdir -p "$TMP" "$PARCIAL"

for zip in "$DADOS"/uf/*.zip; do
  uf=$(basename "$zip" .zip)
  [[ -f "$PARCIAL/$uf.parquet" ]] && continue
  echo "→ $uf"
  unzip -o -q "$zip" -d "$TMP"
  csv=$(ls "$TMP"/*.csv | head -1)
  duckdb -no-agent -c "
    COPY (
      SELECT CEP::INTEGER AS cep,
             COD_MUNICIPIO::INTEGER AS municipio_id,
             trim(coalesce(DSC_LOCALIDADE, '')) AS bairro,
             trim(concat_ws(' ', nullif(trim(NOM_TIPO_SEGLOGR), ''), nullif(trim(NOM_TITULO_SEGLOGR), ''),
                                 nullif(trim(NOM_SEGLOGR), ''))) AS logradouro,
             count(*) AS n
      FROM read_csv('$csv', delim=';', header=true, all_varchar=true, quote='\"')
      WHERE CEP IS NOT NULL AND length(CEP) = 8 AND CEP <> '00000000'
      GROUP BY ALL
    ) TO '$PARCIAL/$uf.parquet' (FORMAT parquet);"
  rm -f "$TMP"/*.csv
done

python3 - "$DADOS" <<'PY'
import json, sys
d = sys.argv[1]
with open(f"{d}/municipios.tsv", "w", encoding="utf-8") as f:
    for m in json.load(open(f"{d}/municipios.json", encoding="utf-8")):
        f.write(f"{m['municipio-id']}\t{m['municipio-nome']}\t{m['UF-sigla']}\n")
PY

duckdb -no-agent -c "
  CREATE TEMP TABLE e AS SELECT * FROM read_parquet('$PARCIAL/*.parquet');
  CREATE TEMP TABLE tot AS SELECT cep, sum(n) AS total FROM e GROUP BY cep;
  CREATE TEMP TABLE lg AS
    SELECT cep, logradouro, s FROM (
      SELECT cep, logradouro, sum(n) AS s,
             row_number() OVER (PARTITION BY cep ORDER BY sum(n) DESC, logradouro) AS r
      FROM e GROUP BY cep, logradouro) WHERE r = 1;
  CREATE TEMP TABLE br AS
    SELECT cep, bairro FROM (
      SELECT cep, bairro, row_number() OVER (PARTITION BY cep ORDER BY sum(n) DESC, bairro) AS r
      FROM e GROUP BY cep, bairro) WHERE r = 1;
  CREATE TEMP TABLE mu AS
    SELECT cep, municipio_id FROM (
      SELECT cep, municipio_id, row_number() OVER (PARTITION BY cep ORDER BY sum(n) DESC, municipio_id) AS r
      FROM e GROUP BY cep, municipio_id) WHERE r = 1;
  COPY (
    SELECT t.cep, lg.logradouro, br.bairro, mu.municipio_id,
           CASE WHEN t.cep % 1000 = 0 AND lg.s * 2 < t.total THEN 1 ELSE 0 END AS geral,
           t.total AS enderecos
    FROM tot t JOIN lg USING (cep) JOIN br USING (cep) JOIN mu USING (cep)
    ORDER BY t.cep
  ) TO '$DADOS/ceps.tsv' (DELIMITER '\t', HEADER false);"
wc -l "$DADOS/ceps.tsv" "$DADOS/municipios.tsv"
