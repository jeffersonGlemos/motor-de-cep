<?php

declare(strict_types=1);

namespace Cep;

/** Metadados de uma base aberta ({@see Cep::info()}). */
final readonly class Info
{
    public function __construct(
        public string $caminho,
        public Modo $modo,
        /** CEPs na base, contando os CEPs gerais de localidade. */
        public int $ceps,
        /** Modo memória: bytes das estruturas em memória. Modo arquivo: tamanho do arquivo mapeado. */
        public int $memoria,
        /** Versão da ABI da biblioteca carregada, como "1.0". */
        public string $versaoAbi,
    ) {
    }
}
