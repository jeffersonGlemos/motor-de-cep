package br.com.motordecep.exemplo;

import br.com.motordecep.CepMotor;
import br.com.motordecep.Endereco;
import br.com.motordecep.Modo;
import java.nio.file.Path;

/**
 * Exemplo de uso: o motor como singleton por holder estático.
 *
 * <p>Rodar: {@code mvn -q test-compile exec:exec} (o pom passa {@code -Dcep.lib} e {@code -Dcep.base}).
 *
 * <p>Por que o holder: a JVM inicializa {@code Holder} uma vez só, na primeira chamada a
 * {@link #motor()}, com a garantia de thread-safety da inicialização de classes (sem
 * {@code synchronized} nem {@code volatile}). Depois disso, {@code motor()} é só a leitura de um campo
 * estático final.
 *
 * <p>Com Spring, o equivalente é um {@code @Bean} (singleton é o escopo padrão):
 *
 * <pre>{@code
 * @Configuration
 * class CepConfig {
 *     @Bean(destroyMethod = "close")   // o Spring já infere close() de AutoCloseable; explícito por clareza
 *     CepMotor cepMotor(@Value("${cep.base}") Path base) {
 *         return CepMotor.abrir(base, Modo.MEMORIA);
 *     }
 * }
 * }</pre>
 *
 * <p>Não use escopo {@code prototype} nem {@code request}: abrir por requisição funciona (a biblioteca
 * devolve a mesma instância), mas paga a abertura e a contagem de referência a cada vez.
 */
public final class Exemplo {
    private Exemplo() {}

    private static final class Holder {
        static final CepMotor MOTOR =
                CepMotor.abrir(Path.of(System.getProperty("cep.base", "base.cep")), Modo.MEMORIA);
    }

    /** O motor do processo, aberto no primeiro uso. Fica aberto até o processo acabar. */
    public static CepMotor motor() {
        return Holder.MOTOR;
    }

    public static void main(String[] args) {
        CepMotor cep = motor();
        System.out.println("ABI " + CepMotor.versaoAbi() + ", " + cep.info());

        String[] consultas = args.length > 0 ? args : new String[] {"01310-100", "01310-200", "37805-555", "99999-999"};
        for (String c : consultas) {
            try {
                System.out.println(c + " -> " + cep.buscar(c).map(Exemplo::descrever).orElse("não existe"));
            } catch (IllegalArgumentException e) {
                System.out.println(c + " -> CEP inválido: " + e.getMessage());
            }
        }
    }

    private static String descrever(Endereco e) {
        return switch (e.tipo()) {
            case ENDERECO -> e.logradouro() + (e.complemento().isEmpty() ? "" : " (" + e.complemento() + ")")
                    + ", " + e.bairro() + ", " + e.cidade() + "/" + e.uf();
            case FAIXA -> "faixa de " + e.cidade() + "/" + e.uf();
        };
    }
}
