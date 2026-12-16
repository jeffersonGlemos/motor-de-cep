#!/usr/bin/env bash
# Compila a biblioteca, confere que o cep.h está em dia e roda o teste em C contra a
# biblioteca dinâmica (e, com SANITIZE=1, com AddressSanitizer e ThreadSanitizer).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release
if command -v cbindgen >/dev/null; then
  cbindgen --config cbindgen.toml --output target/cep.h.novo 2>/dev/null
  diff -u include/cep.h target/cep.h.novo || { echo "cep.h desatualizado: rode cbindgen (ver cabeçalho do arquivo)"; exit 1; }
fi
[ -f testes/amostra.cep ] || cargo run --release --example amostra -- testes/amostra.cep
[ -f testes/amostra-v2.cep ] || cargo run --release --example amostra -- testes/amostra-v2.cep v2
LIB=target/release
cc -std=gnu11 -Wall -Wextra -Werror -O1 -Iinclude testes/teste.c -L"$LIB" -lcep -lpthread -o target/teste_c
DYLD_LIBRARY_PATH="$LIB" LD_LIBRARY_PATH="$LIB" ./target/teste_c testes
if [ "${SANITIZE:-0}" = 1 ]; then
  for s in address thread; do
    cc -std=gnu11 -g -fsanitize=$s -Iinclude testes/teste.c -L"$LIB" -lcep -lpthread -o target/teste_c_$s
    DYLD_LIBRARY_PATH="$LIB" LD_LIBRARY_PATH="$LIB" ./target/teste_c_$s testes
  done
fi
