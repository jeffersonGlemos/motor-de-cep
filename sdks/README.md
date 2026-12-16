# SDKs do motor de CEP

> [!WARNING]
> **Versão alfa, em testes.** Ainda não é indicado para uso em produção: a API pode mudar entre versões. Os pacotes serão publicados no repositório padrão de cada linguagem (NuGet, Maven Central, npm e Packagist) numa próxima etapa; por enquanto, compile a partir deste repositório.

Bibliotecas finas sobre a ABI em C do motor ([`cep-ffi`](../cep-ffi/)). Todas têm a mesma superfície: `abrir(caminho, modo)` (uma instância por processo), `buscar(cep)` com 3 resultados (endereço, faixa de município ou inexistente), `recarregar()` e `fechar()`. Nenhuma distribui a base `.cep` (direitos dos Correios): cada aplicação gera a sua com o `reproduzir.sh`.

> **Aviso:** todos os benchmarks foram medidos num **Mac mini M4** (Apple Silicon, arm64, 16 GB, macOS 27.2.1). As medições em **x86-64** (x64/amd64, servidores Intel e AMD) ainda estão por vir. Também ainda não há testes em Linux nem em Windows.

<img src="imagens/infografico-sdks.png" alt="Uma consulta em memória por linguagem: Rust direto, C pela ABI, Java, C#, Node.js e PHP, todos muito abaixo do PostgreSQL" width="100%">

<img src="imagens/infografico-api.png" alt="A mesma consulta em C#, Java, Node.js e PHP: abrir a base e buscar 01310-100" width="100%">

| SDK | Ponte | Consulta, memória | Consulta, arquivo | Chamada vazia | Testes |
| :-- | :-- | --: | --: | --: | :-- |
| [C# / .NET](csharp/) | `LibraryImport` + `SafeHandle` | 549 ns | 1.784 ns | 0,9 ns | 33 (.NET 11) |
| [Java 22+](java/) | FFM (`java.lang.foreign`) | 529 ns | 1.690 ns | 2,3 ns | 46 (OpenJDK 27) |
| [Node.js](node/) | koffi | 857 ns | 2.056 ns | 13,4 ns | 19 (Node 20) |
| [PHP 8.2+](php/) | extensão FFI | 1.291 ns | 2.591 ns | 41,7 ns | 41 (PHP 8.5) |
| Referência: C pela ABI | chamada direta | 188 ns | 1.315 ns | 0,8 ns | teste em C com ASan e TSan |
| Referência: Rust direto | sem ABI | 69,9 ns | 1.336 ns | | |

Consulta por número, média de 200 mil CEPs sorteados, mediana de 15 rodadas, pelo roteiro comum em [`BENCH.md`](BENCH.md). Cada SDK tem as suas imagens em `<sdk>/imagens/` e os números brutos em `<sdk>/dados/bench.json`. Para medir tudo de novo, um de cada vez, e regerar as imagens:

```sh
CEP_BASE=/caminho/base.cep sdks/bench.sh
```

## Pormenores que valem para todos

- **Uma cópia por processo, garantida no motor.** O registro global do `cep-ffi` devolve o mesmo handle para a mesma base e modo, mesmo quando o singleton da linguagem não alcança (worker threads do Node, class loaders do Java, objetos novos do C#). Entre processos (PHP-FPM, gunicorn), só o modo arquivo compartilha memória.
- **Abrir no modo arquivo não é instantâneo:** cerca de 576 µs na base nacional (`abrir_fechar_arquivo`), porque a abertura percorre partes do arquivo. Com a base já aberta no processo, abrir de novo custa ~8,0 µs. Isso pesa no PHP-FPM sem preload, que é para isso que existe o `Preload::fixar()`.
- **A consulta em memória é dominada pela linguagem, não pelo motor.** O motor responde em ~69,9 ns e a ABI em C em ~188 ns; o resto (entre ~350 ns e ~1,1 µs) é criar as 5 strings e o objeto de resultado na linguagem. Quem precisa de mais vazão pode, no futuro, pedir só os campos que usa.
- **No modo arquivo, o motor pesa mais que a ponte:** ~1.336 ns só no Rust, com CEPs sorteados que fogem do cache.
- **A chamada vazia varia muito por runtime:** ~1 ns no .NET e ~2 ns na JVM (o JIT emite uma chamada quase direta), ~13 ns no Node com koffi e ~42 ns no PHP FFI.
- **Médias, não p50.** O repositório raiz publica a mediana de cada consulta isolada (por exemplo, 42 ns em memória); aqui é a média de 200 mil consultas sorteadas, que inclui as faltas de cache. Por isso os números de referência daqui são maiores e não devem ser comparados diretamente com os da raiz.
- **Troque a base por `rename`.** O registro identifica a base por caminho, inode, tamanho e data. Gerar o arquivo novo ao lado e renomear faz cada SDK abrir uma instância nova no `recarregar()`, enquanto quem ainda usa a antiga continua com ela. Sobrescrever no lugar um arquivo mapeado pode derrubar o processo (`SIGBUS`).

Os detalhes de cada linguagem estão na seção **Pormenores** do README de cada SDK.
