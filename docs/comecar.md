---
title: Reproduzir
nav_order: 2
---

# Reproduzir na sua máquina

Um comando baixa a base do OpenCEP, constrói o arquivo, confere todos os CEPs, mede o motor e gera os dados da página.

## Requisitos

- [Rust](https://rustup.rs) 1.85 ou mais novo (edição 2024);
- Python 3, sem pacotes extras;
- cerca de 1,1 GB de RAM livre para construir o arquivo e cerca de 500 MB de disco para a base;
- Docker, para medir o PostgreSQL da comparação (opcional);
- Node.js 20 ou mais novo, para a página (opcional).

## Um comando

```sh
git clone <este repositório> && cd <pasta>
./reproduzir.sh              # tudo: base, arquivo, conferência, motor, CSV, PostgreSQL e dados da página
./reproduzir.sh --sem-banco  # sem Docker: mede o motor e para antes do PostgreSQL (não gera os dados da página)
```

O que acontece:

1. **Base.** Baixa o `v1.zip` do [OpenCEP 2.0.1](https://github.com/SeuAliado/OpenCEP/releases/tag/2.0.1), com 342 MB e um JSON por CEP, para `./dados-opencep/`, que fica fora do git. Depois confere o SHA-256 `cffa3378…9e62d` e escreve `ceps.tsv` e `municipios.tsv`.
2. **Motor.** Compila com `cargo build --release`, constrói o `base.cep` e consulta a Avenida Paulista como teste.
3. **Medição.** Confere os 1.209.314 CEPs nos dois modos e mede a cascata de técnicas e os tempos do motor e do CSV. Sobe também o PostgreSQL 17 num contêiner e mede a mesma consulta.
4. **Página.** Gera os JSON de `dados/` e grava as evidências desta execução em `./dados-opencep/evidencias/` (as evidências publicadas no repositório ficam em [`docs/evidencias/`](evidencias/README.md), gravadas pelo `motor/scripts/medir.sh`).

Num Mac mini M4 leva cerca de 2 minutos sem o banco, contando a compilação. O download depende da sua conexão.

## Depois

```sh
motor/target/release/cep buscar dados-opencep/base.cep 01310-100
motor/target/release/cep servir --arquivo dados-opencep/base.cep   # API em :8080
curl http://127.0.0.1:8080/cep/01310100

npm install && npm run dev      # a página, em http://localhost:5173
npm run verify                  # tipos, Vitest e Playwright
```

Os tempos variam com a máquina e com o que mais estiver rodando nela. O tamanho do arquivo e a conferência não variam: com a mesma base, o `base.cep` sai igual byte a byte, com 6.740.232 bytes. Para medir a API no Linux, veja [benchmarks](benchmarks/README.md#api-http).
