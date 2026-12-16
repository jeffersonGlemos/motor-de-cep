# SDK PHP do motor de CEP

> [!WARNING]
> **Versão alfa, em testes.** Ainda não é indicado para uso em produção: a API pode mudar entre versões. Os pacotes serão publicados no Packagist, o repositório padrão da linguagem, numa próxima etapa; por enquanto, compile a partir deste repositório.

Consulta de CEP local, sem banco de dados: o SDK chama a biblioteca nativa do motor (`libcep`, crate [`cep-ffi`](../../cep-ffi/README.md)) pela extensão **FFI** do PHP e lê uma base `.cep` (6,7 MB para o Brasil inteiro). Usa o modo arquivo (mmap) por padrão, uma instância por base e modo no processo.

```php
use Cep\Cep;

$cep = Cep::abrir('/dados/brasil.cep');      // Modo::Arquivo (mmap) é o padrão
$e = $cep->buscar('01310-100');              // ?Cep\Endereco

$e->tipo;         // TipoEndereco::Endereco ou TipoEndereco::Faixa
$e->cep;          // "01310-100"
$e->logradouro;   // "Avenida Paulista"
$e->complemento;  // "de 612 a 1510 - lado par"
$e->bairro;       // "Bela Vista"
$e->cidade;       // "São Paulo"
$e->uf;           // "SP"
```

## API

| Chamada | O que faz |
| :-- | :-- |
| `Cep::abrir(string $caminho, Modo $modo = Modo::Arquivo): Cep` | Abre a base. Idempotente por caminho canônico e modo: dentro do processo devolve a mesma instância PHP, e a biblioteca devolve o mesmo handle nativo. Falha: `CepException` com o código da ABI (`Abi::CEP_ERRO_ARQUIVO`, `Abi::CEP_ERRO_FORMATO`). |
| `$cep->buscar(string $cep): ?Endereco` | `"01310-100"`, `"01310100"` e `" 01.310-100 "` valem (normalização do `cep_normalizar`). `null` se o CEP não existe; `\InvalidArgumentException` se o texto não é CEP. |
| `$cep->recarregar(?string $novoCaminho = null): void` | Abre a base nova (o mesmo caminho, se `null`), troca o handle e fecha o antigo. Se a nova não abrir, lança e a antiga continua valendo. |
| `$cep->fechar(): void` | Solta o handle (idempotente). O `__destruct` também fecha. |
| `$cep->info(): Info` | Caminho, modo, nº de CEPs, memória (bytes das estruturas ou tamanho do arquivo mapeado) e versão da ABI. |
| `$cep->ponteiroNativo(): int` | Endereço do `cep_motor*`, para diagnóstico. |

`Endereco` é imutável (`readonly`) e implementa `JsonSerializable`. No tipo `Faixa` (CEP geral de localidade) só vêm `cidade` e `uf`; os campos que a base não tem são string vazia.

Detalhes do contrato que o SDK cumpre:

- confere `cep_abi_versao()` ao carregar e recusa uma biblioteca com versão maior diferente de 1;
- preenche `tamanho` das structs com `FFI::sizeof`;
- reaproveita, por instância, a struct de resultado e um buffer de `CEP_BUFFER_RECOMENDADO` (2048) bytes: `buscar()` não aloca memória C. Se um dia vier `CEP_BUFFER_PEQUENO`, o buffer cresce para o tamanho pedido e a consulta se repete;
- lê os 5 textos com um único `FFI::string` e `substr` pelos `(inicio, tamanho)`.

## O cabeçalho do FFI

O contrato é o [`cep-ffi/include/cep.h`](../../cep-ffi/include/cep.h), gerado pelo cbindgen. O parser de C do PHP FFI não tem pré-processador: recusa `#include`, `#ifndef`, `#ifdef __cplusplus` e `extern "C"`, e não transforma `#define` em nada utilizável. Por isso:

- [`include/cep-ffi.h`](include/cep-ffi.h) é **gerado** do `cep.h` por `php bin/gerar-cabecalho.php` (`composer cabecalho`): tira comentários, diretivas e o bloco `extern "C"`, e mantém typedefs, structs e protótipos como estão. É esse arquivo que vai para `FFI::cdef()`/`FFI::load()`;
- os `#define CEP_*` viram constantes da classe [`Cep\Abi`](src/Abi.php), com os mesmos nomes;
- o `CabecalhoTest` falha se o `cep-ffi.h` ou as constantes divergirem do `cep.h` (`composer cabecalho:conferir` faz a 1ª conferência fora do PHPUnit).

Uma consequência do PHP FFI: ele não converte string PHP em `const uint8_t *`, então o texto do CEP é copiado com `FFI::memcpy` para um buffer nativo de 64 bytes antes do `cep_normalizar`.

## O que o ambiente precisa

1. **Extensão FFI** (`php -m | grep FFI`). Vem compilada no PHP do Homebrew e na maioria das imagens oficiais; no Debian/Ubuntu é `--with-ffi` ou o pacote da distribuição.
2. **`ffi.enable`**:
   - `preload` (padrão do php.ini, **recomendado em produção**): no FPM, o FFI só pode ser montado no `opcache.preload`. No CLI esse valor já libera o FFI (por isso testes e comandos `artisan` funcionam sem mudar nada);
   - `true`: libera `FFI::cdef()` em qualquer lugar. Funciona sem preload, mas cada requisição FPM relê o cabeçalho (~30 µs, `extras.ffi_cdef` no benchmark) e qualquer código da aplicação pode chamar C.
3. **A biblioteca nativa**, procurada nesta ordem:
   1. `\Cep\Biblioteca::usar('/opt/cep/libcep.so')`, antes do primeiro `Cep::abrir()`;
   2. a variável de ambiente **`CEP_LIB`** (no FPM: `env[CEP_LIB] = /opt/cep/libcep.so` no pool, ou `clear_env = no`);
   3. `lib/` dentro deste pacote ([`lib/LEIA-ME.md`](lib/LEIA-ME.md));
   4. `cep-ffi/target/release/` neste repositório (desenvolvimento).
4. **A base `.cep`**, que não vai em pacote nenhum (direitos dos Correios): gere com `./reproduzir.sh` na raiz do repositório.

### Produção com PHP-FPM: preload

No FPM as variáveis estáticas do PHP zeram a cada requisição. Sem preparo, toda requisição monta o FFI e abre a base de novo. O `opcache.preload` resolve as duas coisas:

```ini
; php.ini (ou conf.d/cep.ini)
ffi.enable = preload
opcache.enable = 1
opcache.preload = /app/preload.php
opcache.preload_user = www-data
```

```php
<?php
// /app/preload.php
require '/app/vendor/autoload.php';

\Cep\Preload::carregar('/opt/cep/libcep.so');   // FFI::load() no escopo "CEP"
\Cep\Preload::fixar('/dados/brasil.cep');       // abre e nunca fecha (opcional, recomendado)
```

- `Preload::carregar()` faz `FFI::load()` com o `cep-ffi.h` e `FFI_SCOPE "CEP"`; nas requisições, `Biblioteca::ffi()` pega o FFI pronto com `FFI::scope('CEP')` (`Biblioteca::origem()` diz `"preload"`).
- `Preload::fixar()` deixa uma referência à base viva no processo. O preload roda no processo mestre antes do fork, então os workers herdam o mapeamento, e o `Cep::abrir()` de cada requisição só consulta o registro do motor: **menos de 1 µs em vez de ~630 µs** na base nacional (`reabrir` contra `abrir_fechar_arquivo`, no benchmark abaixo). Depois de trocar a base por `rename`, as requisições novas já abrem a nova (o registro compara inode, tamanho e data); a antiga fica presa até recarregar o FPM (`kill -USR2`).
- Modo arquivo é o certo aqui: as páginas do mmap são compartilhadas pelo sistema entre todos os workers. Modo memória custaria ~29 MB e ~0,4 s **por worker**.

## Laravel

Um service provider registra a base como singleton do container (não precisa de projeto Laravel para usar o SDK; o trecho é o que vai no seu):

```php
<?php
// app/Providers/CepServiceProvider.php
namespace App\Providers;

use Cep\Cep;
use Cep\Modo;
use Illuminate\Support\ServiceProvider;

final class CepServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->singleton(Cep::class, fn () => Cep::abrir(
            config('cep.base', storage_path('cep/brasil.cep')),
            config('cep.modo') === 'memoria' ? Modo::Memoria : Modo::Arquivo,
        ));
    }
}
```

```php
// routes/api.php
Route::get('/cep/{cep}', function (string $cep, \Cep\Cep $base) {
    try {
        $e = $base->buscar($cep);
    } catch (\InvalidArgumentException) {
        abort(422, 'CEP inválido');
    }

    return $e ?? abort(404);   // Endereco é JsonSerializable
});
```

Registre o provider em `bootstrap/providers.php` (Laravel 11+) e, em produção com FPM, use o preload acima (`require base_path('vendor/autoload.php')` no `preload.php`).

### Octane, Swoole e RoadRunner

Num processo longo o singleton sobrevive entre requisições, então o **modo memória** compensa: carga única (~0,4 s na base nacional), consulta mais rápida e nada de abrir por requisição. Configure `cep.modo = memoria`. Cada worker do Octane é um processo e monta a sua cópia (~29 MB cada); com muitos workers, avalie ficar no modo arquivo.

Para trocar a base sem reiniciar: gere `brasil.cep.tmp`, faça `rename()` para `brasil.cep` e chame `app(Cep::class)->recarregar()` em cada worker (por exemplo num listener de `Laravel\Octane\Events\RequestReceived` que confere o `filemtime`, ou com `php artisan octane:reload`). Nunca sobrescreva o arquivo no lugar: no modo arquivo isso pode derrubar o processo com `SIGBUS`.

## Desenvolvimento

```sh
cd sdks/php
composer install
composer test                 # vendor/bin/phpunit
php examples/consultar.php    # usa cep-ffi/testes/amostra.cep
php examples/consultar.php /caminho/brasil.cep 01310-100 70040-010
CEP_BASE=/caminho/base.cep composer bench   # ver Benchmark
```

Os testes usam as bases de amostra do `cep-ffi` (7 CEPs fictícios) e cobrem: os 3 resultados (endereço, faixa, inexistente) nos 2 modos, CEP inválido, buffer pequeno, arquivo ausente e corrompido, instância única (mesma instância PHP e mesmo ponteiro nativo, inclusive com uma abertura direta pela ABI), recarregar depois de `rename` da v2 sobre uma cópia temporária, o caminho do `opcache.preload` (num PHP separado) e o `cep-ffi.h` contra o `cep.h`.

## Benchmark

> **Aviso:** todos os números foram medidos num **Mac mini M4** (Apple Silicon, arm64). As medições em **x86-64** (x64/amd64, servidores Intel e AMD) ainda estão por vir.

<img src="imagens/infografico-resumo.png" alt="SDK PHP em números" width="100%">

<img src="imagens/infografico-tempo.png" alt="Tempo de uma consulta no SDK PHP contra Rust direto e PostgreSQL" width="100%">

<img src="imagens/infografico-fronteira.png" alt="Quanto a ponte do PHP soma a cada consulta" width="100%">

| Medida | PHP | C pela ABI (referência) |
| :-- | --: | --: |
| Chamada vazia (`cep_abi_versao`) | 41,7 ns | 0,8 ns |
| Consulta por número, memória | 1.291 ns | 188 ns |
| Consulta por texto, memória | 1.538 ns | 214 ns |
| Consulta por número, arquivo | 2.591 ns | 1.315 ns |
| Consulta por texto, arquivo | 3.179 ns | 1.428 ns |
| Carga do modo memória | 473 ms | 427 ms |
| Abrir de novo (mesma instância) | 0,2 µs | 8,0 µs |
| Abrir + fechar, modo arquivo | 633 µs | 576 µs |
| Rust direto, memória / arquivo | — | 69,9 ns / 1.336 ns |

PHP 8.5.11 (CLI, NTS, sem JIT), extensão FFI do PHP. 200.000 CEPs sorteados da base nacional, média por consulta, mediana de 15 rodadas, 2026-12-15, commit `87d58a2`. Roteiro comum: [`sdks/BENCH.md`](../BENCH.md). Números brutos: [`dados/bench.json`](dados/bench.json). Para medir de novo:

```sh
CEP_BASE=/caminho/base.cep php bench/bench.php     # só este SDK
CEP_BASE=/caminho/base.cep ../bench.sh   # referência, os 4 SDKs e as imagens, um de cada vez
```

A carga de consultas sai de `cep-ffi/examples/consultas.rs` e não vai para o repositório. A máquina não estava parada durante a medição (outros programas abertos, load average perto de 3,6); os números variam alguns por cento entre execuções.

## Pormenores

Coisas que encontramos ao construir e medir este SDK e que não aparecem só lendo a API:

- **O PHP FFI não lê o `cep.h` como está.** O parser dele recusa `#include`, `#define`, comentários e o bloco `extern "C"`. Por isso existe `include/cep-ffi.h`, gerado do `cep.h` por `bin/gerar-cabecalho.php`, e as constantes viram constantes de classe em `src/Abi.php`. Um teste falha se os dois saírem de sincronia.
- **String do PHP não vira `const uint8_t*`.** O texto do CEP é copiado para um buffer nativo de 64 bytes antes de `cep_normalizar`. `buscar()` também aceita `int` (0 a 99999999), que pula a normalização.
- **No PHP-FPM, "estático por processo" é, na prática, "por requisição".** As variáveis estáticas zeram a cada requisição. Sem preparo, cada requisição abre e fecha a base (`abrir_fechar_arquivo`, na tabela acima) e ainda paga o `FFI::cdef()`. `Preload::fixar()` abre a base no `opcache.preload`, no processo mestre antes do fork, e nunca fecha. Os workers herdam o mapeamento e a abertura vira só o `reabrir`. O preço: depois de trocar a base por `rename`, a antiga fica presa na memória até recarregar o FPM.
- **`ffi.enable=preload` é o padrão.** No CLI isso já libera o FFI; no FPM, o FFI só funciona pelo preload, a menos que você ponha `ffi.enable=true` (não recomendado em produção).
- **Medido sem JIT.** O PHP CLI vem com `opcache.enable_cli` desligado; o campo `linguagem` do `bench.json` registra isso. O bench sobe o `memory_limit` para 1 GB sozinho, porque as listas de 200 mil strings passam dos 128 MB padrão.
- **Campos ausentes vêm como string vazia**, nunca `null` (logradouro, complemento e bairro na faixa; complemento na maioria dos CEPs).
- **Boa parte do tempo é do lado PHP.** Montar as 5 strings e o objeto `Endereco` custa mais que a consulta no motor; `extras.cep_buscar_cru_*` no `bench.json` mostra a chamada crua, sem o objeto.
