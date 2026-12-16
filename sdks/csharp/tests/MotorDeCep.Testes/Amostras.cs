namespace MotorDeCep.Testes;

/// <summary>Caminhos das bases de amostra de cep-ffi/testes (7 CEPs fictícios).</summary>
internal static class Amostras
{
    private static string Pasta =>
        Environment.GetEnvironmentVariable("CEP_AMOSTRAS") is { Length: > 0 } pasta
            ? pasta
            : Path.Combine(AppContext.BaseDirectory, "amostras");

    public static string V1 => Path.Combine(Pasta, "amostra.cep");
    public static string V2 => Path.Combine(Pasta, "amostra-v2.cep");

    /// <summary>Pasta temporária própria do teste, apagada no Dispose.</summary>
    public sealed class PastaTemporaria : IDisposable
    {
        public string Caminho { get; } = Directory.CreateTempSubdirectory("motordecep-").FullName;

        public string Arquivo(string nome) => System.IO.Path.Combine(Caminho, nome);

        public void Dispose()
        {
            try { Directory.Delete(Caminho, recursive: true); } catch (IOException) { }
        }
    }
}
