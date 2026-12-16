---
permalink: /apresentacao/
title: Apresentação
nav_order: 6
has_children: true
---

# Apresentação

Uma apresentação de 8 a 10 minutos que vai do banco de dados por linhas ao banco por colunas e chega ao motor. São 21 slides em 16:9, com todos os números medidos.

| Formato | Onde |
| :-- | :-- |
| Na página, com teclado | [demo/?apresentacao=projeto](../demo/?apresentacao=projeto) (no site publicado; localmente, `npm run dev` e abra `http://localhost:5173/?apresentacao=projeto`): → ou espaço avançam, ← volta, `f` põe em tela cheia |
| PowerPoint, com a fala nas notas | [`motor-de-cep.pptx`](motor-de-cep.pptx) |
| Fala de cada slide | [Roteiro](roteiro.md) |

![Slide: banco por linhas e banco por colunas](../imagens/slide-colunar.jpg)

![Slide: tamanho em disco de cada opção](../imagens/slide-tamanhos.jpg)

![Slide: dois jeitos de consultar a mesma base](../imagens/slide-memoria.jpg)

![Slide: tempo de uma consulta por CEP](../imagens/slide-velocidade.jpg)

O PowerPoint é gerado a partir da página por `scripts/apresentacao_pptx.sh`, que precisa do `python-pptx` (`pip install python-pptx`). Por isso, página, site e slides mostram sempre os mesmos números.
