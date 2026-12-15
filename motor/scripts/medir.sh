#!/usr/bin/env bash
# Medição completa (PRD-001 A4): base → motor → cascata, tempos, banco de dados → dados da página.
#
#   DADOS=./dados-opencep motor/scripts/medir.sh
#
# Base: OpenCEP 2.0.1 (preparar_opencep.py baixa e converte). Com BASE=cnefe, usa o CNEFE 2022
# do IBGE (preparar.sh; precisa de duckdb e dos zips em $DADOS/uf).
# Pré-requisitos: cargo, docker, python3. A saída de cada etapa fica em $DADOS/saida e a cópia
# de evidência em docs/evidencias/.
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
BASE="${BASE:-opencep}"
PASTA_PADRAO="$RAIZ/dados-opencep"; [[ "$BASE" == cnefe ]] && PASTA_PADRAO="$RAIZ/dados-cnefe2022"
DADOS="${DADOS:-$PASTA_PADRAO}"
PORTA="${PORTA:-55499}"
RASTROS="01310100,01001000,04538133,22021001,60165121,41192005,91170200,81495010,37800000,01310101,00000000"
HOJE=$(date +%F)
EVID="${EVID:-$RAIZ/docs/evidencias}"

if [[ ! -f "$DADOS/ceps.tsv" ]]; then
  if [[ "$BASE" == opencep ]]; then python3 -I "$RAIZ/motor/scripts/preparar_opencep.py" "$DADOS"
  else "$RAIZ/motor/scripts/preparar.sh"; fi
fi
git -C "$RAIZ" diff --quiet -- motor || { echo "motor/ com mudanças sem commit: a medição precisa de um commit"; exit 1; }
COMMIT=$(git -C "$RAIZ" rev-parse --short HEAD)

cargo build --release --manifest-path "$RAIZ/motor/Cargo.toml"
CEP="$RAIZ/motor/target/release/cep"

"$CEP" medir --ceps "$DADOS/ceps.tsv" --municipios "$DADOS/municipios.tsv" --dir "$DADOS/saida" \
  --rastros "$RASTROS" 2>&1 | tee "$EVID/$HOJE-medicao-motor.txt"

docker rm -f cep-medicao-pg >/dev/null 2>&1 || true
docker run -d --rm --name cep-medicao-pg -e POSTGRES_PASSWORD=cep -p "127.0.0.1:$PORTA:5432" postgres:17 >/dev/null
trap 'docker rm -f cep-medicao-pg >/dev/null 2>&1 || true' EXIT
for _ in $(seq 1 60); do docker exec cep-medicao-pg pg_isready -U postgres -h 127.0.0.1 >/dev/null 2>&1 && break; sleep 1; done
"$CEP" medir-banco --csv "$DADOS/saida/base.csv" \
  --conexao "host=127.0.0.1 port=$PORTA user=postgres password=cep" > "$DADOS/saida/banco.json"
cp "$DADOS/saida/banco.json" "$EVID/$HOJE-medicao-banco.json"
cp "$DADOS/saida/relatorio.json" "$EVID/$HOJE-medicao-relatorio.json"

python3 "$RAIZ/motor/scripts/gerar_dados.py" --dados "$DADOS" --base "$BASE" --commit "$COMMIT" \
  --comando "motor/scripts/medir.sh"
