<?php

declare(strict_types=1);

/*
 * Gera include/cep-ffi.h a partir de cep-ffi/include/cep.h (o contrato, que não é editado aqui).
 *
 * Por que um arquivo à parte: o parser de C do PHP FFI não tem pré-processador. Ele recusa
 * #include, #ifndef/#endif, #ifdef __cplusplus e extern "C", e ignora os #define de valor (as
 * constantes não viram nada do lado PHP). Então este script:
 *   - tira os comentários, as diretivas de pré-processador e o bloco extern "C";
 *   - mantém as typedefs, structs e protótipos exatamente como no cep.h;
 *   - devolve os #define CEP_* à parte, que viram constantes de classe em src/Abi.php
 *     (o teste CabecalhoTest confere que batem com o cep.h).
 *
 * Uso:
 *   php bin/gerar-cabecalho.php            # reescreve include/cep-ffi.h
 *   php bin/gerar-cabecalho.php --conferir # sai com 1 se o arquivo estiver desatualizado
 */

require __DIR__ . '/../src/Cabecalho.php';

use Cep\Cabecalho;

$origem = $argv[2] ?? Cabecalho::caminhoCepH();
$destino = __DIR__ . '/../include/cep-ffi.h';
$gerado = Cabecalho::gerar((string) file_get_contents($origem));

if (in_array('--conferir', $argv, true)) {
    if (!is_file($destino) || file_get_contents($destino) !== $gerado) {
        fwrite(STDERR, "include/cep-ffi.h está desatualizado: rode php bin/gerar-cabecalho.php\n");
        exit(1);
    }
    echo "include/cep-ffi.h confere com {$origem}\n";
    exit(0);
}

file_put_contents($destino, $gerado);
echo "gerado {$destino}\n";
