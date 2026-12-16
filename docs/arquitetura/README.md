---
permalink: /arquitetura/
title: Arquitetura
nav_order: 4
has_children: true
---

# Arquitetura

Como uma base de 77 MB vira um arquivo de 6,7 MB que responde um CEP em nanossegundos, e como esse arquivo chega a um servidor HTTP e a outras linguagens.

![Arquitetura: o OpenCEP vira um CSV de 77 MB, o cep construir gera a base.cep de 6,7 MB, e dela leem o modo arquivo, o modo em memória, a linha de comando, a API HTTP, a página interativa e a ABI em C com os SDKs](../imagens/infografico-arquitetura.png)

A base é construída uma vez (`cep construir`) e não muda depois. Toda forma de consultar lê o mesmo arquivo, de um de dois jeitos:

- **Modo arquivo:** consulta direto dos bytes do `.cep`, mapeado na memória (mmap), sem carregar nada antes. Bom para processos curtos e para muitos processos dividindo as mesmas páginas.
- **Modo em memória:** decodifica o arquivo uma vez (29 MB) e responde com poucas leituras de memória. Bom para servidores de longa duração.

## Peça por peça

![Nove peças, um arquivo de 6,7 MB: cada mecanismo com a ilustração e o ganho medido; as peças encaixadas levam o CSV de 77,0 MB a 6,7 MB, 11,4 vezes menor](../imagens/infografico-mecanismos.png)

Sete peças encolhem o arquivo e duas fazem a consulta ser rápida. Os detalhes de cada uma estão em [as técnicas](formato-do-arquivo.md).

## Leia nesta ordem

| | Documento | O que explica |
| :-: | :-- | :-- |
| 1 | [Formato do arquivo `.cep`](formato-do-arquivo.md) | As seções e os bytes de cada uma, as 11 técnicas de compressão, a cascata de 77 MB a 6,7 MB e o caminho de uma consulta no modo arquivo. |
| 2 | [Modo em memória](modo-em-memoria.md) | O arranjo feito para o cache do processador: índice com mapa de bits, linha de 6 bytes e a esteira com prefetch que chega a 18 ns por CEP. |
| 3 | [API HTTP](api-http.md) | O servidor próprio do `cep servir`: rotas, respostas, JSON e uma thread por núcleo com `SO_REUSEPORT`. |
| 4 | [ABI em C e SDKs](../../cep-ffi/README.md) | A biblioteca `libcep` e os SDKs de C#, Java, Node.js e PHP sobre ela, com [benchmarks por linguagem](../../sdks/README.md). |

| | | |
| :-: | :-: | :-: |
| [![Onde estão os bytes do arquivo](imagens/infografico-secoes.png)](formato-do-arquivo.md) | [![O caminho de uma consulta](imagens/infografico-consulta.png)](formato-do-arquivo.md#o-caminho-de-uma-consulta) | [![Uma consulta no modo em memória](imagens/infografico-memoria.png)](modo-em-memoria.md) |
| Onde estão os bytes | 666 bytes lidos por consulta | 42 ns em memória |

Os infográficos desta pasta são gerados a partir das medições registradas por `node scripts/infograficos-docs.mjs`. Para usar o motor na linha de comando ou como biblioteca Rust, veja o [guia do motor](../motor.md); para os números e o método, os [benchmarks](../benchmarks/README.md).
