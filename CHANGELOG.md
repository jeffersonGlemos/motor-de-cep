# Changelog

Mudanças do projeto por data, a partir do histórico do git. Os números são os medidos em cada commit; as evidências estão em [`docs/evidencias/`](docs/evidencias/README.md).

## 2026-12-15

- ABI em C (`cep-ffi`, ABI 1.0): biblioteca `libcep` com cabeçalho `cep.h`, uma instância da base por processo, troca de base por `rename` e teste em C com AddressSanitizer e ThreadSanitizer.
- SDKs de C#, Java, Node.js e PHP sobre a ABI (`sdks/`), com testes, exemplos e benchmarks no mesmo roteiro (`sdks/BENCH.md`), cada um com seus infográficos.
- Documentação reorganizada para publicação: índice em cada pasta, infográficos da arquitetura gerados dos dados medidos (`scripts/infograficos-docs.mjs`) e as ilustrações das técnicas no formato do arquivo.
- Licença MIT (`LICENSE`); o README e o rodapé do site deixam claro que ela vale para o código, e não para os dados dos Correios.
- Apresentação: o slide da memória mostra os dois jeitos de consultar lado a lado (6,7 MB no arquivo, 875 ns; 29,2 MB em memória, 42 ns), e o fechamento separa o "20× menor" do arquivo do "2.017× mais rápido" em memória. PowerPoint e roteiro refeitos.
- Infográficos do benchmark (tempo, tamanho e resumo) contra PostgreSQL, DuckDB, ClickHouse e CSV, gerados dos dados medidos por `scripts/infograficos.mjs`; abrem o README, o site e a página de benchmarks.
- README com banner, ícones, tabelas e capturas; ilustrações geradas com o Gemini (Nano Banana) em `docs/imagens/`. Docs reorganizadas: seção Apresentação no site (slides, PowerPoint e roteiro), índice `docs/README.md` completo e layout do tema declarado no `_config.yml`.
- Repositório pronto para publicar: scripts e documentação usam `./dados-opencep` em vez de caminhos desta máquina.

## 2026-12-13

- Apresentação do projeto (`?apresentacao=projeto`): do banco por linhas ao banco por colunas e ao motor, com PostgreSQL, DuckDB e ClickHouse medidos (`bench/colunares.sh`), e o PowerPoint gerado a partir dela.

## 2026-12-12

### API HTTP

- `cep servir`: API HTTP (`GET /cep/<cep>`) sobre o modo em memória, sem framework (mio e socket2), com uma thread por núcleo, `SO_REUSEPORT`, keep-alive e pipelining (6ace42c).
- Benchmark no Linux com wrk: primeira rodada a 462.825 req/s com 1 núcleo (87cb75b); oficial, com mediana de 3 rodadas e roteiro `bench/api_linux.sh`: 468.265 req/s com 1 núcleo, 678.784 com 2 e 693.442 com 4.
- Benchmark com k6: 78 mil req/s, limitado pelo k6, com o servidor a 41% de um núcleo (29d1780).

### Motor integrado: 6.740.232 B

- Quatro linhas de otimização desenvolvidas em paralelo e integradas no formato 6. O arquivo vai de 8.230.816 B para 6.740.232 B sem a leitura do arquivo ficar mais lenta (p50 875 ns).
- Integração: modo em memória com mapa de bits, linha de 6 B e esteira (8675fe3); velocidade sobre o formato novo (67f51ef); colunas por contexto (2d05dd9); escolha do menor formato (996f192).
- Página com o motor integrado: 12 etapas na cascata, 42 ns em memória e PostgreSQL 17 a 84,7 µs (4af7f92).
- Técnicas novas no motor:
  - lacunas com Huffman por contexto e índice dos blocos em Elias-Fano (738703c);
  - RLE com vetor de inícios e rank (b2e13a9);
  - corridas em Elias-Fano, colunas internas no esparso e complemento sem o "/B" previsível (34850e2);
  - par (palavras em comum, palavras novas) e 1ª palavra comum num símbolo de Huffman (9cecfea, b512ed8);
  - Huffman de ordem 1 no vocabulário e ids repetidos em duas camadas (d2149a2);
  - ids repetidos em tamanho variável e escolha de formato com custo de tempo (eb38831);
  - deslocamentos dos dicionários em dois níveis (7e4a333).
- Modo em memória com índice por mapa de bits, linha de 6 bytes, cópia sem desvio e lote em esteira (706112d).
- Lacunas com Huffman nas chaves, ruas em ordem de ocorrência e primeiro modo em memória (92b3f94). A página passa a 10 etapas na cascata e 8,2 MB (2cb8ccd, 25adf7d).
- Testes de populares e aberturas e documentação do dicionário (436c392).

## 2026-12-11

### Motor próprio e base completa

- Motor de CEP em Rust com Elias-Fano, dicionário, front-coding, RLE/bitpack e faixas (3539103), e os scripts de medição e de geração dos dados da página (53e6959).
- Primeira medição real, sobre o CNEFE 2022 do IBGE (1dbae04).
- Base trocada pelo OpenCEP completo (1.209.314 CEPs), com Huffman por letra e por palavra e coluna esparsa: arquivo de 9.258.792 B, consulta p50 833 ns contra 83,6 µs do PostgreSQL (724f946, d12310f).

### Página

- Esqueleto, contrato de dados, consulta e caminho da busca (ecc8206).
- Cascata de tamanho, do CSV ao arquivo final (2c9b759).
- Modo de vídeo 16:9 com avanço por teclado (56d8b13).
- Comparação com CSV e banco de dados (2fa73da).

### Início

- Proposta e desenho técnico da página aprovados (de8d7a6, 7270ad9); início do projeto (f94b592).
