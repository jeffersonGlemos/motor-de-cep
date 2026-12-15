#!/bin/bash
# Vazão da API HTTP (`cep servir`) no Linux: servidor nos núcleos 0..T-1, gerador nos demais (taskset),
# pelo loopback. Cada configuração roda $REPETICOES vezes (mediana). Grava $SAIDA (JSON).
#
#   docker run --rm -v <pasta com target/, base.cep, ceps8.txt, aleatorio.lua>:/b debian:bookworm-slim \
#     bash -c 'apt-get update -qq && apt-get install -y -qq wrk curl >/dev/null; /b/bench.sh'
#
# Normalmente chamado por api_linux.sh. Espera em /b: target/release/cep e examples/carga_http (Linux),
# base.cep, ceps.tsv, ceps8.txt (CEPs de 8 dígitos, um por linha) e aleatorio.lua.
set -u
S=/b/target/release/cep; G=/b/target/release/examples/carga_http
SAIDA=${SAIDA:-/b/api.json}
N=$(nproc)
# wrk escreve latência como 508.00us / 1.08ms / 1.2s: converte para ns.
ns() { awk -v v="$1" 'BEGIN{ u=v; sub(/[0-9.]+/,"",u); n=v+0; m=(u=="us")?1e3:(u=="ms")?1e6:(u=="s")?1e9:1; printf "%d", n*m }'; }
LINHAS=()
REPETICOES=${REPETICOES:-3}
# Mediana de uma lista de números (um por argumento).
mediana() { printf '%s\n' "$@" | sort -n | awk '{a[NR]=$1} END{print a[int((NR+1)/2)]}'; }
for T in 1 2 4; do
  GEN=$((N - T)); CPUS_G="$T-$((N-1))"
  taskset -c 0-$((T-1)) $S servir --arquivo /b/base.cep --endereco 127.0.0.1:8080 --threads $T 2>/dev/null & P=$!
  for i in $(seq 1 50); do curl -s -o /dev/null http://127.0.0.1:8080/cep/01310100 && break; sleep 0.1; done
  R=(); L50=(); L99=(); PP=(); ERROS=0
  for rep in $(seq 1 $REPETICOES); do
    W=$(taskset -c $CPUS_G wrk -t$GEN -c256 -d8s --latency -s /b/aleatorio.lua http://127.0.0.1:8080 2>&1)
    R+=("$(awk '/Requests\/sec/{printf "%d", $2}' <<<"$W")")
    L50+=("$(ns "$(awk '/^ +50%/{print $2}' <<<"$W")")"); L99+=("$(ns "$(awk '/^ +99%/{print $2}' <<<"$W")")")
    E=$(awk '/Non-2xx/{print $NF}' <<<"$W"); ERROS=$((ERROS + ${E:-0}))
    PP+=("$(taskset -c $CPUS_G $G 127.0.0.1:8080 /b/ceps.tsv $GEN 4 16 6 | sed -E 's/.*pipeline 16: ([0-9]+) req.*/\1/')")
  done
  RPS=$(mediana "${R[@]}"); P50=$(mediana "${L50[@]}"); P99=$(mediana "${L99[@]}"); PIPE=$(mediana "${PP[@]}")
  echo "servidor $T núcleo(s), gerador $GEN: wrk ${R[*]} → mediana $RPS req/s, p50 $P50 ns, p99 $P99 ns, não-2xx $ERROS; pipeline 16: ${PP[*]} → $PIPE"
  LINHAS+=("{\"nucleos\":$T,\"nucleosGerador\":$GEN,\"reqPorSegundo\":$RPS,\"p50Ns\":$P50,\"p99Ns\":$P99,\"respostasNao2xx\":$ERROS,\"pipeline16ReqPorSegundo\":$PIPE,\"rodadasReqPorSegundo\":[$(IFS=,; echo "${R[*]}")]}")
  kill $P; wait $P 2>/dev/null; sleep 0.5
done
{
  echo "{\"maquina\":\"Linux $(uname -r) $(uname -m), $N núcleos\",\"gerador\":\"$(wrk --version 2>&1 | head -1 | cut -c1-40)\","
  echo "\"conexoes\":256,\"segundos\":8,\"repeticoes\":$REPETICOES,\"rodadas\":["
  (IFS=,; echo "${LINHAS[*]}")
  echo "]}"
} > "$SAIDA"
