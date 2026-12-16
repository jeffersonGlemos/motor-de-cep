# Roteiro comum dos benchmarks dos SDKs

> **Aviso:** todos os números publicados até aqui foram medidos num **Mac mini M4** (Apple Silicon, arm64, Mac16,10, 16 GB, macOS 27.2.1). As medições em **x86-64** (também chamado x64 ou amd64) ainda estão por vir; até lá, não tome estes números como válidos para servidores Intel ou AMD.

Todo SDK mede **as mesmas coisas, do mesmo jeito**, e grava o resultado em `sdks/<sdk>/dados/bench.json` no formato abaixo. As imagens (`sdks/<sdk>/imagens/infografico-*.png`) saem desse JSON com `node scripts/infograficos-sdk.mjs <sdk>`; nenhum número é digitado à mão. A referência (Rust direto e C pela ABI) é medida pelo mesmo roteiro em `cep-ffi/dados/bench.json`.

## Carga

- Base: a nacional (`base.cep` do `reproduzir.sh`, 1.209.314 CEPs), indicada por `CEP_BASE`.
- Consultas: 200 mil CEPs sorteados entre os CEPs da base, sempre os mesmos e na mesma ordem (mesma semente do `cep tempo`). Gere com:
  ```sh
  cd cep-ffi && cargo run --release --example consultas -- "$CEP_BASE" target/consultas.txt
  ```
  O arquivo (um CEP de 8 dígitos por linha) não vai para o repositório. O bench lê o caminho de `CEP_CONSULTAS` (padrão `cep-ffi/target/consultas.txt`).

## Medidas

Rodadas: **15**. Cada rodada passa pelas 200 mil consultas uma vez; o valor da rodada é o tempo total ÷ 200 mil. O resultado é a **mediana das rodadas**. Antes das rodadas, uma passada inteira de aquecimento sem medir (JIT, cache).

| Chave | Unidade | O que mede |
| :-- | :-- | :-- |
| `vazia` | ns | `cep_abi_versao()` pela ponte da linguagem: o custo puro da fronteira |
| `numero_memoria` | ns | `buscar(cep inteiro)` da API pública, modo memória, devolvendo o objeto da linguagem |
| `numero_arquivo` | ns | idem, modo arquivo |
| `texto_memoria` | ns | `buscar("01310-100")` da API pública (com a normalização), modo memória. As strings "00000-000" são montadas antes de medir |
| `texto_arquivo` | ns | idem, modo arquivo |
| `carga_memoria` | ms | `abrir(memória)` sem outra instância viva: mediana de 5 (abre, mede, fecha) |
| `reabrir` | µs | `abrir` da API pública com a mesma base já aberta no modo memória (o singleton do SDK ou o registro do motor devolve a mesma instância; no SDK, sem fechar). Na referência em C: `cep_abrir` + `cep_fechar` da referência extra. Mediana de 1.000 |
| `abrir_fechar_arquivo` | µs | `abrir(arquivo)` + `fechar` da API pública sem outra referência viva (o caso do PHP-FPM sem preload): mediana de 200 |

`CEP_RODADAS` muda o número de rodadas **só para conferir que o bench roda**; a medição que vai para o JSON usa 15, com a máquina parada (um bench de cada vez, nada mais pesado rodando).

Para não deixar o compilador ou o JIT jogar o trabalho fora, some algo de cada resultado (por exemplo o tamanho da cidade) num acumulador e imprima no fim.

## Formato do JSON

```json
{
  "sdk": "node",
  "linguagem": "Node.js 20.19.0",
  "ponte": "koffi 3.5.0",
  "maquina": "Apple M4 (Mac16,10), 16 GB, macOS 27.2.1",
  "base": { "ceps": 1209314, "bytes": 6740232 },
  "metodo": "200 mil CEPs sorteados (cep-ffi/examples/consultas.rs), 15 rodadas, mediana; ver sdks/BENCH.md",
  "rodadas": 15,
  "consultas": 200000,
  "medidas": {
    "vazia": {
      "valor": 12.1,
      "unidade": "ns",
      "conferido": true,
      "origem": { "commit": "abc1234", "comando": "npm run bench", "data": "2026-12-15", "fonte": "medicao" }
    }
  }
}
```

Todas as 8 chaves de `medidas` são obrigatórias. `commit` é o `git rev-parse --short HEAD` no momento da medição.
