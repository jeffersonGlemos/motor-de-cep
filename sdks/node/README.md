# @motor-de-cep/node

> [!WARNING]
> **Versão alfa, em testes.** Ainda não é indicado para uso em produção: a API pode mudar entre versões. Os pacotes serão publicados no npm, o repositório padrão da linguagem, numa próxima etapa; por enquanto, compile a partir deste repositório.

SDK de Node.js do motor de CEP, sobre a ABI em C do [`cep-ffi`](../../cep-ffi/README.md). Consulta síncrona, sem rede e sem banco: o arquivo `.cep` é aberto uma vez e cada busca custa algumas centenas de nanossegundos.

> Ainda não publicado no npm (`"private": true`). O arquivo `.cep` não vem no pacote (direitos sobre os dados): gere a base com `./reproduzir.sh` na raiz do repositório.

## Uso

```js
const { abrir } = require('@motor-de-cep/node');

const cep = abrir('/dados/base.cep', { modo: 'memoria' }); // ou 'arquivo' (padrão)

cep.buscar('01310-100');
// { tipo: 'endereco', cep: '01310-100', logradouro: 'Avenida Paulista',
//   complemento: 'de 612 a 1510 - lado par', bairro: 'Bela Vista', cidade: 'São Paulo', uf: 'SP' }

cep.buscar('37800-000'); // { tipo: 'faixa', cidade: 'Guaxupé', uf: 'MG', logradouro: '', bairro: '', ... }
cep.buscar('99999-999'); // null (não existe)
cep.buscar('1234');      // lança CepErro (codigo -3, CEP mal formado)

cep.info();              // { caminho, modo, ceps, memoria, abi, biblioteca }
cep.recarregar();        // depois de trocar a base por rename no mesmo caminho
cep.recarregar('/dados/base-nova.cep');
cep.fechar();
```

- **`abrir(caminho, { modo })`** é idempotente: o mesmo caminho e modo devolvem a mesma instância (singleton no escopo do módulo). Por baixo, o registro do motor devolve o mesmo handle nativo no processo inteiro, inclusive entre `worker_threads` (há teste provando).
- **`buscar(cep)`** aceita `"01310-100"`, `"01310100"`, `" 01.310-100 "` ou o número `1310100`; a normalização é a da ABI (`cep_normalizar`). Devolve `cep` sempre como `00000-000`; campos vazios vêm como `""`.
- **`recarregar(novoCaminho?)`** abre a base nova, troca a referência e só então fecha a antiga; se a nova não abrir, a antiga continua. Troque o arquivo sempre por `rename` (gere `base.cep.tmp` e renomeie): sobrescrever no lugar um arquivo mapeado pode derrubar o processo com `SIGBUS`.
- **Modos:** `memoria` para processos de vida longa (servidor Node: ~0,45 s e ~29 MB na carga, consulta mais rápida); `arquivo` para abrir em menos de 1 ms e compartilhar as páginas entre processos.

Exemplo completo: [`examples/consulta.ts`](examples/consulta.ts) (`npm run exemplo`).

## Por que koffi

O [koffi](https://koffi.dev) chama a ABI em C direto do JavaScript, sem compilar addon nem ter toolchain na máquina de quem instala, e aceita `Buffer` como ponteiro, o que permite reaproveitar a struct de resultado e o buffer de textos em toda consulta. O napi-rs daria uma chamada um pouco mais barata, mas exigiria um segundo binding em Rust só para o Node; com o koffi o SDK fica em ~450 linhas de TypeScript sobre o mesmo `libcep` que os outros SDKs usam, e o custo medido da fronteira (~13 ns) é pequeno perto da consulta.

## Onde o SDK procura a biblioteca nativa

1. Variável de ambiente `CEP_LIB` (caminho completo de `libcep.dylib`, `libcep.so` ou `cep.dll`).
2. Pacote da plataforma, no padrão do napi-rs: `@motor-de-cep/node-darwin-arm64`, `-darwin-x64`, `-linux-x64-gnu`, `-linux-arm64-gnu`, `-win32-x64-msvc`. Os `package.json` desses pacotes estão em [`npm/`](npm/); na publicação, o CI copia o binário para cada pasta e move `optionalDependenciesAoPublicar` para `optionalDependencies` (fica fora agora para o `npm install` não procurar pacotes que ainda não existem).
3. Build local do repositório: `../../cep-ffi/target/release/`.

Ao carregar, o SDK confere `cep_abi_versao()` e recusa uma biblioteca com versão maior diferente de 1.

## Desenvolvimento

```sh
cd sdks/node
npm install
npm test          # compila (tsc) e roda node:test: 19 testes
npm run exemplo
CEP_BASE=/caminho/base.cep npm run bench   # ver Benchmark
```

Os testes usam as bases fictícias `cep-ffi/testes/amostra.cep` e `amostra-v2.cep` e cobrem: os 3 resultados (endereço, faixa, inexistente) nos 2 modos, CEP mal formado, `CEP_BUFFER_PEQUENO`, singleton, fechar, recarregar com `rename` da v2 sobre uma cópia temporária e dois `worker_threads` recebendo o mesmo handle nativo em modo memória.

## Benchmark

> **Aviso:** todos os números foram medidos num **Mac mini M4** (Apple Silicon, arm64). As medições em **x86-64** (x64/amd64, servidores Intel e AMD) ainda estão por vir.

<img src="imagens/infografico-resumo.png" alt="SDK Node.js em números" width="100%">

<img src="imagens/infografico-tempo.png" alt="Tempo de uma consulta no SDK Node.js contra Rust direto e PostgreSQL" width="100%">

<img src="imagens/infografico-fronteira.png" alt="Quanto a ponte do Node.js soma a cada consulta" width="100%">

| Medida | Node.js | C pela ABI (referência) |
| :-- | --: | --: |
| Chamada vazia (`cep_abi_versao`) | 13,4 ns | 0,8 ns |
| Consulta por número, memória | 857 ns | 188 ns |
| Consulta por texto, memória | 920 ns | 214 ns |
| Consulta por número, arquivo | 2.056 ns | 1.315 ns |
| Consulta por texto, arquivo | 2.194 ns | 1.428 ns |
| Carga do modo memória | 457 ms | 427 ms |
| Abrir de novo (mesma instância) | 6,5 µs | 8,0 µs |
| Abrir + fechar, modo arquivo | 576 µs | 576 µs |
| Rust direto, memória / arquivo | — | 69,9 ns / 1.336 ns |

Node.js 20.19.0, koffi 3.5.0. 200.000 CEPs sorteados da base nacional, média por consulta, mediana de 15 rodadas, 2026-12-15, commit `87d58a2`. Roteiro comum: [`sdks/BENCH.md`](../BENCH.md). Números brutos: [`dados/bench.json`](dados/bench.json). Para medir de novo:

```sh
CEP_BASE=/caminho/base.cep npm run bench     # só este SDK
CEP_BASE=/caminho/base.cep ../bench.sh   # referência, os 4 SDKs e as imagens, um de cada vez
```

A carga de consultas sai de `cep-ffi/examples/consultas.rs` e não vai para o repositório. A máquina não estava parada durante a medição (outros programas abertos, load average perto de 3,6); os números variam alguns por cento entre execuções.

## Pormenores

Coisas que encontramos ao construir e medir este SDK e que não aparecem só lendo a API:

- **O handle chega como `bigint`.** No koffi 3, o `cep_motor *` devolvido por `cep_abrir` vira um `bigint` no JavaScript, e `koffi.address` devolve esse mesmo valor. É isso que os testes comparam para provar que duas aberturas recebem a mesma instância.
- **`worker_threads` não dividem o singleton do módulo, mas dividem a instância.** Cada worker carrega o módulo do zero, com o seu próprio singleton. Mesmo assim, os workers e o thread principal recebem o mesmo endereço de handle, porque quem garante a instância única é o registro do motor. Resultado: uma só cópia de ~29 MB no modo memória, qualquer que seja o número de workers (há teste para isso).
- **Dependências por plataforma ainda desligadas.** Os pacotes `npm/<plataforma>` estão prontos, mas a lista fica em `optionalDependenciesAoPublicar`, e não em `optionalDependencies`, para o `npm install` não tentar baixar pacotes que ainda não existem. Na publicação, basta renomear o campo.
- **Buffer pequeno é tratado.** Se a ABI responder `CEP_BUFFER_PEQUENO`, o SDK cresce o buffer para o tamanho informado e repete a consulta. Com os 2.048 bytes padrão isso não acontece na base nacional.
- **`recarregar` que falha não derruba nada.** Se o arquivo novo não abrir, a base antiga continua respondendo e o erro sobe para quem chamou.
- **Onde procura a biblioteca:** `CEP_LIB`, depois o pacote da plataforma, depois `cep-ffi/target/release/`.
- **Medido só em Node 20.19.**
