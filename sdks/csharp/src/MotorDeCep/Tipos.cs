using System.Globalization;

namespace MotorDeCep;

/// <summary>Como a base é consultada.</summary>
public enum Modo
{
    /// <summary>Direto do arquivo mapeado (mmap): abre na hora; páginas compartilhadas entre processos.</summary>
    Arquivo = 0,

    /// <summary>Decodifica a base uma vez (~0,3 s, ~29 MB na base nacional) e consulta ~20x mais rápido.</summary>
    Memoria = 1,
}

/// <summary>Os dois tipos de resultado de um CEP que existe.</summary>
public enum TipoEndereco
{
    /// <summary>Endereço completo: logradouro, complemento, bairro, cidade e UF.</summary>
    Endereco = 1,

    /// <summary>CEP geral de localidade (faixa do município): só cidade e UF.</summary>
    Faixa = 2,
}

/// <summary>Resultado de <see cref="CepMotor.Buscar(string)"/>. Campos ausentes vêm como "" (nunca nulos).</summary>
/// <param name="Tipo">Endereço completo ou faixa de município.</param>
/// <param name="Cep">O CEP formatado, como "01310-100".</param>
/// <param name="Logradouro">Vazio no tipo faixa.</param>
/// <param name="Complemento">Ex.: "lado par". Vazio na maioria dos CEPs.</param>
/// <param name="Bairro">Vazio no tipo faixa.</param>
/// <param name="Cidade">Nome do município.</param>
/// <param name="Uf">Sigla com 2 letras.</param>
public sealed record Endereco(
    TipoEndereco Tipo,
    string Cep,
    string Logradouro,
    string Complemento,
    string Bairro,
    string Cidade,
    string Uf)
{
    /// <summary>O CEP como inteiro de 8 dígitos (01310-100 é 1310100).</summary>
    public uint Numero => uint.Parse(Cep.Replace("-", ""), CultureInfo.InvariantCulture);

    internal static string Formatar(uint cep) => cep.ToString("00000-000", CultureInfo.InvariantCulture);
}

/// <summary>Metadados da base aberta.</summary>
/// <param name="Modo">Modo da instância nativa.</param>
/// <param name="Ceps">CEPs na base, contando os CEPs gerais de localidade.</param>
/// <param name="Memoria">Modo memória: bytes das estruturas. Modo arquivo: tamanho do arquivo mapeado.</param>
/// <param name="Caminho">Caminho completo do arquivo .cep.</param>
public sealed record InfoBase(Modo Modo, ulong Ceps, ulong Memoria, string Caminho);

/// <summary>Códigos de erro da ABI (<c>CEP_ERRO_*</c>), mais <see cref="Versao"/> do próprio SDK.</summary>
public enum CepErro
{
    Arquivo = -1,
    Formato = -2,
    Argumento = -3,
    BufferPequeno = -4,
    Interno = -99,

    /// <summary>A libcep carregada tem outra versão maior da ABI.</summary>
    Versao = -1000,
}

/// <summary>Falha ao abrir ou consultar a base. A mensagem inclui a de <c>cep_ultimo_erro()</c>.</summary>
public sealed class CepException : Exception
{
    public CepErro Codigo { get; }

    public CepException(CepErro codigo, string mensagem) : base(mensagem) => Codigo = codigo;

    /// <summary>Monta a exceção a partir de um código da ABI, lendo já a mensagem nativa.</summary>
    internal static CepException DoCodigo(int codigo, string contexto)
    {
        string nativa = Nativo.UltimoErro();
        string texto = string.IsNullOrEmpty(nativa) ? contexto : $"{contexto}: {nativa}";
        return new CepException((CepErro)codigo, texto);
    }
}
