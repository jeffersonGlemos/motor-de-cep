<?php

declare(strict_types=1);

namespace Cep\Testes;

use PHPUnit\Framework\TestCase;

/**
 * Caminho de produção com FPM: opcache.preload chama Preload::carregar() e as requisições usam
 * FFI::scope('CEP'). Roda num PHP separado, porque o preload só acontece na partida.
 */
final class PreloadTest extends TestCase
{
    public function testSdkUsaOEscopoCarregadoNoPreload(): void
    {
        $this->rodarComPreload('');
    }

    public function testBaseFixadaNoPreloadContinuaRespondendo(): void
    {
        $this->rodarComPreload((string) realpath(__DIR__ . '/../../../cep-ffi/testes/amostra.cep'));
    }

    private function rodarComPreload(string $fixar): void
    {
        $cmd = [
            PHP_BINARY,
            '-d', 'opcache.enable_cli=1',
            '-d', 'opcache.preload=' . __DIR__ . '/apoio/preload.php',
            '-d', 'ffi.enable=preload',
            __DIR__ . '/apoio/usa-escopo.php',
            __DIR__ . '/../../../cep-ffi/testes/amostra.cep',
        ];
        $saida = [];
        exec('CEP_FIXAR=' . escapeshellarg($fixar) . ' ' . implode(' ', array_map('escapeshellarg', $cmd)) . ' 2>&1', $saida, $status);

        self::assertSame(0, $status, implode("\n", $saida));
        self::assertSame(
            ['escopo' => true, 'origem' => 'preload', 'logradouro' => 'AVENIDA PAULISTA'],
            json_decode((string) end($saida), true),
        );
    }
}
