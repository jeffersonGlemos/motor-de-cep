<?php

declare(strict_types=1);

namespace Cep;

use FFI;

/**
 * Carrega a biblioteca nativa (libcep) uma vez por processo e confere a versão da ABI.
 *
 * Ordem de procura do FFI:
 *   1. FFI::scope('CEP'), se o opcache.preload já carregou (ver {@see Preload}). É o caminho
 *      de produção com PHP-FPM e ffi.enable=preload: o cabeçalho é lido uma vez no preload,
 *      não a cada requisição.
 *   2. FFI::cdef() com include/cep-ffi.h e a biblioteca de {@see localizar()}. Exige
 *      ffi.enable=true, ou ffi.enable=preload no CLI (o CLI libera o FFI nesse modo).
 */
final class Biblioteca
{
    public const ESCOPO = 'CEP';

    private static ?FFI $ffi = null;
    private static ?string $caminho = null;
    private static string $origem = '';

    private function __construct()
    {
    }

    /**
     * Define o caminho da libcep antes do primeiro uso (tem prioridade sobre CEP_LIB).
     */
    public static function usar(string $caminho): void
    {
        if (self::$ffi !== null) {
            throw new \LogicException('A biblioteca já foi carregada neste processo; defina o caminho antes do primeiro Cep::abrir().');
        }
        self::$caminho = $caminho;
    }

    public static function ffi(): FFI
    {
        if (self::$ffi !== null) {
            return self::$ffi;
        }
        if (!extension_loaded('ffi')) {
            throw new CepException('A extensão FFI do PHP não está carregada (php -m | grep FFI).');
        }

        $ffi = null;
        try {
            $ffi = FFI::scope(self::ESCOPO);
            self::$origem = 'preload';
        } catch (\Throwable) {
            // Sem preload: monta o FFI aqui.
        }

        if ($ffi === null) {
            $lib = self::localizar();
            self::$origem = 'cdef';
            try {
                $ffi = FFI::cdef(self::cabecalho(), $lib);
            } catch (\Throwable $e) {
                throw new CepException(
                    "Não foi possível carregar a libcep em {$lib}: {$e->getMessage()}. "
                    . 'Confira ffi.enable (true, ou preload com opcache.preload) e a variável CEP_LIB.',
                    0,
                    $e,
                );
            }
        }

        /** @var int $versao */
        $versao = $ffi->cep_abi_versao();
        $maior = $versao >> 16;
        if ($maior !== Abi::CEP_ABI_MAJOR) {
            throw new CepException(sprintf(
                'A libcep carregada tem ABI %d.%d; este SDK fala a ABI %d.x.',
                $maior,
                $versao & 0xFFFF,
                Abi::CEP_ABI_MAJOR,
            ));
        }

        return self::$ffi = $ffi;
    }

    /**
     * De onde veio o FFI: "preload" (FFI::scope, cabeçalho lido no opcache.preload) ou "cdef"
     * (cabeçalho lido neste processo). Vazio antes do primeiro uso.
     */
    public static function origem(): string
    {
        return self::$origem;
    }

    /** Versão da ABI da biblioteca carregada, como "1.0". */
    public static function versaoAbi(): string
    {
        /** @var int $v */
        $v = self::ffi()->cep_abi_versao();

        return ($v >> 16) . '.' . ($v & 0xFFFF);
    }

    /** As declarações C que o FFI recebe (include/cep-ffi.h, gerado do cep.h). */
    public static function cabecalho(): string
    {
        return (string) file_get_contents(dirname(__DIR__) . '/include/cep-ffi.h');
    }

    /** Nome do arquivo da biblioteca nesta plataforma. */
    public static function nomeArquivo(): string
    {
        return match (PHP_OS_FAMILY) {
            'Darwin' => 'libcep.dylib',
            'Windows' => 'cep.dll',
            default => 'libcep.so',
        };
    }

    /**
     * Caminho da libcep, nesta ordem:
     *   1. {@see usar()};
     *   2. a variável de ambiente CEP_LIB;
     *   3. lib/<nome> dentro deste pacote (onde um pacote publicado traria o binário);
     *   4. cep-ffi/target/release/<nome> neste repositório (desenvolvimento).
     */
    public static function localizar(): string
    {
        if (self::$caminho !== null) {
            return self::$caminho;
        }
        $env = getenv('CEP_LIB');
        if (is_string($env) && $env !== '') {
            return $env;
        }
        $nome = self::nomeArquivo();
        foreach ([dirname(__DIR__) . '/lib/' . $nome, dirname(__DIR__, 3) . '/cep-ffi/target/release/' . $nome] as $c) {
            if (is_file($c)) {
                return $c;
            }
        }

        throw new CepException(
            "Não encontrei a {$nome}. Defina CEP_LIB com o caminho da biblioteca, "
            . 'ou copie-a para ' . dirname(__DIR__) . '/lib/.',
        );
    }
}
