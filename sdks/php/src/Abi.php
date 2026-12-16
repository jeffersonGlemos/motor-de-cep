<?php

declare(strict_types=1);

namespace Cep;

/**
 * Os #define do cep.h como constantes de classe (o PHP FFI não lê #define).
 *
 * Mesmos nomes e valores do cabeçalho; o teste CabecalhoTest compara com o cep.h para que
 * uma versão nova da ABI não passe despercebida.
 */
final class Abi
{
    public const CEP_ABI_MAJOR = 1;
    public const CEP_ABI_MINOR = 0;

    public const CEP_OK = 0;
    public const CEP_INEXISTENTE = 1;
    public const CEP_ERRO_ARQUIVO = -1;
    public const CEP_ERRO_FORMATO = -2;
    public const CEP_ERRO_ARGUMENTO = -3;
    public const CEP_BUFFER_PEQUENO = -4;
    public const CEP_ERRO_INTERNO = -99;

    public const CEP_ARQUIVO = 0;
    public const CEP_MEMORIA = 1;

    public const CEP_TIPO_INEXISTENTE = 0;
    public const CEP_TIPO_ENDERECO = 1;
    public const CEP_TIPO_FAIXA = 2;

    public const CEP_BUFFER_RECOMENDADO = 2048;

    private function __construct()
    {
    }
}
