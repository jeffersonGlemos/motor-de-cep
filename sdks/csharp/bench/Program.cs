// Benchmark do SDK de C# pelo roteiro comum (sdks/BENCH.md). Grava sdks/csharp/dados/bench.json.
//
//   cd sdks/csharp
//   CEP_BASE=/caminho/base.cep dotnet run -c Release --project bench
//
// CEP_CONSULTAS: arquivo com um CEP por linha (padrão cep-ffi/target/consultas.txt).
// CEP_RODADAS: só para conferir que roda; a medição que vale usa 15.
using System.Diagnostics;
using System.Globalization;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Text.Json.Nodes;
using MotorDeCep;

const string Comando = "sdks/csharp: CEP_BASE=<base.cep> dotnet run -c Release --project bench";

string raiz = Git("rev-parse", "--show-toplevel");
if (raiz.Length == 0)
    raiz = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "../../../../../.."));

string caminhoBase = Environment.GetEnvironmentVariable("CEP_BASE") is { Length: > 0 } b
    ? b
    : throw new InvalidOperationException("Defina CEP_BASE com o caminho da base nacional (.cep).");
string caminhoConsultas = Environment.GetEnvironmentVariable("CEP_CONSULTAS") is { Length: > 0 } c
    ? c
    : Path.Combine(raiz, "cep-ffi/target/consultas.txt");
int rodadasCfg = int.TryParse(Environment.GetEnvironmentVariable("CEP_RODADAS"), out int r) && r > 0 ? r : 15;

if (!File.Exists(caminhoConsultas))
{
    Console.Error.WriteLine($"Consultas não encontradas em {caminhoConsultas}: gere-as como manda sdks/BENCH.md.");
    return 1;
}

uint[] ceps = File.ReadLines(caminhoConsultas)
    .Where(l => l.Length > 0)
    .Select(l => uint.Parse(l, CultureInfo.InvariantCulture))
    .ToArray();
// As strings "00000-000" ficam prontas antes de medir.
string[] textos = ceps.Select(x => x.ToString("00000-000", CultureInfo.InvariantCulture)).ToArray();
int n = ceps.Length;

var medidas = new JsonObject();
void Por(string chave, double valor, string unidade)
{
    Console.WriteLine($"{chave,22}: {valor.ToString("F1", CultureInfo.InvariantCulture)} {unidade}");
    medidas[chave] = new JsonObject
    {
        ["valor"] = Math.Round(valor, 1, MidpointRounding.AwayFromZero),
        ["unidade"] = unidade,
    };
}

long soma = 0; // acumulador para o JIT não jogar o trabalho fora

// Uma passada de aquecimento sem medir e `rodadasCfg` passadas medidas: ns por consulta (mediana).
double Rodadas(Func<long> passada)
{
    soma += passada();
    var valores = new double[rodadasCfg];
    for (int i = 0; i < rodadasCfg; i++)
    {
        long t0 = Stopwatch.GetTimestamp();
        soma += passada();
        valores[i] = Stopwatch.GetElapsedTime(t0).TotalNanoseconds / n;
    }
    return Mediana(valores);
}

// carga_memoria: abrir(memória) sem outra instância viva; mediana de 5 (abre, mede, fecha).
var cargas = new double[5];
for (int i = 0; i < cargas.Length; i++)
{
    long t0 = Stopwatch.GetTimestamp();
    var m = CepMotor.Abrir(caminhoBase, Modo.Memoria);
    cargas[i] = Stopwatch.GetElapsedTime(t0).TotalMilliseconds;
    m.Dispose();
}

using var memoria = CepMotor.Abrir(caminhoBase, Modo.Memoria);
var arquivo = CepMotor.Abrir(caminhoBase, Modo.Arquivo);
InfoBase info = memoria.Info;

Por("vazia", Rodadas(() => Vazia(n)), "ns");
Por("numero_memoria", Rodadas(() => PorNumero(memoria, ceps)), "ns");
Por("numero_arquivo", Rodadas(() => PorNumero(arquivo, ceps)), "ns");
Por("texto_memoria", Rodadas(() => PorTexto(memoria, textos)), "ns");
Por("texto_arquivo", Rodadas(() => PorTexto(arquivo, textos)), "ns");
Por("carga_memoria", Mediana(cargas), "ms");

// reabrir: abrir da API pública com a mesma base já aberta no modo memória. A libcep devolve a
// mesma instância (uma referência a mais); o SDK não tem registro próprio, então cada Abrir é um
// CepMotor novo. Só o Abrir entra no tempo ("sem fechar"); o Dispose fica fora da medida.
var reaberturas = new double[1000];
for (int i = 0; i < reaberturas.Length; i++)
{
    long t0 = Stopwatch.GetTimestamp();
    var m = CepMotor.Abrir(caminhoBase, Modo.Memoria);
    reaberturas[i] = Stopwatch.GetElapsedTime(t0).TotalMicroseconds;
    soma += (long)m.PonteiroNativo;
    m.Dispose();
}
Por("reabrir", Mediana(reaberturas), "µs");

// abrir_fechar_arquivo: abrir(arquivo) + fechar sem outra referência viva no modo arquivo.
arquivo.Dispose();
var abrirFechar = new double[200];
for (int i = 0; i < abrirFechar.Length; i++)
{
    long t0 = Stopwatch.GetTimestamp();
    var m = CepMotor.Abrir(caminhoBase, Modo.Arquivo);
    m.Dispose();
    abrirFechar[i] = Stopwatch.GetElapsedTime(t0).TotalMicroseconds;
}
Por("abrir_fechar_arquivo", Mediana(abrirFechar), "µs");

Console.WriteLine($"(acumulador: {soma})");

string commit = Git("rev-parse", "--short", "HEAD");
string data = DateTime.Now.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
string maquina = Environment.GetEnvironmentVariable("CEP_MAQUINA") is { Length: > 0 } maq
    ? maq
    : "Apple M4 (Mac16,10), 16 GB, macOS 27.2.1";
foreach (var (_, v) in medidas)
{
    v!["conferido"] = true;
    v["origem"] = new JsonObject
    {
        ["commit"] = commit,
        ["comando"] = Comando,
        ["data"] = data,
        ["fonte"] = "medicao",
    };
}

var saida = new JsonObject
{
    ["sdk"] = "csharp",
    ["linguagem"] = RuntimeInformation.FrameworkDescription, // ".NET 11.0.1"
    ["ponte"] = "LibraryImport (P/Invoke gerado em compilação)",
    ["maquina"] = maquina,
    ["base"] = new JsonObject { ["ceps"] = info.Ceps, ["bytes"] = new FileInfo(caminhoBase).Length },
    ["metodo"] = "200 mil CEPs sorteados (cep-ffi/examples/consultas.rs), 15 rodadas, mediana; ver sdks/BENCH.md",
    ["rodadas"] = rodadasCfg,
    ["consultas"] = n,
    ["medidas"] = medidas,
};
string destino = Path.Combine(raiz, "sdks/csharp/dados/bench.json");
Directory.CreateDirectory(Path.GetDirectoryName(destino)!);
var opcoes = new JsonSerializerOptions
{
    WriteIndented = true,
    Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping, // "µs" legível
};
File.WriteAllText(destino, saida.ToJsonString(opcoes) + "\n");
Console.WriteLine(destino);
return 0;

// ---------------------------------------------------------------------------------------------

static double Mediana(double[] v)
{
    var copia = (double[])v.Clone();
    Array.Sort(copia);
    return copia[copia.Length / 2];
}

// vazia: cep_abi_versao() pela ponte LibraryImport, o custo puro da fronteira.
static long Vazia(int n)
{
    long s = 0;
    for (int i = 0; i < n; i++)
        s += Nativo.cep_abi_versao();
    return s;
}

[MethodImpl(MethodImplOptions.NoInlining)]
static long PorNumero(CepMotor motor, uint[] ceps)
{
    long s = 0;
    foreach (uint cep in ceps)
        s += motor.Buscar(cep)?.Cidade.Length ?? 0;
    return s;
}

[MethodImpl(MethodImplOptions.NoInlining)]
static long PorTexto(CepMotor motor, string[] textos)
{
    long s = 0;
    foreach (string cep in textos)
        s += motor.Buscar(cep)?.Cidade.Length ?? 0;
    return s;
}

static string Git(params string[] args)
{
    try
    {
        var psi = new ProcessStartInfo("git") { RedirectStandardOutput = true, RedirectStandardError = true };
        foreach (var a in args)
            psi.ArgumentList.Add(a);
        using var p = Process.Start(psi)!;
        string s = p.StandardOutput.ReadToEnd().Trim();
        p.WaitForExit();
        return p.ExitCode == 0 ? s : "";
    }
    catch (System.ComponentModel.Win32Exception)
    {
        return "";
    }
}
