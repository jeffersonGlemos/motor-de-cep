#!/usr/bin/env bash
# Exporta a apresentação do projeto (?apresentacao=projeto) para PowerPoint, com o roteiro nas notas.
#   scripts/apresentacao_pptx.sh   →   docs/apresentacao/motor-de-cep.pptx
# Precisa de Node (com as dependências do projeto e o Chromium do Playwright) e do python-pptx.
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
cd "$RAIZ"
TMP="$(mktemp -d)"
npm run build >/dev/null
npx vite preview --port 4174 --strictPort >/dev/null 2>&1 &
PREVIEW=$!
trap 'kill $PREVIEW 2>/dev/null; rm -rf "$TMP"' EXIT
for _ in $(seq 1 30); do curl -s -o /dev/null http://localhost:4174/ && break; sleep 0.3; done
node scripts/fotografar_apresentacao.mjs http://localhost:4174/ "$TMP"
"${PYTHON:-python3}" scripts/montar_pptx.py "$TMP" docs/apresentacao/roteiro.md docs/apresentacao/motor-de-cep.pptx
