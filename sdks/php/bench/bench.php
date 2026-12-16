<?php

declare(strict_types=1);

/*
 * Benchmark do SDK PHP pelo roteiro comum (sdks/BENCH.md).
 *
 *   CEP_BASE=/caminho/base.cep php bench/bench.php
 *
 * Lê as consultas de CEP_CONSULTAS (padrão cep-ffi/target/consultas.txt), mede as 8 chaves pela
 * API pública e grava sdks/php/dados/bench.json. CEP_RODADAS (padrão 15) só serve para conferir
 * que o bench roda; a medição publicada usa 15 rodadas.
 *
 * Roda no PHP CLI padrão, sem opções: sem JIT (opcache.enable_cli desligado), e o
 * ffi.enable=preload padrão já libera o FFI no CLI. O campo "linguagem" registra se o JIT
 * estava ligado.
 *
 * As chaves numero_* medem Cep::buscar(int) e as texto_* medem Cep::buscar("01310-100").
 */

require __DIR__ . '/../vendor/autoload.php';

use Cep\Biblioteca;
use Cep\Cep;
use Cep\Modo;

date_default_timezone_set('America/Sao_Paulo');
ini_set('memory_limit', '1G'); // 4 listas de 200 mil strings passam dos 128 MB padrão

const COMANDO = 'sdks/php: php bench/bench.php';
const MAQUINA = 'Apple M4 (Mac16,10), 16 GB, macOS 27.2.1';

$sdk = dirname(__DIR__);
$raiz = dirname($sdk, 2);

$base = getenv('CEP_BASE');
if ($base === false || $base === '') {
    fwrite(STDERR, "Defina CEP_BASE com o caminho da base nacional (ver sdks/BENCH.md).\n");
    exit(2);
}
$arquivoConsultas = getenv('CEP_CONSULTAS') ?: "{$raiz}/cep-ffi/target/consultas.txt";
$R = (int) (getenv('CEP_RODADAS') ?: 15);

$linhas = file($arquivoConsultas, FILE_IGNORE_NEW_LINES | FILE_SKIP_EMPTY_LINES);
if ($linhas === false) {
    fwrite(STDERR, "Não consegui ler {$arquivoConsultas}; gere as consultas (ver sdks/BENCH.md).\n");
    exit(2);
}
$numeros = array_map('intval', $linhas);
unset($linhas);
$N = count($numeros);
// As strings "01310-100" (texto_*) são montadas antes de medir.
$textos = array_map(fn (int $c) => sprintf('%05d-%03d', intdiv($c, 1000), $c % 1000), $numeros);

function mediana(array $xs): float
{
    sort($xs);

    return (float) $xs[intdiv(count($xs), 2)];
}

$acumulador = 0; // soma algo de cada resultado para nada ser descartado

/** Uma passada de aquecimento e $R passadas medidas; ns por consulta (mediana). */
function rodadas(int $R, int $N, callable $passada): float
{
    global $acumulador;
    $acumulador += $passada();
    $t = [];
    for ($i = 0; $i < $R; $i++) {
        $ini = hrtime(true);
        $acumulador += $passada();
        $t[] = (hrtime(true) - $ini) / $N;
    }

    return mediana($t);
}

/** Mediana de $vezes execuções de $f, dividida por $escala (1e3 = µs, 1e6 = ms). */
function repetir(int $vezes, float $escala, callable $f): float
{
    $t = [];
    for ($i = 0; $i < $vezes; $i++) {
        $ini = hrtime(true);
        $f();
        $t[] = (hrtime(true) - $ini) / $escala;
    }

    return mediana($t);
}

/** @param list<string> $ceps */
function passada(Cep $cep, array $ceps): int
{
    $s = 0;
    foreach ($ceps as $c) {
        $e = $cep->buscar($c);
        if ($e !== null) {
            $s += strlen($e->cidade);
        }
    }

    return $s;
}

$medidas = [];
$extras = [];
$por = function (string $chave, float $valor, string $unidade, bool $extra = false) use (&$medidas, &$extras): void {
    printf("%24s: %.1f %s%s\n", $chave, $valor, $unidade, $extra ? '  (extra)' : '');
    $m = ['valor' => round($valor, 1), 'unidade' => $unidade];
    if ($extra) {
        $extras[$chave] = $m;
    } else {
        $medidas[$chave] = $m;
    }
};

$jit = function_exists('opcache_get_status') && (opcache_get_status(false)['jit']['on'] ?? false);
$linguagem = sprintf('PHP %s (CLI, %s, %s)', PHP_VERSION, PHP_ZTS ? 'ZTS' : 'NTS', $jit ? 'com JIT' : 'sem JIT');
printf("%s, %d consultas de %s, %d rodadas\nbase: %s\n\n", $linguagem, $N, $arquivoConsultas, $R, $base);

$ffi = Biblioteca::ffi();

// Carga do modo memória sem outra instância viva: abre, mede, fecha.
$carga = repetir(5, 1e6, fn () => Cep::abrir($base, Modo::Memoria)->fechar());

$memoria = Cep::abrir($base, Modo::Memoria);
$arquivo = Cep::abrir($base, Modo::Arquivo);
$info = $memoria->info();

$por('vazia', rodadas($R, $N, function () use ($ffi, $N) {
    $s = 0;
    for ($i = 0; $i < $N; $i++) {
        $s += $ffi->cep_abi_versao();
    }

    return $s;
}), 'ns');
$por('numero_memoria', rodadas($R, $N, fn () => passada($memoria, $numeros)), 'ns');
$por('numero_arquivo', rodadas($R, $N, fn () => passada($arquivo, $numeros)), 'ns');
$por('texto_memoria', rodadas($R, $N, fn () => passada($memoria, $textos)), 'ns');
$por('texto_arquivo', rodadas($R, $N, fn () => passada($arquivo, $textos)), 'ns');
$por('carga_memoria', $carga, 'ms');
// Com a base já aberta no modo memória, Cep::abrir() devolve a mesma instância, sem fechar.
$por('reabrir', repetir(1000, 1e3, function () use ($base, $memoria) {
    if (Cep::abrir($base, Modo::Memoria) !== $memoria) {
        throw new LogicException('reabrir não devolveu a mesma instância');
    }
}), 'µs');

// Extras: cep_buscar cru (sem normalizar nem montar o Endereco), para separar o custo do lado PHP.
$caminho = realpath($base);
foreach ([Modo::Memoria, Modo::Arquivo] as $modo) {
    $h = $ffi->new('cep_motor*');
    $ffi->cep_abrir($caminho, $modo->value, FFI::addr($h));
    $r = $ffi->new('cep_endereco');
    $buf = $ffi->new('uint8_t[2048]');
    $usado = $ffi->new('size_t');
    $pr = FFI::addr($r);
    $pu = FFI::addr($usado);
    $tam = FFI::sizeof($r);
    $por('cep_buscar_cru_' . strtolower($modo->name), rodadas($R, $N, function () use ($ffi, $h, $r, $pr, $buf, $pu, $tam, $numeros) {
        $s = 0;
        foreach ($numeros as $c) {
            $r->tamanho = $tam;
            $ffi->cep_buscar($h, $c, $pr, $buf, 2048, $pu);
            $s += $r->cidade->tamanho;
        }

        return $s;
    }), 'ns', true);
    $ffi->cep_fechar($h);
}
// Extra: FFI::cdef(), o outro custo fixo de uma requisição FPM sem preload.
$cabecalho = Biblioteca::cabecalho();
$lib = Biblioteca::localizar();
$por('ffi_cdef', repetir(200, 1e3, fn () => FFI::cdef($cabecalho, $lib)), 'µs', true);

// Sem outra referência viva ao modo arquivo: cada Cep::abrir() mapeia a base de novo
// (o caso do PHP-FPM sem preload).
$arquivo->fechar();
unset($arquivo);
$por('abrir_fechar_arquivo', repetir(200, 1e3, fn () => Cep::abrir($base, Modo::Arquivo)->fechar()), 'µs');
$memoria->fechar();

printf("\n(acumulador %d)\n", $acumulador);

$origem = [
    'commit' => trim((string) shell_exec('git -C ' . escapeshellarg($raiz) . ' rev-parse --short HEAD 2>/dev/null')),
    'comando' => COMANDO,
    'data' => date('Y-m-d'),
    'fonte' => 'medicao',
];
$comOrigem = fn (array $ms) => array_map(fn (array $m) => $m + ['conferido' => true, 'origem' => $origem], $ms);

$saida = [
    'sdk' => 'php',
    'linguagem' => $linguagem,
    'ponte' => 'extensão FFI do PHP',
    'maquina' => MAQUINA,
    'base' => ['ceps' => $info->ceps, 'bytes' => filesize($base)],
    'metodo' => sprintf('%d mil CEPs sorteados (cep-ffi/examples/consultas.rs), %d rodadas, mediana; ver sdks/BENCH.md', intdiv($N, 1000), $R),
    'rodadas' => $R,
    'consultas' => $N,
    'medidas' => $comOrigem($medidas),
    'extras' => $comOrigem($extras),
];

$destino = "{$sdk}/dados/bench.json";
if (!is_dir(dirname($destino))) {
    mkdir(dirname($destino), 0777, true);
}
file_put_contents($destino, json_encode($saida, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION) . "\n");
echo "gravado em sdks/php/dados/bench.json\n";
