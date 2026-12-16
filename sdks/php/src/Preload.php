<?php

declare(strict_types=1);

namespace Cep;

use FFI;

/**
 * Carrega a libcep no opcache.preload, no escopo FFI "CEP".
 *
 * Com ffi.enable=preload (o padrão do php.ini e o recomendado em produção), o FPM só aceita
 * FFI::load() dentro do script de preload; depois, cada requisição pega o FFI pronto com
 * FFI::scope('CEP'), sem reler o cabeçalho. {@see Biblioteca::ffi()} tenta o escopo primeiro.
 *
 * No script de preload:
 *
 *     require '/app/vendor/autoload.php';
 *     \Cep\Preload::carregar();               // ou carregar('/opt/cep/libcep.so')
 *     \Cep\Preload::fixar('/dados/brasil.cep'); // opcional: ver fixar()
 */
final class Preload
{
    private function __construct()
    {
    }

    public static function carregar(?string $biblioteca = null): void
    {
        if ($biblioteca !== null) {
            Biblioteca::usar($biblioteca);
        }
        $lib = Biblioteca::localizar();

        // FFI::load() lê FFI_SCOPE e FFI_LIB do próprio arquivo; o cep-ffi.h versionado não os
        // traz (o caminho da biblioteca varia por máquina), então montamos um temporário.
        $cabecalho = sprintf("#define FFI_SCOPE \"%s\"\n#define FFI_LIB \"%s\"\n", Biblioteca::ESCOPO, addslashes($lib))
            . Biblioteca::cabecalho();
        $tmp = tempnam(sys_get_temp_dir(), 'cep-ffi-');
        if ($tmp === false) {
            throw new CepException('Não consegui criar o cabeçalho temporário para o FFI::load().');
        }
        try {
            file_put_contents($tmp, $cabecalho);
            if (FFI::load($tmp) === null) {
                throw new CepException("FFI::load() falhou para a libcep em {$lib}.");
            }
        } finally {
            @unlink($tmp);
        }
    }

    /**
     * Abre a base no preload e não fecha nunca: a referência fica viva no processo.
     *
     * No PHP-FPM as variáveis estáticas zeram a cada requisição, então o SDK abre e fecha a
     * base em toda requisição. Quando a última referência fecha, o motor desfaz o mmap, e a
     * próxima abertura refaz tudo (~83 µs medidos na amostra, ver README). Com a base fixada
     * no preload, que roda no processo mestre antes do fork, cada worker herda o mapeamento e
     * cep_abrir vira só uma consulta ao registro do motor (~13 µs).
     *
     * Trocou o arquivo (rename)? As requisições novas já abrem a base nova (o registro
     * compara inode, tamanho e data); a antiga fica presa até recarregar o FPM (kill -USR2).
     *
     * Chame depois de {@see carregar()}, dentro do script de opcache.preload.
     */
    public static function fixar(string $caminho, Modo $modo = Modo::Arquivo): void
    {
        $ffi = FFI::scope(Biblioteca::ESCOPO);
        $saida = $ffi->new('cep_motor*');
        $rc = $ffi->cep_abrir($caminho, $modo->value, FFI::addr($saida));
        if ($rc !== Abi::CEP_OK) {
            throw new CepException("Preload::fixar não abriu {$caminho}: código {$rc}", $rc);
        }
        // Sem cep_fechar de propósito: a referência vive até o processo sair.
    }
}
