<?php

declare(strict_types=1);

/*
 * Exemplo: consulta CEPs numa base .cep.
 *
 *   php examples/consultar.php [base.cep] [cep ...]
 *   CEP_LIB=/caminho/libcep.dylib php examples/consultar.php base.cep 01310-100
 */

require __DIR__ . '/../vendor/autoload.php';

use Cep\Cep;
use Cep\CepException;
use Cep\Modo;
use Cep\TipoEndereco;

$base = $argv[1] ?? __DIR__ . '/../../../cep-ffi/testes/amostra.cep';
$consultas = array_slice($argv, 2) ?: ['01310-100', '01310-200', '37805-555', '99999-999', '1234'];

try {
    $cep = Cep::abrir($base);                    // Modo::Arquivo (mmap) é o padrão
} catch (CepException $e) {
    fwrite(STDERR, $e->getMessage() . "\n");
    exit(1);
}

$info = $cep->info();
printf("Base %s: %s CEPs, modo %s, ABI %s\n\n", $info->caminho, number_format($info->ceps, 0, ',', '.'), $info->modo->name, $info->versaoAbi);

foreach ($consultas as $texto) {
    try {
        $e = $cep->buscar($texto);
    } catch (\InvalidArgumentException $erro) {
        printf("%-12s inválido (%s)\n", $texto, $erro->getMessage());
        continue;
    }
    if ($e === null) {
        printf("%-12s não existe\n", $texto);
    } elseif ($e->tipo === TipoEndereco::Faixa) {
        printf("%-12s CEP geral de %s/%s\n", $texto, $e->cidade, $e->uf);
    } else {
        $compl = $e->complemento !== '' ? " ({$e->complemento})" : '';
        printf("%-12s %s%s, %s, %s/%s\n", $texto, $e->logradouro, $compl, $e->bairro, $e->cidade, $e->uf);
    }
}

// Mesmo caminho e modo devolvem a mesma instância (e o mesmo handle nativo).
var_dump(Cep::abrir($base) === $cep);

// Processo longo (Octane, Swoole, RoadRunner): modo memória, carregado uma vez.
$memoria = Cep::abrir($base, Modo::Memoria);
echo json_encode($memoria->buscar($consultas[0]), JSON_UNESCAPED_UNICODE | JSON_PRETTY_PRINT), "\n";
