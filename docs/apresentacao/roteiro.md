---
parent: Apresentação
title: Roteiro da apresentação
nav_order: 1
---

# Roteiro da apresentação

A apresentação abre na página com `?apresentacao=projeto` (no site: [demo/?apresentacao=projeto](../demo/?apresentacao=projeto)). Tem 21 slides em 16:9. → ou espaço avançam, ← volta, `f` põe em tela cheia e Home volta ao início.

Em PowerPoint: [`motor-de-cep.pptx`](motor-de-cep.pptx), com os mesmos slides e esta fala nas notas do apresentador. Para gerá-lo de novo depois de mudar a página, rode `scripts/apresentacao_pptx.sh`, que precisa do `python-pptx`.

Todo número dos slides vem das medições do projeto; o método está em [benchmarks](../benchmarks/README.md#bancos-de-dados-por-linhas-e-por-colunas). Abaixo, a fala sugerida para cada slide: ela usa os mesmos números, para a fala e a tela não se contradizerem. Duração estimada: 8 a 10 minutos.

## 1. Todos os CEPs do Brasil

> O Brasil tem 1.209.314 CEPs. Cada um com rua, complemento, bairro, cidade e UF. A pergunta parece simples: onde a gente guarda isso para consultar rápido?

## 2. Imagine salvar tudo num banco de dados

> O caminho natural é um banco de dados. Coloquei a base inteira no PostgreSQL 17, com chave primária no CEP: 136,5 MB. São 109,2 MB de tabela e 27,2 MB de índice, para um CSV que tem 77 MB. O banco ficou maior que o próprio texto.

## 3. O banco guarda tuplas

> Por quê? O PostgreSQL guarda a base em tuplas: cada linha leva o texto inteiro dela. "São Paulo" está escrito 57.719 vezes. "Centro", 51.613 vezes. A sigla "SP", 331.743 vezes, e "MT", de Mato Grosso, 23.401. O mesmo texto, gravado de novo em cada linha.

## 4. Quanto disso é repetição

> Somando todos os campos, a base tem 60,1 MB de texto. Os textos distintos somam 16,8 MB. Ou seja, 72% do que se guarda é repetição. E cada linha ainda paga 24 bytes de cabeçalho: são 82 bytes por linha, dos quais 58 são dados.

## 5. A alternativa: um banco por colunas

> Uma saída conhecida é um banco colunar. Ele guarda cada coluna separada, então os valores iguais ficam lado a lado e comprimem muito bem. O ClickHouse guardou a base em 20,4 MB e o DuckDB em 22,8 MB: perto de 7 vezes menos que o PostgreSQL. Mas, para achar um CEP depressa, o DuckDB precisa de um índice, e aí sobe para 53 MB.

## 6. Porém

> Porém, todos os CEPs, sem perder um campo, cabem em 6,7 MB. É 20 vezes menos que o PostgreSQL e 3 vezes menos que o melhor banco colunar. E isso não é um resumo: cada CEP foi lido de volta e comparado com a base original, com zero diferenças.

## 7. Tamanho em disco

> Lado a lado, na mesma escala: o PostgreSQL, os dois jeitos do DuckDB, o ClickHouse e o motor.

## 8. Dois jeitos de consultar

> A mesma base pode ser consultada de dois jeitos. Direto do arquivo de 6,7 MB, sem descompactar nada: 875 nanossegundos por consulta. Ou carregada inteira na memória, num arranjo de 29,2 MB feito para o cache do processador: 42 nanossegundos. O arquivo é o que se distribui; a memória é o modo mais rápido.

*Os dois números são medidos: 6,7 MB é o arquivo, 29,2 MB é a memória no modo mais rápido. Não junte os dois (o "2.017 vezes mais rápido" é do modo em memória, não do arquivo de 6,7 MB).*

## 9. Tempo de uma consulta

> O tempo de uma consulta por CEP, uma de cada vez. O ClickHouse e o DuckDB sem índice levam cerca de 1 milissegundo, porque são feitos para análise, e não para buscar uma linha. O DuckDB com índice, 223 microssegundos. O PostgreSQL, 85 microssegundos. O motor em memória, 42 nanossegundos: 2.017 vezes mais rápido que o PostgreSQL.

*Se perguntarem sobre o método: cada banco foi medido pelo seu cliente natural, o PostgreSQL pelo cliente em Rust, o DuckDB dentro do processo pelo Python e o ClickHouse pelo `clickhouse-benchmark`. O texto do slide diz isso.*

## 10. Como

> Como isso funciona? Quatro ideias.
> - **Rust do começo ao fim:** compilado para a máquina, sem coletor de lixo e sem pausas.
> - **Um algoritmo para cada coluna:** Elias-Fano e lacunas para os CEPs; dicionários, front-coding e Huffman para os nomes.
> - **Sem copiar dados:** o arquivo é mapeado na memória e lido no lugar.
> - **Feito para o cache:** cada CEP vira uma linha de 6 bytes, o índice é de bits, e a busca em lote avisa o processador antes do que ele vai precisar.

## 11 a 17. Uma consulta, passo a passo

> Vamos ver uma consulta por dentro: 01310-100, a Avenida Paulista. A cada passo, a técnica usada e quantos bytes ela leu. No fim, o motor leu algumas centenas de bytes de um arquivo de 6,7 MB.

## 18. Como a base encolhe

> Esta é a cascata completa: do CSV de 77 MB ao arquivo de 6,7 MB, técnica por técnica, com o ganho de cada uma.

## 19. Onde ficam os 6,7 MB

> E onde ficam os bytes: as ruas são 73% do arquivo. Todo o resto cabe em 1,8 MB.

## 20. E como API na rede?

> E não fica só na teoria. Escrevi também uma API HTTP em Rust, sem framework. Com um núcleo só, ela responde 468 mil requisições por segundo.

## 21. Fechamento

> Para fechar. Um arquivo de 6,7 MB, 20 vezes menor que um banco de dados, sem perder um campo. Carregado em 29 MB de memória, 2.017 vezes mais rápido. Não foi mágica nem hardware especial: foi escolher a estrutura de dados certa para cada pedaço do problema e medir cada passo.
>
> Muita coisa que vai direto para um banco de dados não precisa de um. Quando os dados mudam pouco e são lidos muito, como CEPs, códigos de produto ou tabelas de preço, uma estrutura bem pensada ganha em tamanho, em velocidade e em custo de servidor.
>
> O projeto é aberto: o código, os números e o comando que reproduz tudo, da base do OpenCEP ao gráfico, estão no repositório. Obrigado.
