---
permalink: /benchmarks/
title: "Benchmarks"
nav_order: 5
---

# Benchmarks

Todo número publicado sobre o motor vem de uma medição registrada em [`docs/evidencias/`](../evidencias/README.md), com data e, quando possível, o commit. Este documento diz, para cada medida, o método, a máquina, o comando para reproduzir e o resultado. A regra é uma só: nada é estimado.

## Em uma imagem

![Tempo de uma consulta por CEP: motor em memória 42 ns, direto do arquivo 875 ns, PostgreSQL 85 µs, DuckDB 223 µs a 1,12 ms, ClickHouse 1,18 ms, CSV 15 ms](../imagens/infografico-tempo.png)

![Espaço para guardar todos os CEPs: motor 6,7 MB, ClickHouse 20,4 MB, DuckDB 22,8 a 53,0 MB, CSV 77,0 MB, PostgreSQL 136,5 MB](../imagens/infografico-tamanho.png)

Os infográficos saem dos dados medidos (`dados/bancos.json` e `dados/comparacao.json`) por `node scripts/infograficos.mjs`; nenhum número é digitado à mão.

## Máquinas

| Nome | Descrição |
| :-- | :-- |
| **Mac** | Apple M4 (Mac16,10; 4 núcleos de desempenho + 6 de eficiência), 16 GB, macOS (Darwin 27.2.0), páginas de 16 KB. Relógio de 41,67 ns por passo. |
| **Linux** | O mesmo Apple M4, com Linux aarch64 no OrbStack (10 núcleos). Servidor e gerador de carga presos a núcleos diferentes (`taskset` ou `--cpuset-cpus`) e falando por loopback. |

## Resumo

| Medida | Resultado | Máquina | Evidência |
| :-- | :-- | :-- | :-- |
| Tamanho do `.cep` | 6.740.232 B | — | [relatório](../evidencias/2026-12-12-medicao-relatorio.json) |
| Consulta no arquivo (mmap) | p50 875 ns, média 877 ns, p99 1.334 ns | Mac | [motor](../evidencias/2026-12-12-medicao-motor.txt) |
| Consulta em memória | p50 42 ns, média 55 ns; lote 42 ns; esteira 18 ns | Mac | [motor](../evidencias/2026-12-12-medicao-motor.txt) |
| PostgreSQL 17.12 | p50 84,7 µs; 136.503.296 B | Mac (Docker) | [banco](../evidencias/2026-12-12-medicao-banco.json) |
| CSV | p50 15,1 ms; 77.038.769 B | Mac | [motor](../evidencias/2026-12-12-medicao-motor.txt) |
| Construção (TSV → `.cep`) | 6,8 s no melhor de 3 (7,8 s e 21,7 s nas outras, com a máquina ocupada); pico de 1,1 GB | Mac | [construção](../evidencias/2026-12-12-construcao.txt) |
| Construção (zip → TSV) | 15,1 s em Python; pico de 0,94 GB | Mac | [construção](../evidencias/2026-12-12-construcao.txt) |
| API, wrk, 1 / 2 / 4 núcleos (mediana de 3) | 468.265 / 678.784 / 693.442 req/s | Linux | [api](../evidencias/2026-12-12-api-http-linux.json) |
| API, pipeline 16, 1 / 2 núcleos (mediana de 3) | 1.455.448 / 2.279.546 req/s | Linux | [api](../evidencias/2026-12-12-api-http-linux.json) |
| API, sem pipeline | ~140 mil req/s (teto do loopback) | Mac | [mac](../evidencias/2026-12-12-servidor-http.txt) |
| API, k6 | 78.335 req/s (teto do k6) | Linux | [k6](../evidencias/2026-12-12-servidor-http-k6.txt) |

## Medição completa: `medir.sh`

Tamanho, consulta no arquivo, consulta em memória, CSV e PostgreSQL saem de um único comando, que também gera os JSON da página:

```sh
DADOS=./dados-opencep motor/scripts/medir.sh
```

O script:

1. prepara a base se `$DADOS/ceps.tsv` não existir (`preparar_opencep.py`);
2. **recusa rodar se `motor/` tiver mudanças sem commit**: todo número aponta para um commit;
3. compila em release e roda `cep medir` (cascata, conferência, tempos, rastros dos 11 CEPs da página), gravando `docs/evidencias/<data>-medicao-motor.txt`;
4. sobe `postgres:17` no Docker, roda `cep medir-banco` e grava `<data>-medicao-banco.json`;
5. copia o `relatorio.json` para `<data>-medicao-relatorio.json`;
6. roda `gerar_dados.py`, que escreve `dados/*.json` com o commit, o comando e a data em cada número.

Requisitos: cargo, Docker e Python 3. Com `BASE=cnefe`, mede sobre o CNEFE 2022 do IBGE (base da rodada de 2026-12-11).

### Tamanho

- **Método:** `cep medir` constrói o arquivo 11 vezes, ligando uma técnica por vez, e anota os bytes de cada seção. O CSV de partida (`cep;logradouro;complemento;bairro;cidade;uf`) é escrito pelo próprio motor a partir da mesma base. A página exige que a última etapa seja igual ao tamanho do arquivo, com 0 byte de diferença.
- **Resultado:** 77.038.769 B (CSV) → 6.740.232 B. Cascata completa em [formato-do-arquivo.md](../arquitetura/formato-do-arquivo.md#a-cascata-de-onde-vem-cada-byte).
- **Conferência:** todos os 1.209.314 CEPs são consultados e comparados com o que entrou: 0 divergências.

### Consulta no arquivo (mmap)

- **Método:** o arquivo é aberto por mmap no próprio processo. 200 mil CEPs sorteados entre os existentes, com semente fixa (as mesmas consultas em toda medição). Uma passada de aquecimento; depois cada consulta é cronometrada sozinha (`Instant::now` antes e depois) e, numa 3ª passada, o lote inteiro é cronometrado de uma vez. A consulta escreve os textos numa `Saida` reaproveitada (`Motor::buscar_em`).
- **Resultado:** p50 875 ns, p90 1.084 ns, p99 1.334 ns, média 877 ns, média em lote 875 ns.
- **Para comparar dois arquivos:** `cep tempo a.cep b.cep` alterna os arquivos em 7 rodadas com as mesmas consultas e mostra o p50 mediano e o mínimo.

### Consulta em memória

- **Método:** as mesmas 200 mil consultas, sobre `Quente::novo(motor.exportar())`. A medida publicada usa `Quente::buscar_em`, que **copia** os textos para a `Saida`, como o modo arquivo. Três números: consulta a consulta (percentis), em lote uma depois da outra e em lote pela esteira (`buscar_lote_em`, com prefetch). A memória é a soma das estruturas (`Quente::memoria`); a carga é o tempo de `Quente::novo`.
- **Resultado:** p50 42 ns, p90 125 ns, p99 208 ns, média 55 ns; lote 42 ns; esteira 18 ns; 29.184.951 B; carga 317 ms. Conferência contra o modo arquivo, consulta a consulta e em esteira: 0 divergências.

### PostgreSQL

- **Método:** `postgres:17` no Docker, na mesma máquina (porta local). Tabela `ceps (cep integer PRIMARY KEY, logradouro, complemento, bairro, cidade, uf)`, carregada com `COPY` a partir do mesmo CSV, seguida de `VACUUM ANALYZE`. Consulta preparada `SELECT … WHERE cep = $1`, 2 mil consultas de aquecimento e 20 mil medidas, uma a uma, pelo cliente `postgres` do Rust (ida e volta incluída). Tamanho: `pg_total_relation_size('ceps')` (tabela + índice).
- **Comando isolado:** `cep medir-banco --csv saida/base.csv --conexao "host=127.0.0.1 port=55499 user=postgres password=cep"`.
- **Resultado:** p50 84.708 ns (84,7 µs), p90 93,9 µs, p99 120,8 µs; 136.503.296 B; versão 17.12.
- **Leitura justa:** o PostgreSQL paga a ida e volta pelo socket e o protocolo; o motor roda no próprio processo. A comparação responde "quanto custa pôr a base num banco", não "o PostgreSQL é lento".

### CSV

- **Método:** o `base.csv` inteiro é lido para a memória **antes** de cronometrar; cada consulta varre o texto linha a linha até achar a linha que começa com o CEP. 300 consultas (as primeiras das 200 mil sorteadas). Não inclui o tempo de ler o disco.
- **Resultado:** p50 15.128.291 ns (~15 ms), média 14,8 ms, p99 27,2 ms; 77.038.769 B.

### Construção

- **Do zip para o TSV:** `python3 -I motor/scripts/preparar_opencep.py <pasta>`. Lê o `v1.zip` do OpenCEP (um JSON por CEP) e escreve `ceps.tsv` e `municipios.tsv`. Resultado: 15,1 s, pico de 0,94 GB.
- **Do TSV para o `.cep`:** `/usr/bin/time -l cep construir --ceps ceps.tsv --municipios municipios.tsv --saida base.cep`. Num núcleo só (o construtor não usa threads). Resultado: 6,8 s no melhor de 3 execuções (7,8 s e 21,7 s nas outras, com carga de fundo de ~13 na máquina), pico de 1,03 a 1,11 GB.
- **Determinismo:** duas construções seguidas dão arquivos iguais byte a byte (`cmp`), e iguais ao `base.cep` da medição oficial.
- **Comando de tudo:** `DADOS=./dados-opencep motor/scripts/medir_construcao.sh` faz o preparo e 3 construções numa pasta temporária (sem tocar em `$DADOS`), compara com o `base.cep` oficial e grava a evidência.
- **Evidência:** [`2026-12-12-construcao.txt`](../evidencias/2026-12-12-construcao.txt). A variação entre execuções (6,8 s a 21,7 s) vem da carga de outros programas na máquina, registrada no próprio arquivo.

## API HTTP

![Uma thread por núcleo, cada uma com seu socket na mesma porta; 468 mil requisições por segundo num núcleo, 679 mil em dois e 2,28 milhões com pipeline](../arquitetura/imagens/infografico-api.png)

O servidor (`cep servir`) responde do modo em memória. Em todos os testes, os CEPs são sorteados entre os existentes e as respostas são conferidas (status 200; no k6, também a presença de `"cidade"` no corpo).

### wrk no Linux

- **Máquina:** Linux (OrbStack), commit 29d1780 (o servidor não mudou desde 6ace42c). Servidor nos núcleos `0..T-1`, wrk nos demais.
- **Método:** wrk 4.1.0 (epoll), 256 conexões keep-alive, 8 s, um CEP sorteado por requisição (`aleatorio.lua`, sobre uma lista de 100 mil CEPs). O teste com pipeline de 16 usa o gerador leve `examples/carga_http.rs` (4 conexões por thread, 6 s).
- **Comando:** `DADOS=./dados-opencep motor/scripts/bench/api_linux.sh`. Ele compila `cep` e `carga_http` para Linux (`rust:1-bookworm`), sorteia 100 mil CEPs existentes com semente fixa (`ceps8.txt`), roda o `bench.sh` num contêiner Debian com wrk e grava `docs/evidencias/<data>-api-http-linux.json` com o commit e a carga da máquina.

  O `bench.sh` atual roda cada configuração (1, 2 e 4 núcleos) `REPETICOES` vezes (padrão 3), publica a mediana e grava um JSON (`SAIDA`, padrão `/b/api.json`), que vira `docs/evidencias/<data>-api-http-linux.json` e alimenta a seção de API da página. A evidência `.txt` abaixo é de uma versão anterior do roteiro (uma rodada, núcleos 1, 2, 4 e 5, saída em texto).

  O `api_linux.sh` monta a pasta com tudo de que o `bench.sh` precisa: os binários para Linux aarch64, `base.cep`, `ceps.tsv`, `ceps8.txt`, `aleatorio.lua` e o próprio `bench.sh`.
- **Resultado oficial** (mediana de 3 rodadas, [`2026-12-12-api-http-linux.json`](../evidencias/2026-12-12-api-http-linux.json), fonte do gráfico da página):

  | Núcleos do servidor | Núcleos do gerador | wrk (req/s) | Rodadas | p50 | p99 | Pipeline 16 (req/s) |
  | --: | --: | --: | :-- | --: | --: | --: |
  | 1 | 9 | 468.265 | 199.638 / 468.265 / 469.057 | 0,51 ms | 1,06 ms | 1.455.448 |
  | 2 | 8 | 678.784 | 678.784 / 668.680 / 714.465 | 0,28 ms | 2,00 ms | 2.279.546 |
  | 4 | 6 | 693.442 | 857.947 / 693.442 / 348.357 | 0,18 ms | 3,62 ms | 2.102.530 |

  A 1ª rodada de 1 núcleo é o aquecimento; a variação nas de 4 núcleos vem do gerador, que fica com menos núcleos e divide a máquina com outros programas. O número de 4 núcleos é um piso, não o teto do servidor.

- **Primeira rodada** (uma repetição, núcleos 1, 2, 4 e 5, [`2026-12-12-servidor-http-linux.txt`](../evidencias/2026-12-12-servidor-http-linux.txt)): 462.825, 784.922, 908.759 e 776.154 req/s; pipeline 16 em 1.638.073 e 2.833.970 req/s com 1 e 2 núcleos. Mostra a mesma forma, com a variação esperada entre rodadas.

### Gerador leve e oha no Mac

- **Máquina:** Mac, servidor e gerador na mesma máquina, por loopback.
- **Gerador leve:** `cargo run --release --example carga_http -- 127.0.0.1:8080 ceps.tsv <threads> <conexões> <pipeline> 6` (argumentos: endereço, lista de CEPs, threads, conexões por thread, requisições por envio, segundos).
- **oha:** oha 1.17.0, 256 conexões, 8 s, sem pipeline: `oha --no-tui -z 8s -c 256 --urls-from-file urls.txt`, com `urls.txt` de 100 mil linhas `http://127.0.0.1:18080/cep/<8 dígitos>` sorteadas da base (semente 7).
- **Resultado:**

  | Servidor | Gerador | Vazão |
  | :-- | :-- | --: |
  | 1 thread | carga_http, 2 × 1 conexão, pipeline 16 | 961.059 req/s |
  | 4 threads | carga_http, 4 × 1 conexão, pipeline 16 | 1.400.311 req/s |
  | 4 threads | carga_http, 4 × 16 conexões, sem pipeline | 142.593 req/s |
  | 1 thread | oha, 256 conexões | 136.407 req/s, p50 1,82 ms |
  | 4 threads | oha, 256 conexões | 135.437 req/s, p50 1,82 ms |

  Sem pipeline, nem o servidor (76% de CPU) nem o gerador (115%, de 1.000%) saturam: o limite é a ida e volta pelo TCP de loopback do macOS (~29 µs com 4 requisições em voo). Por isso as medidas de vários núcleos foram para o Linux.

### k6 no Linux

- **Máquina:** Linux (OrbStack), commit 87cb75b. Servidor num contêiner com `--cpuset-cpus` nos núcleos `0..T-1`, k6 v2.4.0 (`grafana/k6`) noutro contêiner nos demais, mesma rede.
- **Método:** `motor/scripts/bench/k6.js`, 256 VUs, 15 s, CEP sorteado de `/b/ceps8.txt`, checks de status 200 e de `"cidade"` no corpo. `VUS` e `DURACAO` mudam por variável de ambiente. Comandos (pasta `<p>` com `target/release/cep` para Linux, `base.cep`, `ceps8.txt` e `k6.js`):

  ```sh
  docker run -d --name cepsrv --cpuset-cpus 0-$((T-1)) -v <p>:/b:ro debian:bookworm-slim \
    /b/target/release/cep servir --arquivo /b/base.cep --endereco 127.0.0.1:8080 --threads $T
  docker run --rm --network container:cepsrv --cpuset-cpus $T-9 -v <p>:/b grafana/k6:latest \
    run -q --summary-export /b/k6-$T.json -e VUS=256 /b/k6.js
  ```
- **Resultado:** 78.335 req/s com o servidor em 1 núcleo (mediana 0,86 ms, p99 8,63 ms, 100% dos checks em 1.175.979 requisições). Com 2 e 4 núcleos, 38.235 e 43.873 req/s. Numa 4ª rodada, o `docker stats` mostrou o servidor a 41% de um núcleo e o k6 a 568%: **o k6 satura antes do servidor**. O wrk, nas mesmas condições, fez 462.825 req/s.

## Bancos de dados por linhas e por colunas

Para a apresentação: a mesma base em PostgreSQL (por linhas) e em DuckDB e ClickHouse (por colunas), com o tamanho em disco e o tempo de uma consulta por CEP.

- **Máquina:** Apple M4, os três bancos em contêiner Docker (OrbStack), em 2026-12-13.
- **Comando:** `DADOS=./dados-opencep motor/scripts/bench/colunares.sh`. Ele lê o `saida/base.csv` que o `medir.sh` gera, sorteia 20 mil CEPs (semente 11) e grava `docs/evidencias/<data>-bancos-colunares.json`.
- **Método:**
  - **PostgreSQL 17.12:** a mesma tabela do `medir.sh`, com chave primária no CEP. O roteiro mede a anatomia do espaço (`pg_relation_size`, `pg_indexes_size` e `pg_column_size` da linha e de cada campo). O tempo é o do `medir.sh`, pelo cliente em Rust.
  - **DuckDB 2.0.1:** dentro do processo, pelo Python, com duas tabelas ordenadas pelo CEP: uma sem índice e outra com chave primária. O tempo é a mediana de 18 mil consultas preparadas, depois de 2 mil de aquecimento, e inclui a chamada do Python.
  - **ClickHouse 25.8:** `MergeTree ORDER BY cep`, depois de `OPTIMIZE FINAL`. O tamanho é o `bytes_on_disk` de `system.parts`. O tempo vem do `clickhouse-benchmark`, com 5 mil consultas, uma por vez, pelo protocolo nativo. Os percentis dele são arredondados em 1 ms, por isso o número usado é a média, 1/QPS.
  - **Repetição do texto:** contada direto no CSV, somando os bytes de cada campo em todas as linhas e só nos valores distintos.
- **Resultado** ([`2026-12-13-bancos-colunares.json`](../evidencias/2026-12-13-bancos-colunares.json)):

  | Armazenamento | Tamanho | Consulta por CEP |
  | :-- | --: | --: |
  | PostgreSQL 17.12 (tabela 109,2 MB + índice 27,2 MB) | 136,5 MB | 84,7 µs (mediana) |
  | DuckDB 2.0.1 com chave primária | 53,0 MB | 223 µs (mediana) |
  | DuckDB 2.0.1 sem índice | 22,8 MB | 1,12 ms (mediana) |
  | ClickHouse 25.8 | 20,4 MB | 1,18 ms (média) |
  | Motor, lendo do arquivo | 6,7 MB | 875 ns (mediana) |
  | Motor em memória | 29,2 MB de RAM | 42 ns (mediana) |

  No CSV, os campos de texto somam 60,1 MB, e os textos distintos só 16,8 MB: 72,1% é repetição. Alguns exemplos: "SP" aparece 331.743 vezes, "São Paulo" 57.719, "Centro" 51.613 e "MT" 23.401. No PostgreSQL, a linha média tem 82 bytes, dos quais 58 são dados: o resto é cabeçalho.

![Como cada um foi medido: o motor no próprio processo, o CSV em memória, o PostgreSQL em contêiner pelo socket, o DuckDB pelo Python e o ClickHouse pelo clickhouse-benchmark](../imagens/infografico-metodo.png)

- **Cuidado ao comparar:** cada banco foi medido pelo seu cliente natural, então o tempo inclui caminhos diferentes (rede local do contêiner, chamada do Python, protocolo nativo). Os bancos colunares são feitos para análise de muitas linhas, não para buscar uma. A comparação mostra a ordem de grandeza, não um empate técnico.
- **Memória do servidor:** com `cep servir`, as estruturas vivas somam 29,4 MB, contadas pelo `heap` do macOS. O processo inteiro aparece com 69 MB no `footprint`, porque o alocador guarda as páginas liberadas durante a construção. Duas tentativas de devolvê-las (`shrink_to_fit` e `malloc_zone_pressure_relief`) não mudaram o número e foram desfeitas.

## SDKs e ABI em C

A mesma consulta chamada de C#, Java, Node.js e PHP pela ABI em C (`cep-ffi`), com um roteiro comum: 200 mil CEPs sorteados, média por consulta, mediana de 15 rodadas. Roteiro em [`sdks/BENCH.md`](../../sdks/BENCH.md), resultados e infográficos em [`sdks/`](../../sdks/README.md).

![Uma consulta em memória por linguagem: Rust direto 70 ns, C pela ABI 188 ns, Java 529 ns, C# 549 ns, Node.js 857 ns, PHP 1,29 µs e PostgreSQL 85 µs](../../sdks/imagens/infografico-sdks.png)

Esses números são médias de 200 mil consultas sorteadas, e não a mediana de cada consulta isolada usada acima (42 ns e 875 ns). Por isso até o Rust direto, medido assim (70 ns), fica acima dos 42 ns da tabela acima: a média inclui as faltas de cache de CEPs espalhados pela base.

## Armadilhas de medição

**A resolução do relógio.** No macOS em Apple Silicon, `Instant::now` anda em passos de 41,67 ns. Uma consulta de 20 ns aparece como 0 ou 42 ns; o p50 de 42 ns do modo em memória é "um passo", e p90 125 ns e p99 208 ns são 3 e 5 passos. Ler o relógio também custa. Por isso o motor publica, ao lado dos percentis, a **média em lote**: o relógio é lido uma vez para 200 mil consultas. Abaixo de ~100 ns, confie no lote.

**O gerador de carga que satura antes do servidor.** Um teste de vazão mede o mais lento entre servidor, gerador e rede. Aconteceu três vezes aqui: o oha no Mac ocupou mais CPU que o servidor; o k6 usou 5,7 núcleos para gerar 78 mil req/s enquanto o servidor ficava a 41% de um; e no Linux, com 4 e 5 núcleos para o servidor, o wrk ficou sem núcleos e a vazão caiu. Antes de publicar um número de vazão, olhe a CPU dos dois lados. Se o servidor não está perto de 100% nos núcleos dele, o número é do gerador.

**A máquina compartilhada entre medições.** As medições rodam num Mac mini M4 de uso diário, com outros programas abertos, e o Linux é uma VM no mesmo processador. Antes de repetir rodadas, o mesmo k6 deu 78 mil e 48 mil req/s em duas execuções, e a mesma construção variou de 6,8 s a 21,7 s. Por isso o `bench.sh` repete cada configuração e publica a mediana. Mitigações usadas: `cep tempo` alterna os arquivos em rodadas (a carga da máquina pesa igual para todos), consultas com semente fixa, passada de aquecimento, servidor e gerador presos a núcleos separados e o `medir.sh` amarrado a um commit. Compare só números medidos na mesma rodada.

**Ler os bytes do texto para a medida ser honesta.** O modo em memória pode responder com fatias (`Quente::buscar`), sem copiar nada. Medir isso compararia "achar o endereço" com "achar e decodificar" no modo arquivo. A medida publicada usa `buscar_em`, que copia os cinco textos para a `Saida`, como o modo arquivo. Na esteira, a função de retorno lê o resultado, e todas as entradas e saídas passam por `black_box` para o compilador não apagar o trabalho. Na API, o gerador confere o status de cada resposta e o k6 procura `"cidade"` no corpo. Sem isso, um servidor que respondesse 404 rápido pareceria ótimo.

**Medir com os dados reais.** Os CEPs consultados são sorteados entre os existentes, não sequenciais: consultas em ordem aproveitam o cache e dão números melhores do que o uso real. CEPs gerais e inexistentes caem nas faixas, um caminho diferente; o modo em memória ganhou um atalho nas faixas justamente porque elas puxavam o p99.
