<?php

declare(strict_types=1);

namespace Cep;

/**
 * Resultado de {@see Cep::buscar()}. Campos que a base não tem vêm como string vazia
 * (no tipo faixa: logradouro, complemento e bairro; complemento na maioria dos CEPs).
 */
final readonly class Endereco implements \JsonSerializable
{
    public function __construct(
        public TipoEndereco $tipo,
        /** Formatado com hífen: "01310-100". */
        public string $cep,
        public string $logradouro,
        public string $complemento,
        public string $bairro,
        public string $cidade,
        /** Sigla, 2 letras. */
        public string $uf,
    ) {
    }

    /** @return array{tipo: string, cep: string, logradouro: string, complemento: string, bairro: string, cidade: string, uf: string} */
    public function jsonSerialize(): array
    {
        return [
            'tipo' => $this->tipo->value,
            'cep' => $this->cep,
            'logradouro' => $this->logradouro,
            'complemento' => $this->complemento,
            'bairro' => $this->bairro,
            'cidade' => $this->cidade,
            'uf' => $this->uf,
        ];
    }
}
