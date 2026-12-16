<?php

declare(strict_types=1);

namespace Cep;

/**
 * Converte o cep.h (gerado pelo cbindgen) num cdef que o parser do PHP FFI aceita.
 *
 * O PHP FFI não tem pré-processador: recusa #include, #ifndef, #ifdef __cplusplus e
 * extern "C". As declarações (typedefs, structs e protótipos) passam sem mudança; os
 * #define CEP_* são lidos à parte e viram constantes de classe em {@see Abi}.
 *
 * @internal Usado por bin/gerar-cabecalho.php e pelos testes; o SDK em produção só lê
 *           include/cep-ffi.h, que já vem gerado.
 */
final class Cabecalho
{
    /** Caminho do cep.h dentro deste repositório (sdks/php -> cep-ffi/include). */
    public static function caminhoCepH(): string
    {
        return dirname(__DIR__, 3) . '/cep-ffi/include/cep.h';
    }

    /** Texto do cep-ffi.h: só declarações C, sem comentários nem diretivas. */
    public static function gerar(string $cepH): string
    {
        // Comentários de bloco e de linha.
        $sem = preg_replace('~/\*.*?\*/~s', '', $cepH) ?? '';
        $sem = preg_replace('~//[^\n]*~', '', $sem) ?? '';

        $linhas = [];
        foreach (explode("\n", $sem) as $linha) {
            $t = trim($linha);
            if ($t === '' || $t[0] === '#') {
                continue; // diretivas: #ifndef, #define, #include, #ifdef __cplusplus, #endif
            }
            if ($t === 'extern "C" {' || $t === '}') {
                continue; // abertura e fechamento do bloco extern "C"
            }
            $linhas[] = rtrim($linha);
        }

        // Linha em branco entre declarações de topo, para o arquivo continuar legível.
        $saida = '';
        foreach ($linhas as $linha) {
            $saida .= $linha . "\n";
            if (str_ends_with($linha, ';') && (!str_starts_with($linha, ' ') || str_ends_with($linha, ');'))) {
                $saida .= "\n";
            }
        }

        return "/* GERADO por bin/gerar-cabecalho.php a partir de cep-ffi/include/cep.h. Não edite. */\n\n"
            . rtrim($saida) . "\n";
    }

    /**
     * Os #define numéricos do cep.h, na ordem em que aparecem.
     *
     * @return array<string, int>
     */
    public static function definicoes(string $cepH): array
    {
        preg_match_all('/^#define\s+(CEP_[A-Z0-9_]+)\s+(-?\d+)\s*$/m', $cepH, $m, PREG_SET_ORDER);
        $out = [];
        foreach ($m as [, $nome, $valor]) {
            $out[$nome] = (int) $valor;
        }

        return $out;
    }
}
