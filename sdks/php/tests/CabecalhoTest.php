<?php

declare(strict_types=1);

namespace Cep\Testes;

use Cep\Abi;
use Cep\Cabecalho;
use PHPUnit\Framework\TestCase;

/** O cdef do FFI e as constantes PHP têm de continuar batendo com o cep.h. */
final class CabecalhoTest extends TestCase
{
    public function testCepFfiHEstaEmDiaComOCepH(): void
    {
        $gerado = Cabecalho::gerar((string) file_get_contents(Cabecalho::caminhoCepH()));
        self::assertSame(
            $gerado,
            file_get_contents(__DIR__ . '/../include/cep-ffi.h'),
            'include/cep-ffi.h desatualizado: rode php bin/gerar-cabecalho.php',
        );
        self::assertStringNotContainsString('#', $gerado, 'o parser do PHP FFI não aceita diretivas');
        self::assertStringNotContainsString('extern', $gerado);
    }

    public function testConstantesDaClasseAbiSaoAsDoCepH(): void
    {
        $doCabecalho = Cabecalho::definicoes((string) file_get_contents(Cabecalho::caminhoCepH()));
        self::assertNotEmpty($doCabecalho);
        self::assertSame($doCabecalho, (new \ReflectionClass(Abi::class))->getConstants());
    }

    public function testOCabecalhoLimpoCarregaNoFfi(): void
    {
        $ffi = \FFI::cdef(\Cep\Biblioteca::cabecalho());
        self::assertSame(52, \FFI::sizeof($ffi->type('cep_endereco')));
        self::assertSame(24, \FFI::sizeof($ffi->type('cep_info')));
    }
}
