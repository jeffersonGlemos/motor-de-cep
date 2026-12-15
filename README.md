# Motor de CEP

**Todos os 1.209.314 CEPs do Brasil num arquivo de 6,7 MB, consultado em nanossegundos, com estruturas de dados no lugar de um banco de dados.**

Um motor de CEP em Rust e uma página interativa que explica como ele funciona: o caminho de uma busca, quanto cada técnica economiza e a comparação com um CSV e com o PostgreSQL.

📖 **Documentação e página interativa:** o site do projeto, gerado pelo GitHub Pages a partir de [`docs/`](docs/index.md).

| | Motor de CEP | PostgreSQL 17 | CSV |
| :-- | --: | --: | --: |
| Tamanho | **6,7 MB** | 136,5 MB | 77,0 MB |
| Consulta (mediana) | **875 ns** do arquivo · **42 ns** em memória | 84,7 µs | 15 ms |

Também: API HTTP própria com **468 mil requisições por segundo** num núcleo (Linux, wrk). Os 1.209.314 CEPs conferem com a base, com 0 divergências. Método, comandos e evidências estão em [`docs/benchmarks/`](docs/benchmarks/README.md).

## Reproduzir

```sh
./reproduzir.sh              # baixa o OpenCEP, constrói, confere, mede e gera os dados da página
./reproduzir.sh --sem-banco  # sem Docker
```

Requisitos: Rust 1.85 ou mais novo e Python 3. Docker é opcional, para o PostgreSQL. Node.js 20 ou mais novo é opcional, para a página. O passo a passo está em [`docs/comecar.md`](docs/comecar.md).

```sh
motor/target/release/cep buscar dados-opencep/base.cep 01310-100
motor/target/release/cep servir --arquivo dados-opencep/saida/base.cep && curl localhost:8080/cep/01310100
npm install && npm run dev   # a página, em http://localhost:5173
```

## Dados e direitos

Os testes usam o [OpenCEP 2.0.1](https://github.com/SeuAliado/OpenCEP). **Os direitos sobre os dados de CEP são dos Correios.** Este repositório **não distribui a base**: o `reproduzir.sh` baixa a base do OpenCEP na sua máquina e confere o SHA-256. A página traz só números agregados e 11 CEPs de exemplo. Mais em [`docs/dados-e-direitos.md`](docs/dados-e-direitos.md).

## Estrutura

```
.
├── reproduzir.sh     um comando: base → arquivo → conferência → medição → dados da página
├── motor/            motor em Rust (crate cep-motor, binário cep): formato, técnicas, modo em memória, API HTTP
│   └── scripts/      preparar a base, medir, gerar os dados da página, bench/ (wrk, k6)
├── index.html, src/  página interativa (Vite + TypeScript, sem framework)
├── dados/            JSON da página (agregados e os 11 CEPs de exemplo)
├── tests/, e2e/      Vitest e Playwright
└── docs/             site: arquitetura, benchmarks, evidências, decisões (ADR), PRD e TDD
```

## Desenvolvimento

```sh
cargo test --release --manifest-path motor/Cargo.toml   # motor
npm run verify                                           # tipos, Vitest e Playwright
npm run demo                                             # recompila a página publicada em docs/demo/
```

Histórico em [`CHANGELOG.md`](CHANGELOG.md).

## Licença

O código está sob a [licença MIT](LICENSE). A licença vale para o código, a página e a documentação deste repositório, e não para os dados de CEP, cujos direitos são dos Correios (veja [Dados e direitos](#dados-e-direitos)).
