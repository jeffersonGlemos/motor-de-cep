<?php

declare(strict_types=1);

namespace Cep\Tests;

use Cep\Cep;
use Cep\Modo;
use Cep\TipoEndereco;
use PHPUnit\Framework\TestCase;

final class CepIntTest extends TestCase
{
    public function testBuscaPorInteiroNosDoisModos(): void
    {
        $base = __DIR__ . '/../../../cep-ffi/testes/amostra.cep';
        foreach ([Modo::Arquivo, Modo::Memoria] as $modo) {
            $cep = Cep::abrir($base, $modo);
            $e = $cep->buscar(1310200);
            $this->assertNotNull($e);
            $this->assertSame(TipoEndereco::Endereco, $e->tipo);
            $this->assertSame('lado par', $e->complemento);
            $this->assertEquals($e, $cep->buscar('01310-200'));
            $this->assertNull($cep->buscar(99999999));
        }
    }

    public function testInteiroForaDoIntervaloLancaErro(): void
    {
        $cep = Cep::abrir(__DIR__ . '/../../../cep-ffi/testes/amostra.cep');
        $this->expectException(\InvalidArgumentException::class);
        $cep->buscar(100000000);
    }
}
