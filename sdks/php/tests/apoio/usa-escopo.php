<?php
// Roda depois do preload: confere que o FFI veio do escopo "CEP" e consulta um CEP.
require __DIR__ . '/../../vendor/autoload.php';
$escopo = \FFI::scope('CEP');
$cep = \Cep\Cep::abrir($argv[1]);
$e = $cep->buscar('01310-100');
echo json_encode(['escopo' => $escopo instanceof \FFI, 'origem' => \Cep\Biblioteca::origem(), 'logradouro' => $e?->logradouro]), "\n";
