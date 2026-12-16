# Documentação

Tudo sobre o motor de CEP: como reproduzir, como o arquivo de 6,7 MB funciona por dentro, como foi medido e como usar em outras linguagens. Para a visão geral, comece pelo [README do projeto](../README.md).

![Arquitetura: o OpenCEP vira um CSV de 77 MB, o cep construir gera a base.cep de 6,7 MB, e dela leem o modo arquivo, o modo em memória, a linha de comando, a API HTTP, a página interativa e a ABI em C com os SDKs](imagens/infografico-arquitetura.png)

## Ordem de leitura

| | Onde | O que tem |
| :-: | :-- | :-- |
| 1 | [Começar](comecar.md) | Reproduzir tudo na sua máquina com um comando (`reproduzir.sh`). |
| 2 | [Arquitetura](arquitetura/README.md) | O formato do arquivo e as 11 técnicas, o modo em memória e a API HTTP. |
| 3 | [Benchmarks](benchmarks/README.md) | Método, máquina, comando e resultado de cada medida, contra PostgreSQL, DuckDB, ClickHouse e CSV. |
| 4 | [Evidências](evidencias/README.md) | As saídas brutas de cada medição e as capturas da página, por data. |
| 5 | [Guia do motor](motor.md) | A linha de comando `cep` e o uso como biblioteca Rust. |
| 6 | [ABI em C](../cep-ffi/README.md) e [SDKs](../sdks/README.md) | A biblioteca `libcep` e os SDKs de C#, Java, Node.js e PHP, com benchmarks por linguagem. |
| 7 | [Apresentação](apresentacao/README.md) | Os 21 slides, o PowerPoint e o roteiro de fala. |
| 8 | [Dados e direitos](dados-e-direitos.md) | De onde vêm os dados e o que o repositório não distribui. |

## Pastas

| Pasta | O que tem |
| :-- | :-- |
| [`arquitetura/`](arquitetura/README.md) | Documentos técnicos e os infográficos deles (`arquitetura/imagens/`). |
| [`benchmarks/`](benchmarks/README.md) | O documento de benchmarks. |
| [`evidencias/`](evidencias/README.md) | Medições e capturas, com a data no nome. Arquivos não são editados depois de gravados. |
| [`apresentacao/`](apresentacao/README.md) | PowerPoint e roteiro. |
| [`imagens/`](imagens/README.md) | Ilustrações, infográficos e capturas usados no README e no site. |
| [`demo/`](demo/) | A página interativa compilada (`npm run demo`), publicada junto com o site. |

O site do projeto é gerado desta pasta pelo GitHub Pages; a página inicial dele é [`index.md`](index.md). O histórico de mudanças está no [CHANGELOG](../CHANGELOG.md).
