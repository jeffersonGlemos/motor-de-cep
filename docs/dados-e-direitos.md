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

Em resumo: o código é aberto (MIT); a base não é distribuída, e cada pessoa a baixa do OpenCEP ao reproduzir.

## Bases de teste

As bases pequenas em `cep-ffi/testes/` (`amostra.cep` e `amostra-v2.cep`) têm só 7 CEPs, montados à mão para os testes da ABI e dos SDKs. Elas podem ser usadas e copiadas livremente.

## Base alternativa: CNEFE

A primeira medição do projeto usou os endereços do **CNEFE 2022** (Cadastro Nacional de Endereços para Fins Estatísticos, do IBGE), que é público. O roteiro `motor/scripts/preparar.sh` e a opção `BASE=cnefe` do `medir.sh` ainda aceitam essa base, mas todos os números publicados hoje são do OpenCEP.
