<?php
// Script de opcache.preload usado pelo PreloadTest (mesmo formato recomendado no README).
require __DIR__ . '/../../vendor/autoload.php';
\Cep\Preload::carregar();
if (($base = getenv('CEP_FIXAR')) !== false && $base !== '') {
    \Cep\Preload::fixar($base);
}
