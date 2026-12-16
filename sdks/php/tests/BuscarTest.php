<?php

declare(strict_types=1);

namespace Cep\Testes;

use Cep\Abi;
use Cep\Cep;
use Cep\CepException;
use Cep\Modo;
use Cep\TipoEndereco;
use PHPUnit\Framework\Attributes\DataProvider;

final class BuscarTest extends BaseDeTeste
{
    #[DataProvider('modos')]
    public function testEnderecoCompleto(Modo $modo): void
    {
        $e = $this->abrir(self::AMOSTRA, $modo)->buscar('01310-100');

        self::assertNotNull($e);
        self::assertSame(TipoEndereco::Endereco, $e->tipo);
        self::assertSame('01310-100', $e->cep);
        self::assertSame('AVENIDA PAULISTA', $e->logradouro);
        self::assertSame('', $e->complemento);
        self::assertSame('BELA VISTA', $e->bairro);
        self::assertSame('São Paulo', $e->cidade);
        self::assertSame('SP', $e->uf);
    }

    #[DataProvider('modos')]
    public function testEnderecoComComplementoEAcentos(Modo $modo): void
    {
        $cep = $this->abrir(self::AMOSTRA, $modo);

        self::assertSame('lado par', $cep->buscar('01310200')?->complemento);

        $rio = $cep->buscar('22021-001');
        self::assertSame(TipoEndereco::Endereco, $rio?->tipo);
        self::assertSame('AVENIDA ATLÂNTICA', $rio->logradouro);
        self::assertSame('Rio de Janeiro', $rio->cidade);
        self::assertSame('RJ', $rio->uf);
    }

    #[DataProvider('modos')]
    public function testFaixaDeMunicipio(Modo $modo): void
    {
        $cep = $this->abrir(self::AMOSTRA, $modo);

        foreach ([['37800-000', '37800-000'], ['37805555', '37805-555']] as [$consulta, $formatado]) {
            $e = $cep->buscar($consulta);
            self::assertNotNull($e, $consulta);
            self::assertSame(TipoEndereco::Faixa, $e->tipo);
            self::assertSame($formatado, $e->cep);
            self::assertSame('Guaxupé', $e->cidade);
            self::assertSame('MG', $e->uf);
            self::assertSame('', $e->logradouro);
            self::assertSame('', $e->bairro);
        }
    }

    #[DataProvider('modos')]
    public function testInexistenteDevolveNull(Modo $modo): void
    {
        $cep = $this->abrir(self::AMOSTRA, $modo);
        self::assertNull($cep->buscar('99999999'));
        self::assertNull($cep->buscar('00000-000'));
    }

    public function testAceitaSeparadores(): void
    {
        $cep = $this->abrir(self::AMOSTRA);
        self::assertSame('01310-100', $cep->buscar(' 01.310-100 ')?->cep);
    }

    /** @return iterable<string, array{string}> */
    public static function cepsInvalidos(): iterable
    {
        yield 'vazio' => [''];
        yield 'letras' => ['abc'];
        yield '7 digitos' => ['0131010'];
        yield '9 digitos' => ['013101000'];
        yield 'letra no meio' => ['01310-10a'];
        yield 'barra' => ['01310/100'];
        yield 'longo demais' => [str_repeat('1', 5000)];
    }

    #[DataProvider('cepsInvalidos')]
    public function testCepInvalidoLancaInvalidArgument(string $texto): void
    {
        $cep = $this->abrir(self::AMOSTRA);
        $this->expectException(\InvalidArgumentException::class);
        $cep->buscar($texto);
    }

    public function testBufferPequenoCresceERepete(): void
    {
        $cep = $this->abrir(self::AMOSTRA);
        // Força um buffer de 4 bytes: a 1ª chamada volta CEP_BUFFER_PEQUENO com o tamanho certo.
        $r = new \ReflectionObject($cep);
        $ffi = \Cep\Biblioteca::ffi();
        $r->getProperty('cap')->setValue($cep, 4);
        $r->getProperty('buf')->setValue($cep, $ffi->new('uint8_t[4]'));

        self::assertSame('AVENIDA PAULISTA', $cep->buscar('01310-100')?->logradouro);
        self::assertGreaterThan(4, $r->getProperty('cap')->getValue($cep));
    }

    public function testInfo(): void
    {
        foreach ([Modo::Arquivo, Modo::Memoria] as $modo) {
            $info = $this->abrir(self::AMOSTRA, $modo)->info();
            self::assertSame($modo, $info->modo);
            self::assertSame(7, $info->ceps);
            self::assertGreaterThan(0, $info->memoria);
            self::assertSame(realpath(self::AMOSTRA), $info->caminho);
            self::assertSame('1.0', $info->versaoAbi);
        }
    }

    public function testArquivoQueNaoExiste(): void
    {
        try {
            Cep::abrir($this->dirTemp() . '/nao-existe.cep');
            self::fail('deveria lançar');
        } catch (CepException $e) {
            self::assertSame(Abi::CEP_ERRO_ARQUIVO, $e->getCode());
        }
    }

    public function testArquivoQueNaoEBaseCep(): void
    {
        $lixo = $this->dirTemp() . '/lixo.cep';
        file_put_contents($lixo, str_repeat("isto não é uma base\n", 100));
        try {
            Cep::abrir($lixo);
            self::fail('deveria lançar');
        } catch (CepException $e) {
            self::assertSame(Abi::CEP_ERRO_FORMATO, $e->getCode());
        }
    }

    public function testFecharEIdempotenteEBuscarDepoisLanca(): void
    {
        $cep = Cep::abrir(self::AMOSTRA);
        $cep->fechar();
        $cep->fechar();
        self::assertFalse($cep->aberta());

        $this->expectException(\LogicException::class);
        $cep->buscar('01310-100');
    }

    public function testEnderecoViraJson(): void
    {
        $json = json_encode($this->abrir(self::AMOSTRA)->buscar('37800-000'), JSON_UNESCAPED_UNICODE);
        self::assertSame(
            '{"tipo":"faixa","cep":"37800-000","logradouro":"","complemento":"","bairro":"","cidade":"Guaxupé","uf":"MG"}',
            $json,
        );
    }
}
