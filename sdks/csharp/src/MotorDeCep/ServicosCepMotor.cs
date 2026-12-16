using MotorDeCep;

namespace Microsoft.Extensions.DependencyInjection;

/// <summary>Registro do motor de CEP no contêiner de injeção de dependência.</summary>
public static class ServicosCepMotor
{
    /// <summary>
    /// Registra um único <see cref="CepMotor"/> (singleton, aberto no primeiro uso) como
    /// <see cref="CepMotor"/> e como <see cref="ICepMotor"/>. O contêiner o descarta ao final.
    /// </summary>
    public static IServiceCollection AddCepMotor(this IServiceCollection services, string caminho, Modo modo = Modo.Memoria)
    {
        ArgumentNullException.ThrowIfNull(services);
        ArgumentException.ThrowIfNullOrEmpty(caminho);
        services.AddSingleton<CepMotor>(_ => CepMotor.Abrir(caminho, modo));
        services.AddSingleton<ICepMotor>(sp => sp.GetRequiredService<CepMotor>());
        return services;
    }
}
