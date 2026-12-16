package br.com.motordecep;

/**
 * Erro devolvido pela biblioteca nativa (abrir a base, ler metadados, erro interno).
 *
 * <p>CEP mal formado não cai aqui: vira {@link IllegalArgumentException}.
 */
public class CepException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    /** Não foi possível abrir ou mapear o arquivo (não existe, sem permissão...). */
    public static final int ERRO_ARQUIVO = -1;
    /** O arquivo não é uma base {@code .cep} válida, é de outra versão ou está corrompido. */
    public static final int ERRO_FORMATO = -2;
    /** Argumento inválido (não deveria acontecer pelo SDK). */
    public static final int ERRO_ARGUMENTO = -3;
    /** Buffer pequeno (o SDK trata sozinho; só aparece se a biblioteca se contradisser). */
    public static final int BUFFER_PEQUENO = -4;
    /** Pânico capturado dentro da biblioteca. */
    public static final int ERRO_INTERNO = -99;

    private final int codigo;

    public CepException(int codigo, String mensagem) {
        super(mensagem + " (código " + codigo + ")");
        this.codigo = codigo;
    }

    /** Código de erro do {@code cep.h} ({@code CEP_ERRO_*}). */
    public int codigo() {
        return codigo;
    }
}
