# cep-ffi

> [!WARNING]
> **Versão alfa, em testes.** Ainda não é indicado para uso em produção. A ABI segue a versão `CEP_ABI_MAJOR/MINOR`, mas pode mudar enquanto o projeto estiver em alfa.

ABI em C do motor de CEP. É o núcleo que todos os SDKs em [`sdks/`](../sdks/README.md) chamam: uma biblioteca nativa (`libcep.dylib`, `libcep.so`, `cep.dll`) e um cabeçalho, [`include/cep.h`](include/cep.h).

<img src="imagens/infografico-abi.png" alt="Uma biblioteca em C, quatro linguagens por cima: os SDKs de C#, Java, Node.js e PHP chamam a libcep, que guarda uma cópia da base por processo e consulta no modo arquivo (1,31 µs) ou em memória (188 ns)" width="100%">

Os comandos abaixo rodam dentro de `cep-ffi/`.

```sh
cargo build --release          # target/release/libcep.{dylib,so,a}
./testes/rodar.sh              # confere o cep.h e roda o teste em C
SANITIZE=1 ./testes/rodar.sh   # idem, também com AddressSanitizer e ThreadSanitizer
```

## O contrato em 6 regras

1. **Handle opaco.** `cep_abrir(caminho, modo, &m)` devolve um `cep_motor *`; `cep_fechar(m)` solta. Cada abertura bem-sucedida pede um fechamento.
2. **Uma instância por base e modo no processo.** Abrir de novo o mesmo arquivo no mesmo modo devolve **o mesmo ponteiro**, sem carregar de novo (registro global com `Weak`: quando o último handle fecha, a instância é liberada). Vale entre threads, e portanto entre `worker_threads` do Node, `AppDomain`s e class loaders, desde que a biblioteca seja a mesma no processo.
3. **Buffer do chamador.** `cep_buscar` escreve os textos (UTF-8, sem `\0`) num buffer seu; `cep_endereco` traz `(inicio, tamanho)` de cada campo. A biblioteca não aloca nada para você liberar. `CEP_BUFFER_RECOMENDADO` (2048) sempre basta; se o buffer for menor que o necessário, volta `CEP_BUFFER_PEQUENO` com `*usado` = o tamanho certo.
4. **Três resultados.** `CEP_TIPO_ENDERECO` (logradouro, complemento, bairro, cidade, UF), `CEP_TIPO_FAIXA` (CEP geral de localidade: só cidade e UF) e `CEP_TIPO_INEXISTENTE` (a função devolve `CEP_INEXISTENTE`).
5. **Erros por código**, mensagem em `cep_ultimo_erro()` (por thread, vale até a próxima chamada). Nenhum pânico atravessa a fronteira: tudo roda em `catch_unwind`, a biblioteca compila com `panic = "unwind"` e um arquivo corrompido vira `CEP_ERRO_FORMATO`.
6. **Versão.** `cep_abi_versao()` = `(maior << 16) | menor`. O SDK recusa maior diferente de `CEP_ABI_MAJOR`. As structs começam com `tamanho` (preencha com `sizeof`) para poderem crescer.

| Código | Valor | Quando |
| :-- | --: | :-- |
| `CEP_OK` | 0 | deu certo (endereço ou faixa) |
| `CEP_INEXISTENTE` | 1 | CEP não existe |
| `CEP_ERRO_ARQUIVO` | -1 | não abriu ou não mapeou o arquivo |
| `CEP_ERRO_FORMATO` | -2 | não é base `.cep`, outra versão ou corrompido |
| `CEP_ERRO_ARGUMENTO` | -3 | ponteiro nulo, modo desconhecido, CEP fora de 0..=99999999, texto que não é CEP, `tamanho` menor que o desta versão |
| `CEP_BUFFER_PEQUENO` | -4 | buffer pequeno; `*usado` diz quanto pedir |
| `CEP_ERRO_INTERNO` | -99 | pânico capturado |

Funções: `cep_abi_versao`, `cep_abrir`, `cep_fechar`, `cep_buscar`, `cep_normalizar` (texto "01310-100" para o inteiro 1310100), `cep_informacoes` (modo, nº de CEPs, memória) e `cep_ultimo_erro`.

## Modos

- `CEP_ARQUIVO` (0): consulta direto do arquivo mapeado. Abre em cerca de 0,6 ms na base nacional (sem decodificar nada para a memória); as páginas são compartilhadas pelo sistema entre processos. Padrão para PHP-FPM, gunicorn e outros ambientes com muitos processos.
- `CEP_MEMORIA` (1): decodifica a base uma vez (~0,3 s e ~29 MB na base nacional) e consulta bem mais rápido (chamada de C: ~190 ns contra ~1,3 µs no modo arquivo). Use num processo de vida longa (.NET, JVM, Node), com o singleton da linguagem por cima do registro do motor.

## Recarregar a base

<img src="imagens/infografico-registro.png" alt="O registro: threads, workers, class loaders e novas aberturas da mesma base recebem a mesma instância; trocar a base por rename cria uma instância nova, e recarregar() passa a usá-la" width="100%">


O SDK faz `recarregar()` assim: `cep_abrir` do arquivo novo, troca atômica da referência, `cep_fechar` do antigo. A chave do registro é o caminho canônico **mais** dispositivo, inode, tamanho e data de modificação; então uma base trocada no mesmo caminho abre uma instância nova, e quem ainda segura a antiga continua respondendo com ela até fechar.

**Troque o arquivo por `rename`** (gere em `base.cep.tmp` e renomeie para `base.cep`). Sobrescrever no lugar um arquivo que está mapeado no modo arquivo pode derrubar o processo com `SIGBUS`; o `rename` preserva os dados de quem já mapeou.

## Arquivos

| Caminho | O que é |
| :-- | :-- |
| `src/lib.rs` | a ABI (fonte da verdade do cabeçalho) |
| `include/cep.h` | gerado pelo cbindgen e versionado; o `rodar.sh` falha se estiver desatualizado |
| `examples/amostra.rs` | gera `testes/amostra.cep` e `testes/amostra-v2.cep` (7 CEPs fictícios, sem dados dos Correios), usados pelos testes daqui e dos SDKs |
| `testes/teste.c` | teste em C: os 3 tipos nos 2 modos, buffer pequeno, instância única, recarregar, arquivo corrompido, 8 threads |
