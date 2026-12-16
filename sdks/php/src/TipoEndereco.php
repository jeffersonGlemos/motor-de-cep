<?php

declare(strict_types=1);

namespace Cep;

/** O que o CEP é na base. CEP inexistente não tem tipo: {@see Cep::buscar()} devolve null. */
enum TipoEndereco: string
{
    /** Endereço completo: logradouro, complemento, bairro, cidade e UF. */
    case Endereco = 'endereco';

    /** CEP geral de localidade (faixa do município): só cidade e UF. */
    case Faixa = 'faixa';
}
