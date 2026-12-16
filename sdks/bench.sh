#!/usr/bin/env bash
# Mede a referência (Rust e C) e os 4 SDKs pelo roteiro comum (sdks/BENCH.md), um de cada vez,
# e gera as imagens. Uso: CEP_BASE=/caminho/base.cep sdks/bench.sh
set -euo pipefail
RAIZ="$(cd "$(dirname "$0")/.." && pwd)"
: "${CEP_BASE:?defina CEP_BASE com o caminho da base nacional (.cep)}"
export CEP_BASE
export CEP_CONSULTAS="${CEP_CONSULTAS:-$RAIZ/cep-ffi/target/consultas.txt}"
export DOTNET_ROOT="${DOTNET_ROOT:-/opt/homebrew/opt/dotnet/libexec}"
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk}"
export PATH="/opt/homebrew/opt/dotnet/bin:$JAVA_HOME/bin:$PATH"

cd "$RAIZ/cep-ffi"
cargo build --release -q
[ -f "$CEP_CONSULTAS" ] || cargo run --release -q --example consultas -- "$CEP_BASE" "$CEP_CONSULTAS"
echo "== referência (Rust e C)"; cargo run --release -q --example bench
echo "== node";   (cd "$RAIZ/sdks/node" && npm run -s bench)
echo "== php";    (cd "$RAIZ/sdks/php" && php bench/bench.php)
echo "== csharp"; (cd "$RAIZ/sdks/csharp" && dotnet run -c Release --project bench)
echo "== java";   (cd "$RAIZ/sdks/java" && mvn -q -Pbench test-compile exec:exec)
echo "== imagens"; (cd "$RAIZ" && node scripts/infograficos-sdk.mjs)
