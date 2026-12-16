package br.com.motordecep;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import br.com.motordecep.exemplo.Exemplo;
import java.io.IOException;
import java.lang.foreign.MemoryLayout;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import java.util.concurrent.atomic.AtomicBoolean;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * Testes contra as bases de amostra de {@code cep-ffi/testes} (7 CEPs fictícios). O pom.xml passa
 * {@code -Dcep.lib} e {@code -Dcep.amostras}; para rodar fora do Maven, passe os dois.
 */
class CepMotorTest {
    private static final Path AMOSTRAS = Path.of(System.getProperty("cep.amostras", "../../cep-ffi/testes"));
    private static final Path AMOSTRA = AMOSTRAS.resolve("amostra.cep");
    private static final Path AMOSTRA_V2 = AMOSTRAS.resolve("amostra-v2.cep");

    // ---- Layouts conferidos contra o cep.h -------------------------------------------------------

    @Test
    void layoutsBatemComOCabecalho() {
        assertEquals(8, Nativo.CAMPO.byteSize());
        assertEquals(52, Nativo.ENDERECO.byteSize());
        assertEquals(4, Nativo.ENDERECO.byteAlignment());
        assertEquals(24, Nativo.INFO.byteSize());
        assertEquals(8, Nativo.INFO.byteAlignment());
        assertEquals(12, Nativo.ENDERECO.byteOffset(MemoryLayout.PathElement.groupElement("logradouro")));
        assertEquals(44, Nativo.ENDERECO.byteOffset(MemoryLayout.PathElement.groupElement("uf")));
        assertEquals(8, Nativo.INFO.byteOffset(MemoryLayout.PathElement.groupElement("ceps")));
        assertEquals(16, Nativo.INFO.byteOffset(MemoryLayout.PathElement.groupElement("memoria")));
    }

    @Test
    void abiMaior1() {
        assertTrue(CepMotor.versaoAbi().startsWith("1."), CepMotor.versaoAbi());
    }

    // ---- Os 3 tipos de resultado nos 2 modos -------------------------------------------------------

    @ParameterizedTest
    @EnumSource(Modo.class)
    void enderecoCompleto(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            Endereco e = cep.buscar("01310-100").orElseThrow();
            assertEquals(new Endereco(Endereco.Tipo.ENDERECO, "01310-100", "AVENIDA PAULISTA", "",
                    "BELA VISTA", "São Paulo", "SP"), e);
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void enderecoComComplemento(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            Endereco e = cep.buscar("01310200").orElseThrow();
            assertEquals(Endereco.Tipo.ENDERECO, e.tipo());
            assertEquals("01310-200", e.cep());
            assertEquals("AVENIDA PAULISTA", e.logradouro());
            assertEquals("lado par", e.complemento());
            assertEquals("BELA VISTA", e.bairro());
            assertEquals("São Paulo", e.cidade());
            assertEquals("SP", e.uf());
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void textoComAcento(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            Endereco e = cep.buscar("22021-001").orElseThrow();
            assertEquals("AVENIDA ATLÂNTICA", e.logradouro());
            assertEquals("Rio de Janeiro", e.cidade());
            assertEquals("RJ", e.uf());
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void faixaDoMunicipio(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            for (String c : List.of("37800-000", "37805-555")) {
                Endereco e = cep.buscar(c).orElseThrow();
                assertEquals(Endereco.Tipo.FAIXA, e.tipo(), c);
                assertEquals(c, e.cep());
                assertEquals("", e.logradouro());
                assertEquals("", e.bairro());
                assertEquals("Guaxupé", e.cidade());
                assertEquals("MG", e.uf());
            }
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void inexistente(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            assertEquals(Optional.empty(), cep.buscar("99999-999"));
            assertEquals(Optional.empty(), cep.buscar("00000000"));
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void info(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            Info i = cep.info();
            assertEquals(modo, i.modo());
            assertEquals(7, i.ceps());
            assertTrue(i.memoria() > 0);
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void bufferPequenoRepeteComOTamanhoCerto(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            Endereco esperado = cep.buscar("01310-200").orElseThrow();
            assertEquals(esperado, cep.buscar("01310-200", 4).orElseThrow());
            assertEquals(esperado, cep.buscar("01310-200", 1).orElseThrow());
            assertEquals(Optional.empty(), cep.buscar("99999999", 1));
        }
    }

    // ---- CEP inválido ------------------------------------------------------------------------------

    @ParameterizedTest
    @ValueSource(strings = {"", "1310-100", "01310x100", "013101000", "abc", "01310-10O"})
    void cepInvalidoLancaIllegalArgument(String texto) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.ARQUIVO)) {
            IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> cep.buscar(texto));
            assertTrue(!e.getMessage().isEmpty());
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void buscarPorNumeroIgualAoTexto(Modo modo) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo)) {
            for (String texto : new String[] {"01310-100", "01310-200", "37805-555", "99999-999"}) {
                int numero = Integer.parseInt(texto.replace("-", ""));
                assertEquals(cep.buscar(texto), cep.buscar(numero), texto);
            }
            assertEquals(Optional.empty(), cep.buscar(0));
        }
    }

    @ParameterizedTest
    @ValueSource(ints = {-1, 100_000_000, Integer.MAX_VALUE, Integer.MIN_VALUE})
    void numeroForaDaFaixaLancaIllegalArgument(int numero) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.ARQUIVO)) {
            assertThrows(IllegalArgumentException.class, () -> cep.buscar(numero));
        }
    }

    @Test
    void formatarCep() {
        assertEquals("00000-000", Endereco.formatar(0));
        assertEquals("01310-100", Endereco.formatar(1310100));
        assertEquals("37805-555", Endereco.formatar(37805555));
        assertEquals("99999-999", Endereco.formatar(99_999_999));
    }

    @Test
    void abiVersaoNativaIgualACarregada() {
        assertEquals(Nativo.ABI_VERSAO_CARREGADA, Nativo.abiVersao());
    }

    @Test
    void separadoresAceitos() {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.ARQUIVO)) {
            assertEquals("01310-100", cep.buscar(" 01.310-100 ").orElseThrow().cep());
            // Mais de 64 bytes: passa pelo caminho do texto longo.
            assertEquals("01310-100", cep.buscar(" ".repeat(80) + "01310100").orElseThrow().cep());
        }
    }

    @Test
    void cepNuloLancaNpe() {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.ARQUIVO)) {
            assertThrows(NullPointerException.class, () -> cep.buscar(null));
        }
    }

    // ---- Abrir e fechar -----------------------------------------------------------------------------

    @Test
    void arquivoQueNaoExiste() {
        CepException e = assertThrows(CepException.class,
                () -> CepMotor.abrir(Path.of("/nao/existe.cep"), Modo.ARQUIVO));
        assertEquals(CepException.ERRO_ARQUIVO, e.codigo());
        assertTrue(e.getMessage().contains("/nao/existe.cep"), e.getMessage());
    }

    @Test
    void arquivoQueNaoEhBase(@TempDir Path pasta) throws IOException {
        Path ruim = pasta.resolve("ruim.cep");
        Files.writeString(ruim, "isto não é um arquivo .cep, só texto qualquer com mais de quarenta bytes");
        CepException e = assertThrows(CepException.class, () -> CepMotor.abrir(ruim, Modo.MEMORIA));
        assertEquals(CepException.ERRO_FORMATO, e.codigo());
    }

    @Test
    void fecharDuasVezesEUsarDepois() {
        CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.ARQUIVO);
        cep.close();
        cep.close();
        assertThrows(IllegalStateException.class, () -> cep.buscar("01310-100"));
        assertThrows(IllegalStateException.class, cep::info);
        assertThrows(IllegalStateException.class, () -> cep.recarregar(AMOSTRA));
    }

    // ---- Instância única ------------------------------------------------------------------------------

    @ParameterizedTest
    @EnumSource(Modo.class)
    void mesmaBaseMesmoModoMesmoPonteiro(Modo modo) {
        try (CepMotor a = CepMotor.abrir(AMOSTRA, modo)) {
            try (CepMotor b = CepMotor.abrir(AMOSTRA, modo)) {
                assertEquals(a.enderecoNativo(), b.enderecoNativo());
            }
            // Fechar b soltou só a referência dele: a continua respondendo.
            assertTrue(a.buscar("01310-100").isPresent());

            Modo outro = modo == Modo.ARQUIVO ? Modo.MEMORIA : Modo.ARQUIVO;
            try (CepMotor c = CepMotor.abrir(AMOSTRA, outro)) {
                assertNotEquals(a.enderecoNativo(), c.enderecoNativo());
            }
        }
    }

    @Test
    void singletonDoExemplo() throws Exception {
        // O holder estático cria o motor uma vez, na primeira chamada, de qualquer thread.
        List<CepMotor> vistos = new ArrayList<>();
        try (ExecutorService ex = Executors.newFixedThreadPool(4)) {
            List<Future<CepMotor>> fs = new ArrayList<>();
            for (int i = 0; i < 8; i++) {
                fs.add(ex.submit(Exemplo::motor));
            }
            for (Future<CepMotor> f : fs) {
                vistos.add(f.get());
            }
        }
        for (CepMotor m : vistos) {
            assertSame(vistos.get(0), m);
        }
        // E o ponteiro é o mesmo de qualquer outra abertura da mesma base e modo no processo.
        try (CepMotor outro = CepMotor.abrir(Exemplo.motor().caminho(), Exemplo.motor().modo())) {
            assertEquals(Exemplo.motor().enderecoNativo(), outro.enderecoNativo());
        }
    }

    // ---- Recarregar -----------------------------------------------------------------------------------

    @ParameterizedTest
    @EnumSource(Modo.class)
    void recarregarDepoisDeRename(Modo modo, @TempDir Path pasta) throws IOException {
        Path base = pasta.resolve("base.cep");
        Files.copy(AMOSTRA, base);

        try (CepMotor velho = CepMotor.abrir(base, modo);
                CepMotor cep = CepMotor.abrir(base, modo)) {
            long antes = cep.enderecoNativo();
            assertEquals(antes, velho.enderecoNativo());

            trocarPorRename(AMOSTRA_V2, base);
            cep.recarregar();

            assertNotEquals(antes, cep.enderecoNativo());
            assertEquals("AVENIDA PAULISTA (V2)", cep.buscar("01310-100").orElseThrow().logradouro());
            // Quem ainda segura a base antiga continua respondendo com ela.
            assertEquals("AVENIDA PAULISTA", velho.buscar("01310-100").orElseThrow().logradouro());
        }
    }

    @Test
    void recarregarQueFalhaMantemABaseAntiga(@TempDir Path pasta) {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.MEMORIA)) {
            assertThrows(CepException.class, () -> cep.recarregar(pasta.resolve("nao-existe.cep")));
            assertEquals("AVENIDA PAULISTA", cep.buscar("01310-100").orElseThrow().logradouro());
        }
    }

    @ParameterizedTest
    @EnumSource(Modo.class)
    void recarregarComConsultasEmAndamento(Modo modo, @TempDir Path pasta) throws Exception {
        Path base = pasta.resolve("base.cep");
        Files.copy(AMOSTRA, base);
        AtomicBoolean parar = new AtomicBoolean();

        try (CepMotor cep = CepMotor.abrir(base, modo);
                ExecutorService ex = Executors.newFixedThreadPool(8)) {
            List<Future<Long>> fs = new ArrayList<>();
            for (int t = 0; t < 8; t++) {
                fs.add(ex.submit(() -> {
                    long n = 0;
                    while (!parar.get()) {
                        String l = cep.buscar("01310-100").orElseThrow().logradouro();
                        if (!l.equals("AVENIDA PAULISTA") && !l.equals("AVENIDA PAULISTA (V2)")) {
                            throw new AssertionError("logradouro inesperado: " + l);
                        }
                        n++;
                    }
                    return n;
                }));
            }
            try {
                for (int i = 0; i < 30; i++) {
                    trocarPorRename(i % 2 == 0 ? AMOSTRA_V2 : AMOSTRA, base);
                    cep.recarregar();
                    Thread.sleep(2);
                }
            } finally {
                parar.set(true); // senão o close() do executor esperaria as threads para sempre
            }
            for (Future<Long> f : fs) {
                assertTrue(f.get() > 0); // get() relança qualquer falha da thread
            }
            // 30 trocas: termina na v1 (a última, i = 29, copiou AMOSTRA).
            assertEquals("AVENIDA PAULISTA", cep.buscar("01310-100").orElseThrow().logradouro());
        }
    }

    // ---- Várias threads -------------------------------------------------------------------------------

    @ParameterizedTest
    @EnumSource(Modo.class)
    void variasThreads(Modo modo) throws Exception {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, modo);
                ExecutorService ex = Executors.newFixedThreadPool(8)) {
            List<Future<Integer>> fs = new ArrayList<>();
            for (int t = 0; t < 8; t++) {
                fs.add(ex.submit(() -> {
                    int erros = 0;
                    for (int k = 0; k < 20_000; k++) {
                        if ((k & 1) == 1) {
                            Endereco e = cep.buscar("01310-200").orElseThrow();
                            if (!e.complemento().equals("lado par")) erros++;
                        } else {
                            Endereco e = cep.buscar("37805-555").orElseThrow();
                            if (e.tipo() != Endereco.Tipo.FAIXA || !e.cidade().equals("Guaxupé")) erros++;
                        }
                    }
                    return erros;
                }));
            }
            for (Future<Integer> f : fs) {
                assertEquals(0, f.get());
            }
        }
    }

    @Test
    void threadsVirtuais() throws Exception {
        try (CepMotor cep = CepMotor.abrir(AMOSTRA, Modo.MEMORIA);
                ExecutorService ex = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<Endereco>> fs = new ArrayList<>();
            for (int t = 0; t < 1_000; t++) {
                fs.add(ex.submit(() -> cep.buscar("22021-001").orElseThrow()));
            }
            for (Future<Endereco> f : fs) {
                assertEquals("AVENIDA ATLÂNTICA", f.get().logradouro());
            }
        }
    }

    /** Copia {@code origem} para {@code base}.tmp e renomeia por cima de {@code base}, como manda o README. */
    private static void trocarPorRename(Path origem, Path base) throws IOException {
        Path tmp = base.resolveSibling(base.getFileName() + ".tmp");
        Files.copy(origem, tmp, StandardCopyOption.REPLACE_EXISTING);
        Files.move(tmp, base, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
    }
}
