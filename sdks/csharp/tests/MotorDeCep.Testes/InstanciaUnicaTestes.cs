using Microsoft.Extensions.DependencyInjection;

namespace MotorDeCep.Testes;

public class InstanciaUnicaTestes
{
    // O padrão recomendado: um campo estático preguiçoso, aberto no primeiro uso.
    private static readonly Lazy<CepMotor> Singleton = new(() => CepMotor.Abrir(Amostras.V1, Modo.Memoria));

    [Theory]
    [InlineData(Modo.Arquivo)]
    [InlineData(Modo.Memoria)]
    public void Abrir_duas_vezes_da_o_mesmo_ponteiro_nativo(Modo modo)
    {
        using var a = CepMotor.Abrir(Amostras.V1, modo);
        using var b = CepMotor.Abrir(Amostras.V1, modo);
        Assert.NotEqual(IntPtr.Zero, a.PonteiroNativo);
        Assert.Equal(a.PonteiroNativo, b.PonteiroNativo);

        // Fechar um não invalida o outro: cada abertura é uma referência na libcep.
        b.Dispose();
        Assert.NotNull(a.Buscar("01310-100"));
    }

    [Fact]
    public void Modos_diferentes_sao_instancias_diferentes()
    {
        using var arquivo = CepMotor.Abrir(Amostras.V1, Modo.Arquivo);
        using var memoria = CepMotor.Abrir(Amostras.V1, Modo.Memoria);
        Assert.NotEqual(arquivo.PonteiroNativo, memoria.PonteiroNativo);
    }

    [Fact]
    public void Lazy_estatico_devolve_sempre_o_mesmo_objeto()
    {
        CepMotor[] vistos = new CepMotor[64];
        Parallel.For(0, vistos.Length, i => vistos[i] = Singleton.Value);
        Assert.All(vistos, m => Assert.Same(Singleton.Value, m));

        using var outro = CepMotor.Abrir(Amostras.V1, Modo.Memoria);
        Assert.Equal(Singleton.Value.PonteiroNativo, outro.PonteiroNativo);
    }

    [Fact]
    public void AddCepMotor_registra_um_singleton()
    {
        var services = new ServiceCollection();
        services.AddCepMotor(Amostras.V1, Modo.Arquivo);
        using var provedor = services.BuildServiceProvider();

        var motor = provedor.GetRequiredService<CepMotor>();
        Assert.Same(motor, provedor.GetRequiredService<ICepMotor>());
        Assert.Same(motor, provedor.GetRequiredService<CepMotor>());
        Assert.Equal("AVENIDA PAULISTA", provedor.GetRequiredService<ICepMotor>().Buscar("01310-100")?.Logradouro);
    }
}
