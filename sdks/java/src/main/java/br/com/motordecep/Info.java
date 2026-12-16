package br.com.motordecep;

/**
 * Metadados da base aberta ({@code cep_informacoes}).
 *
 * @param modo modo em que a base foi aberta
 * @param ceps CEPs na base, contando os CEPs gerais de localidade
 * @param memoria modo memória: bytes das estruturas em memória; modo arquivo: tamanho do arquivo
 */
public record Info(Modo modo, long ceps, long memoria) {}
