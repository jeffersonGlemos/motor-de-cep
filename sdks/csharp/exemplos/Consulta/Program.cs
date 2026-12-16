// Exemplo: dotnet run --project exemplos/Consulta -- <base.cep> [arquivo|memoria] <cep>...
// Ex.:     dotnet run --project exemplos/Consulta -- ../../cep-ffi/testes/amostra.cep memoria 01310-100 37805555 99999999
using System.Diagnostics;
using MotorDeCep;

if (args.Length < 2)
{
    Console.Error.WriteLine("uso: Consulta <base.cep> [arquivo|memoria] <cep>...");
    return 2;
}

string caminho = args[0];
var resto = args.Skip(1).ToList();
Modo modo = Modo.Memoria;
if (resto[0] is "arquivo" or "memoria")
{
    modo = resto[0] == "arquivo" ? Modo.Arquivo : Modo.Memoria;
    resto.RemoveAt(0);
}

Base.Caminho = caminho;
Base.Modo = modo;

var relogio = Stopwatch.StartNew();
var info = Base.Motor.Info; // primeiro uso: abre a base
Console.WriteLine($"Base {info.Caminho} ({info.Modo}): {info.Ceps:N0} CEPs, {info.Memoria:N0} bytes, aberta em {relogio.Elapsed.TotalMilliseconds:F1} ms");

int codigo = 0;
foreach (string cep in resto)
{
    try
    {
        relogio.Restart();
        Endereco? e = Base.Motor.Buscar(cep);
        double us = relogio.Elapsed.TotalMicroseconds;
        if (e is null)
            Console.WriteLine($"{cep}: inexistente ({us:F1} µs)");
        else if (e.Tipo == TipoEndereco.Faixa)
            Console.WriteLine($"{e.Cep}: faixa de {e.Cidade}/{e.Uf} ({us:F1} µs)");
        else
        {
            string complemento = e.Complemento.Length > 0 ? $" ({e.Complemento})" : "";
            Console.WriteLine($"{e.Cep}: {e.Logradouro}{complemento}, {e.Bairro}, {e.Cidade}/{e.Uf} ({us:F1} µs)");
        }
    }
    catch (ArgumentException ex)
    {
        Console.Error.WriteLine(ex.Message);
        codigo = 1;
    }
}
return codigo;

/// <summary>
/// O padrão de singleton recomendado: um <see cref="Lazy{T}"/> estático, aberto no primeiro uso
/// e compartilhado por todas as threads. Num app ASP.NET, prefira <c>services.AddCepMotor(...)</c>.
/// </summary>
static class Base
{
    public static string Caminho = "";
    public static Modo Modo = Modo.Memoria;

    private static readonly Lazy<CepMotor> _motor = new(() => CepMotor.Abrir(Caminho, Modo));

    public static CepMotor Motor => _motor.Value;
}
