---
title: Início
nav_order: 1
permalink: /
---

![O mapa do Brasil feito de pontos de luz, um por CEP, convergindo para um pequeno arquivo](imagens/banner.jpg)

# 1.209.314 CEPs em 6,7 MB
{: .fs-9 }

Todos os CEPs do Brasil num único arquivo, consultado em nanossegundos, com estruturas de dados no lugar de um banco de dados.
{: .fs-6 .fw-300 }

[Ver a página interativa](demo/){: .btn .btn-primary .fs-5 .mb-4 .mb-md-0 .mr-2 }
[Reproduzir na sua máquina](comecar.md){: .btn .fs-5 .mb-4 .mb-md-0 .mr-2 }
[Apresentação](demo/?apresentacao=projeto){: .btn .fs-5 .mb-4 .mb-md-0 }

---

## O que é

Um motor de CEP escrito em Rust. Ele coloca a base nacional (OpenCEP 2.0.1, com dados dos Correios) num arquivo `.cep` de **6.740.232 bytes** e responde a uma consulta lendo só algumas centenas de bytes desse arquivo. A **página interativa** mostra o caminho de uma busca, quanto cada técnica economiza e a comparação com um CSV, o PostgreSQL, o DuckDB e o ClickHouse.

O repositório traz o código, a página, os roteiros de medição e as evidências. A base de CEPs **não** vem junto: um comando baixa do OpenCEP e reproduz tudo ([dados e direitos](dados-e-direitos.md)).

## O que tem dentro dos 6,7 MB

Tudo: **rua, complemento, bairro, cidade e UF** de cada um dos 1.209.314 CEPs. Nada foi resumido nem descartado. A medição lê cada CEP de volta do arquivo e compara com a base original, e o resultado são **0 divergências**.

| Parte | Tamanho | % |
| :-- | --: | --: |
| Ruas | 4,95 MB | 73,4% |
| Complementos ("de 500 a 1240 - lado par") | 0,76 MB | 11,3% |
| Bairros | 0,47 MB | 7,0% |
| Os próprios CEPs | 0,45 MB | 6,7% |
| Cidades e faixas de município | 0,11 MB | 1,6% |

O CSV da mesma base tem 77 MB porque repete "São Paulo", "Centro" e "Rua" milhões de vezes. Aqui, cada nome distinto é guardado uma vez: os 1,2 milhão de CEPs com rua usam 641 mil nomes de rua diferentes. Os nomes em ordem guardam só o que muda em relação ao anterior, e as letras comuns viram códigos de poucos bits. Os CEPs custam cerca de 3 bits cada, porque o arquivo guarda o salto de um para o seguinte e não o número inteiro.

## Resultados

![Tempo de uma consulta por CEP: o motor contra PostgreSQL, DuckDB, ClickHouse e CSV](imagens/infografico-tempo.png)

Medidos em 2026-12-12 num Apple M4. Cada número aponta para o arquivo de evidência; o método e o comando estão em [benchmarks](benchmarks/README.md).

| O quê | Resultado | Evidência |
| :-- | :-- | :-- |
| Tamanho | **6,7 MB**, contra 77 MB do CSV e 136,5 MB do PostgreSQL 17 | [relatório](evidencias/2026-12-12-medicao-relatorio.json) |
| Conferência | 1.209.314 CEPs, **0 divergências** | [motor](evidencias/2026-12-12-medicao-motor.txt) |
| Consulta lendo o arquivo (mmap) | **875 ns** (mediana) | [motor](evidencias/2026-12-12-medicao-motor.txt) |
| Consulta em memória | **42 ns** (mediana); 18 ns por CEP em lote | [motor](evidencias/2026-12-12-medicao-motor.txt) |
| PostgreSQL 17, mesma consulta | 84,7 µs (mediana) | [banco](evidencias/2026-12-12-medicao-banco.json) |
| Bancos por colunas | DuckDB 22,8 MB (1,12 ms) ou 53,0 MB com chave (223 µs); ClickHouse 20,4 MB (1,18 ms) | [bancos](evidencias/2026-12-13-bancos-colunares.json) |
| API HTTP, 1 núcleo (Linux, wrk) | **468 mil requisições/s**, 0,51 ms | [API](evidencias/2026-12-12-api-http-linux.json) |

## Como funciona, em uma linha por técnica

- **Colunas com dicionário:** cada texto distinto é guardado uma vez; a linha guarda um número.
- **Front-coding e Huffman:** nomes em ordem guardam só o que muda; letras e palavras comuns ganham códigos curtos.
- **RLE, bitpack e corridas:** cada coluna escolhe a compressão que a deixa menor.
- **Elias-Fano e lacunas:** a lista de CEPs vira os passos de um para o seguinte, com cerca de 3 bits por CEP depois do Huffman nas lacunas.
- **Faixas de município:** a cidade sai da faixa de CEPs, sem uma coluna própria.
- **mmap ou memória:** consulta direto do arquivo, ou de um arranjo de 29 MB feito para o cache do processador.

Detalhes em [formato do arquivo](arquitetura/formato-do-arquivo.md), [modo em memória](arquitetura/modo-em-memoria.md) e [API HTTP](arquitetura/api-http.md).
