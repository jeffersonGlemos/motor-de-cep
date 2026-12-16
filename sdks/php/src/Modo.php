<?php

declare(strict_types=1);

namespace Cep;

/**
 * Como a base é consultada.
 *
 * - Arquivo (padrão): consulta direto do arquivo mapeado (mmap). Abre na hora e o sistema
 *   operacional compartilha as páginas entre processos: é o modo certo para PHP-FPM, em que
 *   cada worker é um processo.
 * - Memoria: decodifica a base uma vez por processo (~0,3 s e ~29 MB na base nacional) e a
 *   consulta fica bem mais rápida. Só compensa em processo longo (Octane, Swoole, RoadRunner,
 *   workers de fila), em que a carga se paga ao longo de muitas requisições.
 */
enum Modo: int
{
    case Arquivo = Abi::CEP_ARQUIVO;
    case Memoria = Abi::CEP_MEMORIA;
}
