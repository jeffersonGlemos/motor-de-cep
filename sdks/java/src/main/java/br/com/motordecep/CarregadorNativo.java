package br.com.motordecep;

import java.io.IOException;
import java.io.InputStream;
import java.lang.foreign.Arena;
import java.lang.foreign.SymbolLookup;
import java.nio.file.FileAlreadyExistsException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HexFormat;
import java.util.Locale;

/**
 * Acha e carrega a biblioteca nativa ({@code libcep.dylib}, {@code libcep.so} ou {@code cep.dll}).
 *
 * <p>Ordem de busca:
 *
 * <ol>
 *   <li>propriedade de sistema {@code cep.lib} (caminho do arquivo);
 *   <li>variável de ambiente {@code CEP_LIB};
 *   <li>dentro do JAR, em {@code /native/<so>-<arq>/<nome>} (ex.: {@code native/darwin-aarch64/libcep.dylib}),
 *       extraída para uma pasta temporária estável;
 *   <li>o carregador do sistema ({@code dlopen("libcep.dylib")}, {@code LD_LIBRARY_PATH}, {@code PATH}...).
 * </ol>
 */
final class CarregadorNativo {
    private CarregadorNativo() {}

    static SymbolLookup carregar() {
        String nome = System.mapLibraryName("cep");

        String explicito = System.getProperty("cep.lib");
        String origem = "propriedade cep.lib";
        if (explicito == null || explicito.isBlank()) {
            explicito = System.getenv("CEP_LIB");
            origem = "variável CEP_LIB";
        }
        if (explicito != null && !explicito.isBlank()) {
            return abrir(Path.of(explicito), origem);
        }

        String recurso = "/native/" + plataforma() + "/" + nome;
        Path extraido = extrair(recurso, nome);
        if (extraido != null) {
            return abrir(extraido, "recurso " + recurso + " do JAR");
        }

        try {
            // Arena.global(): a biblioteca fica carregada até o processo acabar (as MethodHandles
            // estáticas dependem dela).
            return SymbolLookup.libraryLookup(nome, Arena.global());
        } catch (IllegalArgumentException e) {
            UnsatisfiedLinkError erro = new UnsatisfiedLinkError(
                    "não achei a biblioteca do motor de CEP (" + nome + "). Informe o caminho com "
                            + "-Dcep.lib=/caminho/" + nome + " ou a variável CEP_LIB, ou empacote-a em "
                            + recurso.substring(1) + " dentro do JAR.");
            erro.initCause(e);
            throw erro;
        }
    }

    private static SymbolLookup abrir(Path caminho, String origem) {
        try {
            return SymbolLookup.libraryLookup(caminho.toAbsolutePath(), Arena.global());
        } catch (IllegalArgumentException e) {
            UnsatisfiedLinkError erro =
                    new UnsatisfiedLinkError("não consegui carregar " + caminho + " (" + origem + ")");
            erro.initCause(e);
            throw erro;
        }
    }

    /** "darwin-aarch64", "linux-x86_64", "windows-x86_64"... */
    static String plataforma() {
        String so = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        if (so.contains("mac") || so.contains("darwin")) {
            so = "darwin";
        } else if (so.contains("win")) {
            so = "windows";
        } else if (so.contains("linux")) {
            so = "linux";
        } else {
            so = so.replaceAll("[^a-z0-9]", "");
        }
        String arq = System.getProperty("os.arch", "").toLowerCase(Locale.ROOT);
        arq = switch (arq) {
            case "amd64", "x86_64", "x86-64" -> "x86_64";
            case "aarch64", "arm64" -> "aarch64";
            default -> arq;
        };
        return so + "-" + arq;
    }

    /**
     * Copia o nativo de dentro do JAR para {@code <tmp>/motor-de-cep/<sha256>/<nome>}.
     *
     * <p>O caminho depende só do conteúdo: dois class loaders (ou dois deploys do mesmo JAR) acabam
     * carregando o MESMO arquivo, e o sistema carrega a biblioteca uma vez só. Isso mantém o registro
     * global do motor (uma instância por base e modo no processo) valendo para todos.
     *
     * @return o caminho extraído, ou {@code null} se o JAR não traz o nativo desta plataforma
     */
    private static Path extrair(String recurso, String nome) {
        byte[] bytes;
        try (InputStream in = CarregadorNativo.class.getResourceAsStream(recurso)) {
            if (in == null) {
                return null;
            }
            bytes = in.readAllBytes();
        } catch (IOException e) {
            throw new UncheckedIOExceptionComContexto("lendo " + recurso + " do JAR", e);
        }

        try {
            String hash = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes), 0, 8);
            Path pasta = Path.of(System.getProperty("java.io.tmpdir"), "motor-de-cep", hash);
            Path destino = pasta.resolve(nome);
            if (Files.isRegularFile(destino) && Files.size(destino) == bytes.length) {
                return destino;
            }
            Files.createDirectories(pasta);
            // Escreve ao lado e renomeia: outro processo (ou class loader) pode estar extraindo ao
            // mesmo tempo, e ninguém deve carregar um arquivo pela metade.
            Path temporario = Files.createTempFile(pasta, nome, ".parcial");
            Files.write(temporario, bytes);
            try {
                Files.move(temporario, destino, StandardCopyOption.ATOMIC_MOVE);
            } catch (FileAlreadyExistsException jaExiste) {
                Files.deleteIfExists(temporario); // outro chegou antes, com o mesmo conteúdo
            }
            return destino;
        } catch (IOException e) {
            throw new UncheckedIOExceptionComContexto("extraindo " + recurso + " para a pasta temporária", e);
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException("SHA-256 indisponível", e); // toda JVM tem
        }
    }

    /** {@link java.io.UncheckedIOException} com uma mensagem que diz o que estava sendo feito. */
    private static final class UncheckedIOExceptionComContexto extends java.io.UncheckedIOException {
        private static final long serialVersionUID = 1L;

        UncheckedIOExceptionComContexto(String contexto, IOException causa) {
            super(contexto + ": " + causa.getMessage(), causa);
        }
    }
}
