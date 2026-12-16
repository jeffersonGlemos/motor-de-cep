<p align="center">
  <img src="docs/imagens/banner.jpg" alt="O mapa do Brasil feito de pontos de luz, um por CEP, convergindo para um pequeno cubo: a base inteira num arquivo compacto" width="100%">
</p>

<h1 align="center">Motor de CEP</h1>

<p align="center">
  <strong>Todos os 1.209.314 CEPs do Brasil num arquivo de 6,7 MB, consultado em nanossegundos.</strong><br>
  Estruturas de dados no lugar de um banco de dados, com cada número medido e um comando que reproduz tudo.
</p>

<p align="center">
  <img alt="Versão alfa" src="https://img.shields.io/badge/versão-alfa-c0392b?labelColor=1b1f27">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-motor%20e%20API-f2b134?logo=rust&logoColor=white&labelColor=1b1f27">
  <img alt="TypeScript" src="https://img.shields.io/badge/TypeScript-página-f2b134?logo=typescript&logoColor=white&labelColor=1b1f27">
  <img alt="Licença MIT" src="https://img.shields.io/badge/licença-MIT-f2b134?labelColor=1b1f27">
  <img alt="CEPs" src="https://img.shields.io/badge/CEPs-1.209.314-f2b134?labelColor=1b1f27">
  <img alt="Arquivo" src="https://img.shields.io/badge/arquivo-6%2C7%20MB-f2b134?labelColor=1b1f27">
  <img alt="Divergências" src="https://img.shields.io/badge/divergências-0-f2b134?labelColor=1b1f27">
</p>

<p align="center">
  <a href="#-benchmark-motor-contra-postgresql-duckdb-e-clickhouse">📊 Benchmark</a> ·
  <a href="docs/comecar.md">🚀 Reproduzir</a> ·
  <a href="docs/arquitetura/README.md">🧩 Arquitetura</a> ·
  <a href="sdks/README.md">🔌 SDKs</a> ·
  <a href="docs/apresentacao/README.md">🎬 Apresentação</a> ·
  <a href="docs/dados-e-direitos.md">⚖️ Dados e direitos</a>
</p>

---

> [!WARNING]
> **Versão alfa.** O projeto está em fase de testes e ainda não é indicado para uso em produção: o formato do arquivo, a ABI em C e as APIs dos SDKs ainda podem mudar sem aviso. Os números publicados valem para a máquina em que foram medidos (Mac mini M4, arm64); as medições em x86-64 vêm depois.
>
> **Pacotes por linguagem.** Os SDKs ainda não estão nos repositórios oficiais. A publicação de cada um, no padrão da sua linguagem (NuGet para C#, Maven Central para Java, npm para Node.js e Packagist para PHP), virá numa próxima etapa. Até lá, compile a partir deste repositório.

<p align="center">
  <img src="docs/imagens/infografico-resumo.png" alt="Em números: 6,7 MB a base inteira, 20 vezes menor que o PostgreSQL; 42 ns por consulta em memória, 2.017 vezes mais rápido; 875 ns direto do arquivo; 0 divergências em 1.209.314 CEPs" width="100%">
</p>

## 📊 Benchmark: motor contra PostgreSQL, DuckDB e ClickHouse

A mesma base, os mesmos CEPs sorteados e a mesma máquina para todas as opções.

<p align="center">
  <img src="docs/imagens/infografico-tempo.png" alt="Tempo de uma consulta por CEP: motor em memória 42 ns, motor direto do arquivo 875 ns, PostgreSQL 85 µs, DuckDB com chave 223 µs, DuckDB sem índice 1,12 ms, ClickHouse 1,18 ms, CSV 15 ms" width="100%">
</p>

<p align="center">
  <img src="docs/imagens/infografico-tamanho.png" alt="Espaço para guardar todos os CEPs: motor 6,7 MB, ClickHouse 20,4 MB, DuckDB 22,8 MB, motor em memória 29,2 MB, DuckDB com chave 53,0 MB, CSV 77,0 MB, PostgreSQL 136,5 MB" width="100%">
</p>

A API HTTP própria responde **468 mil requisições por segundo** com 1 núcleo (Linux, wrk). Cada um dos 1.209.314 CEPs é lido de volta e comparado com a base original: **0 divergências**.

<details>
<summary>Os números em tabela</summary>

| | Tamanho | Consulta (mediana) |
| :-- | --: | --: |
| 🟡 **Motor, lendo o arquivo** (mmap) | **6,7 MB** | **875 ns** |
| 🟡 **Motor, base em memória** | 29,2 MB de RAM | **42 ns** |
| 🐘 PostgreSQL 17 (tabela + índice) | 136,5 MB | 84,7 µs |
| 🦆 DuckDB com chave primária | 53,0 MB | 223 µs |
| 🦆 DuckDB sem índice | 22,8 MB | 1,12 ms |
| 🏠 ClickHouse (MergeTree) | 20,4 MB | 1,18 ms ¹ |
| 📄 CSV | 77,0 MB | 15 ms |

¹ Média do clickhouse-benchmark. Medido num Apple M4. Os infográficos são gerados a partir dos dados medidos por `scripts/infograficos.mjs`.
</details>

Método, comandos e arquivos de evidência estão em [benchmarks](docs/benchmarks/README.md).

## 🔎 Como uma busca acontece

<p align="center">
  <img src="docs/imagens/pagina-consulta.jpg" alt="Página interativa: a consulta do CEP 01310-100 mostra Avenida Paulista e os cinco passos da busca, que leem 666 bytes de um arquivo de 6,7 MB" width="560">
</p>

A página interativa mostra o caminho de cada consulta: para achar a Avenida Paulista, o motor lê **666 bytes** de um arquivo de 6,7 MB, cerca de 0,01% da base. Cada passo diz qual técnica foi usada e quantos bytes ela leu.

<p align="center">
  <img src="docs/imagens/infografico-arquitetura.png" alt="Arquitetura: o OpenCEP vira um CSV de 77 MB, o cep construir gera a base.cep de 6,7 MB, e dela leem o modo arquivo (875 ns), o modo em memória (42 ns), a linha de comando, a API HTTP, a página interativa e a ABI em C com os SDKs" width="100%">
</p>

O mesmo arquivo serve a todos: a linha de comando, a API HTTP, a página e os SDKs. A visão completa está em [arquitetura](docs/arquitetura/README.md).

## 🧠 Por que cabe em 6,7 MB

<p align="center">
  <img src="docs/imagens/linhas-colunas.jpg" alt="À esquerda, uma pilha de linhas repetidas de tabela; à direita, as mesmas informações em poucas colunas com dicionário" width="720">
</p>

Um banco de dados por linhas guarda cada CEP como uma linha completa: "SP" aparece 331 mil vezes, "São Paulo" 57 mil, "Centro" 51 mil. **72% do texto da base é repetição.** O motor guarda cada coluna separada e escolhe uma técnica para cada uma:

| Técnica | O que faz |
| :-- | :-- |
| 📚 **Dicionário** | Cada texto distinto é guardado uma vez; a linha guarda só um número. |
| ✂️ **Front-coding e Huffman** | Nomes em ordem guardam só o que muda; letras comuns viram códigos de poucos bits. |
| 🧮 **RLE, bitpack e corridas** | Cada coluna usa a compressão que a deixa menor. |
| 🪜 **Elias-Fano e lacunas** | A lista de CEPs vira os saltos de um para o seguinte, com cerca de 3 bits por CEP depois do Huffman nas lacunas. |
| 🗺️ **Faixas de município** | A cidade sai da faixa de CEPs, sem precisar de coluna própria. |
| 🗂️ **mmap** | O arquivo é lido no lugar, sem copiar e sem carregar a base inteira. |

Nada é resumido: rua, complemento, bairro, cidade e UF de todos os CEPs estão no arquivo. Os detalhes estão em [formato do arquivo](docs/arquitetura/formato-do-arquivo.md).

## ⚡ Por que é tão rápido

<p align="center">
  <img src="docs/imagens/cache.jpg" alt="Um processador com um pacote de dados entrando direto na memória cache" width="720">
</p>

- **Rust do começo ao fim:** compilado para a máquina, sem coletor de lixo e sem pausas.
- **Sem copiar dados:** a resposta sai direto das fatias de bytes do arquivo mapeado.
- **Feito para o cache do processador:** no modo em memória, cada CEP ocupa uma linha de 6 bytes, com um índice de bits e uma busca em lote com prefetch. Detalhes em [modo em memória](docs/arquitetura/modo-em-memoria.md).

```mermaid
flowchart LR
    A["OpenCEP 2.0.1<br/>(dados dos Correios)"] --> B["preparar<br/>TSV"]
    B --> C["cep construir<br/>arquivo .cep de 6,7 MB"]
    C --> D["cep buscar<br/>875 ns, direto do arquivo"]
    C --> E["cep servir<br/>29 MB em memória, API HTTP"]
    C --> F["conferência<br/>0 divergências"]
```

## 🚀 Reproduzir

```sh
./reproduzir.sh              # baixa o OpenCEP, constrói, confere, mede e gera os dados da página
./reproduzir.sh --sem-banco  # sem Docker: para antes do PostgreSQL e não gera a página
```

Requisitos: **Rust 1.85+** e **Python 3**. Opcionais: **Docker**, para comparar com o PostgreSQL, e **Node.js 20+**, para a página. O passo a passo está em [`docs/comecar.md`](docs/comecar.md).

```sh
motor/target/release/cep buscar dados-opencep/base.cep 01310-100
motor/target/release/cep servir --arquivo dados-opencep/base.cep && curl localhost:8080/cep/01310100
npm install && npm run dev   # a página, em http://localhost:5173
```

## 🔌 Use na sua linguagem

<p align="center">
  <img src="sdks/imagens/infografico-sdks.png" alt="Uma consulta em memória por linguagem: Rust direto 70 ns, C pela ABI 188 ns, Java 529 ns, C# 549 ns, Node.js 857 ns, PHP 1,29 µs e PostgreSQL 85 µs" width="100%">
</p>

O motor também é uma biblioteca em C ([`cep-ffi`](cep-ffi/README.md)), com SDKs finos para **C#**, **Java**, **Node.js** e **PHP** em [`sdks/`](sdks/README.md). Todos abrem a mesma base, guardam uma cópia só por processo e trocam a base sem derrubar consultas em andamento. Os pacotes ainda não foram publicados: a publicação no NuGet, no Maven Central, no npm e no Packagist vem numa próxima etapa. Por enquanto, compile a partir deste repositório.

## 🎬 Apresentação

| | |
| :-: | :-: |
| <img src="docs/imagens/slide-colunar.jpg" alt="Slide: banco por linhas e banco por colunas" width="400"> | <img src="docs/imagens/slide-tamanhos.jpg" alt="Slide: tamanho em disco de cada opção" width="400"> |
| <img src="docs/imagens/slide-memoria.jpg" alt="Slide: dois jeitos de consultar a mesma base" width="400"> | <img src="docs/imagens/slide-velocidade.jpg" alt="Slide: tempo de uma consulta por CEP" width="400"> |

São 21 slides gerados a partir da própria página, com o roteiro de fala nas notas: [PowerPoint](docs/apresentacao/motor-de-cep.pptx) · [roteiro](docs/apresentacao/roteiro.md). Na página, use `?apresentacao=projeto`.

## 📂 Estrutura

<p align="center">
  <img src="docs/imagens/infografico-repositorio.png" alt="O mapa do repositório: motor, cep-ffi, sdks, página, dados, docs, reproduzir.sh, testes e scripts" width="100%">
</p>

```
.
├── reproduzir.sh    um comando: base → arquivo → conferência → medição → dados da página
├── motor/           motor em Rust (crate cep-motor, binário cep): formato, modo em memória, API HTTP
│   └── scripts/     preparar a base, medir, gerar os dados da página, bench/
├── src/, index.html página interativa (Vite + TypeScript, sem framework)
├── cep-ffi/         ABI em C (libcep + cep.h): a mesma base em qualquer linguagem
├── sdks/            SDKs de C#, Java, Node.js e PHP sobre a ABI, com benchmarks
├── dados/           JSON da página: agregados e 11 CEPs de exemplo
├── tests/, e2e/     Vitest e Playwright
├── scripts/         infográficos e PowerPoint da apresentação
└── docs/            site do projeto: arquitetura, benchmarks, evidências, apresentação
```

## 🛠️ Desenvolvimento

```sh
cargo test --release --manifest-path motor/Cargo.toml   # motor
npm run verify                                           # tipos, Vitest e Playwright
npm run demo                                             # recompila a página publicada em docs/demo/
scripts/apresentacao_pptx.sh                             # refaz o PowerPoint
node scripts/infograficos.mjs                            # refaz os infográficos do benchmark
```

O histórico está no [CHANGELOG](CHANGELOG.md).

## ⚖️ Dados e direitos

Os testes usam o [OpenCEP 2.0.1](https://github.com/SeuAliado/OpenCEP). **Os direitos sobre os dados de CEP são dos Correios.** Este repositório **não distribui a base**: o `reproduzir.sh` baixa a base do OpenCEP na sua máquina e confere o SHA-256. A página traz só números agregados e 11 CEPs de exemplo. Mais em [dados e direitos](docs/dados-e-direitos.md).

## 📜 Licença

O código está sob a [licença MIT](LICENSE). Ela vale para o código, a página e a documentação deste repositório, e **não** para os dados de CEP.

<sub>As ilustrações do topo e das seções foram geradas com o Gemini (Nano Banana). As capturas são da própria página.</sub>
