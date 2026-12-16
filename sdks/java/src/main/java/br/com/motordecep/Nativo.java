package br.com.motordecep;

import static java.lang.foreign.MemoryLayout.PathElement.groupElement;
import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.StructLayout;
import java.lang.foreign.SymbolLookup;
import java.lang.invoke.MethodHandle;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.Optional;

/**
 * Ponte com a ABI em C ({@code cep-ffi/include/cep.h}): layouts das structs, MethodHandles das 7
 * funções e a conversão de resultados. Nada aqui guarda estado de motor; quem cuida do ciclo de vida
 * do handle é {@link CepMotor}.
 *
 * <p>Sobre {@code cep_ultimo_erro()}: a mensagem é por thread do sistema. Uma thread virtual só troca
 * de thread portadora em operações que bloqueiam, e entre a chamada que falhou e a leitura da
 * mensagem não há nenhuma; então a mensagem lida é a certa também com threads virtuais.
 */
final class Nativo {
    private Nativo() {}

    // ---- Constantes do cep.h -------------------------------------------------------------------

    static final int CEP_ABI_MAJOR = 1;
    static final int CEP_OK = 0;
    static final int CEP_INEXISTENTE = 1;
    static final int CEP_ERRO_ARGUMENTO = -3;
    static final int CEP_BUFFER_PEQUENO = -4;
    static final int CEP_TIPO_INEXISTENTE = 0;
    static final int CEP_TIPO_ENDERECO = 1;
    static final int CEP_TIPO_FAIXA = 2;
    static final int CEP_BUFFER_RECOMENDADO = 2048;

    // ---- Layouts ---------------------------------------------------------------------------------

    /** {@code struct cep_campo { uint32_t inicio; uint32_t tamanho; }}: 8 bytes, alinhamento 4. */
    static final StructLayout CAMPO = MemoryLayout.structLayout(
            JAVA_INT.withName("inicio"),
            JAVA_INT.withName("tamanho"));

    /**
     * {@code struct cep_endereco}: 3 campos de 4 bytes e 5 {@code cep_campo} (pares de u32). Tudo
     * alinhado em 4, sem preenchimento: 12 + 5 × 8 = 52 bytes.
     */
    static final StructLayout ENDERECO = MemoryLayout.structLayout(
            JAVA_INT.withName("tamanho"),
            JAVA_INT.withName("tipo"),
            JAVA_INT.withName("cep"),
            CAMPO.withName("logradouro"),
            CAMPO.withName("complemento"),
            CAMPO.withName("bairro"),
            CAMPO.withName("cidade"),
            CAMPO.withName("uf"));

    /** {@code struct cep_info}: u32, i32, u64, u64. Os u64 já caem em múltiplos de 8: 24 bytes. */
    static final StructLayout INFO = MemoryLayout.structLayout(
            JAVA_INT.withName("tamanho"),
            JAVA_INT.withName("modo"),
            JAVA_LONG.withName("ceps"),
            JAVA_LONG.withName("memoria"));

    // Deslocamentos calculados do layout (e conferidos nos testes contra os números do cabeçalho).
    private static final long END_TAMANHO = ENDERECO.byteOffset(groupElement("tamanho"));
    private static final long END_TIPO = ENDERECO.byteOffset(groupElement("tipo"));
    private static final long END_CEP = ENDERECO.byteOffset(groupElement("cep"));
    private static final long END_LOGRADOURO = ENDERECO.byteOffset(groupElement("logradouro"));
    private static final long END_COMPLEMENTO = ENDERECO.byteOffset(groupElement("complemento"));
    private static final long END_BAIRRO = ENDERECO.byteOffset(groupElement("bairro"));
    private static final long END_CIDADE = ENDERECO.byteOffset(groupElement("cidade"));
    private static final long END_UF = ENDERECO.byteOffset(groupElement("uf"));
    private static final long CAMPO_INICIO = CAMPO.byteOffset(groupElement("inicio"));
    private static final long CAMPO_TAMANHO = CAMPO.byteOffset(groupElement("tamanho"));
    private static final long INFO_TAMANHO = INFO.byteOffset(groupElement("tamanho"));
    private static final long INFO_MODO = INFO.byteOffset(groupElement("modo"));
    private static final long INFO_CEPS = INFO.byteOffset(groupElement("ceps"));
    private static final long INFO_MEMORIA = INFO.byteOffset(groupElement("memoria"));

    // ---- Funções -------------------------------------------------------------------------------
    // size_t é JAVA_LONG: o SDK só aceita plataformas de 64 bits (conferido abaixo).

    private static final MethodHandle ABI_VERSAO;
    private static final MethodHandle ABRIR;
    private static final MethodHandle FECHAR;
    private static final MethodHandle BUSCAR;
    private static final MethodHandle NORMALIZAR;
    private static final MethodHandle INFORMACOES;
    private static final MethodHandle ULTIMO_ERRO;

    /** Versão lida de {@code cep_abi_versao()}: {@code (maior << 16) | menor}. */
    static final int ABI_VERSAO_CARREGADA;

    static {
        if (ADDRESS.byteSize() != 8) {
            throw new UnsatisfiedLinkError("o SDK do motor de CEP só roda em JVM de 64 bits");
        }
        SymbolLookup lib = CarregadorNativo.carregar();
        Linker linker = Linker.nativeLinker();

        ABI_VERSAO = funcao(linker, lib, "cep_abi_versao", FunctionDescriptor.of(JAVA_INT));
        ABRIR = funcao(linker, lib, "cep_abrir", FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_INT, ADDRESS));
        FECHAR = funcao(linker, lib, "cep_fechar", FunctionDescriptor.ofVoid(ADDRESS));
        BUSCAR = funcao(linker, lib, "cep_buscar",
                FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_INT, ADDRESS, ADDRESS, JAVA_LONG, ADDRESS));
        NORMALIZAR = funcao(linker, lib, "cep_normalizar",
                FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_LONG, ADDRESS));
        INFORMACOES = funcao(linker, lib, "cep_informacoes", FunctionDescriptor.of(JAVA_INT, ADDRESS, ADDRESS));
        ULTIMO_ERRO = funcao(linker, lib, "cep_ultimo_erro", FunctionDescriptor.of(ADDRESS));

        int versao;
        try {
            versao = (int) ABI_VERSAO.invokeExact();
        } catch (Throwable t) {
            throw inesperado(t);
        }
        if ((versao >>> 16) != CEP_ABI_MAJOR) {
            throw new UnsatisfiedLinkError("a biblioteca do motor de CEP tem ABI " + (versao >>> 16) + "."
                    + (versao & 0xFFFF) + "; este SDK fala a ABI " + CEP_ABI_MAJOR + ".x");
        }
        ABI_VERSAO_CARREGADA = versao;
    }

    private static MethodHandle funcao(Linker linker, SymbolLookup lib, String nome, FunctionDescriptor d) {
        MemorySegment simbolo = lib.find(nome)
                .orElseThrow(() -> new UnsatisfiedLinkError("símbolo " + nome + " não está na biblioteca do motor"));
        return linker.downcallHandle(simbolo, d);
    }

    // ---- Área de trabalho por thread ---------------------------------------------------------------

    /**
     * Memória nativa reaproveitada pelas consultas de uma thread: a struct de resultado, o buffer de
     * textos ({@code CEP_BUFFER_RECOMENDADO} bytes), o {@code usado} e o texto do CEP. Vem de
     * {@link Arena#ofAuto()}: o coletor libera quando a thread (e o seu ThreadLocal) some. Com threads
     * virtuais cada uma tem a sua área de ~2,2 KB, liberada do mesmo jeito.
     */
    private static final class Area {
        static final int TEXTO = 64;

        final MemorySegment endereco;
        final MemorySegment buffer;
        final MemorySegment usado;
        final MemorySegment texto;
        final MemorySegment inteiro;
        final MemorySegment info;

        Area() {
            Arena arena = Arena.ofAuto();
            endereco = arena.allocate(ENDERECO);
            buffer = arena.allocate(CEP_BUFFER_RECOMENDADO);
            usado = arena.allocate(JAVA_LONG);
            texto = arena.allocate(TEXTO);
            inteiro = arena.allocate(JAVA_INT);
            info = arena.allocate(INFO);
        }
    }

    private static final ThreadLocal<Area> AREA = ThreadLocal.withInitial(Area::new);

    // ---- Chamadas --------------------------------------------------------------------------------

    /** {@code cep_abi_versao()} chamada de verdade (não a versão guardada): o custo puro da ponte, no benchmark. */
    static int abiVersao() {
        try {
            return (int) ABI_VERSAO.invokeExact();
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    /** {@code cep_abrir}: devolve o handle (mesmo ponteiro para a mesma base e modo). */
    static MemorySegment abrir(Path caminho, Modo modo) {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment texto = arena.allocateFrom(caminho.toAbsolutePath().toString()); // UTF-8 com \0
            MemorySegment saida = arena.allocate(ADDRESS);
            int rc = (int) ABRIR.invokeExact(texto, modo.codigo(), saida);
            if (rc != CEP_OK) {
                throw new CepException(rc, ultimoErro());
            }
            // Segmento de tamanho zero e escopo global: só carrega o endereço, vale depois do arena.
            return saida.get(ADDRESS, 0);
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    /** {@code cep_fechar}: solta uma referência. */
    static void fechar(MemorySegment handle) {
        try {
            FECHAR.invokeExact(handle);
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    /**
     * {@code cep_normalizar}: "01310-100" → 1310100.
     *
     * @throws IllegalArgumentException se o texto não é um CEP de 8 dígitos
     */
    static int normalizar(String cep) {
        byte[] bytes = cep.getBytes(StandardCharsets.UTF_8);
        Area area = AREA.get();
        try {
            int rc;
            if (bytes.length <= Area.TEXTO) {
                MemorySegment.copy(bytes, 0, area.texto, JAVA_BYTE, 0, bytes.length);
                rc = (int) NORMALIZAR.invokeExact(area.texto, (long) bytes.length, area.inteiro);
            } else {
                // Raro (muitos espaços em volta); a biblioteca decide se é CEP.
                try (Arena arena = Arena.ofConfined()) {
                    MemorySegment texto = arena.allocate(bytes.length);
                    MemorySegment.copy(bytes, 0, texto, JAVA_BYTE, 0, bytes.length);
                    rc = (int) NORMALIZAR.invokeExact(texto, (long) bytes.length, area.inteiro);
                }
            }
            if (rc != CEP_OK) {
                throw new IllegalArgumentException(ultimoErro());
            }
            return area.inteiro.get(JAVA_INT, 0);
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    /**
     * {@code cep_buscar} com o buffer da thread; se ele não bastar ({@code CEP_BUFFER_PEQUENO}),
     * repete com um buffer do tamanho que a biblioteca pediu em {@code *usado}.
     */
    static Optional<Endereco> buscar(MemorySegment handle, int cep) {
        Area area = AREA.get();
        return buscar(handle, cep, area, area.buffer);
    }

    /** Igual a {@link #buscar(MemorySegment, int)}, com um buffer de {@code capacidade} bytes (testes). */
    static Optional<Endereco> buscar(MemorySegment handle, int cep, long capacidade) {
        try (Arena arena = Arena.ofConfined()) {
            return buscar(handle, cep, AREA.get(), arena.allocate(Math.max(1, capacidade)));
        }
    }

    private static Optional<Endereco> buscar(MemorySegment handle, int cep, Area area, MemorySegment buffer) {
        try {
            int rc = chamarBuscar(handle, cep, area, buffer);
            if (rc == CEP_BUFFER_PEQUENO) {
                long necessario = area.usado.get(JAVA_LONG, 0);
                try (Arena arena = Arena.ofConfined()) {
                    MemorySegment maior = arena.allocate(Math.max(1, necessario));
                    rc = chamarBuscar(handle, cep, area, maior);
                    // Lê os textos antes de o arena liberar o buffer.
                    return resultado(rc, cep, area.endereco, maior);
                }
            }
            return resultado(rc, cep, area.endereco, buffer);
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    private static int chamarBuscar(MemorySegment handle, int cep, Area area, MemorySegment buffer)
            throws Throwable {
        // A struct cresce em versões futuras; `tamanho` diz à biblioteca qual versão temos.
        area.endereco.set(JAVA_INT, END_TAMANHO, (int) ENDERECO.byteSize());
        area.usado.set(JAVA_LONG, 0, 0L);
        return (int) BUSCAR.invokeExact(handle, cep, area.endereco, buffer, buffer.byteSize(), area.usado);
    }

    private static Optional<Endereco> resultado(int rc, int cep, MemorySegment r, MemorySegment buf) {
        if (rc == CEP_INEXISTENTE) {
            return Optional.empty();
        }
        if (rc == CEP_ERRO_ARGUMENTO) {
            throw new IllegalArgumentException(ultimoErro());
        }
        if (rc != CEP_OK) {
            throw new CepException(rc, ultimoErro());
        }
        int tipo = r.get(JAVA_INT, END_TIPO);
        Endereco.Tipo t = switch (tipo) {
            case CEP_TIPO_ENDERECO -> Endereco.Tipo.ENDERECO;
            case CEP_TIPO_FAIXA -> Endereco.Tipo.FAIXA;
            case CEP_TIPO_INEXISTENTE -> null;
            default -> throw new CepException(rc, "tipo desconhecido no resultado: " + tipo);
        };
        if (t == null) {
            return Optional.empty();
        }
        return Optional.of(new Endereco(
                t,
                Endereco.formatar(r.get(JAVA_INT, END_CEP)),
                texto(r, END_LOGRADOURO, buf),
                texto(r, END_COMPLEMENTO, buf),
                texto(r, END_BAIRRO, buf),
                texto(r, END_CIDADE, buf),
                texto(r, END_UF, buf)));
    }

    /** Lê um {@code cep_campo}: bytes UTF-8 em {@code buf[inicio .. inicio+tamanho]}, sem {@code \0}. */
    private static String texto(MemorySegment r, long campo, MemorySegment buf) {
        int tamanho = r.get(JAVA_INT, campo + CAMPO_TAMANHO);
        if (tamanho == 0) {
            return "";
        }
        long inicio = Integer.toUnsignedLong(r.get(JAVA_INT, campo + CAMPO_INICIO));
        byte[] bytes = new byte[tamanho];
        // copy confere os limites: um (inicio, tamanho) fora do buffer vira exceção, não leitura solta.
        MemorySegment.copy(buf, JAVA_BYTE, inicio, bytes, 0, tamanho);
        return new String(bytes, StandardCharsets.UTF_8);
    }

    /** {@code cep_informacoes}. */
    static Info informacoes(MemorySegment handle) {
        MemorySegment i = AREA.get().info;
        try {
            i.set(JAVA_INT, INFO_TAMANHO, (int) INFO.byteSize());
            int rc = (int) INFORMACOES.invokeExact(handle, i);
            if (rc != CEP_OK) {
                throw new CepException(rc, ultimoErro());
            }
            return new Info(Modo.deCodigo(i.get(JAVA_INT, INFO_MODO)), i.get(JAVA_LONG, INFO_CEPS),
                    i.get(JAVA_LONG, INFO_MEMORIA));
        } catch (RuntimeException | Error e) {
            throw e;
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    /** {@code cep_ultimo_erro()}, copiado para uma String (o ponteiro só vale até a próxima chamada). */
    static String ultimoErro() {
        try {
            MemorySegment p = (MemorySegment) ULTIMO_ERRO.invokeExact();
            if (p.equals(MemorySegment.NULL)) {
                return "";
            }
            // O ponteiro volta com tamanho zero; reinterpret deixa ler até o \0.
            return p.reinterpret(Long.MAX_VALUE).getString(0);
        } catch (Throwable t) {
            throw inesperado(t);
        }
    }

    private static RuntimeException inesperado(Throwable t) {
        if (t instanceof RuntimeException r) {
            return r;
        }
        if (t instanceof Error e) {
            throw e;
        }
        return new IllegalStateException("falha inesperada ao chamar a biblioteca do motor de CEP", t);
    }
}
