namespace MotorDeCep.Testes;

public class RecarregarEParaleloTestes
{
    private const string V1 = "AVENIDA PAULISTA";
    private const string V2 = "AVENIDA PAULISTA (V2)";

    /// <summary>Troca o arquivo como manda o contrato: escreve em .tmp e renomeia por cima.</summary>
    private static void TrocarPorRename(string origem, string destino)
    {
        string tmp = destino + ".tmp";
        File.Copy(origem, tmp, overwrite: true);
        File.Move(tmp, destino, overwrite: true); // rename(2)
    }

    [Theory]
    [InlineData(Modo.Arquivo)]
    [InlineData(Modo.Memoria)]
    public void Recarregar_depois_de_rename_usa_a_base_nova(Modo modo)
    {
        using var tmp = new Amostras.PastaTemporaria();
        string base_ = tmp.Arquivo("base.cep");
        File.Copy(Amostras.V1, base_);

        using var motor = CepMotor.Abrir(base_, modo);
        IntPtr antes = motor.PonteiroNativo;
        Assert.Equal(V1, motor.Buscar("01310-100")?.Logradouro);

        // Outro dono do handle antigo (mesmo ponteiro) continua vendo a base antiga.
        using var antigo = CepMotor.Abrir(base_, modo);
        Assert.Equal(antes, antigo.PonteiroNativo);

        TrocarPorRename(Amostras.V2, base_);
        motor.Recarregar();

        Assert.NotEqual(antes, motor.PonteiroNativo);
        Assert.Equal(V2, motor.Buscar("01310-100")?.Logradouro);
        Assert.Equal(V1, antigo.Buscar("01310-100")?.Logradouro);
    }

    [Fact]
    public void Recarregar_com_outro_caminho()
    {
        using var motor = CepMotor.Abrir(Amostras.V1, Modo.Memoria);
        motor.Recarregar(Amostras.V2);
        Assert.Equal(Path.GetFullPath(Amostras.V2), motor.Caminho);
        Assert.Equal(V2, motor.Buscar("01310-100")?.Logradouro);
    }

    [Fact]
    public void Recarregar_que_falha_mantem_a_base_antiga()
    {
        using var motor = CepMotor.Abrir(Amostras.V1, Modo.Memoria);
        Assert.Throws<CepException>(() => motor.Recarregar("/nao/existe.cep"));
        Assert.Equal(V1, motor.Buscar("01310-100")?.Logradouro);
        Assert.Equal(Path.GetFullPath(Amostras.V1), motor.Caminho);
    }

    [Theory]
    [InlineData(Modo.Arquivo)]
    [InlineData(Modo.Memoria)]
    public void Consultas_em_paralelo(Modo modo)
    {
        using var motor = CepMotor.Abrir(Amostras.V1, modo);
        int erros = 0;
        Parallel.For(0, 20_000, i =>
        {
            var e = (i % 3) switch
            {
                0 => motor.Buscar("01310-200"),
                1 => motor.Buscar(37805555u),
                _ => motor.Buscar("99999999"),
            };
            bool certo = (i % 3) switch
            {
                0 => e is { Tipo: TipoEndereco.Endereco, Complemento: "lado par", Cidade: "São Paulo" },
                1 => e is { Tipo: TipoEndereco.Faixa, Cidade: "Guaxupé", Uf: "MG" },
                _ => e is null,
            };
            if (!certo)
                Interlocked.Increment(ref erros);
        });
        Assert.Equal(0, erros);
    }

    [Theory]
    [InlineData(Modo.Arquivo)]
    [InlineData(Modo.Memoria)]
    public async Task Consultas_em_paralelo_durante_recarregar(Modo modo)
    {
        using var tmp = new Amostras.PastaTemporaria();
        string base_ = tmp.Arquivo("base.cep");
        File.Copy(Amostras.V1, base_);
        using var motor = CepMotor.Abrir(base_, modo);

        using var parar = new CancellationTokenSource();
        int erros = 0, consultas = 0;

        var leitores = Task.Run(() => Parallel.For(0, Environment.ProcessorCount, _ =>
        {
            while (!parar.IsCancellationRequested)
            {
                string? logradouro = motor.Buscar("01310-100")?.Logradouro;
                if (logradouro is not (V1 or V2))
                    Interlocked.Increment(ref erros);
                Interlocked.Increment(ref consultas);
            }
        }));

        // Troca a base várias vezes enquanto as consultas rodam.
        for (int i = 0; i < 20; i++)
        {
            TrocarPorRename(i % 2 == 0 ? Amostras.V2 : Amostras.V1, base_);
            motor.Recarregar();
            Thread.Sleep(5);
        }
        parar.Cancel();
        await leitores;

        Assert.Equal(0, erros);
        Assert.True(consultas > 0);
        // 20 trocas: a última foi i = 19 (V1).
        Assert.Equal(V1, motor.Buscar("01310-100")?.Logradouro);
    }
}
