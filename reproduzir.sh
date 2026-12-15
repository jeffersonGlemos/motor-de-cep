#!/usr/bin/env bash
# Reproduz o projeto do zero: baixa a base do OpenCEP, constrói o arquivo .cep, confere todos os
# CEPs, mede o motor e (com Docker) o PostgreSQL, e gera os dados da página interativa.
#
#   ./reproduzir.sh                 # tudo; os dados ficam em ./dados-opencep (fora do git)
#   DADOS=/outra/pasta ./reproduzir.sh
#   ./reproduzir.sh --sem-banco     # sem Docker: para depois da medição do motor
#
# Requisitos: Rust (cargo), Python 3; Docker para o PostgreSQL; Node 20+ para a página.
# Tempo: ~1 min para baixar 342 MB, ~15 s para preparar, ~7 s para construir, alguns minutos para medir.
# Os dados vêm dos Correios via OpenCEP (github.com/SeuAliado/OpenCEP): use-os conforme as regras deles.
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")" && pwd)"
export DADOS="${DADOS:-$RAIZ/dados-opencep}"
SEM_BANCO=0
[[ "${1:-}" == "--sem-banco" ]] && SEM_BANCO=1

falta() { echo "falta $1: $2" >&2; exit 1; }
command -v cargo >/dev/null || falta cargo "instale o Rust em https://rustup.rs"
command -v python3 >/dev/null || falta python3 "instale o Python 3"
if [[ $SEM_BANCO == 0 ]] && ! docker info >/dev/null 2>&1; then
  falta docker "o PostgreSQL da comparação roda em contêiner; inicie o Docker ou use --sem-banco"
fi

echo "== 1/4 base OpenCEP 2.0.1 em $DADOS"
python3 -I "$RAIZ/motor/scripts/preparar_opencep.py" "$DADOS"

echo "== 2/4 motor (cargo build --release)"
cargo build --release --manifest-path "$RAIZ/motor/Cargo.toml"
CEP="$RAIZ/motor/target/release/cep"
"$CEP" construir --ceps "$DADOS/ceps.tsv" --municipios "$DADOS/municipios.tsv" --saida "$DADOS/base.cep"
"$CEP" buscar "$DADOS/base.cep" 01310-100

if [[ $SEM_BANCO == 1 ]]; then
  echo "== 3/4 medição do motor (sem banco)"
  "$CEP" medir --ceps "$DADOS/ceps.tsv" --municipios "$DADOS/municipios.tsv" --dir "$DADOS/saida" \
    --rastros 01310100,01001000,22021001
  echo "pronto: relatório em $DADOS/saida/relatorio.json (sem PostgreSQL, a página não é gerada)"
  exit 0
fi

echo "== 3/4 medição completa (motor, CSV e PostgreSQL); evidências em $DADOS/evidencias"
mkdir -p "$DADOS/evidencias"
EVID="$DADOS/evidencias" "$RAIZ/motor/scripts/medir.sh"

echo "== 4/4 pronto"
echo "  arquivo:  $DADOS/saida/base.cep"
echo "  API:      $CEP servir --arquivo $DADOS/saida/base.cep   e   curl localhost:8080/cep/01310100"
echo "  página:   npm install && npm run dev"
