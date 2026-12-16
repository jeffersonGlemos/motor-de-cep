---
title: "Modo em memória"
parent: Arquitetura
nav_order: 2
---

# Modo em memória (`Quente`)

O modo arquivo lê o `.cep` compacto a cada consulta e decodifica o que precisa: 875 ns no p50. O modo em memória decodifica o arquivo **uma vez**, na abertura, e monta estruturas em que a consulta passa a ser aritmética e poucas leituras de memória, sem decodificar nada. Código: `motor/src/quente.rs`.

| Medida (2026-12-12, Apple M4) | Valor |
| :-- | :-- |
| Consulta, p50 / p90 / p99 | **42 ns** / 125 ns / 208 ns |
| Consulta, média medida uma a uma | 55 ns |
| Em lote, uma consulta depois da outra | 42 ns por CEP |
| Em lote com prefetch (esteira) | **18 ns** por CEP |
| Memória das estruturas | 29.184.951 B |
| Carga (decodificar e montar) | 317 ms |
| Conferência | 0 divergências contra o modo arquivo, consulta a consulta e em esteira, nos 1.209.314 CEPs |

Fonte: [`2026-12-12-medicao-motor.txt`](../evidencias/2026-12-12-medicao-motor.txt). O relógio do macOS anda em passos de 41,67 ns: 42, 125 e 208 ns são 1, 3 e 5 passos. Por isso a média em lote, que lê o relógio uma vez para 200 mil consultas, é a medida mais fina. Mais em [armadilhas de medição](../benchmarks/README.md#armadilhas-de-medição).

## Como abre

```rust
let motor = Motor::abrir(&mmap)?;
let quente = Quente::novo(motor.exportar());   // 317 ms
drop(mmap);                                     // o modo em memória tem cópia própria de tudo
```

`Motor::exportar` decodifica o arquivo inteiro: o CEP, os ids e o município de cada linha, os textos de cada dicionário (com o "/B" do complemento já expandido) e as faixas. `Quente::novo` monta as estruturas abaixo. O modo exige um arquivo com dicionário e faixas, que é o caso do arquivo padrão.

## O arranjo

![Modo em memória: linhas compactas de seis células entram em sequência no cache do processador, com setas de prefetch buscando as próximas antes da hora](../imagens/mecanismos/memoria.jpg)

![Uma consulta no modo em memória: índice, bloco do balde com popcount, linha de 6 bytes e textos; 42 ns por consulta e 18 ns por CEP em esteira](imagens/infografico-memoria.png)

A consulta é uma cadeia de leituras dependentes: cada uma precisa do resultado da anterior. O arranjo foi medido contra a hierarquia de memória do Apple M4 (linha de cache de 128 B, L2 de 16 MB por grupo de núcleos, páginas de 16 KB) para que cada degrau seja pequeno, caiba no L2 e não tenha desvio que dependa do dado lido. Um desvio previsto errado joga fora o trabalho que o processador vinha adiantando.

```mermaid
%% título: as leituras de uma consulta no modo em memória
flowchart LR
  C["CEP"] --> I["idx[cep >> 8]<br/>u16, 781 KB"]
  I --> B["bloco do balde<br/>base + acum + 256 bits"]
  B -->|"popcount"| L["linha de 6 B<br/>7,2 MB"]
  L --> T["trio<br/>(complemento, bairro, município)<br/>1,3 MB"]
  L --> A["textos: arenas por uso"]
  T --> A
  B -->|"bit desligado"| F["faixas com atalho<br/>CEP geral ou inexistente"]
```

1. **Índice com mapa de bits.** `idx[cep >> 8]` (u16, 781 KB) aponta para o bloco do balde de 256 CEPs. O bloco (40 B) tem a base (nº da 1ª linha do balde), as contagens acumuladas por palavra de 64 bits e 256 bits, um por CEP existente. A linha é `base + acum[w] + popcount(bits[w] abaixo do CEP)`: tempo constante, sem laço e sem comparar CEP a CEP. Antes, a busca andava linha a linha no balde, e 3/4 das linhas estão em baldes de 32 a 256 CEPs.
2. **Linha de 6 bytes** (7,2 MB; antes eram 16 B e 19 MB). Guarda a posição do logradouro na arena e o nº do trio (complemento, bairro, município). Só há cerca de 168 mil trios distintos: a tabela de trios (8 B cada, 1,3 MB) fica no L2 e traz as três coisas numa leitura. Se a largura não couber em 48 bits, a linha passa a 8 bytes.
3. **Textos por frequência de uso.** Cada arena guarda os textos mais usados primeiro, no formato `[tamanho: 1 byte][bytes]`. Como 55% das consultas pedem um logradouro usado por 2 ou mais CEPs, esses 105 mil textos ficam em 2,3 MB quentes no cache, em vez de espalhados por 15 MB.
4. **Cópia sem desvio.** `push_str` faz o `memcpy` escolher o caminho pelo tamanho do texto, que acabou de chegar da memória, e o processador para e espera. Aqui a cópia é sempre de 64 bytes (as arenas têm 64 bytes de folga no fim) e só o raro texto maior tem um 2º passo. Sozinha, essa mudança tirou cerca de 40% do tempo da consulta.
5. **Lote em esteira** (`buscar_lote`, `buscar_lote_em`). Cinco estágios, cada um 6 CEPs atrás do anterior: 0 pré-busca o índice; 1 lê o índice e pré-busca o bloco; 2 acha a linha e pré-busca a linha; 3 lê a linha e o trio e pré-busca os três textos; 4 entrega. Cada leitura encontra o dado já a caminho, e as faltas de cache de várias consultas correm juntas. É o que leva de 42 para 18 ns por CEP.

   ![A esteira: cinco estágios, cada um 6 CEPs atrás do anterior; em lote com prefetch, 18 ns por CEP](imagens/infografico-esteira.png)

6. **Atalho nas faixas.** CEPs gerais e inexistentes caem nas faixas. `atalho[cep >> 14]` diz quantas faixas começam antes daquele trecho de 16.384 CEPs, e a busca anda só as poucas faixas que começam dentro dele. Antes era uma busca binária de 13 passos numa tabela quase sempre fora do cache (~120 ns), o que puxava o p99 para cima.

### Medido e descartado

Registrado no cabeçalho de `quente.rs`, com as variantes em `motor/examples/memoria`:

- logradouros usados uma só vez dentro do registro da linha: em tese, uma falta de cache em vez de duas; na prática, a região de registros ficou grande demais para o L2 e piorou;
- blocos do índice alinhados a 64 B: sem ganho;
- vetor de bytes baixos com contagem NEON no lugar do mapa de bits: um pouco mais lento;
- páginas grandes: o macOS em ARM não oferece superpáginas ao usuário (o `mmap` recusa).

## API

| Método | O que faz |
| :-- | :-- |
| `Quente::novo(Exportado)` | Monta as estruturas. |
| `buscar(cep) -> Consulta<'_>` | Devolve fatias (`&str`) dos textos em memória, sem cópia. É o que o servidor HTTP usa. |
| `buscar_em(cep, &mut Saida) -> Tipo` | Copia os textos para a `Saida`, como `Motor::buscar_em`. É a comparação justa com o modo arquivo e a medida publicada. |
| `buscar_lote(ceps, f)` | Esteira: chama `f(i, Consulta)` para cada CEP, na ordem. |
| `buscar_lote_em(ceps, &mut Saida, f)` | Esteira com cópia: `f(i, Tipo, &Saida)`. |
| `memoria() -> usize` | Bytes ocupados pelas estruturas. |

`Quente` é só leitura depois de montado: várias threads consultam ao mesmo tempo por `Arc<Quente>`, sem trava.

## Quando usar cada modo

- **Modo arquivo:** processo curto ou função serverless (abre sem decodificar), pouca RAM (só as páginas tocadas), quando se quer o rastro dos bytes lidos.
- **Modo em memória:** servidor de longa duração. Paga 317 ms e 29 MB uma vez e responde em dezenas de nanossegundos. A API HTTP (`cep servir`) usa este modo.

## Como reproduzir

```sh
cep medir --ceps ceps.tsv --municipios municipios.tsv --dir saida   # linha "memória: {…}"
cargo run --release --example memoria -- base.cep ceps.tsv           # variantes lado a lado
```
