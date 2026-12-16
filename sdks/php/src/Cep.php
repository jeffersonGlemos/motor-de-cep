<?php

declare(strict_types=1);

namespace Cep;

use FFI;
use FFI\CData;

/**
 * Uma base .cep aberta.
 *
 *     $cep = Cep::abrir('/dados/brasil.cep');         // modo arquivo (mmap), o padrão
 *     $e = $cep->buscar('01310-100');                 // ?Endereco
 *
 * {@see abrir()} é idempotente por caminho e modo: dentro do processo PHP devolve a mesma
 * instância, e a biblioteca nativa devolve o mesmo handle (o registro global do cep-ffi).
 *
 * Cada instância reaproveita os mesmos buffers nativos entre consultas (a struct de
 * resultado, CEP_BUFFER_RECOMENDADO bytes para os textos e 64 bytes para o CEP de entrada):
 * buscar() não aloca memória C.
 * Não é para uso simultâneo por várias threads do PHP (ZTS/parallel): cada thread abre a sua.
 */
final class Cep
{
    /** @var array<string, self> instâncias abertas, por caminho canônico + modo */
    private static array $abertas = [];

    private readonly FFI $ffi;

    /** cep_motor*; null depois de fechar() */
    private ?CData $handle;

    private string $chave;

    /** cep_endereco reaproveitado */
    private readonly CData $resultado;
    private readonly int $tamanhoResultado;

    /** uint8_t[cap]: textos do resultado */
    private CData $buf;
    private int $cap;

    /** uint8_t[ENTRADA]: o texto do CEP para cep_normalizar */
    private const ENTRADA = 64;
    private readonly CData $entrada;

    /** size_t e uint32_t de saída */
    private readonly CData $usado;
    private readonly CData $numero;

    private function __construct(private string $caminho, private readonly Modo $modo)
    {
        $this->caminho = realpath($caminho) ?: $caminho;
        $this->ffi = Biblioteca::ffi();
        $this->handle = self::abrirNativo($this->ffi, $caminho, $modo);
        $this->chave = self::chave($caminho, $modo);

        $this->resultado = $this->ffi->new('cep_endereco');
        $this->tamanhoResultado = FFI::sizeof($this->resultado);
        $this->cap = Abi::CEP_BUFFER_RECOMENDADO;
        $this->buf = $this->ffi->new("uint8_t[{$this->cap}]");
        $this->entrada = $this->ffi->new('uint8_t[' . self::ENTRADA . ']');
        $this->usado = $this->ffi->new('size_t');
        $this->numero = $this->ffi->new('uint32_t');
    }

    /**
     * Abre a base (ou devolve a que já está aberta neste processo com o mesmo caminho e modo).
     *
     * @throws CepException arquivo que não abre (código CEP_ERRO_ARQUIVO), que não é base .cep
     *                      (CEP_ERRO_FORMATO), ou libcep ausente/incompatível
     */
    public static function abrir(string $caminho, Modo $modo = Modo::Arquivo): self
    {
        $chave = self::chave($caminho, $modo);
        $existente = self::$abertas[$chave] ?? null;
        if ($existente !== null && $existente->handle !== null) {
            return $existente;
        }

        return self::$abertas[$chave] = new self($caminho, $modo);
    }

    /**
     * Consulta um CEP: "01310-100", "01310100", " 01.310-100 " (8 dígitos; "-", "." e espaços
     * como separadores) ou o inteiro 1310100 (0 a 99999999), que dispensa a normalização.
     *
     * @return Endereco|null null se o CEP não existe na base (nem como faixa de município)
     *
     * @throws \InvalidArgumentException CEP mal formado
     */
    public function buscar(string|int $cep): ?Endereco
    {
        $handle = $this->handleAberto();
        $ffi = $this->ffi;

        if (is_int($cep)) {
            if ($cep < 0 || $cep > 99999999) {
                throw new \InvalidArgumentException("CEP inválido: {$cep}");
            }
            return $this->consultar($handle, $cep);
        }

        // cep_normalizar recebe const uint8_t*: o PHP FFI não converte string para uint8_t*,
        // então o texto é copiado para um buffer nativo (o fixo, ou um maior só se precisar).
        $n = strlen($cep);
        if ($n === 0) {
            throw new \InvalidArgumentException('CEP inválido: ""');
        }
        $entrada = $n <= self::ENTRADA ? $this->entrada : $ffi->new("uint8_t[{$n}]");
        FFI::memcpy($entrada, $cep, $n);
        if ($ffi->cep_normalizar($entrada, $n, FFI::addr($this->numero)) !== Abi::CEP_OK) {
            throw new \InvalidArgumentException("CEP inválido: \"{$cep}\"");
        }
        return $this->consultar($handle, $this->numero->cdata);
    }

    private function consultar(CData $handle, int $numero): ?Endereco
    {
        $ffi = $this->ffi;
        $r = $this->resultado;
        while (true) {
            $r->tamanho = $this->tamanhoResultado;
            $rc = $ffi->cep_buscar($handle, $numero, FFI::addr($r), $this->buf, $this->cap, FFI::addr($this->usado));
            if ($rc !== Abi::CEP_BUFFER_PEQUENO) {
                break;
            }
            // Não acontece com CEP_BUFFER_RECOMENDADO, mas o contrato permite: cresce e repete.
            $this->cap = max($this->cap * 2, (int) $this->usado->cdata);
            $this->buf = $ffi->new("uint8_t[{$this->cap}]");
        }

        if ($rc === Abi::CEP_INEXISTENTE) {
            return null;
        }
        if ($rc !== Abi::CEP_OK) {
            throw $this->erro($rc, 'cep_buscar');
        }

        $t = FFI::string($this->buf, $this->usado->cdata);

        return new Endereco(
            tipo: $r->tipo === Abi::CEP_TIPO_FAIXA ? TipoEndereco::Faixa : TipoEndereco::Endereco,
            cep: sprintf('%05d-%03d', intdiv($numero, 1000), $numero % 1000),
            logradouro: substr($t, $r->logradouro->inicio, $r->logradouro->tamanho),
            complemento: substr($t, $r->complemento->inicio, $r->complemento->tamanho),
            bairro: substr($t, $r->bairro->inicio, $r->bairro->tamanho),
            cidade: substr($t, $r->cidade->inicio, $r->cidade->tamanho),
            uf: substr($t, $r->uf->inicio, $r->uf->tamanho),
        );
    }

    /**
     * Troca a base sem derrubar consultas: abre a nova (mesmo caminho, se null), troca o handle
     * e fecha o antigo. Se a nova não abrir, lança e a antiga continua valendo.
     *
     * Para trocar o arquivo no mesmo caminho, gere em base.cep.tmp e faça rename() para
     * base.cep: sobrescrever no lugar um arquivo mapeado pode derrubar o processo (SIGBUS).
     */
    public function recarregar(?string $novoCaminho = null): void
    {
        $antigo = $this->handleAberto();
        $caminho = $novoCaminho ?? $this->caminho;
        $novo = self::abrirNativo($this->ffi, $caminho, $this->modo);

        if ((self::$abertas[$this->chave] ?? null) === $this) {
            unset(self::$abertas[$this->chave]);
        }
        $this->handle = $novo;
        $this->caminho = realpath($caminho) ?: $caminho;
        $this->chave = self::chave($caminho, $this->modo);
        self::$abertas[$this->chave] = $this;

        $this->ffi->cep_fechar($antigo);
    }

    /** Solta o handle. Idempotente; buscar() depois disso lança \LogicException. */
    public function fechar(): void
    {
        if ($this->handle === null) {
            return;
        }
        $h = $this->handle;
        $this->handle = null;
        if ((self::$abertas[$this->chave] ?? null) === $this) {
            unset(self::$abertas[$this->chave]);
        }
        $this->ffi->cep_fechar($h);
    }

    public function aberta(): bool
    {
        return $this->handle !== null;
    }

    public function info(): Info
    {
        $i = $this->ffi->new('cep_info');
        $i->tamanho = FFI::sizeof($i);
        $rc = $this->ffi->cep_informacoes($this->handleAberto(), FFI::addr($i));
        if ($rc !== Abi::CEP_OK) {
            throw $this->erro($rc, 'cep_informacoes');
        }

        return new Info(
            caminho: $this->caminho,
            modo: Modo::from($i->modo),
            ceps: $i->ceps,
            memoria: $i->memoria,
            versaoAbi: Biblioteca::versaoAbi(),
        );
    }

    /**
     * Endereço do handle nativo (cep_motor*), para diagnóstico: duas aberturas da mesma base
     * no mesmo modo dão o mesmo número, mesmo vindas de instâncias PHP diferentes.
     */
    public function ponteiroNativo(): int
    {
        return $this->ffi->cast('uintptr_t', $this->handleAberto())->cdata;
    }

    public function __destruct()
    {
        $this->fechar();
    }

    private function handleAberto(): CData
    {
        return $this->handle ?? throw new \LogicException('A base foi fechada; abra de novo com Cep::abrir().');
    }

    private static function abrirNativo(FFI $ffi, string $caminho, Modo $modo): CData
    {
        $saida = $ffi->new('cep_motor*');
        $rc = $ffi->cep_abrir($caminho, $modo->value, FFI::addr($saida));
        if ($rc !== Abi::CEP_OK || FFI::isNull($saida)) {
            $msg = self::ultimoErro($ffi);
            throw new CepException("Não foi possível abrir {$caminho} ({$modo->name}): " . ($msg !== '' ? $msg : "código {$rc}"), $rc);
        }

        return $saida;
    }

    /** cep_ultimo_erro(): o PHP FFI já converte o retorno const char* em string PHP. */
    private static function ultimoErro(FFI $ffi): string
    {
        $m = $ffi->cep_ultimo_erro();

        return $m instanceof CData ? FFI::string($m) : (string) $m;
    }

    private static function chave(string $caminho, Modo $modo): string
    {
        $real = realpath($caminho);

        return ($real !== false ? $real : $caminho) . "\0" . $modo->value;
    }

    private function erro(int $rc, string $funcao): CepException
    {
        $msg = self::ultimoErro($this->ffi);

        return new CepException("{$funcao} devolveu {$rc}" . ($msg !== '' ? ": {$msg}" : ''), $rc);
    }
}
