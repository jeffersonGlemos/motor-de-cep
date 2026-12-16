package br.com.motordecep;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.LocalDate;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Optional;
import java.util.function.LongSupplier;

/**
 * Benchmark do SDK Java pelo roteiro comum (sdks/BENCH.md): as 8 medidas pela API pública, gravadas em
 * {@code sdks/java/dados/bench.json}.
 *
 * <pre>{@code
 * CEP_BASE=/caminho/base.cep mvn -q -Pbench test-compile exec:exec
 * }</pre>
 *
 * <p>Variáveis: {@code CEP_BASE} (obrigatória), {@code CEP_CONSULTAS} (padrão
 * {@code cep-ffi/target/consultas.txt}), {@code CEP_RODADAS} (padrão 15; menos só para conferir que roda).
 *
 * <p>Fica no pacote do SDK só para chamar {@code cep_abi_versao()} de verdade na medida {@code vazia}
 * ({@link CepMotor#versaoAbi()} devolve a versão guardada, sem atravessar a ponte). O resto usa só a API
 * pública.
 */
public final class Bench {
    private Bench() {}

    private static final String COMANDO = "sdks/java: mvn -q -Pbench test-compile exec:exec";
    private static final String MAQUINA = "Apple M4 (Mac16,10), 16 GB, macOS 27.2.1";

    private static int rodadas;

    /** Acumulador impresso no fim: impede o JIT de descartar o trabalho medido. */
    private static long soma;

    public static void main(String[] args) throws Exception {
        String base = System.getenv("CEP_BASE");
        if (base == null || base.isBlank()) {
            System.err.println("defina CEP_BASE com o caminho da base nacional (sdks/BENCH.md)");
            System.exit(2);
        }
        Path caminho = Path.of(base);
        String cfgConsultas = System.getenv("CEP_CONSULTAS");
        if (cfgConsultas == null || cfgConsultas.isBlank()) {
            cfgConsultas = System.getProperty("cep.consultas", "../../cep-ffi/target/consultas.txt");
        }
        String cfgRodadas = System.getenv("CEP_RODADAS");
        rodadas = cfgRodadas == null || cfgRodadas.isBlank() ? 15 : Integer.parseInt(cfgRodadas.trim());
        Path saida = Path.of(System.getProperty("cep.bench.saida", "dados/bench.json"));

        // As consultas em número e, montadas antes de medir, em texto "00000-000".
        List<String> linhas = Files.readAllLines(Path.of(cfgConsultas), StandardCharsets.UTF_8);
        int[] ceps = linhas.stream().map(String::trim).filter(l -> !l.isEmpty()).mapToInt(Integer::parseInt).toArray();
        String[] textos = new String[ceps.length];
        for (int k = 0; k < ceps.length; k++) {
            textos[k] = String.format(Locale.ROOT, "%05d-%03d", ceps[k] / 1000, ceps[k] % 1000);
        }
        int n = ceps.length;

        // Carrega a biblioteca e inicializa as MethodHandles fora de qualquer medida.
        CepMotor.versaoAbi();

        Map<String, double[]> medidas = new LinkedHashMap<>(); // chave -> {valor}; a unidade fica em `unidades`
        Map<String, String> unidades = new LinkedHashMap<>();

        // carga_memoria: sem outra instância viva; mediana de 5 (abre, mede, fecha).
        double[] carga = new double[5];
        for (int k = 0; k < carga.length; k++) {
            long t = System.nanoTime();
            CepMotor m = CepMotor.abrir(caminho, Modo.MEMORIA);
            carga[k] = (System.nanoTime() - t) / 1e6;
            m.close();
        }
        double cargaMemoria = mediana(carga);

        CepMotor mem = CepMotor.abrir(caminho, Modo.MEMORIA);
        CepMotor arq = CepMotor.abrir(caminho, Modo.ARQUIVO);
        long cepsNaBase = mem.info().ceps();

        registrar(medidas, unidades, "vazia", rodadas(n, () -> {
            long s = 0;
            for (int k = 0; k < n; k++) {
                s += Nativo.abiVersao();
            }
            return s;
        }), "ns");
        registrar(medidas, unidades, "numero_memoria", rodadas(n, () -> porNumero(mem, ceps)), "ns");
        registrar(medidas, unidades, "numero_arquivo", rodadas(n, () -> porNumero(arq, ceps)), "ns");
        registrar(medidas, unidades, "texto_memoria", rodadas(n, () -> porTexto(mem, textos)), "ns");
        registrar(medidas, unidades, "texto_arquivo", rodadas(n, () -> porTexto(arq, textos)), "ns");
        registrar(medidas, unidades, "carga_memoria", cargaMemoria, "ms");

        // reabrir: abrir() com a mesma base já aberta no modo memória (a biblioteca devolve a mesma
        // instância). Mede só o abrir; o close() de cada referência extra fica fora do tempo.
        double[] reabrir = new double[1000];
        for (int k = 0; k < reabrir.length; k++) {
            long t = System.nanoTime();
            CepMotor m = CepMotor.abrir(caminho, Modo.MEMORIA);
            reabrir[k] = (System.nanoTime() - t) / 1e3;
            soma += m.info().ceps();
            m.close();
        }
        registrar(medidas, unidades, "reabrir", mediana(reabrir), "µs");

        // abrir_fechar_arquivo: abrir(arquivo) + close() sem outra referência viva no modo arquivo.
        arq.close();
        double[] abrirFechar = new double[200];
        for (int k = 0; k < abrirFechar.length; k++) {
            long t = System.nanoTime();
            CepMotor m = CepMotor.abrir(caminho, Modo.ARQUIVO);
            m.close();
            abrirFechar[k] = (System.nanoTime() - t) / 1e3;
        }
        registrar(medidas, unidades, "abrir_fechar_arquivo", mediana(abrirFechar), "µs");
        mem.close();

        String json = json(medidas, unidades, cepsNaBase, Files.size(caminho), n);
        Path pasta = saida.toAbsolutePath().getParent();
        if (pasta != null) {
            Files.createDirectories(pasta);
        }
        Files.writeString(saida, json, StandardCharsets.UTF_8);
        System.out.println("(acumulador " + soma + ")");
        System.out.println(saida);
    }

    private static long porNumero(CepMotor m, int[] ceps) {
        long s = 0;
        for (int c : ceps) {
            Optional<Endereco> e = m.buscar(c);
            if (e.isPresent()) {
                s += e.get().cidade().length();
            }
        }
        return s;
    }

    private static long porTexto(CepMotor m, String[] textos) {
        long s = 0;
        for (String t : textos) {
            Optional<Endereco> e = m.buscar(t);
            if (e.isPresent()) {
                s += e.get().cidade().length();
            }
        }
        return s;
    }

    /** Uma passada de aquecimento sem medir e {@code rodadas} passadas medidas; ns por consulta (mediana). */
    private static double rodadas(int n, LongSupplier passada) {
        soma += passada.getAsLong();
        double[] v = new double[rodadas];
        for (int r = 0; r < rodadas; r++) {
            long t = System.nanoTime();
            soma += passada.getAsLong();
            v[r] = (double) (System.nanoTime() - t) / n;
        }
        return mediana(v);
    }

    /** Igual à referência em Rust: ordena e pega o elemento do meio ({@code v[len / 2]}). */
    private static double mediana(double[] v) {
        double[] c = v.clone();
        Arrays.sort(c);
        return c[c.length / 2];
    }

    private static void registrar(Map<String, double[]> medidas, Map<String, String> unidades, String chave,
            double valor, String unidade) {
        System.out.println(String.format(Locale.ROOT, "%22s: %.1f %s", chave, valor, unidade));
        medidas.put(chave, new double[] {Math.round(valor * 10.0) / 10.0});
        unidades.put(chave, unidade);
    }

    // ---- JSON (pequeno e de formato fixo: escrito à mão, sem dependência) ---------------------------

    private static String json(Map<String, double[]> medidas, Map<String, String> unidades, long ceps, long bytes,
            int consultas) throws IOException, InterruptedException {
        String origem = "{ \"commit\": " + str(commit()) + ", \"comando\": " + str(COMANDO) + ", \"data\": "
                + str(LocalDate.now().toString()) + ", \"fonte\": \"medicao\" }";
        List<String> itens = new ArrayList<>();
        for (Map.Entry<String, double[]> e : medidas.entrySet()) {
            itens.add("    " + str(e.getKey()) + ": {\n"
                    + "      \"valor\": " + String.format(Locale.ROOT, "%.1f", e.getValue()[0]) + ",\n"
                    + "      \"unidade\": " + str(unidades.get(e.getKey())) + ",\n"
                    + "      \"conferido\": true,\n"
                    + "      \"origem\": " + origem + "\n"
                    + "    }");
        }
        String linguagem = "Java " + Runtime.version() + " (" + System.getProperty("java.vm.name") + ")";
        return "{\n"
                + "  \"sdk\": \"java\",\n"
                + "  \"linguagem\": " + str(linguagem) + ",\n"
                + "  \"ponte\": \"FFM (java.lang.foreign)\",\n"
                + "  \"maquina\": " + str(MAQUINA) + ",\n"
                + "  \"base\": { \"ceps\": " + ceps + ", \"bytes\": " + bytes + " },\n"
                + "  \"metodo\": " + str("200 mil CEPs sorteados (cep-ffi/examples/consultas.rs), " + rodadas
                        + " rodadas, mediana; ver sdks/BENCH.md") + ",\n"
                + "  \"rodadas\": " + rodadas + ",\n"
                + "  \"consultas\": " + consultas + ",\n"
                + "  \"medidas\": {\n"
                + String.join(",\n", itens) + "\n"
                + "  }\n"
                + "}\n";
    }

    private static String commit() throws IOException, InterruptedException {
        Process p = new ProcessBuilder("git", "rev-parse", "--short", "HEAD").redirectErrorStream(true).start();
        String saida = new String(p.getInputStream().readAllBytes(), StandardCharsets.UTF_8).trim();
        return p.waitFor() == 0 ? saida : "";
    }

    /** Texto JSON com as poucas escapadas que podem aparecer aqui. */
    private static String str(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (char c : s.toCharArray()) {
            switch (c) {
                case '"' -> b.append("\\\"");
                case '\\' -> b.append("\\\\");
                case '\n' -> b.append("\\n");
                default -> {
                    if (c < 0x20) {
                        b.append(String.format("\\u%04x", (int) c));
                    } else {
                        b.append(c);
                    }
                }
            }
        }
        return b.append('"').toString();
    }
}
