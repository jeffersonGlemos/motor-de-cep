<?php

declare(strict_types=1);

namespace Cep\Testes;

use Cep\Biblioteca;
use Cep\Cep;
use Cep\Modo;
use PHPUnit\Framework\Attributes\DataProvider;

/** Cep::abrir é idempotente por caminho e modo, no PHP e na biblioteca nativa. */
final class InstanciaUnicaTest extends BaseDeTeste
{
    #[DataProvider('modos')]
    public function testMesmaInstanciaPhpEMesmoPonteiroNativo(Modo $modo): void
    {
        $a = $this->abrir(self::AMOSTRA, $modo);
        // Outro caminho para o mesmo arquivo: a chave é o caminho canônico.
        $b = $this->abrir(dirname(self::AMOSTRA) . '/../testes/./amostra.cep', $modo);

        self::assertSame($a, $b);
        self::assertSame($a->ponteiroNativo(), $b->ponteiroNativo());
    }

    #[DataProvider('modos')]
    public function testRegistroNativoDevolveOMesmoPonteiroParaOutraAbertura(Modo $modo): void
    {
        $cep = $this->abrir(self::AMOSTRA, $modo);

        // Abre direto pela ABI, por fora do singleton PHP: o cep-ffi devolve o mesmo cep_motor*.
        $ffi = Biblioteca::ffi();
        $saida = $ffi->new('cep_motor*');
        self::assertSame(0, $ffi->cep_abrir(realpath(self::AMOSTRA), $modo->value, \FFI::addr($saida)));
        try {
            self::assertSame($cep->ponteiroNativo(), $ffi->cast('uintptr_t', $saida)->cdata);
        } finally {
            $ffi->cep_fechar($saida);
        }
        // A referência extra foi solta; a instância do SDK continua respondendo.
        self::assertSame('SP', $cep->buscar('01310-100')?->uf);
    }

    public function testModosDiferentesSaoInstanciasDiferentes(): void
    {
        $arquivo = $this->abrir(self::AMOSTRA, Modo::Arquivo);
        $memoria = $this->abrir(self::AMOSTRA, Modo::Memoria);

        self::assertNotSame($arquivo, $memoria);
        self::assertNotSame($arquivo->ponteiroNativo(), $memoria->ponteiroNativo());
    }

    public function testDepoisDeFecharAbrirDevolveInstanciaNova(): void
    {
        $a = Cep::abrir(self::AMOSTRA);
        $a->fechar();
        $b = $this->abrir(self::AMOSTRA);

        self::assertNotSame($a, $b);
        self::assertTrue($b->aberta());
    }
}
