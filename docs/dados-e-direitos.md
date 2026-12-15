---
title: Dados e direitos
nav_order: 7
---

# Dados e direitos

## De onde vêm os dados

Os testes e as medições usam o **OpenCEP 2.0.1** ([github.com/SeuAliado/OpenCEP](https://github.com/SeuAliado/OpenCEP)), um projeto que reúne os CEPs do Brasil num JSON por CEP. O arquivo usado é o `v1.zip` da versão 2.0.1, com SHA-256 `cffa33783b7cb2bec060acd499eb8356698918efdc79238708aac46fcce9e62d`.

**Os direitos sobre os dados de CEP são dos Correios** (base e-DNE). O código do OpenCEP é distribuído sob licença MIT, e isso vale para o código dele, não para os dados dos Correios.

## O que este repositório traz e o que não traz

| Traz | Não traz |
| :-- | :-- |
| O código do motor, da página e dos roteiros | A base de CEPs (`ceps.tsv`, `base.csv`) |
| Números agregados: tamanhos, tempos e contagens | O arquivo `.cep` construído |
| 11 CEPs de exemplo na página (endereços públicos, como os de qualquer consulta de CEP) | Qualquer lista de endereços além desses exemplos |

Quem quiser reproduzir baixa a base direto do OpenCEP com o [`reproduzir.sh`](comecar.md), na própria máquina, e deve usá-la conforme as regras dos Correios.

Decisão registrada no [ADR-0001](decisoes/ADR-0001-fonte-e-licenca-da-base.md).
