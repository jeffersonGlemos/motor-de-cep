# Documentação

Índice da pasta `docs/`. Para começar, leia o [README do projeto](../README.md).

| Onde | O que tem |
| :-- | :-- |
| [`index.md`](index.md) | Início do site: o que é, o que tem nos 6,7 MB e os resultados. |
| [`comecar.md`](comecar.md) | Reproduzir na sua máquina com o `reproduzir.sh`. |
| [`motor.md`](motor.md) | Linha de comando (`cep`) e uso como biblioteca. |
| [`arquitetura/`](arquitetura/index.md) | Como o motor funciona por dentro, abaixo. |
| [`benchmarks/`](benchmarks/README.md) | Método, máquina, comando e resultado de cada medida, inclusive PostgreSQL, DuckDB e ClickHouse. |
| [`apresentacao/`](apresentacao/index.md) | Os 21 slides, o PowerPoint e o roteiro de fala. |
| [`dados-e-direitos.md`](dados-e-direitos.md) | De onde vêm os dados e de quem são os direitos. |
| [`evidencias/`](evidencias/README.md) | Saídas brutas das medições e capturas da página, por data. |
| [`imagens/`](imagens/) | Ilustrações e capturas usadas no README e no site. |
| [`demo/`](demo/) | A página interativa compilada, publicada junto com o site. |

## Decisões

| ADR | Decisão | Status |
| :-- | :-- | :-- |

Formato: título `ADR-NNNN · <decisão>`, bloco de status, data e relacionados, e as seções Contexto, Decisão, Alternativas descartadas (quando houver) e Consequências. Um ADR aceito não é reescrito: uma mudança de rumo ganha um ADR novo, ou uma nota de atualização datada no topo, como no ADR-0001.

## Arquitetura

- [Formato do arquivo `.cep`](arquitetura/formato-do-arquivo.md): cabeçalho, seções e bytes, cada técnica, a cascata, o caminho de uma consulta e a `VERSAO`.
- [Modo em memória](arquitetura/modo-em-memoria.md): o arranjo para o cache do processador, a esteira com prefetch e as alternativas descartadas.
- [API HTTP](arquitetura/api-http.md): rotas, respostas, formato do JSON e o desenho do servidor.

O guia da linha de comando e da biblioteca está em [`motor.md`](motor.md). Este índice é para quem navega no GitHub; o site do projeto começa em [`index.md`](index.md). O histórico de mudanças está no [CHANGELOG](../CHANGELOG.md).
