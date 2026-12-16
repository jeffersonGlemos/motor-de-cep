package br.com.motordecep;

import java.nio.charset.StandardCharsets;
import java.util.Objects;

/**
 * Resultado de uma consulta que encontrou o CEP.
 *
 * <p>No tipo {@link Tipo#FAIXA} (CEP geral de localidade) só {@code cidade} e {@code uf} vêm
 * preenchidos; os outros textos são vazios ({@code ""}), nunca {@code null}.
 *
 * @param tipo endereço completo ou faixa do município
 * @param cep o CEP consultado, formatado com 8 dígitos e hífen ("01310-100")
 * @param logradouro vazio no tipo faixa
 * @param complemento ex.: "lado par"; vazio na maioria dos CEPs
 * @param bairro vazio no tipo faixa
 * @param cidade nome do município
 * @param uf sigla com 2 letras
 */
public record Endereco(
        Tipo tipo, String cep, String logradouro, String complemento, String bairro, String cidade, String uf) {

    /** Os dois tipos de CEP que existem (o inexistente vira {@code Optional.empty()}). */
    public enum Tipo {
        /** Endereço completo: logradouro, complemento, bairro, cidade e UF. */
        ENDERECO,
        /** CEP geral de localidade (faixa do município): só cidade e UF. */
        FAIXA
    }

    public Endereco {
        Objects.requireNonNull(tipo, "tipo");
        Objects.requireNonNull(cep, "cep");
        Objects.requireNonNull(logradouro, "logradouro");
        Objects.requireNonNull(complemento, "complemento");
        Objects.requireNonNull(bairro, "bairro");
        Objects.requireNonNull(cidade, "cidade");
        Objects.requireNonNull(uf, "uf");
    }

    /** Formata o inteiro do motor (1310100) como "01310-100". */
    static String formatar(int cep) {
        // À mão, não com String.format: roda a cada consulta, e o format custava ~1/3 do tempo da
        // busca no modo memória. Dígitos ASCII sempre, qualquer que seja o Locale.
        if (cep < 0 || cep > 99_999_999) {
            throw new IllegalArgumentException("CEP fora de 0..99999999: " + cep);
        }
        byte[] b = new byte[9];
        for (int k = 8; k >= 0; k--) {
            if (k == 5) {
                b[k] = '-';
                continue;
            }
            b[k] = (byte) ('0' + cep % 10);
            cep /= 10;
        }
        return new String(b, StandardCharsets.US_ASCII);
    }
}
