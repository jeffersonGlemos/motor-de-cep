using System.Reflection;
using System.Runtime.InteropServices;

namespace MotorDeCep;

// Espelhos das structs de cep-ffi/include/cep.h. Todas são blittable (só inteiros), então
// passam por ponteiro sem cópia nem marshalling.

/// <summary><c>cep_campo</c>: fatia <c>[Inicio, Inicio + Tamanho)</c> do buffer, em UTF-8, sem <c>\0</c>.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct CepCampo
{
    public uint Inicio;
    public uint Tamanho;
}

/// <summary><c>cep_endereco</c> (52 bytes).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct CepEnderecoNativo
{
    public uint Tamanho;   // entrada: sizeof(cep_endereco)
    public int Tipo;       // CEP_TIPO_*
    public uint Cep;
    public CepCampo Logradouro;
    public CepCampo Complemento;
    public CepCampo Bairro;
    public CepCampo Cidade;
    public CepCampo Uf;
}

/// <summary><c>cep_info</c> (24 bytes).</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct CepInfoNativo
{
    public uint Tamanho;   // entrada: sizeof(cep_info)
    public int Modo;
    public ulong Ceps;
    public ulong Memoria;
}

/// <summary>
/// P/Invoke da libcep com <see cref="LibraryImportAttribute"/> (os stubs são gerados na
/// compilação, sem marshalling em tempo de execução).
/// </summary>
internal static unsafe partial class Nativo
{
    /// <summary>Nome lógico: o .NET procura <c>libcep.dylib</c>, <c>libcep.so</c> ou <c>cep.dll</c>.</summary>
    internal const string Biblioteca = "cep";

    /// <summary>Variável de ambiente com o caminho completo da biblioteca nativa (opcional).</summary>
    internal const string VariavelCaminho = "CEP_LIB";

    internal const uint CEP_ABI_MAJOR = 1;

    internal const int CEP_OK = 0;
    internal const int CEP_INEXISTENTE = 1;
    internal const int CEP_ERRO_ARQUIVO = -1;
    internal const int CEP_ERRO_FORMATO = -2;
    internal const int CEP_ERRO_ARGUMENTO = -3;
    internal const int CEP_BUFFER_PEQUENO = -4;
    internal const int CEP_ERRO_INTERNO = -99;

    internal const int CEP_TIPO_INEXISTENTE = 0;
    internal const int CEP_TIPO_ENDERECO = 1;
    internal const int CEP_TIPO_FAIXA = 2;

    internal const int CEP_BUFFER_RECOMENDADO = 2048;

    // Construtor estático explícito: roda antes da primeira chamada a qualquer método desta
    // classe, portanto antes de o runtime resolver a biblioteca nativa.
    static Nativo()
    {
        NativeLibrary.SetDllImportResolver(typeof(Nativo).Assembly, Resolver);
    }

    /// <summary>
    /// <c>CEP_LIB</c> definida: carrega exatamente aquele arquivo. Senão devolve zero e o .NET
    /// segue a busca padrão (pasta do app e <c>runtimes/&lt;rid&gt;/native/</c> do pacote NuGet).
    /// </summary>
    private static IntPtr Resolver(string nome, Assembly assembly, DllImportSearchPath? busca)
    {
        if (nome != Biblioteca)
            return IntPtr.Zero;
        string? caminho = Environment.GetEnvironmentVariable(VariavelCaminho);
        return string.IsNullOrWhiteSpace(caminho) ? IntPtr.Zero : NativeLibrary.Load(caminho);
    }

    private static int _versaoConferida;

    /// <summary>Confere uma vez por processo que a versão maior da ABI é a que este SDK conhece.</summary>
    internal static void GarantirVersao()
    {
        if (Volatile.Read(ref _versaoConferida) == 1)
            return;
        uint versao = cep_abi_versao();
        uint maior = versao >> 16, menor = versao & 0xFFFF;
        if (maior != CEP_ABI_MAJOR)
            throw new CepException(CepErro.Versao,
                $"A libcep carregada tem ABI {maior}.{menor}; este SDK precisa da {CEP_ABI_MAJOR}.x.");
        Volatile.Write(ref _versaoConferida, 1);
    }

    /// <summary>Mensagem de <c>cep_ultimo_erro()</c>; chame logo depois do código de erro, na mesma thread.</summary>
    internal static string UltimoErro() => Marshal.PtrToStringUTF8(cep_ultimo_erro()) ?? "";

    [LibraryImport(Biblioteca)]
    internal static partial uint cep_abi_versao();

    [LibraryImport(Biblioteca, StringMarshalling = StringMarshalling.Utf8)]
    internal static partial int cep_abrir(string caminho, int modo, out IntPtr saida);

    [LibraryImport(Biblioteca)]
    internal static partial void cep_fechar(IntPtr m);

    [LibraryImport(Biblioteca)]
    internal static partial int cep_buscar(IntPtr m, uint cep, CepEnderecoNativo* r, byte* buf, nuint cap, nuint* usado);

    [LibraryImport(Biblioteca)]
    internal static partial int cep_normalizar(byte* texto, nuint tamanho, uint* cep);

    [LibraryImport(Biblioteca)]
    internal static partial int cep_informacoes(IntPtr m, CepInfoNativo* i);

    [LibraryImport(Biblioteca)]
    internal static partial IntPtr cep_ultimo_erro();
}

/// <summary>
/// Handle de um <c>cep_motor *</c>. Cada instância corresponde a uma abertura bem-sucedida e
/// faz exatamente um <c>cep_fechar</c>. O <see cref="SafeHandle"/> conta referências: se o
/// handle for descartado enquanto uma consulta o segura (<c>DangerousAddRef</c>), o
/// <c>cep_fechar</c> só acontece quando essa consulta termina.
/// </summary>
internal sealed class CepHandle : SafeHandle
{
    public CepHandle(IntPtr ponteiro) : base(IntPtr.Zero, ownsHandle: true) => SetHandle(ponteiro);

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        Nativo.cep_fechar(handle);
        return true;
    }
}
