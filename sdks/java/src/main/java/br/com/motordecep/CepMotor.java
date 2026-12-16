package br.com.motordecep;

import java.lang.foreign.MemorySegment;
import java.lang.ref.Cleaner;
import java.nio.file.Path;
import java.util.Objects;
import java.util.Optional;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicReference;

/**
 * Uma base {@code .cep} aberta. Segura para várias threads; feita para viver o processo inteiro.
 *
 * <pre>{@code
 * try (CepMotor cep = CepMotor.abrir(Path.of("base.cep"), Modo.MEMORIA)) {
 *     cep.buscar("01310-100").ifPresent(e -> System.out.println(e.logradouro()));
 * }
 * }</pre>
 *
 * <p><b>Uma instância por processo.</b> Abrir de novo a mesma base no mesmo modo não carrega nada de
 * novo: a biblioteca devolve o mesmo ponteiro e só conta mais uma referência. Mesmo assim, guarde o
 * motor num singleton (holder estático ou {@code @Bean} do Spring) em vez de abrir por requisição.
 *
 * <p><b>Ciclo de vida.</b> {@link #close()} solta a referência. Se o objeto for coletado sem
 * {@code close()}, um {@link Cleaner} solta por você; não conte com isso para a ordem de liberação.
 *
 * <p><b>Recarregar.</b> {@link #recarregar(Path)} abre a base nova, troca a referência atomicamente e
 * solta a antiga só quando a última consulta em andamento com ela terminar (contagem de uso).
 */
public final class CepMotor implements AutoCloseable {
    private static final Cleaner LIMPADOR = Cleaner.create();

    /**
     * Um handle nativo com contagem de uso. Começa em 1 (a referência do próprio motor); cada consulta
     * soma 1 enquanto roda. Quem leva a contagem a 0 chama {@code cep_fechar}, uma vez só.
     */
    static final class Instancia {
        final MemorySegment handle;
        final Path caminho;
        final Modo modo;
        private final AtomicLong usos = new AtomicLong(1);

        Instancia(MemorySegment handle, Path caminho, Modo modo) {
            this.handle = handle;
            this.caminho = caminho;
            this.modo = modo;
        }

        /** Pega um uso; falha se a instância já chegou a 0 (foi trocada e está sendo fechada). */
        boolean adquirir() {
            long u;
            do {
                u = usos.get();
                if (u == 0) {
                    return false;
                }
            } while (!usos.compareAndSet(u, u + 1));
            return true;
        }

        void soltar() {
            long u = usos.decrementAndGet();
            if (u == 0) {
                Nativo.fechar(handle);
            } else if (u < 0) {
                throw new IllegalStateException("instância do motor solta mais vezes do que foi pega");
            }
        }
    }

    /**
     * O estado que o {@link Cleaner} enxerga. Não pode referenciar o {@code CepMotor}, senão o motor
     * nunca fica inalcançável.
     */
    private static final class Estado implements Runnable {
        final AtomicReference<Instancia> atual;

        Estado(Instancia inicial) {
            this.atual = new AtomicReference<>(inicial);
        }

        @Override
        public void run() {
            Instancia i = atual.getAndSet(null);
            if (i != null) {
                i.soltar(); // consultas em andamento seguram a sua parte; fecha quando a última sair
            }
        }
    }

    private final Estado estado;
    private final Cleaner.Cleanable limpeza;

    private CepMotor(Instancia inicial) {
        this.estado = new Estado(inicial);
        this.limpeza = LIMPADOR.register(this, estado);
    }

    /**
     * Abre a base em {@code caminho}.
     *
     * <p>Idempotente: a mesma base no mesmo modo dá o mesmo handle nativo (sem carregar de novo);
     * cada {@code CepMotor} devolvido conta uma referência e pede o seu {@link #close()}.
     *
     * @throws CepException {@link CepException#ERRO_ARQUIVO} se não abriu o arquivo,
     *     {@link CepException#ERRO_FORMATO} se não é uma base {@code .cep} válida
     * @throws UnsatisfiedLinkError se a biblioteca nativa não foi achada ou tem ABI incompatível
     */
    public static CepMotor abrir(Path caminho, Modo modo) {
        Objects.requireNonNull(caminho, "caminho");
        Objects.requireNonNull(modo, "modo");
        return new CepMotor(new Instancia(Nativo.abrir(caminho, modo), caminho, modo));
    }

    /**
     * Consulta um CEP.
     *
     * @param cep 8 dígitos, com ou sem separadores: "01310-100", "01310100", " 01.310-100 "
     * @return o endereço (tipo {@link Endereco.Tipo#ENDERECO} ou {@link Endereco.Tipo#FAIXA}), ou vazio
     *     se o CEP não existe na base
     * @throws IllegalArgumentException se o texto não é um CEP de 8 dígitos
     * @throws IllegalStateException se o motor já foi fechado
     */
    public Optional<Endereco> buscar(String cep) {
        Objects.requireNonNull(cep, "cep");
        int valor = Nativo.normalizar(cep);
        Instancia i = adquirir();
        try {
            return Nativo.buscar(i.handle, valor);
        } finally {
            i.soltar();
        }
    }

    /**
     * Consulta um CEP já em número: {@code 1310100} é "01310-100". Pula a normalização do texto.
     *
     * @param cep de 0 a 99.999.999
     * @return o endereço, ou vazio se o CEP não existe na base
     * @throws IllegalArgumentException se o número tem mais de 8 dígitos ou é negativo
     * @throws IllegalStateException se o motor já foi fechado
     */
    public Optional<Endereco> buscar(int cep) {
        if (cep < 0 || cep > 99_999_999) {
            throw new IllegalArgumentException("CEP fora de 0..99999999: " + cep);
        }
        Instancia i = adquirir();
        try {
            return Nativo.buscar(i.handle, cep);
        } finally {
            i.soltar();
        }
    }

    /** Igual a {@link #buscar(String)}, com um buffer de {@code capacidade} bytes (testes do buffer pequeno). */
    Optional<Endereco> buscar(String cep, long capacidade) {
        int valor = Nativo.normalizar(Objects.requireNonNull(cep, "cep"));
        Instancia i = adquirir();
        try {
            return Nativo.buscar(i.handle, valor, capacidade);
        } finally {
            i.soltar();
        }
    }

    /** Modo, número de CEPs e memória da base atual. */
    public Info info() {
        Instancia i = adquirir();
        try {
            return Nativo.informacoes(i.handle);
        } finally {
            i.soltar();
        }
    }

    /**
     * Troca a base por outra (ou pela mesma, regerada), sem parar as consultas.
     *
     * <p>Gere a base nova em {@code base.cep.tmp} e renomeie para {@code base.cep} antes de chamar:
     * sobrescrever no lugar um arquivo mapeado pode derrubar o processo com {@code SIGBUS}; o
     * {@code rename} preserva os dados de quem ainda usa a base antiga. O modo continua o mesmo.
     *
     * <p>Se a base nova não abrir, a exceção sobe e a antiga continua valendo.
     *
     * @throws CepException se a base nova não abriu
     * @throws IllegalStateException se o motor já foi fechado
     */
    public void recarregar(Path novoCaminho) {
        Objects.requireNonNull(novoCaminho, "novoCaminho");
        Instancia atual = estado.atual.get();
        if (atual == null) {
            throw fechado();
        }
        Instancia nova = new Instancia(Nativo.abrir(novoCaminho, atual.modo), novoCaminho, atual.modo);
        while (true) {
            Instancia antiga = estado.atual.get();
            if (antiga == null) { // fechado enquanto abríamos a nova
                nova.soltar();
                throw fechado();
            }
            if (estado.atual.compareAndSet(antiga, nova)) {
                antiga.soltar(); // fecha agora ou quando a última consulta com ela terminar
                return;
            }
        }
    }

    /** {@link #recarregar(Path)} no mesmo caminho (a base foi trocada por rename). */
    public void recarregar() {
        Instancia atual = estado.atual.get();
        if (atual == null) {
            throw fechado();
        }
        recarregar(atual.caminho);
    }

    /** Caminho da base atual. */
    public Path caminho() {
        Instancia i = estado.atual.get();
        if (i == null) {
            throw fechado();
        }
        return i.caminho;
    }

    /** Modo em que a base foi aberta. */
    public Modo modo() {
        Instancia i = estado.atual.get();
        if (i == null) {
            throw fechado();
        }
        return i.modo;
    }

    /** Versão da ABI da biblioteca carregada, como "1.0". */
    public static String versaoAbi() {
        int v = Nativo.ABI_VERSAO_CARREGADA;
        return (v >>> 16) + "." + (v & 0xFFFF);
    }

    /** Endereço do handle nativo atual (diagnóstico e testes da instância única). */
    long enderecoNativo() {
        Instancia i = estado.atual.get();
        if (i == null) {
            throw fechado();
        }
        return i.handle.address();
    }

    /**
     * Solta a referência à base. Consultas já em andamento terminam normalmente; as novas lançam
     * {@link IllegalStateException}. Chamar de novo não faz nada.
     */
    @Override
    public void close() {
        limpeza.clean(); // roda Estado.run() no máximo uma vez, e tira o registro do Cleaner
    }

    @Override
    public String toString() {
        Instancia i = estado.atual.get();
        return i == null ? "CepMotor[fechado]" : "CepMotor[" + i.caminho + ", " + i.modo + "]";
    }

    private Instancia adquirir() {
        while (true) {
            Instancia i = estado.atual.get();
            if (i == null) {
                throw fechado();
            }
            if (i.adquirir()) {
                return i;
            }
            // Chegou a 0: foi trocada por recarregar() (ou o motor fechou) logo depois de lida.
            // A troca já está publicada em `atual`; ler de novo pega a nova (ou null).
        }
    }

    private static IllegalStateException fechado() {
        return new IllegalStateException("o CepMotor já foi fechado");
    }
}
