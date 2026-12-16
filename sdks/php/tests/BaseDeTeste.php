<?php

declare(strict_types=1);

namespace Cep\Testes;

use Cep\Cep;
use PHPUnit\Framework\TestCase;

/** Bases de amostra do cep-ffi (7 CEPs fictícios) e limpeza das instâncias abertas. */
abstract class BaseDeTeste extends TestCase
{
    protected const AMOSTRA = __DIR__ . '/../../../cep-ffi/testes/amostra.cep';
    protected const AMOSTRA_V2 = __DIR__ . '/../../../cep-ffi/testes/amostra-v2.cep';

    /** @var list<Cep> */
    private array $abertas = [];
    private ?string $dirTemp = null;

    protected function abrir(string $caminho, \Cep\Modo $modo = \Cep\Modo::Arquivo): Cep
    {
        return $this->abertas[] = Cep::abrir($caminho, $modo);
    }

    protected function dirTemp(): string
    {
        if ($this->dirTemp === null) {
            $this->dirTemp = sys_get_temp_dir() . '/cep-php-' . bin2hex(random_bytes(6));
            mkdir($this->dirTemp);
        }

        return $this->dirTemp;
    }

    protected function tearDown(): void
    {
        foreach ($this->abertas as $c) {
            $c->fechar();
        }
        $this->abertas = [];
        if ($this->dirTemp !== null) {
            array_map('unlink', glob($this->dirTemp . '/*') ?: []);
            rmdir($this->dirTemp);
            $this->dirTemp = null;
        }
    }

    /** @return iterable<string, array{\Cep\Modo}> */
    public static function modos(): iterable
    {
        yield 'arquivo' => [\Cep\Modo::Arquivo];
        yield 'memoria' => [\Cep\Modo::Memoria];
    }
}
