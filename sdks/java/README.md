# Motor de CEP para Java

> [!WARNING]
> **Versão alfa, em testes.** Ainda não é indicado para uso em produção: a API pode mudar entre versões. Os pacotes serão publicados no Maven Central, o repositório padrão da linguagem, numa próxima etapa; por enquanto, compile a partir deste repositório.

SDK fino sobre a ABI em C do motor ([`cep-ffi/include/cep.h`](../../cep-ffi/include/cep.h)), chamado pela API FFM (`java.lang.foreign`). Sem JNI, sem dependências em tempo de execução.

**Versão mínima: Java 22** (a FFM é estável a partir dele; o `pom.xml` compila com `release 22`).

**Estado:** compila e passa nos testes (`mvn test`: 46 testes, 0 falhas) com OpenJDK 27.0.1.1 gerando bytecode `release 22`, Maven 3.10.3, macOS arm64 (Apple M4). Ainda não rodou numa JVM 22 de verdade nem em Linux/Windows.

## Uso

```java
try (CepMotor cep = CepMotor.abrir(Path.of("base.cep"), Modo.MEMORIA)) {
    Optional<Endereco> e = cep.buscar("01310-100");   // vazio se o CEP não existe
    e.ifPresent(x -> System.out.println(x.logradouro() + ", " + x.cidade() + "/" + x.uf()));
}
```

| Método | O que faz |
| :-- | :-- |
| `CepMotor.abrir(Path, Modo)` | abre a base; a mesma base no mesmo modo dá o mesmo handle nativo (idempotente) |
| `buscar(String)` | `Optional<Endereco>`; `Endereco.tipo()` é `ENDERECO` ou `FAIXA` (CEP geral do município: só cidade e UF, os outros textos vêm `""`); CEP mal formado lança `IllegalArgumentException` |
| `buscar(int)` | o mesmo com o CEP já em número (`1310100` é "01310-100"), sem normalizar texto; fora de 0..99.999.999 lança `IllegalArgumentException` |
| `recarregar(Path)` / `recarregar()` | abre a base nova, troca atomicamente e solta a antiga quando a última consulta com ela terminar |
| `info()` | modo, nº de CEPs e memória |
| `close()` | solta a referência; um `Cleaner` solta sozinho se o objeto for coletado sem `close()` |

Erros da biblioteca (arquivo que não abre, base corrompida) viram `CepException` com `codigo()` (`ERRO_ARQUIVO`, `ERRO_FORMATO`...).

**Modo:** na JVM use `Modo.MEMORIA` (cerca de 3 vezes mais rápido que o modo arquivo no Java, ~29 MB, carga de ~0,5 s uma vez). `Modo.ARQUIVO` abre em menos de 1 ms, sem carregar a base, e serve para ferramentas de linha de comando.

## Singleton

Abra uma vez por processo. Holder estático ([`Exemplo.java`](src/test/java/br/com/motordecep/exemplo/Exemplo.java)):

```java
private static final class Holder {
    static final CepMotor MOTOR = CepMotor.abrir(Path.of("base.cep"), Modo.MEMORIA);
}
public static CepMotor motor() { return Holder.MOTOR; }
```

Com Spring, um `@Bean` (singleton é o padrão; o `close()` é chamado no desligamento):

```java
@Bean(destroyMethod = "close")
CepMotor cepMotor(@Value("${cep.base}") Path base) { return CepMotor.abrir(base, Modo.MEMORIA); }
```

## Recarregar a base

Gere a base nova em `base.cep.tmp`, **renomeie** para `base.cep` e chame `recarregar()`. Nunca sobrescreva no lugar: um arquivo mapeado sobrescrito pode derrubar o processo com `SIGBUS`. As consultas em andamento terminam com a base antiga (cada consulta segura um uso da instância; a antiga só é fechada quando o último uso sai).

## A biblioteca nativa

Procurada nesta ordem:

1. propriedade `-Dcep.lib=/caminho/libcep.dylib`;
2. variável de ambiente `CEP_LIB`;
3. dentro do JAR, em `native/<so>-<arq>/` (`darwin-aarch64/libcep.dylib`, `linux-x86_64/libcep.so`, `windows-x86_64/cep.dll`...). É extraída para `<tmp>/motor-de-cep/<sha256>/`, um caminho que só depende do conteúdo: dois class loaders carregam o mesmo arquivo e continuam vendo a mesma instância da base;
4. o carregador do sistema (`DYLD_LIBRARY_PATH`, `LD_LIBRARY_PATH`, `PATH`).

As pastas de `src/main/resources/native/` já existem, vazias. Para um JAR com o nativo dentro, copie `cep-ffi/target/release/libcep.dylib` para `src/main/resources/native/darwin-aarch64/` antes do `mvn package` (os binários ficam fora do git). Nada é publicado.

Ao carregar, o SDK confere `cep_abi_versao()`: recusa (`UnsatisfiedLinkError`) maior diferente de 1. Só roda em JVM de 64 bits.

### `--enable-native-access`

A FFM avisa no primeiro uso de uma operação restrita. Para calar o aviso (e se preparar para quando virar erro):

- classpath: `java --enable-native-access=ALL-UNNAMED ...`
- module path: `java --enable-native-access=br.com.motordecep ...` (o JAR declara `Automatic-Module-Name: br.com.motordecep`)
- JAR executável: `Enable-Native-Access: ALL-UNNAMED` no manifesto do JAR principal.

O `pom.xml` já passa a flag nos testes (surefire) e no exemplo.

## Testes e exemplo

Precisam da biblioteca compilada (`cd cep-ffi && cargo build --release`) e usam as bases de amostra de `cep-ffi/testes` (7 CEPs fictícios).

```sh
mvn test                          # 3 tipos nos 2 modos, texto e número, CEP inválido, instância única, recarregar, threads
mvn -q test-compile exec:exec     # roda o Exemplo
```

Os caminhos vêm de `cep.ffi.dir` no `pom.xml` (`../../cep-ffi`); troque com `-Dcep.lib=...`.

## Benchmark

> **Aviso:** todos os números foram medidos num **Mac mini M4** (Apple Silicon, arm64). As medições em **x86-64** (x64/amd64, servidores Intel e AMD) ainda estão por vir.

<img src="imagens/infografico-resumo.png" alt="SDK Java em números" width="100%">

<img src="imagens/infografico-tempo.png" alt="Tempo de uma consulta no SDK Java contra Rust direto e PostgreSQL" width="100%">

<img src="imagens/infografico-fronteira.png" alt="Quanto a ponte do Java soma a cada consulta" width="100%">

| Medida | Java | C pela ABI (referência) |
| :-- | --: | --: |
| Chamada vazia (`cep_abi_versao`) | 2,3 ns | 0,8 ns |
| Consulta por número, memória | 529 ns | 188 ns |
| Consulta por texto, memória | 540 ns | 214 ns |
| Consulta por número, arquivo | 1.690 ns | 1.315 ns |
| Consulta por texto, arquivo | 1.817 ns | 1.428 ns |
| Carga do modo memória | 479 ms | 427 ms |
| Abrir de novo (mesma instância) | 13,6 µs | 8,0 µs |
| Abrir + fechar, modo arquivo | 592 µs | 576 µs |
| Rust direto, memória / arquivo | — | 69,9 ns / 1.336 ns |

Java 27.0.1.1 (OpenJDK 64-Bit Server VM), FFM (java.lang.foreign). 200.000 CEPs sorteados da base nacional, média por consulta, mediana de 15 rodadas, 2026-12-15, commit `87d58a2`. Roteiro comum: [`sdks/BENCH.md`](../BENCH.md). Números brutos: [`dados/bench.json`](dados/bench.json). Para medir de novo:

```sh
CEP_BASE=/caminho/base.cep mvn -q -Pbench test-compile exec:exec     # só este SDK
CEP_BASE=/caminho/base.cep ../bench.sh   # referência, os 4 SDKs e as imagens, um de cada vez
```

A carga de consultas sai de `cep-ffi/examples/consultas.rs` e não vai para o repositório. A máquina não estava parada durante a medição (outros programas abertos, load average perto de 3,6); os números variam alguns por cento entre execuções.

## Detalhes da ponte

- Layouts espelham o `cep.h`: `cep_campo` 8 bytes, `cep_endereco` 52 (alinhamento 4), `cep_info` 24 (alinhamento 8). Um teste confere tamanhos e deslocamentos.
- Cada thread reaproveita uma área nativa de ~2,2 KB (`ThreadLocal`, `Arena.ofAuto()`), com o buffer de `CEP_BUFFER_RECOMENDADO` bytes: a consulta não aloca memória nativa. Se a biblioteca responder `CEP_BUFFER_PEQUENO`, o SDK repete com o tamanho que ela pediu.
- `tamanho` das structs é preenchido a cada chamada, como pede a ABI.
- Funciona com threads virtuais (testado). A mensagem de `cep_ultimo_erro()` é lida logo depois da chamada que falhou, sem nenhum ponto de bloqueio no meio, então não troca de thread portadora.

## E Java 17 ou 21?

A FFM só é estável no 22; no 21 ela é *preview* (exige `--enable-preview` e a API mudou entre versões), então não serve para uma biblioteca. O caminho para 17/21 seria **JNA** sobre a mesma ABI: o mapeamento é direto (interfaces `Library`, `Structure` para as 3 structs, `Memory` para o buffer) e daria para manter uma API Java idêntica, trocando só a classe `Nativo`. O contra é desempenho e peso: o JNA chama por reflexão e copia as `Structure` a cada chamada (alguns microssegundos por consulta, o que apaga boa parte da vantagem do modo memória) e adiciona uma dependência de ~2 MB com nativos próprios. Seria um segundo módulo (`motor-de-cep-jna`) com os mesmos testes; só vale se aparecer demanda real em 17/21, e a cada ano esse público diminui (o 25 é LTS desde setembro de 2025).

## Pormenores

Coisas que encontramos ao construir e medir este SDK e que não aparecem só lendo a API:

- **Versão mínima: Java 22**, a primeira com a FFM estável. Compilado e testado com o OpenJDK 27 gerando bytecode `release 22`; ainda não rodou numa JVM 22 de verdade, nem em Linux ou Windows.
- **Avisos de acesso nativo.** Em execução, use `--enable-native-access=ALL-UNNAMED` (ou o nome do módulo). Na compilação, o pom usa `-Xlint:all,-restricted`: os avisos de "restricted method" são o uso normal da FFM.
- **Threads virtuais e `cep_ultimo_erro`.** A mensagem de erro da ABI é guardada por thread do sistema. Com threads virtuais isso funciona porque o SDK lê a mensagem logo depois da chamada que falhou, sem ponto de bloqueio no meio (a thread virtual não troca de thread portadora ali). Há teste com 1.000 threads virtuais.
- **Nativo dentro do JAR.** A biblioteca é extraída para `tmp/motor-de-cep/<sha256>/`, um caminho que só depende do conteúdo. Assim, dois class loaders carregam o mesmo arquivo e o registro do motor continua garantindo uma instância por processo.
- **`String.format` custava caro.** Formatar o CEP com `String.format` em cada consulta somava cerca de 190 ns; o texto agora é montado à mão.
- **A chamada vazia custa ~2 ns**, perto do ~1 ns de C: o JIT transforma a chamada FFM numa chamada quase direta. `Linker.Option.critical` não foi usado.
- **`buscar(int)`** existe ao lado de `buscar(String)` e pula a normalização.
