using System.Buffers;
using System.Text;

namespace MotorDeCep;

/// <summary>Superfície do motor, para injeção de dependência e testes.</summary>
public interface ICepMotor
{
    /// <summary>Consulta um CEP em texto ("01310-100", "01310100", " 01.310-100 ").</summary>
    Endereco? Buscar(string cep);

    /// <summary>Consulta um CEP como inteiro de 8 dígitos (01310-100 é 1310100).</summary>
    Endereco? Buscar(uint cep);

    /// <summary>Metadados da base em uso.</summary>
    InfoBase Info { get; }

    /// <summary>Troca a base sem parar as consultas.</summary>
    void Recarregar(string? novoCaminho = null);
}

/// <summary>
/// Motor de CEP sobre a libcep. Seguro para várias threads: <see cref="Buscar(string)"/> não
/// trava nem aloca buffer (usa a pilha) e pode rodar junto com <see cref="Recarregar"/>.
/// </summary>
/// <remarks>
/// Abrir o mesmo arquivo no mesmo modo é idempotente: a libcep devolve a mesma instância nativa
/// (mesmo ponteiro, uma referência a mais), então o modo memória não carrega a base duas vezes.
/// Mesmo assim, mantenha um único <see cref="CepMotor"/> por processo (singleton).
/// </remarks>
public sealed class CepMotor : ICepMotor, IDisposable
{
    private readonly object _trava = new();
    private readonly Modo _modo;
    private CepHandle? _handle;          // null depois do Dispose
    private volatile string _caminho;

    private CepMotor(CepHandle handle, string caminho, Modo modo)
    {
        _handle = handle;
        _caminho = caminho;
        _modo = modo;
    }

    /// <summary>Abre a base <paramref name="caminho"/> no <paramref name="modo"/> pedido.</summary>
    /// <exception cref="CepException">Arquivo ausente, sem permissão, inválido ou ABI incompatível.</exception>
    /// <exception cref="DllNotFoundException">A libcep não foi encontrada (veja a variável CEP_LIB).</exception>
    public static CepMotor Abrir(string caminho, Modo modo = Modo.Memoria)
    {
        ArgumentException.ThrowIfNullOrEmpty(caminho);
        if (!Enum.IsDefined(modo))
            throw new ArgumentOutOfRangeException(nameof(modo), modo, "Modo desconhecido.");
        Nativo.GarantirVersao();
        string completo = Path.GetFullPath(caminho);
        return new CepMotor(AbrirHandle(completo, modo), completo, modo);
    }

    /// <summary>Caminho completo da base em uso.</summary>
    public string Caminho => _caminho;

    /// <summary>Modo pedido na abertura.</summary>
    public Modo Modo => _modo;

    private static CepHandle AbrirHandle(string caminho, Modo modo)
    {
        int codigo = Nativo.cep_abrir(caminho, (int)modo, out IntPtr ponteiro);
        if (codigo != Nativo.CEP_OK || ponteiro == IntPtr.Zero)
            throw CepException.DoCodigo(codigo, $"Não foi possível abrir a base '{caminho}'");
        return new CepHandle(ponteiro);
    }

    /// <inheritdoc/>
    /// <returns>O endereço, ou <c>null</c> se o CEP não existe na base.</returns>
    /// <exception cref="ArgumentException">O texto não é um CEP de 8 dígitos.</exception>
    public Endereco? Buscar(string cep)
    {
        ArgumentNullException.ThrowIfNull(cep);
        return Buscar(Normalizar(cep));
    }

    /// <inheritdoc/>
    /// <returns>O endereço, ou <c>null</c> se o CEP não existe na base.</returns>
    /// <exception cref="ArgumentOutOfRangeException">Fora de 0..99999999.</exception>
    public Endereco? Buscar(uint cep)
    {
        if (cep > 99_999_999)
            throw new ArgumentOutOfRangeException(nameof(cep), cep, "O CEP tem 8 dígitos (0 a 99999999).");
        CepHandle h = Adquirir();
        try
        {
            return BuscarNativo(h.DangerousGetHandle(), cep);
        }
        finally
        {
            h.DangerousRelease();
        }
    }

    /// <summary>Converte "01310-100" (ou "01310100", " 01.310-100 ") no inteiro 1310100.</summary>
    /// <exception cref="ArgumentException">O texto não é um CEP de 8 dígitos.</exception>
    public static unsafe uint Normalizar(string cep)
    {
        ArgumentNullException.ThrowIfNull(cep);
        Nativo.GarantirVersao();
        int maximo = Encoding.UTF8.GetMaxByteCount(cep.Length);
        byte[]? alugado = null;
        Span<byte> bytes = maximo <= 128 ? stackalloc byte[128] : (alugado = ArrayPool<byte>.Shared.Rent(maximo));
        try
        {
            int n = Encoding.UTF8.GetBytes(cep, bytes);
            uint valor = 0;
            int codigo;
            fixed (byte* p = bytes)
                codigo = Nativo.cep_normalizar(p, (nuint)n, &valor);
            if (codigo != Nativo.CEP_OK)
                throw new ArgumentException($"CEP inválido: \"{cep}\". Use 8 dígitos, como 01310-100.", nameof(cep));
            return valor;
        }
        finally
        {
            if (alugado is not null)
                ArrayPool<byte>.Shared.Return(alugado);
        }
    }

    private static unsafe Endereco? BuscarNativo(IntPtr motor, uint cep)
    {
        var r = new CepEnderecoNativo { Tamanho = (uint)sizeof(CepEnderecoNativo) };
        nuint usado = 0;
        int codigo;

        // CEP_BUFFER_RECOMENDADO sempre basta; fica na pilha, sem alocar por consulta.
        Span<byte> pilha = stackalloc byte[Nativo.CEP_BUFFER_RECOMENDADO];
        fixed (byte* p = pilha)
            codigo = Nativo.cep_buscar(motor, cep, &r, p, (nuint)pilha.Length, &usado);
        if (codigo != Nativo.CEP_BUFFER_PEQUENO)
            return Converter(codigo, cep, in r, pilha, usado);

        // Defesa para uma ABI futura com textos maiores: pede o tamanho que a libcep informou.
        byte[] alugado = ArrayPool<byte>.Shared.Rent(checked((int)usado));
        try
        {
            fixed (byte* p = alugado)
                codigo = Nativo.cep_buscar(motor, cep, &r, p, (nuint)alugado.Length, &usado);
            return Converter(codigo, cep, in r, alugado, usado);
        }
        finally
        {
            ArrayPool<byte>.Shared.Return(alugado);
        }
    }

    private static Endereco? Converter(int codigo, uint cep, in CepEnderecoNativo r, ReadOnlySpan<byte> buf, nuint usado)
    {
        if (codigo == Nativo.CEP_INEXISTENTE)
            return null;
        if (codigo != Nativo.CEP_OK)
            throw CepException.DoCodigo(codigo, $"Falha ao consultar o CEP {Endereco.Formatar(cep)}");

        buf = buf[..(int)usado];
        var tipo = r.Tipo switch
        {
            Nativo.CEP_TIPO_ENDERECO => TipoEndereco.Endereco,
            Nativo.CEP_TIPO_FAIXA => TipoEndereco.Faixa,
            _ => throw new CepException(CepErro.Interno, $"Tipo de resultado desconhecido: {r.Tipo}."),
        };
        return new Endereco(
            tipo,
            Endereco.Formatar(r.Cep),
            Texto(buf, r.Logradouro),
            Texto(buf, r.Complemento),
            Texto(buf, r.Bairro),
            Texto(buf, r.Cidade),
            Texto(buf, r.Uf));
    }

    private static string Texto(ReadOnlySpan<byte> buf, CepCampo campo) =>
        campo.Tamanho == 0 ? "" : Encoding.UTF8.GetString(buf.Slice((int)campo.Inicio, (int)campo.Tamanho));

    /// <inheritdoc/>
    public unsafe InfoBase Info
    {
        get
        {
            CepHandle h = Adquirir();
            try
            {
                var i = new CepInfoNativo { Tamanho = (uint)sizeof(CepInfoNativo) };
                int codigo = Nativo.cep_informacoes(h.DangerousGetHandle(), &i);
                if (codigo != Nativo.CEP_OK)
                    throw CepException.DoCodigo(codigo, "Falha ao ler as informações da base");
                return new InfoBase((Modo)i.Modo, i.Ceps, i.Memoria, _caminho);
            }
            finally
            {
                h.DangerousRelease();
            }
        }
    }

    /// <summary>
    /// Abre a base de novo (o mesmo caminho, já trocado por <c>rename</c>, ou
    /// <paramref name="novoCaminho"/>), troca o handle atomicamente e fecha o antigo.
    /// </summary>
    /// <remarks>
    /// Consultas em andamento seguram o handle antigo com <c>DangerousAddRef</c>; o
    /// <c>cep_fechar</c> dele só acontece quando a última termina. Se a abertura falhar, a base
    /// antiga continua em uso e a exceção sobe. Troque o arquivo por <c>rename</c>, nunca
    /// sobrescrevendo no lugar (no modo arquivo isso pode dar SIGBUS).
    /// </remarks>
    public void Recarregar(string? novoCaminho = null)
    {
        lock (_trava)
        {
            ObjectDisposedException.ThrowIf(_handle is null, this);
            string caminho = novoCaminho is null ? _caminho : Path.GetFullPath(novoCaminho);
            CepHandle novo = AbrirHandle(caminho, _modo);
            CepHandle? velho = Interlocked.Exchange(ref _handle, novo);
            _caminho = caminho;
            velho?.Dispose();
        }
    }

    /// <summary>Ponteiro nativo atual (diagnóstico e testes de instância única).</summary>
    internal IntPtr PonteiroNativo
    {
        get
        {
            CepHandle h = Adquirir();
            try { return h.DangerousGetHandle(); }
            finally { h.DangerousRelease(); }
        }
    }

    /// <summary>
    /// Pega o handle atual com uma referência a mais. Se <see cref="Recarregar"/> fechou o
    /// handle entre a leitura e o <c>DangerousAddRef</c>, tenta de novo com o novo.
    /// </summary>
    private CepHandle Adquirir()
    {
        while (true)
        {
            CepHandle h = Volatile.Read(ref _handle) ?? throw new ObjectDisposedException(nameof(CepMotor));
            bool ok = false;
            try
            {
                h.DangerousAddRef(ref ok);
            }
            catch (ObjectDisposedException)
            {
                // Foi trocado e fechado por Recarregar (ou descartado): decide abaixo.
            }
            if (ok)
                return h;
            if (ReferenceEquals(h, Volatile.Read(ref _handle)))
                throw new ObjectDisposedException(nameof(CepMotor));
        }
    }

    /// <summary>Solta a referência à instância nativa. Consultas em andamento terminam normalmente.</summary>
    public void Dispose()
    {
        lock (_trava)
        {
            Interlocked.Exchange(ref _handle, null)?.Dispose();
        }
    }
}
