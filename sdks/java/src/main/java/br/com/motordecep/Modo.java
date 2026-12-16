package br.com.motordecep;

/** Como a base é aberta (constantes {@code CEP_ARQUIVO} e {@code CEP_MEMORIA} do {@code cep.h}). */
public enum Modo {
    /**
     * Consulta direto do arquivo mapeado (mmap). Abre na hora e as páginas são compartilhadas pelo
     * sistema entre processos.
     */
    ARQUIVO(0),

    /**
     * Decodifica a base uma vez (~0,3 s e ~29 MB na base nacional) e consulta ~20 vezes mais
     * rápido. É o modo indicado para a JVM, que é um processo de vida longa.
     */
    MEMORIA(1);

    private final int codigo;

    Modo(int codigo) {
        this.codigo = codigo;
    }

    /** O valor que vai para {@code cep_abrir}. */
    int codigo() {
        return codigo;
    }

    static Modo deCodigo(int codigo) {
        for (Modo m : values()) {
            if (m.codigo == codigo) {
                return m;
            }
        }
        throw new IllegalStateException("modo desconhecido devolvido pela biblioteca: " + codigo);
    }
}
