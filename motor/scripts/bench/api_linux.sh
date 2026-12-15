#!/usr/bin/env bash
# Mede a vazão da API HTTP (`cep servir`) num Linux via Docker e grava a evidência.
#
#   DADOS=./dados-opencep motor/scripts/bench/api_linux.sh
#
# Passos: compila `cep` e `examples/carga_http` para Linux (rust:1-bookworm), sorteia 100 mil CEPs
# existentes (semente fixa), roda bench.sh num debian com wrk e grava
# docs/evidencias/<data>-api-http-linux.json com o commit e a carga da máquina.
# Pré-requisitos: docker; $DADOS/ceps.tsv e $DADOS/saida/base.cep (medir.sh gera).
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/../../.." && pwd)"
DADOS="${DADOS:-$RAIZ/dados-opencep}"
TRAB="${TRAB:-$(mktemp -d)}"
git -C "$RAIZ" diff --quiet -- motor/src || { echo "motor/src com mudanças sem commit"; exit 1; }
COMMIT=$(git -C "$RAIZ" rev-parse --short HEAD)
HOJE=$(date +%F)

docker run --rm -v "$RAIZ/motor:/src:ro" -v "$TRAB:/out" -e CARGO_TARGET_DIR=/out/target -w /src rust:1-bookworm \
  cargo build --release --bin cep --example carga_http
cp "$RAIZ/motor/scripts/bench/bench.sh" "$RAIZ/motor/scripts/bench/aleatorio.lua" "$DADOS/ceps.tsv" "$DADOS/saida/base.cep" "$TRAB/"
python3 -I -c "
import random, sys
random.seed(11)
c = [l.split('\t')[0] for l in open(sys.argv[1])]
open(sys.argv[2], 'w').write(''.join(f'{int(random.choice(c)):08d}\n' for _ in range(100000)))" "$TRAB/ceps.tsv" "$TRAB/ceps8.txt"

CARGA=$(sysctl -n vm.loadavg 2>/dev/null | awk '{print $2}' || uptime)
docker run --rm -v "$TRAB:/b" debian:bookworm-slim bash -c \
  'apt-get update -qq >/dev/null && apt-get install -y -qq wrk curl >/dev/null 2>&1; /b/bench.sh'
python3 -I -c "
import json, sys
d = json.load(open(sys.argv[1]))
d.update(commit=sys.argv[2], data=sys.argv[3], cargaHospedeiroAntes=float(sys.argv[4]))
json.dump(d, open(sys.argv[5], 'w'), ensure_ascii=False, indent=2)" \
  "$TRAB/api.json" "$COMMIT" "$HOJE" "$CARGA" "$RAIZ/docs/evidencias/$HOJE-api-http-linux.json"
echo "evidência: docs/evidencias/$HOJE-api-http-linux.json"
