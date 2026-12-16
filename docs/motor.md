---
title: Motor e linha de comando
nav_order: 3
---

# Motor e linha de comando

Motor de CEP em Rust: a base nacional inteira num único arquivo compacto (`.cep`), consultada direto dos bytes. Crate `cep-motor` (biblioteca) e binário `cep` (linha de comando).

Com o OpenCEP 2.0.1 (1.209.314 CEPs, 5.882 faixas de município), o arquivo tem **6.740.232 bytes**. Uma consulta leva 875 ns (p50) lendo o arquivo por mmap e 42 ns (p50) no modo em memória, contra 84,7 µs do PostgreSQL 17 na mesma máquina. Números e método: [benchmarks](benchmarks/README.md).

- Formato do arquivo e técnicas: [`docs/arquitetura/formato-do-arquivo.md`](arquitetura/formato-do-arquivo.md)
- Modo em memória: [`docs/arquitetura/modo-em-memoria.md`](arquitetura/modo-em-memoria.md)
- API HTTP: [`docs/arquitetura/api-http.md`](arquitetura/api-http.md)

## Compilar e testar

```sh
cd motor
cargo build --release          # motor/target/release/cep
cargo test --release           # testes de unidade e o teste do servidor pela rede
cargo build --release --no-default-features   # sem o cliente PostgreSQL (tira o medir-banco)
```

O perfil `release` usa `lto = "fat"`, `codegen-units = 1` e `panic = "abort"`. A feature `banco` (ligada por padrão) traz o cliente `postgres`, usado só pelo `cep medir-banco`.

## Entrada

O motor lê dois arquivos TSV (UTF-8, sem cabeçalho), escritos por `motor/scripts/preparar_opencep.py`:

| Arquivo | Colunas |
| :-- | :-- |
| `ceps.tsv` | CEP (inteiro, sem zeros à esquerda), logradouro, bairro, código IBGE do município, geral (`1` = CEP sem logradouro próprio), `0`, complemento (opcional) |
| `municipios.tsv` | código IBGE, nome, UF |

Um CEP **geral** (10.392 na base) não tem rua: fica só na faixa do seu município e responde com cidade e UF.

## Linha de comando

```
cep construir --ceps ceps.tsv --municipios municipios.tsv --saida base.cep [--sem t1,t2]
cep buscar base.cep 01310-100 [--rastro]
cep servir --arquivo base.cep [--endereco 127.0.0.1:8080] [--threads N]
cep medir --ceps ceps.tsv --municipios municipios.tsv --dir saida [--rastros 01310100,…]
cep tempo a.cep [b.cep …]
cep medir-banco --csv base.csv --conexao "host=… user=…"
```

Em erro, o comando escreve `erro: …` na saída de erro e sai com código 1.

### `construir`

Monta o `.cep` com todas as técnicas e mostra o tamanho de cada seção e de cada parte (coluna de ids e dicionário):

```sh
cep construir --ceps ceps.tsv --municipios municipios.tsv --saida base.cep
```

```
1209314 CEPs, 1198922 linhas, 5882 faixas, 6740232 bytes
  cabeçalho                      40
  chaves                     453240
  logradouro                4947152
  complemento                763536
  bairro                     468864
  nomes dos municípios        58032
  faixas                      49368
    logradouro: coluna (ocorrência)     1328880
    logradouro: dicionário              3618272
    …
```

A saída é determinística: duas construções da mesma base dão o mesmo arquivo, byte a byte. `--sem` desliga técnicas para investigação: `contexto`, `ocorrencia`, `lacunas`, `palavras` e `lacunas-contexto`.

### `buscar`

```sh
cep buscar base.cep 01310-100       # aceita com ou sem hífen
cep buscar base.cep 37800000        # CEP geral: só cidade e UF
cep buscar base.cep 00000000        # {"tipo": "inexistente"}
cep buscar base.cep 01310100 --rastro
```

Saída em JSON, com `tipo` igual a `endereco`, `faixa` ou `inexistente`. Com `--rastro`, mostra os bytes lidos em cada passo e quantas páginas do sistema operacional a consulta tocou:

```json
{
  "cep": "01310100",
  "paginas": 39,
  "passos": [
    { "bytes": 70,  "tecnica": "Lacunas com Huffman" },
    { "bytes": 177, "tecnica": "RLE ou bitpack" },
    { "bytes": 110, "tecnica": "Faixas de município" },
    { "bytes": 309, "tecnica": "Front-coding e Huffman" }
  ],
  "resultado": { "tipo": "endereco", "logradouro": "Avenida Paulista", "complemento": "de 612 a 1510 - lado par",
                 "bairro": "Bela Vista", "cidade": "São Paulo", "uf": "SP" },
  "tamanhoPagina": 16384
}
```

### `servir`

Sobe a API HTTP sobre o modo em memória, uma thread por núcleo (padrão: todos os núcleos):

```sh
cep servir --arquivo base.cep --endereco 0.0.0.0:8080 --threads 4
# cep servir: 29 MB em memória, carga 428 ms (ler o arquivo + decodificar), 4 threads em http://0.0.0.0:8080/cep/01310100
```

O arquivo é lido uma vez e decodificado; depois disso não precisa mais ficar mapeado. Detalhes na seção [API HTTP](#api-http).

### `medir`

A medição completa que alimenta a página e as evidências. Escreve em `--dir` o `base.csv`, o `base.cep` e o `relatorio.json`:

1. **Cascata:** constrói o arquivo 11 vezes, ligando uma técnica por vez (dicionário, front-coding, Huffman, palavras, RLE/bitpack, Elias-Fano, faixas, ocorrência, lacunas, lacunas com contexto, contexto), e anota os bytes de cada seção.
2. **Conferência:** consulta todos os CEPs e compara com o que entrou; depois compara o modo em memória (consulta a consulta e em esteira) com o modo arquivo.
3. **Tempo:** 200 mil consultas sorteadas (semente fixa) no modo arquivo e no modo em memória, mais 300 consultas no CSV.
4. **Rastros** dos CEPs de `--rastros`.

Sai com erro se algum CEP responder diferente do que entrou. Normalmente roda por `scripts/medir.sh`.

### `tempo`

Compara o tempo de consulta de vários arquivos em 7 rodadas alternadas (a carga da máquina pesa igual para todos), com as mesmas 200 mil consultas. Mostra o p50 e a média em lote de cada arquivo e o tempo de cada parte (linha e ids de cada coluna). Com `CEP_PERFIL=n`, só consulta, n rodadas no 1º arquivo, para um amostrador de perfil.

### `medir-banco`

Carrega o `base.csv` numa tabela do PostgreSQL (`cep integer PRIMARY KEY`), roda `VACUUM ANALYZE` e mede 20 mil consultas preparadas (`SELECT … WHERE cep = $1`) depois de 2 mil de aquecimento. Imprime JSON com o tamanho (`pg_total_relation_size`), a versão e os percentis. Precisa da feature `banco`.

### Variáveis de investigação (para quem desenvolve o motor)

Não mudam o arquivo padrão; servem para comparar alternativas: `CEP_FORMATO_<CAMPO>` (força o formato de uma coluna, ex.: `CEP_FORMATO_BAIRRO=RLE+ocorrência`), `CEP_PESO` (peso de tempo na escolha do formato; padrão 0), `CEP_BLOCO_RUAS`, `CEP_BLOCO_COMP`, `CEP_BLOCO_BAIRRO`, `CEP_BLOCO_MUN`, `CEP_BLOCO_CHAVES`, `CEP_LAC_MODO`, `CEP_CONTEXTOS`, `CEP_SEM_COMPL`, `CEP_SEM_VARIAVEL` e `CEP_DEPURAR`.

## Dois modos de consulta

| | Arquivo (mmap) | Memória (`Quente`) |
| :-- | :-- | :-- |
| Como abre | `Motor::abrir(&mmap)`: lê o cabeçalho e os índices das seções; nada é copiado | `Quente::novo(motor.exportar())`: decodifica tudo uma vez |
| Memória | as páginas do arquivo que a consulta toca (6,7 MB no total) | 29.184.951 B |
| Abertura | lê o cabeçalho e monta os leitores das seções: ~0,6 ms na base nacional ([`sdks/`](../sdks/README.md)) | 317 ms |
| Consulta (p50) | 875 ns | 42 ns (18 ns por CEP em lote com prefetch) |
| Para quê | processo curto, função serverless, pouca RAM, rastro da consulta | servidor de longa duração, vazão máxima |

Os dois modos dão a mesma resposta para todos os 1.209.314 CEPs (0 divergências na medição de 2026-12-12).

## API HTTP

`GET /cep/<cep>`, com o CEP em 8 dígitos, com ou sem hífen (`01310100` ou `01310-100`). Também aceita `HEAD`. A query string é ignorada.

| Situação | Status | Corpo |
| :-- | :-- | :-- |
| CEP com endereço | 200 | `{"cep":"01310100","logradouro":"Avenida Paulista","complemento":"de 612 a 1510 - lado par","bairro":"Bela Vista","cidade":"São Paulo","uf":"SP"}` |
| CEP geral (só a faixa do município) | 200 | `{"cep":"37800000","cidade":"Guaxupé","uf":"MG"}` |
| CEP que não existe | 404 | `{"erro":"CEP não encontrado"}` |
| Caminho fora de `/cep/` | 404 | `{"erro":"use /cep/00000000"}` |
| CEP com formato inválido | 400 | `{"erro":"CEP inválido: use 8 dígitos"}` |
| Requisição com corpo (`Content-Length` ou `Transfer-Encoding`) | 400 | `{"erro":"requisição com corpo"}` (fecha a conexão) |
| Linha de requisição malformada | 400 | `{"erro":"requisição inválida"}` (fecha a conexão) |
| Método diferente de GET e HEAD | 405 | `{"erro":"só GET"}`, com `Allow: GET, HEAD` |
| Cabeçalho com mais de 8 KB | 431 | `{"erro":"requisição grande demais"}` (fecha a conexão) |
| Versão diferente de HTTP/1.x | 505 | `{"erro":"só HTTP/1.x"}` (fecha a conexão) |

Toda resposta tem `Content-Type: application/json; charset=utf-8` e `Content-Length`. O campo `cep` volta sempre com 8 dígitos, sem hífen. O `complemento` vem vazio (`""`) na maioria dos CEPs. HTTP/1.1 mantém a conexão aberta, salvo `Connection: close`; HTTP/1.0 fecha, salvo `Connection: keep-alive`. Várias requisições no mesmo envio (pipelining) são respondidas em ordem.

```sh
curl -i http://127.0.0.1:8080/cep/01310-100
```

Desenho do servidor: [`docs/arquitetura/api-http.md`](arquitetura/api-http.md).

## Biblioteca

```rust
// Esboço: os erros de Motor::abrir são String; ajuste o `?` ao tipo de erro do seu código.
use cep_motor::{Motor, Quente, Consulta, Saida, Tipo, Rastro};

let f = std::fs::File::open("base.cep")?;
let mm = unsafe { memmap2::Mmap::map(&f)? };

// Modo arquivo: consulta direto dos bytes mapeados.
let motor = Motor::abrir(&mm)?;                     // Result<Motor, String>
let mut saida = Saida::default();                   // reaproveitada entre consultas
match motor.buscar_em(1310100, &mut saida, &mut Rastro::desligado()) {
    Tipo::Endereco => println!("{}, {}", saida.logradouro, saida.cidade),
    Tipo::Faixa => println!("CEP geral de {}/{}", saida.cidade, saida.uf),
    Tipo::Inexistente => println!("não existe"),
}

// Modo em memória: decodifica uma vez; depois o arquivo pode ser fechado.
let quente = Quente::novo(motor.exportar());
if let Consulta::Endereco { logradouro, bairro, cidade, uf, .. } = quente.buscar(1310100) {
    println!("{logradouro}, {bairro}, {cidade}/{uf}");  // fatias, sem cópia
}
```

| Tipo | Para quê |
| :-- | :-- |
| `Motor<'a>` | Leitor do arquivo, emprestado dos bytes (`&'a [u8]`, normalmente um mmap). `abrir`, `buscar` (devolve `Resultado`, com `String`s novas), `buscar_em` (escreve numa `Saida`, sem alocar quando ela já tem capacidade), `exportar` (tudo decodificado, para o modo em memória), `formato_colunas`. Recusa arquivo de outra versão do formato. |
| `Quente` | Modo em memória. `novo(Exportado)`, `buscar` (devolve `Consulta`, sem cópia), `buscar_em` (copia para uma `Saida`, a comparação justa com o modo arquivo), `buscar_lote` e `buscar_lote_em` (esteira com prefetch, mesma resposta, na ordem), `memoria` (bytes ocupados). É só leitura: pode ser compartilhado entre threads por `Arc`. |
| `Consulta<'a>` | Resposta do modo em memória: `Endereco { logradouro, complemento, bairro, cidade, uf }` com `&str`, `Faixa { cidade, uf }` ou `Inexistente`. |
| `Saida` | Os cinco campos (`logradouro`, `complemento`, `bairro`, `cidade`, `uf`) como `String`, reaproveitados entre consultas. |
| `Tipo` | `Endereco`, `Faixa` ou `Inexistente`: o que `buscar_em` achou. |
| `Resultado` | Como `Tipo`, mas com os textos (`String`), comparável com `==`. |
| `Rastro` | `Rastro::desligado()` (custo de um teste de booleano) ou `Rastro::ligado()`, que anota os bytes lidos por passo. |
| `construir`, `Registro`, `Municipio`, `Tecnicas` | Construção do arquivo; `Tecnicas::todas()` é o padrão, e cada técnica pode ser desligada para medir o seu ganho. |
| `servidor::servir(Arc<Quente>, SocketAddr, threads)` | Sobe a API HTTP e bloqueia. |

## Código

| Arquivo | O que tem |
| :-- | :-- |
| `src/arquivo.rs` | Formato do arquivo (cabeçalho, seções, `VERSAO`), construção e o `Motor` |
| `src/lacunas.rs` | Chaves por lacunas com Huffman, tabelas por contexto e índice dos blocos em Elias-Fano |
| `src/elias_fano.rs` | Elias-Fano (lista crescente com busca sem descompactar) |
| `src/coluna.rs`, `src/velhos.rs` | Colunas de ids: bitpack, RLE, corridas, esparso, ocorrência, ids repetidos em tamanho variável |
| `src/dicionario.rs`, `src/huffman.rs` | Dicionários com front-coding e Huffman por caractere ou por palavra |
| `src/complemento.rs` | Previsão pelo contexto nos complementos (o "/B" = A + 1) |
| `src/inteiros.rs`, `src/bits.rs` | Inteiros de largura fixa e leitura/escrita de bits |
| `src/quente.rs` | Modo em memória |
| `src/servidor.rs` | API HTTP |
| `src/rastro.rs` | Registro dos bytes lidos por passo |
| `src/main.rs` | A linha de comando |
| `examples/` | `bancada` (A/B do modo arquivo), `etapas` e `perfil` (tempo por etapa), `memoria` (variantes do modo em memória), `carga_http` (gerador de carga leve com pipelining), `carga`, `estat`, `ordem` (investigações) |
| `scripts/` | `preparar_opencep.py`, `preparar.sh` (base alternativa: endereços do CNEFE 2022, do IBGE), `medir.sh`, `gerar_dados.py`, `bench/` |

## Licença

O `Cargo.toml` declara MIT para o código. Os dados de CEP são dos Correios e não são distribuídos aqui: ver [dados e direitos](dados-e-direitos.md).
