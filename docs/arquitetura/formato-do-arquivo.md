---
title: "Formato do arquivo"
parent: Arquitetura
nav_order: 1
---

# Formato do arquivo `.cep`

O arquivo guarda a base inteira (1.209.314 CEPs do OpenCEP 2.0.1) em **6.740.232 bytes** e é consultado direto dos bytes, por mmap, sem carregar nada antes. Este documento descreve a versão 6 do formato, implementada em `motor/src/arquivo.rs`. Os bytes vêm de [`2026-12-12-medicao-relatorio.json`](../evidencias/2026-12-12-medicao-relatorio.json) e da saída de `cep construir`.

## Visão geral

O arquivo é um cabeçalho de 40 bytes seguido de seções em sequência, cada uma alinhada a 8 bytes. Não há índice de seções: o leitor abre uma seção, que diz onde ela acaba, e a seguinte começa ali. No fim, `Motor::abrir` confere que não sobrou nenhum byte.

Uma **linha** é um CEP com endereço. Os 10.392 CEPs gerais (sem logradouro próprio) não viram linha: ficam só nas faixas de município. Por isso o arquivo tem 1.198.922 linhas para 1.209.314 CEPs.

![As seções do arquivo em ordem de tamanho: nomes de rua 4.947 KB, complementos 764 KB, bairros 469 KB, CEPs 453 KB, municípios 58 KB e faixas 49 KB](imagens/infografico-secoes.png)

```mermaid
%% título: seções do arquivo .cep, em ordem, com os bytes de cada uma
flowchart LR
  C["cabeçalho<br/>40 B"] --> K["chaves<br/>453.240 B"]
  K --> L["logradouro<br/>4.947.152 B"]
  L --> P["complemento<br/>763.536 B"]
  P --> B["bairro<br/>468.864 B"]
  B --> M["nomes dos municípios<br/>58.032 B"]
  M --> F["faixas<br/>49.368 B"]
```

| Seção | Bytes | % do arquivo | Bits por CEP | O que guarda |
| :-- | --: | --: | --: | :-- |
| cabeçalho | 40 | 0,0% | 0,0 | assinatura, versão, técnicas ligadas, nº de linhas e de CEPs |
| chaves | 453.240 | 6,7% | 3,0 | os CEPs das linhas, em ordem: lacunas com Huffman por contexto |
| logradouro | 4.947.152 | 73,4% | 32,7 | coluna de ids (1.328.880 B, formato "ocorrência") e dicionário de nomes (3.618.272 B) |
| complemento | 763.536 | 11,3% | 5,1 | coluna (345.176 B, "corridas+ocorrência") e dicionário (418.360 B) |
| bairro | 468.864 | 7,0% | 3,1 | coluna (252.392 B, "corridas+ocorrência+variável") e dicionário (216.472 B) |
| nomes dos municípios | 58.032 | 0,9% | 0,4 | dicionário de "Nome/UF", só os municípios que aparecem na base |
| faixas | 49.368 | 0,7% | 0,3 | 5.882 faixas: 1º CEP, último CEP e município, em bitpack |
| **total** | **6.740.232** | 100% | 44,6 | |

O nome da rua é quase três quartos do arquivo. Depois de todas as técnicas, o CEP em si custa 3 bits.

A compressão não perde nada. Todo campo da base (logradouro, complemento, bairro, município e UF) volta igual: o `cep medir` lê cada um dos 1.209.314 CEPs do arquivo e compara com o TSV de origem, e registra 0 divergências ([evidência](../evidencias/2026-12-12-medicao-motor.txt)).

### Cabeçalho (40 bytes)

| Deslocamento | Tamanho | Campo |
| --: | --: | :-- |
| 0 | 8 | assinatura `CEPMOTOR` |
| 8 | 8 | `VERSAO` (u64, little-endian) = 6 |
| 16 | 8 | técnicas ligadas, um bit por técnica (`Tecnicas::bits`) |
| 24 | 8 | nº de linhas (1.198.922) |
| 32 | 8 | nº de CEPs (1.209.314) |

Os bits de técnica, na ordem: 0 dicionário, 1 front-coding, 2 colunas (RLE/bitpack), 3 Elias-Fano, 4 faixas, 5 Huffman, 6 palavras, 7 ocorrência, 8 lacunas, 9 contexto, 10 lacunas com contexto. O leitor monta as seções de acordo com eles: é assim que a cascata mede cada técnica com o mesmo código de leitura.

Se as faixas estiverem desligadas, entra uma seção **município** (uma coluna com o município de cada linha) antes dos nomes, e não há seção de faixas. No arquivo final as faixas estão ligadas.

### `VERSAO`

`VERSAO = 6` é o formato atual. `Motor::abrir` recusa qualquer outra versão com "versão N não suportada": arquivos de versões anteriores precisam ser construídos de novo. Toda mudança no layout dos bytes sobe a versão.

## A cascata: de onde vem cada byte

A cascata parte do CSV (77.038.769 B) e liga uma técnica por vez. Cada linha é um arquivo construído de verdade por `cep medir`, e a última é o arquivo final.

![A cascata: de 77 MB a 6,7 MB, uma técnica por vez, com o tamanho depois de cada uma](imagens/infografico-cascata.png)

| # | Etapa | Bytes depois | Ganho da etapa |
| --: | :-- | --: | --: |
| 0 | CSV (`cep;logradouro;complemento;bairro;cidade;uf`) | 77.038.769 | |
| 1 | dicionário | 43.919.368 | −33.119.401 (43,0%) |
| 2 | front-coding | 32.585.288 | −11.334.080 (25,8%) |
| 3 | Huffman por caractere | 29.506.808 | −3.078.480 (9,4%) |
| 4 | Huffman por palavra | 28.148.760 | −1.358.048 (4,6%) |
| 5 | RLE ou bitpack por coluna | 11.246.888 | −16.901.872 (60,0%) |
| 6 | Elias-Fano nas chaves | 8.435.784 | −2.811.104 (25,0%) |
| 7 | faixas de município | 8.413.032 | −22.752 (0,3%) |
| 8 | dicionário em ordem de ocorrência | 7.558.312 | −854.720 (10,2%) |
| 9 | lacunas com Huffman nas chaves | 6.973.768 | −584.544 (7,7%) |
| 10 | lacunas com contexto | 6.750.280 | −223.488 (3,2%) |
| 11 | previsão pelo contexto no complemento | **6.740.232** | −10.048 (0,1%) |

Do CSV ao arquivo final, o tamanho cai 11,4 vezes. As seções de cada etapa estão no relatório. Alguns movimentos que a tabela esconde:

- **Etapa 5** é a maior: antes dela, cada linha guardava um id de 32 bits por coluna (`u32`). Com RLE e bitpack, a coluna de município cai de 4.837.296 B para 17.304 B, porque CEPs vizinhos são da mesma cidade.
- **Etapa 7** troca a coluna de município (17.304 B) por 5.882 faixas (49.368 B) e tira os CEPs gerais das linhas. O ganho líquido é pequeno, mas a faixa também responde CEPs que não estão na base.
- **Etapa 4** usa Huffman por palavra só onde ele ganha do Huffman por caractere (o construtor monta os dois e fica com o menor).

## As técnicas

![Nove peças, um arquivo: cada mecanismo com a ilustração e o ganho medido na cascata; dicionário −33,1 MB, front-coding −11,3 MB, Huffman −4,4 MB, corridas e bitpack −16,9 MB, lacunas −3,6 MB, previsão −865 KB, faixas −23 KB; o mmap lê 666 bytes por consulta e o modo em memória responde em 42 ns](../imagens/infografico-mecanismos.png)

![Dicionário: muitas etiquetas repetidas à esquerda, poucos potes únicos à direita, cada linha ligada ao seu pote por um número](../imagens/mecanismos/dicionario.jpg)

**Dicionário.** Cada texto distinto (nome de rua, bairro, complemento, município) é guardado uma vez, e a linha guarda só o número dele. O Brasil tem 1,2 milhão de CEPs, mas muito menos nomes de rua distintos: "Rua São José" aparece em centenas de cidades.

![Front-coding: tiras de nomes empilhadas em ordem, com o começo repetido apagado e só o final novo aceso](../imagens/mecanismos/front-coding.jpg)

**Front-coding.** Em ordem alfabética, nomes vizinhos começam igual ("Rua Doutor Antônio…", "Rua Doutor Arnaldo…"). A cada bloco de 16 textos, o primeiro vai inteiro e os outros guardam só quantos caracteres compartilham com o anterior e o final que muda. Na versão por palavra, conta-se palavras inteiras em vez de letras (`dicionario.rs`).

![Huffman: uma árvore em que símbolos frequentes ficam perto da raiz, com códigos curtos, e os raros longe, com códigos longos](../imagens/mecanismos/huffman.jpg)

**Huffman.** Letras frequentes (A, E, espaço) ganham códigos curtos e as raras (K, W), longos: cada caractere sai com pouco mais de 4 bits em vez de 8. O arquivo guarda só os comprimentos dos códigos (Huffman canônico) e a tabela de leitura, de 2¹² entradas, é montada na abertura (`huffman.rs`). Na versão **por palavra**, cada palavra ("RUA", "DOUTOR", "SÃO") vira um símbolo e o texto dela fica uma vez num vocabulário; as letras do vocabulário usam Huffman de ordem 1 (o código depende da letra anterior). O dicionário de ruas usa blocos de 16 textos; os de complemento e bairro, de 4; o de municípios, de 1 (o nome sai cerca de 17 ns mais rápido por 13 KB a mais).

![RLE e bitpack: uma esteira de blocos iguais vira um bloco só com o comprimento da corrida, e números estreitos formam uma parede sem espaço vazio](../imagens/mecanismos/corridas.jpg)

**RLE ou bitpack, escolhido por coluna.** A coluna de ids de cada campo é escrita em vários formatos e fica o menor (`coluna.rs`):

- *bitpack*: cada id com só os bits do maior id;
- *RLE*: corridas de valores iguais, com um vetor de bits marcando onde cada corrida começa (o rank desse vetor dá a corrida da linha);
- *corridas*: como o RLE, mas os inícios num Elias-Fano (cerca de 5 bits por corrida em vez de 1 bit por linha) e os valores das corridas numa coluna interna;
- *esparso*: quando quase toda linha tem o mesmo valor, guarda as exceções;
- *ocorrência*: ver abaixo.

O peso de tempo na escolha é 0 no arquivo final: fica sempre o menor, porque os ganhos de velocidade da integração pagam o custo (`CEP_PESO` muda isso para investigação).

**Ordem de ocorrência.** Se o dicionário for numerado na ordem em que os textos aparecem nos CEPs, a linha que traz um texto novo não precisa guardar o id: ele é a quantidade de textos novos antes dela. Um bit por linha diz "novo"; só as linhas que repetem um texto já visto guardam o id. Os ids repetidos vão em tamanho variável: o id ou a distância até o próximo id novo, o que for mais curto (cerca de 16 bits nas ruas, contra cerca de 20 no bitpack; `velhos.rs`). Os nomes mais citados ficam numa tabela pequena de populares.

![As chaves: CEPs vizinhos andam em passos pequenos; guardar o passo leva o custo de 32 bits por CEP para 8,4 com Elias-Fano, 4,5 com lacunas e Huffman e 3,0 com lacunas pelo contexto](imagens/infografico-chaves.png)

**Elias-Fano.** Uma lista crescente de n inteiros menores que u ocupa cerca de n·(2 + log₂(u/n)) bits e responde "em que posição está x?" sem descompactar. Cada valor se divide em bits baixos (num array de largura fixa) e bits altos (em unário). Nas chaves, deu 1.270.368 B, cerca de 8 bits por CEP. No arquivo final, ele indexa as cabeças dos blocos de lacunas e os inícios das corridas.

![Lacunas: em vez de pilares altos com o valor inteiro de cada CEP, só os pequenos degraus entre um CEP e o seguinte](../imagens/mecanismos/lacunas.jpg)

**Lacunas com Huffman (chaves).** Os CEPs de uma cidade andam de 10 em 10, de 1 em 1, de 2 em 2 (lados par e ímpar). Guardar a diferença entre vizinhos com Huffman dá 2 a 4 bits por CEP. A lista vai em blocos de 64 CEPs, cada um com o 1º CEP inteiro (a "cabeça"): a busca acha o bloco e decodifica só ele. Uma 2ª tabela devolve de uma vez a soma de até 4 diferenças curtas, então o bloco anda várias posições por leitura de tabela. Diferenças a partir de 224 viram um símbolo de "número de bits" seguido dos bits.

**Lacunas com contexto.** A tabela de Huffman de cada diferença é escolhida pela diferença anterior: depois de um passo de 10 vem quase sempre outro de 10. São 8 tabelas (`CONTEXTOS = 8` em `lacunas.rs`), e as cabeças dos blocos viram um Elias-Fano (achar o bloco é achar o predecessor do CEP). Custa cerca de 20 ns a mais na busca da linha e economiza 224 KB.

![Faixas: uma régua dividida em faixas contíguas, uma por cidade, e uma lupa mostrando um CEP caindo dentro de uma delas](../imagens/mecanismos/faixas.jpg)

**Faixas de município.** Corridas máximas de CEPs consecutivos do mesmo município viram uma faixa (1º CEP, último CEP, município). Substituem a coluna de município das linhas e respondem também os CEPs gerais e os que caem numa faixa sem estar na base.

![Previsão: uma fila de peças em que a maioria é só um contorno previsto pela anterior; só as poucas surpresas são guardadas de fato](../imagens/mecanismos/previsao.jpg)

**Previsão pelo contexto (complemento).** Em complementos como "de 691/692 a 1398/1399", o número depois da barra é quase sempre o anterior + 1 (os dois lados da rua). Esse "/B" previsível vira um byte de controle antes de ir para o dicionário, e a leitura o reconstrói. Só vira marcador o B sem zeros à esquerda e igual a A + 1, então a volta é exata (`complemento.rs`).

## O caminho de uma consulta

![Para achar 01310-100, o modo arquivo lê 666 bytes de 6.740.232 em quatro passos: chaves 70 B, colunas 177 B, faixa 110 B e textos 309 B](imagens/infografico-consulta.png)

![mmap: de uma prateleira com milhares de páginas, um feixe de luz levanta só as poucas páginas que a consulta precisa](../imagens/mecanismos/mmap.jpg)

`Motor::buscar_em` (modo arquivo) faz as leituras numa ordem pensada para o processador esperar a memória várias vezes ao mesmo tempo, e não uma depois da outra:

```mermaid
%% título: caminho de uma consulta no modo arquivo, com os bytes lidos para 01310-100
flowchart TD
  A["CEP 01310100"] --> F["faixa do município<br/>(só depende do CEP; sai primeiro)"]
  A --> K["chaves: lacunas com Huffman<br/>acha o bloco e decodifica até o CEP → nº da linha<br/>70 B"]
  K -->|não achou| G{"tem faixa?"}
  G -->|sim| GM["CEP geral: cidade e UF"]
  G -->|não| GX["inexistente"]
  K -->|linha| C["ids nas colunas: logradouro, complemento, bairro<br/>177 B"]
  F --> P
  C --> P["preparar: acha o bloco de cada um dos 4 dicionários<br/>e já pede as linhas de cache"]
  P --> T["decodifica os textos (front-coding + Huffman)<br/>309 B"]
  T --> R["Avenida Paulista, de 612 a 1510 - lado par,<br/>Bela Vista, São Paulo/SP"]
```

Para `01310-100`, o rastro (`cep buscar base.cep 01310100 --rastro`) registra 70 B nas chaves, 177 B nas colunas, 110 B nas faixas e 309 B nos textos: **666 bytes lidos de 6.740.232**, espalhados por 39 páginas de 16 KB. Os rastros dos 11 CEPs da página estão no relatório.

1. **Faixa.** Como só depende do CEP, a busca da faixa começa antes, e a falta de cache dela corre junto com a das chaves. (Com o rastro ligado, ela é feita depois das colunas, para os bytes ficarem no passo certo.)
2. **Chaves.** O Elias-Fano das cabeças dá o bloco de 64 CEPs; o bloco é decodificado com as tabelas por contexto até achar o CEP ou passar dele. A posição é o nº da linha.
3. **Sem linha:** se o CEP cai numa faixa, a resposta é o município (CEP geral); se não, "inexistente".
4. **Colunas.** O nº da linha dá o id de logradouro, complemento e bairro, cada um no formato da sua coluna.
5. **Preparar.** Para cada um dos quatro dicionários (inclusive o de municípios), acha o bloco do id e pede a linha de cache.
6. **Textos.** Decodifica cada texto, expande o "/B" do complemento e separa "Nome/UF" em cidade e UF.

O modo em memória troca tudo isso por duas leituras e um popcount: ver [modo-em-memoria.md](modo-em-memoria.md).

## Como reproduzir

```sh
cep construir --ceps ceps.tsv --municipios municipios.tsv --saida base.cep   # seções e partes
cep medir --ceps ceps.tsv --municipios municipios.tsv --dir saida --rastros 01310100   # cascata e rastros
```

A construção é determinística: o mesmo `ceps.tsv` dá o mesmo arquivo, byte a byte.
