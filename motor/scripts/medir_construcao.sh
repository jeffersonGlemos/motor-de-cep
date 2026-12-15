#!/usr/bin/env bash
# Tempo e memória para ir do zip do OpenCEP ao arquivo .cep, numa pasta temporária (não toca $DADOS).
#
#   DADOS=./dados-opencep motor/scripts/medir_construcao.sh
#
# Grava docs/evidencias/<data>-construcao.txt: preparo (zip → TSV, Python), construção (TSV → .cep,
# 3 vezes) e se o arquivo sai igual byte a byte ao $DADOS/saida/base.cep oficial.
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
DADOS="${DADOS:-$RAIZ/dados-opencep}"
TRAB="${TRAB:-$(mktemp -d)}"
HOJE=$(date +%F)
SAIDA="$RAIZ/docs/evidencias/$HOJE-construcao.txt"
cargo build --release --manifest-path "$RAIZ/motor/Cargo.toml" 2>/dev/null
cp "$DADOS/v1.zip" "$TRAB/"
medir() { /usr/bin/time -l "$@" 2>&1 | awk '/ real /{printf "%s s", $1} /maximum resident/{printf ", pico %.2f GB", $1/1e9} END{print ""}'; }
{
  echo "Construção do arquivo .cep, $HOJE, commit $(git -C "$RAIZ" rev-parse --short HEAD)."
  echo "Máquina: $(sysctl -n machdep.cpu.brand_string), carga média antes: $(sysctl -n vm.loadavg)."
  echo -n "preparo (v1.zip → ceps.tsv + municipios.tsv, preparar_opencep.py): "
  medir python3 -I "$RAIZ/motor/scripts/preparar_opencep.py" "$TRAB"
  for i in 1 2 3; do
    echo -n "construção $i (ceps.tsv → base.cep, cep construir, 1 núcleo): "
    medir "$RAIZ/motor/target/release/cep" construir --ceps "$TRAB/ceps.tsv" --municipios "$TRAB/municipios.tsv" --saida "$TRAB/base.cep"
  done
  echo "tamanho: $(stat -f %z "$TRAB/base.cep") bytes"
  if cmp -s "$TRAB/base.cep" "$DADOS/saida/base.cep"; then echo "igual byte a byte ao $DADOS/saida/base.cep"
  else echo "DIFERENTE de $DADOS/saida/base.cep"; fi
} | tee "$SAIDA"
