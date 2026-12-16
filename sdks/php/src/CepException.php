<?php

declare(strict_types=1);

namespace Cep;

/**
 * Falha do motor: arquivo que não abre, base inválida, biblioteca incompatível, erro interno.
 * O código da exceção é o código da ABI (Abi::CEP_ERRO_*), quando houver um.
 *
 * CEP mal formado não cai aqui: é \InvalidArgumentException.
 */
final class CepException extends \RuntimeException
{
}
