---
permalink: /evidencias/
title: "Evidências"
nav_order: 9
---

# Evidências

Saídas brutas de medições e capturas da página. Todo número publicado no README, na página e nos documentos aponta para um arquivo daqui. Os arquivos não são editados depois de gravados: uma medição nova ganha um arquivo novo, com a data no nome (`AAAA-MM-DD-<assunto>.<ext>`).

Os arquivos `*-medicao-*` são escritos por `motor/scripts/medir.sh`; os `*-impl-*.png`, pelos testes do Playwright (`npm run e2e`); os `*-servidor-http*` e `*-k6-*`, à mão a partir dos roteiros de `motor/scripts/bench/` e de `motor/examples/carga_http.rs`. Método de cada medida: [`docs/benchmarks/`](../benchmarks/README.md).

## Onde está cada número

| Número publicado | Evidência |
| :-- | :-- |
| 6.740.232 bytes, 0 divergências em 1.209.314 CEPs | [`2026-12-12-medicao-motor.txt`](2026-12-12-medicao-motor.txt), [`…-relatorio.json`](2026-12-12-medicao-relatorio.json) |
| Consulta: 875 ns no arquivo, 42 ns em memória, 18 ns em esteira | [`2026-12-12-medicao-motor.txt`](2026-12-12-medicao-motor.txt) |
| PostgreSQL: 136,5 MB e 84,7 µs | [`2026-12-12-medicao-banco.json`](2026-12-12-medicao-banco.json) |
| DuckDB e ClickHouse | [`2026-12-13-bancos-colunares.json`](2026-12-13-bancos-colunares.json) |
| API HTTP: 468.265 req/s em 1 núcleo | [`2026-12-12-api-http-linux.json`](2026-12-12-api-http-linux.json) |
| SDKs (C#, Java, Node.js, PHP) e a ABI em C | `sdks/<sdk>/dados/bench.json` e `cep-ffi/dados/bench.json`, pelo roteiro de [`sdks/BENCH.md`](../../sdks/BENCH.md) |

Tudo foi medido num Mac mini M4 (Apple Silicon, arm64); medições em x86-64 ainda estão por vir.

## 2026-12-15: capturas refeitas da apresentação

| Arquivo | O que mostra |
| :-- | :-- |
| [`2026-12-15-impl-projeto-08-memoria.png`](2026-12-15-impl-projeto-08-memoria.png) | O slide dos dois jeitos de consultar (arquivo e memória), lado a lado. |
| [`2026-12-15-impl-projeto-21-fecho.png`](2026-12-15-impl-projeto-21-fecho.png) | O fechamento da apresentação, separando o "20× menor" do "2.017× mais rápido". |

## 2026-12-13: bancos colunares e apresentação do projeto

| Arquivo | O que prova |
| :-- | :-- |
| [`2026-12-13-bancos-colunares.json`](2026-12-13-bancos-colunares.json) | `bench/colunares.sh`: PostgreSQL com 109,2 MB de tabela e 27,2 MB de índice, linha média de 82 B (58 de dados); DuckDB 2.0.1 com 22,8 MB sem índice e 53,0 MB com chave primária (p50 de 1,12 ms e 223 µs); ClickHouse 25.8 com 20,4 MB e 1,18 ms de média; 72,1% do texto do CSV é repetição. Fonte de `dados/bancos.json`. |
| `2026-12-13-impl-projeto-*.png` (11 quadros) | Os slides da apresentação do projeto (`?apresentacao=projeto`), fotografados pelo Playwright, que também confere que nenhum quadro passa do palco 16:9. |
| `2026-12-13-impl-{consulta,cascata,comparacao,composicao,api}-{1920,360}.png` | As seções da página em 1920×1080 e em 360 px, sem rolagem horizontal. |
| `2026-12-13-impl-video-*.png` (8 quadros) | O modo de apresentação 16:9 da página. |

## 2026-12-12: motor integrado (6.740.232 B) e API HTTP

Base OpenCEP 2.0.1, 1.209.314 CEPs. Máquina: Apple M4, macOS; os testes de API no Linux usam o OrbStack no mesmo processador.

### Medição do motor (commit 996f192, página no 4af7f92)

| Arquivo | O que prova |
| :-- | :-- |
| [`2026-12-12-medicao-motor.txt`](2026-12-12-medicao-motor.txt) | A cascata com 11 técnicas (12 etapas contando o CSV) até 6.740.232 B; a conferência (1.209.314 CEPs, 0 divergências) nos dois modos; consulta no arquivo com p50 875 ns; modo em memória com p50 42 ns, média 55 ns, lote 42 ns, esteira 18 ns, 29.184.951 B e carga em 317 ms; CSV com p50 15,1 ms. |
| [`2026-12-12-medicao-relatorio.json`](2026-12-12-medicao-relatorio.json) | O mesmo, com detalhe: bytes de cada seção em cada etapa da cascata, formato escolhido por coluna, 1.198.922 linhas, 10.392 CEPs gerais, 5.882 faixas, rastros dos 11 CEPs da página (bytes por passo e páginas tocadas) e a máquina (Mac16,10, 16 GB, páginas de 16 KB). |
| [`2026-12-12-medicao-banco.json`](2026-12-12-medicao-banco.json) | PostgreSQL 17.12 com a mesma base: 136.503.296 B e p50 de 84,7 µs em 20 mil consultas. |

### API HTTP

| Arquivo | O que prova |
| :-- | :-- |
| [`2026-12-12-servidor-http.txt`](2026-12-12-servidor-http.txt) | Mac, loopback: ~960 mil req/s com 1 thread e pipeline de 16; ~140 mil req/s sem pipeline, limitado pelo TCP de loopback do macOS e não pelo servidor (76% de CPU) nem pelo gerador; oha 1.17.0 a ~136 mil req/s. Carga do servidor de ~370 a 440 ms e 29 MB. |
| [`2026-12-12-servidor-http-linux.txt`](2026-12-12-servidor-http-linux.txt) | Linux (OrbStack), commit 6ace42c, wrk 4.1.0 com 256 conexões: 462.825 req/s com 1 núcleo (p50 0,51 ms), 784.922 com 2, 908.759 com 4 e 776.154 com 5 (o gerador limita a partir de 4); com pipeline de 16, 1,64 milhão de req/s em 1 núcleo e 2,83 milhões em 2. |
| [`2026-12-12-servidor-http-k6.txt`](2026-12-12-servidor-http-k6.txt) | Linux, commit 87cb75b, k6 v2.4.0 com 256 VUs: 78.335 req/s com 1 núcleo e 100% dos checks; o servidor a 41% de um núcleo e o k6 a 568%, ou seja, o limite é o k6. |
| [`2026-12-12-k6-servidor-1-nucleo.json`](2026-12-12-k6-servidor-1-nucleo.json) | Resumo completo do k6 (`--summary-export`) com o servidor em 1 núcleo: 1.175.979 requisições, 0 falhas. |
| [`2026-12-12-k6-servidor-2-nucleo.json`](2026-12-12-k6-servidor-2-nucleo.json) | Idem, 2 núcleos: 38.235 req/s, 0 falhas. |
| [`2026-12-12-k6-servidor-4-nucleo.json`](2026-12-12-k6-servidor-4-nucleo.json) | Idem, 4 núcleos: 43.873 req/s, 0 falhas. |
| [`2026-12-12-api-http-linux.json`](2026-12-12-api-http-linux.json) | **Oficial da API.** `bench/api_linux.sh`, commit 29d1780, wrk com mediana de 3 rodadas: 468.265 req/s com 1 núcleo, 678.784 com 2 e 693.442 com 4; pipeline de 16 em 1,46, 2,28 e 2,10 milhões de req/s; 0 respostas de erro. Fonte do gráfico "E como API na rede?" (`dados/api.json`). |
| [`2026-12-12-construcao.txt`](2026-12-12-construcao.txt) | `medir_construcao.sh`: zip → TSV em 15,1 s (pico 0,94 GB); TSV → `.cep` em 6,8, 7,8 e 21,7 s (pico 1,03 a 1,11 GB, carga de fundo ~13); arquivo igual byte a byte ao oficial. |

### Capturas da página (12 etapas na cascata, motor em memória na comparação)

| Arquivo | O que prova |
| :-- | :-- |
| [`2026-12-12-impl-consulta-1920.png`](2026-12-12-impl-consulta-1920.png), [`…-360.png`](2026-12-12-impl-consulta-360.png) | Consulta e caminho da busca em 1920×1080 e em 360 px, sem rolagem horizontal. |
| [`2026-12-12-impl-cascata-1920.png`](2026-12-12-impl-cascata-1920.png), [`…-360.png`](2026-12-12-impl-cascata-360.png) | A cascata com as etapas medidas, em 1920×1080 e em barras horizontais no celular. |
| [`2026-12-12-impl-comparacao-1920.png`](2026-12-12-impl-comparacao-1920.png), [`…-360.png`](2026-12-12-impl-comparacao-360.png) | A comparação com CSV, PostgreSQL e o motor em memória, com máquina e método. |
| [`2026-12-12-impl-video-01-abertura.png`](2026-12-12-impl-video-01-abertura.png) | Modo de apresentação 16:9: quadro de abertura. |
| [`2026-12-12-impl-video-05-passo-3.png`](2026-12-12-impl-video-05-passo-3.png) | Apresentação: 3º passo do caminho da busca. |
| [`2026-12-12-impl-video-08-total-lido.png`](2026-12-12-impl-video-08-total-lido.png) | Apresentação: total de bytes lidos contra o tamanho do arquivo. |
| [`2026-12-12-impl-video-11-cascata-front-coding.png`](2026-12-12-impl-video-11-cascata-front-coding.png) | Apresentação: a cascata na etapa de front-coding. |
| [`2026-12-12-impl-composicao-1920.png`](2026-12-12-impl-composicao-1920.png), [`…-360.png`](2026-12-12-impl-composicao-360.png) | A composição do arquivo final, seção por seção. |
| [`2026-12-12-impl-api-1920.png`](2026-12-12-impl-api-1920.png), [`…-360.png`](2026-12-12-impl-api-360.png) | A seção da API HTTP, com a vazão por núcleo. |
| [`2026-12-12-impl-video-21-composicao.png`](2026-12-12-impl-video-21-composicao.png), [`…-22-comparacao.png`](2026-12-12-impl-video-22-comparacao.png), [`…-23-api.png`](2026-12-12-impl-video-23-api.png), [`…-24-fecho.png`](2026-12-12-impl-video-24-fecho.png) | Apresentação: composição, comparação, API e fecho. |

## 2026-12-11: primeira medição real e primeira versão da página

Rodada anterior, substituída pela de 2026-12-12. Fica como histórico de onde o arquivo partiu.

### Medição do motor

| Arquivo | O que prova |
| :-- | :-- |
| [`2026-12-11-medicao-motor.txt`](2026-12-11-medicao-motor.txt) | OpenCEP com 1.209.314 CEPs e 0 divergências: cascata com 7 técnicas (8 etapas contando o CSV) até 9.258.792 B; consulta no arquivo com p50 833 ns; CSV com p50 15,5 ms. Ainda sem modo em memória. |
| [`2026-12-11-medicao-relatorio.json`](2026-12-11-medicao-relatorio.json) | Seções, formatos, rastros, tempos e máquina dessa rodada. |
| [`2026-12-11-medicao-banco.json`](2026-12-11-medicao-banco.json) | PostgreSQL 17.12: 136.503.296 B e p50 de 83,6 µs. |

### Capturas da página

| Arquivo | O que prova |
| :-- | :-- |
| [`2026-12-11-impl-consulta-1920.png`](2026-12-11-impl-consulta-1920.png), [`…-360.png`](2026-12-11-impl-consulta-360.png) | Consulta e caminho em 1920×1080 e em 360 px. |
| [`2026-12-11-impl-cascata-1920.png`](2026-12-11-impl-cascata-1920.png), [`…-360.png`](2026-12-11-impl-cascata-360.png) | Cascata com explicação e exemplo; barras horizontais no celular. |
| [`2026-12-11-impl-comparacao-1920.png`](2026-12-11-impl-comparacao-1920.png), [`…-360.png`](2026-12-11-impl-comparacao-360.png) | Seção de comparação com máquina e método. |
| [`2026-12-11-impl-video-01-abertura.png`](2026-12-11-impl-video-01-abertura.png), [`…-05-passo-3.png`](2026-12-11-impl-video-05-passo-3.png), [`…-08-total-lido.png`](2026-12-11-impl-video-08-total-lido.png), [`…-11-cascata-front-coding.png`](2026-12-11-impl-video-11-cascata-front-coding.png), [`…-17-comparacao.png`](2026-12-11-impl-video-17-comparacao.png), [`…-18-fecho.png`](2026-12-11-impl-video-18-fecho.png) | Palco 16:9 com avanço por teclado, sem carregamento depois da abertura. |

