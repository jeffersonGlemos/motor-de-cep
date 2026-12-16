<?php

declare(strict_types=1);

namespace Cep\Testes;

use Cep\Cep;
use Cep\CepException;
use Cep\Modo;
use PHPUnit\Framework\Attributes\DataProvider;

/** Troca da base por rename(), como o README do cep-ffi manda. */
final class RecarregarTest extends BaseDeTeste
{
    #[DataProvider('modos')]
    public function testRecarregarDepoisDoRename(Modo $modo): void
    {
        $base = $this->dirTemp() . '/base.cep';
        copy(self::AMOSTRA, $base);

        $cep = $this->abrir($base, $modo);
        $antes = $cep->ponteiroNativo();
        self::assertSame('AVENIDA PAULISTA', $cep->buscar('01310-100')?->logradouro);

        // Gera a v2 ao lado e renomeia por cima: quem já abriu continua com a v1.
        copy(self::AMOSTRA_V2, $base . '.tmp');
        rename($base . '.tmp', $base);
        self::assertSame('AVENIDA PAULISTA', $cep->buscar('01310-100')?->logradouro);

        $cep->recarregar();

        self::assertSame('AVENIDA PAULISTA (V2)', $cep->buscar('01310-100')?->logradouro);
        self::assertNotSame($antes, $cep->ponteiroNativo());
        // O singleton continua apontando para a mesma instância PHP, já com a base nova.
        self::assertSame($cep, Cep::abrir($base, $modo));
    }

    #[DataProvider('modos')]
    public function testRecarregarComOutroCaminho(Modo $modo): void
    {
        $cep = $this->abrir(self::AMOSTRA, $modo);
        $cep->recarregar(self::AMOSTRA_V2);

        self::assertSame('AVENIDA PAULISTA (V2)', $cep->buscar('01310-100')?->logradouro);
        self::assertSame(realpath(self::AMOSTRA_V2), $cep->info()->caminho);
        self::assertSame($cep, Cep::abrir(self::AMOSTRA_V2, $modo));
    }

    public function testRecarregarComArquivoRuimMantemABaseAntiga(): void
    {
        $cep = $this->abrir(self::AMOSTRA);
        $antes = $cep->ponteiroNativo();

        try {
            $cep->recarregar($this->dirTemp() . '/nao-existe.cep');
            self::fail('deveria lançar');
        } catch (CepException) {
        }

        self::assertSame($antes, $cep->ponteiroNativo());
        self::assertSame('AVENIDA PAULISTA', $cep->buscar('01310-100')?->logradouro);
    }

    public function testRecarregarSemMudancaMantemOMesmoPonteiro(): void
    {
        $cep = $this->abrir(self::AMOSTRA);
        $antes = $cep->ponteiroNativo();
        $cep->recarregar();

        self::assertSame($antes, $cep->ponteiroNativo());
        self::assertSame('SP', $cep->buscar('01310-100')?->uf);
    }
}
