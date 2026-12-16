# MotorDeCep: SDK de C#/.NET

> [!WARNING]
> **Versão alfa, em testes.** Ainda não é indicado para uso em produção: a API pode mudar entre versões. Os pacotes serão publicados no NuGet, o repositório padrão da linguagem, numa próxima etapa; por enquanto, compile a partir deste repositório.

SDK fino sobre a ABI em C do motor de CEP ([`cep-ffi`](../../cep-ffi/README.md)). A biblioteca mira `net8.0` (e também `net9.0` quando o SDK instalado for 9+); testes, exemplo e bench rodam em `net11.0`. P/Invoke com `[LibraryImport]` (gerado na compilação), structs blittable e buffer na pilha: a consulta não aloca nada além das strings do resultado.

> **Estado:** compila e passa nos 33 testes (xUnit) com o .NET SDK 11.0.101 em macOS arm64, contra a `libcep.dylib` do build local. Benchmark pronto (veja [Benchmark](#benchmark)); outras plataformas e o `.nupkg` ainda não foram conferidos ([O que falta](#o-que-falta)).

## Uso

```csharp
using MotorDeCep;

using var motor = CepMotor.Abrir("/dados/base.cep", Modo.Memoria);   // ou Modo.Arquivo

Endereco? e = motor.Buscar("01310-100");   // também "01310100", " 01.310-100 " ou 1310100u
if (e is null)
    Console.WriteLine("CEP inexistente");
else if (e.Tipo == TipoEndereco.Faixa)          // CEP geral de localidade: só cidade e UF
    Console.WriteLine($"{e.Cidade}/{e.Uf}");
else
    Console.WriteLine($"{e.Logradouro}, {e.Bairro}, {e.Cidade}/{e.Uf}");
```

- `Endereco` é um `record`: `Tipo` (`Endereco` ou `Faixa`), `Cep` ("01310-100"), `Logradouro`, `Complemento`, `Bairro`, `Cidade`, `Uf`. Campos ausentes vêm como `""`.
- `null` só para CEP inexistente. Texto que não é CEP lança `ArgumentException`; inteiro acima de 99999999, `ArgumentOutOfRangeException`.
- Arquivo ausente, inválido ou de outra versão: `CepException` com `Codigo` (`CepErro.Arquivo`, `Formato`...) e a mensagem de `cep_ultimo_erro()`.
- `motor.Info`: modo, nº de CEPs, bytes em memória (ou do arquivo mapeado) e caminho.
- Na primeira chamada o SDK confere `cep_abi_versao()` e recusa uma libcep com ABI maior diferente de 1.

### Onde fica a libcep

O nome lógico é `cep` (`libcep.dylib`, `libcep.so`, `cep.dll`). Ordem de busca:

1. `CEP_LIB=/caminho/completo/libcep.dylib`, se definida (`NativeLibrary.SetDllImportResolver`);
2. a busca padrão do .NET: pasta do app e `runtimes/<rid>/native/` do pacote NuGet.

## Singleton

Abrir o mesmo arquivo no mesmo modo é idempotente: a libcep devolve **o mesmo ponteiro** (uma referência a mais), então o modo memória não carrega a base duas vezes. Mesmo assim, guarde um único `CepMotor` por processo:

```csharp
static readonly Lazy<CepMotor> Motor = new(() => CepMotor.Abrir("/dados/base.cep", Modo.Memoria));
// Motor.Value.Buscar("01310-100")
```

Com injeção de dependência (ASP.NET Core e afins):

```csharp
builder.Services.AddCepMotor("/dados/base.cep", Modo.Memoria);   // AddSingleton de CepMotor e ICepMotor

app.MapGet("/cep/{cep}", (string cep, ICepMotor motor) =>
    motor.Buscar(cep) is { } e ? Results.Ok(e) : Results.NotFound());
```

`CepMotor` é seguro para várias threads: `Buscar` não trava e pode rodar junto com `Recarregar`.

## Recarregar a base

Gere a base nova ao lado e troque por **rename** (nunca sobrescreva no lugar: no modo arquivo isso pode derrubar o processo com `SIGBUS`):

```sh
# gere a base nova em /dados/base.cep.tmp (mesmo sistema de arquivos) e depois:
mv /dados/base.cep.tmp /dados/base.cep
```

```csharp
motor.Recarregar();                    // reabre o mesmo caminho (agora outro arquivo)
motor.Recarregar("/dados/outra.cep");  // ou outro caminho
```

`Recarregar` abre o arquivo novo, troca o `SafeHandle` com `Interlocked.Exchange` e descarta o antigo. Cada consulta segura o handle com `DangerousAddRef`, então o `cep_fechar` do antigo só acontece quando a última consulta em andamento termina. Se a abertura falhar, a base antiga continua em uso e a exceção sobe.

## Estrutura e como rodar

| Caminho | O que é |
| :-- | :-- |
| `src/MotorDeCep/` | a biblioteca (`Nativo.cs`: P/Invoke e structs; `CepMotor.cs`: API; `ServicosCepMotor.cs`: `AddCepMotor`) |
| `tests/MotorDeCep.Testes/` | xUnit: 3 tipos nos 2 modos, CEP inválido, erros, instância única (mesmo ponteiro), `Lazy`, DI, recarregar com rename, `Parallel.For` com e sem recarga |
| `exemplos/Consulta/` | console que abre a base e consulta CEPs, com o tempo de cada um |
| `bench/` | benchmark do roteiro comum ([`sdks/BENCH.md`](../BENCH.md)); grava `dados/bench.json` |

Pré-requisitos: .NET SDK 11 (a biblioteca em si roda em .NET 8+; para outro runtime, troque o `TargetFramework` de testes, exemplo e bench) e a libcep compilada (`cd cep-ffi && cargo build --release`). Os projetos de teste e exemplo copiam `cep-ffi/target/release/libcep.*` e as bases de amostra (`cep-ffi/testes/amostra*.cep`, 7 CEPs fictícios) para a pasta de saída.

```sh
cd sdks/csharp
dotnet test
dotnet run --project exemplos/Consulta -- ../../cep-ffi/testes/amostra.cep memoria 01310-100 37805-555 99999999
dotnet pack src/MotorDeCep -c Release   # gera o .nupkg em src/MotorDeCep/bin/Release (não publica)
```

### Pacote NuGet

O `.csproj` já empacota `src/MotorDeCep/runtimes/<rid>/native/*` (`osx-arm64`, `linux-x64`, `linux-arm64`, `win-x64`): o CI copia cada binário para lá antes do `dotnet pack`. Sem essa pasta, num Mac, ele empacota o `libcep.dylib` do build local como `osx-arm64`. O arquivo `.cep` **não** vai no pacote (direitos dos Correios, ver [dados e direitos](../../docs/dados-e-direitos.md)): a aplicação recebe o caminho.

## Benchmark

> **Aviso:** todos os números foram medidos num **Mac mini M4** (Apple Silicon, arm64). As medições em **x86-64** (x64/amd64, servidores Intel e AMD) ainda estão por vir.

<img src="imagens/infografico-resumo.png" alt="SDK C# em números" width="100%">

<img src="imagens/infografico-tempo.png" alt="Tempo de uma consulta no SDK C# contra Rust direto e PostgreSQL" width="100%">

<img src="imagens/infografico-fronteira.png" alt="Quanto a ponte do C# soma a cada consulta" width="100%">

| Medida | C# | C pela ABI (referência) |
| :-- | --: | --: |
| Chamada vazia (`cep_abi_versao`) | 0,9 ns | 0,8 ns |
| Consulta por número, memória | 549 ns | 188 ns |
| Consulta por texto, memória | 706 ns | 214 ns |
| Consulta por número, arquivo | 1.784 ns | 1.315 ns |
| Consulta por texto, arquivo | 1.981 ns | 1.428 ns |
| Carga do modo memória | 476 ms | 427 ms |
| Abrir de novo (mesma instância) | 8,0 µs | 8,0 µs |
| Abrir + fechar, modo arquivo | 584 µs | 576 µs |
| Rust direto, memória / arquivo | — | 69,9 ns / 1.336 ns |

.NET 11.0.1, LibraryImport (P/Invoke gerado em compilação). 200.000 CEPs sorteados da base nacional, média por consulta, mediana de 15 rodadas, 2026-12-15, commit `87d58a2`. Roteiro comum: [`sdks/BENCH.md`](../BENCH.md). Números brutos: [`dados/bench.json`](dados/bench.json). Para medir de novo:

```sh
CEP_BASE=/caminho/base.cep dotnet run -c Release --project bench     # só este SDK
CEP_BASE=/caminho/base.cep ../bench.sh   # referência, os 4 SDKs e as imagens, um de cada vez
```

A carga de consultas sai de `cep-ffi/examples/consultas.rs` e não vai para o repositório. A máquina não estava parada durante a medição (outros programas abertos, load average perto de 3,6); os números variam alguns por cento entre execuções.

## O que falta

- Medir a alocação por consulta (esperado: só as 5 strings e o `record`).
- Binários das outras plataformas no CI e conferir o `.nupkg` num projeto limpo.

## Pormenores

Coisas que encontramos ao construir e medir este SDK e que não aparecem só lendo a API:

- **Alvos.** A biblioteca é `net8.0` (e também `net9.0` quando o SDK instalado é 9 ou mais novo). Testes, exemplo e bench são `net11.0` porque foi o runtime usado nos testes (.NET 11, instalado pelo Homebrew). Nada foi testado ainda num runtime 8 ou 9 de verdade, nem em Linux ou Windows.
- **`Abrir` não guarda cache próprio.** Cada `CepMotor.Abrir` cria um objeto .NET novo, mas o handle nativo é o mesmo (o registro do motor devolve a mesma instância e soma uma referência). O singleton da aplicação fica com `Lazy<CepMotor>` ou `AddCepMotor` (DI).
- **`Recarregar` sem quebrar consultas em andamento.** Cada consulta segura o `SafeHandle` com `DangerousAddRef`; a troca é um `Interlocked.Exchange`; o `cep_fechar` do handle antigo só acontece quando a última consulta que o usava solta a referência. Se a base nova não abrir, a antiga continua.
- **`File.Copy` no macOS preserva a data de modificação.** A chave do registro é caminho, inode, tamanho e data. Se você copiar por cima e o sistema reaproveitar o inode com o mesmo tamanho, a chave pode coincidir com a de uma instância antiga ainda aberta. Não dá erro (o conteúdo é o mesmo), mas para trocar a base use sempre arquivo novo + `rename`.
- **`InternalsVisibleTo` para o bench.** A medida `vazia` chama `cep_abi_versao()` pela mesma ponte `LibraryImport`, que é interna; o resto do bench usa só a API pública.
