---
title: Imagens
nav_exclude: true
permalink: /imagens/
---

# Imagens

Ilustrações, infográficos e capturas usados no README e no site. Os infográficos são gerados a partir dos dados medidos; nenhum número é digitado à mão.

## Infográficos

| Imagem | Gerada por | Onde aparece |
| :-- | :-- | :-- |
| [`infografico-resumo.png`](infografico-resumo.png), [`infografico-tempo.png`](infografico-tempo.png), [`infografico-tamanho.png`](infografico-tamanho.png) | `node scripts/infograficos.mjs` | README, site e [benchmarks](../benchmarks/README.md) |
| [`infografico-arquitetura.png`](infografico-arquitetura.png) | `node scripts/infograficos-docs.mjs` | README, [docs](../README.md) e [arquitetura](../arquitetura/README.md) |
| [`infografico-mecanismos.png`](infografico-mecanismos.png) | `node scripts/infograficos-mecanismos.mjs` | README, [arquitetura](../arquitetura/README.md) e [formato do arquivo](../arquitetura/formato-do-arquivo.md) |
| [`infografico-repositorio.png`](infografico-repositorio.png) | `node scripts/infograficos-docs.mjs` | README (Estrutura) |
| [`infografico-metodo.png`](infografico-metodo.png) | `node scripts/infograficos-docs.mjs` | [benchmarks](../benchmarks/README.md) |

Os infográficos de cada documento técnico ficam junto dele, em [`arquitetura/imagens/`](../arquitetura/imagens/); os dos SDKs, em `sdks/<sdk>/imagens/` e [`sdks/imagens/`](../../sdks/imagens/); o da ABI, em [`cep-ffi/imagens/`](../../cep-ffi/imagens/).

## Ilustrações

Geradas com o Gemini (Nano Banana) pelo Antigravity CLI, em 16:9, no mesmo estilo: ilustração isométrica, fundo grafite (`#0e1116`), destaque âmbar (`#f2b134`), sem texto.

| Imagem | O que mostra | Onde aparece |
| :-- | :-- | :-- |
| [`banner.jpg`](banner.jpg) | O mapa do Brasil em pontos de luz convergindo para um arquivo | README, site |
| [`linhas-colunas.jpg`](linhas-colunas.jpg) | Linhas repetidas de tabela contra colunas com dicionário | README |
| [`cache.jpg`](cache.jpg) | Dados entrando direto no cache do processador | README |
| [`mecanismos/`](mecanismos/) | Uma ilustração por técnica, cada uma numa peça de quebra-cabeça: dicionário, front-coding, Huffman, corridas (RLE e bitpack), lacunas, faixas, previsão, mmap, memória e o encaixe de todas | [formato do arquivo](../arquitetura/formato-do-arquivo.md), [modo em memória](../arquitetura/modo-em-memoria.md) e o infográfico das peças |

## Capturas

`pagina-consulta.jpg` é uma captura da página interativa, usada no README.
