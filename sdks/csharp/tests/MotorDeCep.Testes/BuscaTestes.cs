namespace MotorDeCep.Testes;

public class BuscaTestes
{
    public static TheoryData<Modo> Modos => new() { Modo.Arquivo, Modo.Memoria };

    [Theory]
    [MemberData(nameof(Modos))]
    public void Endereco_com_complemento(Modo modo)
    {
        using var motor = CepMotor.Abrir(Amostras.V1, modo);
        var e = motor.Buscar("01310-200");
        Assert.NotNull(e);
        Assert.Equal(TipoEndereco.Endereco, e.Tipo);
        Assert.Equal("01310-200", e.Cep);
        Assert.Equal(1310200u, e.Numero);
        Assert.Equal("AVENIDA PAULISTA", e.Logradouro);
        Assert.Equal("lado par", e.Complemento);
        Assert.Equal("BELA VISTA", e.Bairro);
        Assert.Equal("São Paulo", e.Cidade);
        Assert.Equal("SP", e.Uf);
    }

    [Theory]
    [MemberData(nameof(Modos))]
    public void Endereco_sem_complemento_e_utf8(Modo modo)
    {
        using var motor = CepMotor.Abrir(Amostras.V1, modo);

        var paulista = motor.Buscar(1310100u);
        Assert.NotNull(paulista);
        Assert.Equal("AVENIDA PAULISTA", paulista.Logradouro);
        Assert.Equal("", paulista.Complemento);

        var atlantica = motor.Buscar("22021001");
        Assert.NotNull(atlantica);
        Assert.Equal(TipoEndereco.Endereco, atlantica.Tipo);
        Assert.Equal("AVENIDA ATLÂNTICA", atlantica.Logradouro);
        Assert.Equal("Rio de Janeiro", atlantica.Cidade);
        Assert.Equal("RJ", atlantica.Uf);
    }

    [Theory]
    [MemberData(nameof(Modos))]
    public void Faixa_de_municipio(Modo modo)
    {
        using var motor = CepMotor.Abrir(Amostras.V1, modo);
        foreach (var cep in new[] { "37800-000", "37805-555" })
        {
            var e = motor.Buscar(cep);
            Assert.NotNull(e);
            Assert.Equal(TipoEndereco.Faixa, e.Tipo);
            Assert.Equal(cep, e.Cep);
            Assert.Equal("", e.Logradouro);
            Assert.Equal("", e.Bairro);
            Assert.Equal("Guaxupé", e.Cidade);
            Assert.Equal("MG", e.Uf);
        }
    }

    [Theory]
    [MemberData(nameof(Modos))]
    public void Inexistente_devolve_null(Modo modo)
    {
        using var motor = CepMotor.Abrir(Amostras.V1, modo);
        Assert.Null(motor.Buscar("99999-999"));
        Assert.Null(motor.Buscar(0u));
    }

    [Theory]
    [MemberData(nameof(Modos))]
    public void Info_da_base(Modo modo)
    {
        using var motor = CepMotor.Abrir(Amostras.V1, modo);
        var info = motor.Info;
        Assert.Equal(modo, info.Modo);
        Assert.Equal(7ul, info.Ceps);
        Assert.True(info.Memoria > 0);
        Assert.Equal(Path.GetFullPath(Amostras.V1), info.Caminho);
    }

    [Theory]
    [InlineData("")]
    [InlineData("abc")]
    [InlineData("0131010")]
    [InlineData("013101000")]
    [InlineData("01310-10x")]
    public void Cep_invalido_lanca_ArgumentException(string cep)
    {
        using var motor = CepMotor.Abrir(Amostras.V1);
        Assert.Throws<ArgumentException>(() => motor.Buscar(cep));
    }

    [Fact]
    public void Cep_inteiro_fora_da_faixa_lanca()
    {
        using var motor = CepMotor.Abrir(Amostras.V1);
        Assert.Throws<ArgumentOutOfRangeException>(() => motor.Buscar(100_000_000u));
        Assert.Throws<ArgumentNullException>(() => motor.Buscar((string)null!));
    }

    [Fact]
    public void Normalizar_aceita_separadores()
    {
        Assert.Equal(1310100u, CepMotor.Normalizar("01310-100"));
        Assert.Equal(1310100u, CepMotor.Normalizar("01310100"));
        Assert.Equal(1310100u, CepMotor.Normalizar(" 01.310-100 "));
    }

    [Fact]
    public void Arquivo_inexistente_lanca_CepException()
    {
        var erro = Assert.Throws<CepException>(() => CepMotor.Abrir("/nao/existe.cep", Modo.Arquivo));
        Assert.Equal(CepErro.Arquivo, erro.Codigo);
        Assert.Contains("/nao/existe.cep", erro.Message);
    }

    [Fact]
    public void Arquivo_que_nao_e_base_lanca_CepException()
    {
        using var tmp = new Amostras.PastaTemporaria();
        string ruim = tmp.Arquivo("ruim.cep");
        File.WriteAllText(ruim, "isto não é um arquivo .cep, só texto qualquer com mais de quarenta bytes");
        var erro = Assert.Throws<CepException>(() => CepMotor.Abrir(ruim, Modo.Memoria));
        Assert.Equal(CepErro.Formato, erro.Codigo);
    }

    [Fact]
    public void Depois_do_Dispose_lanca_ObjectDisposedException()
    {
        var motor = CepMotor.Abrir(Amostras.V1);
        motor.Dispose();
        motor.Dispose(); // idempotente
        Assert.Throws<ObjectDisposedException>(() => motor.Buscar("01310-100"));
        Assert.Throws<ObjectDisposedException>(() => motor.Recarregar());
    }
}
