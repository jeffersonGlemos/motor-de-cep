/*
 * cep.h: ABI em C do motor de CEP (ADR-0005).
 * GERADO pelo cbindgen a partir de cep-ffi/src/lib.rs. Não edite à mão:
 *   cd cep-ffi && cbindgen --config cbindgen.toml --output include/cep.h
 */

#ifndef CEP_H
#define CEP_H

#include <stddef.h>
#include <stdint.h>

// Versão maior da ABI. Um SDK recusa carregar uma biblioteca com versão maior diferente.
#define CEP_ABI_MAJOR 1

// Versão menor da ABI: só cresce com funções novas (compatível para trás).
#define CEP_ABI_MINOR 0

// Deu certo (em `cep_buscar`: o CEP existe, como endereço ou como faixa).
#define CEP_OK 0

// `cep_buscar`: o CEP não existe na base (nem como faixa de município).
#define CEP_INEXISTENTE 1

// Não foi possível abrir ou mapear o arquivo (não existe, sem permissão...).
#define CEP_ERRO_ARQUIVO -1

// O arquivo não é uma base `.cep` válida, é de outra versão ou está corrompido.
#define CEP_ERRO_FORMATO -2

// Argumento inválido: ponteiro nulo, modo desconhecido, CEP fora de 0..=99999999, texto que
// não é CEP, `tamanho` da struct menor que o desta versão.
#define CEP_ERRO_ARGUMENTO -3

// O buffer não comporta os textos; `*usado` traz o tamanho necessário. Nada foi escrito.
#define CEP_BUFFER_PEQUENO -4

// Erro interno (um pânico capturado). A mensagem está em `cep_ultimo_erro()`.
#define CEP_ERRO_INTERNO -99

// Modo arquivo: consulta direto do arquivo mapeado (mmap). Abertura instantânea; memória
// compartilhada pelo sistema entre processos. Padrão para PHP-FPM e similares.
#define CEP_ARQUIVO 0

// Modo memória: o arquivo é decodificado uma vez (~0,3 s, ~29 MB) e a consulta fica ~20x mais
// rápida. Exige uma instância por processo (o registro global garante).
#define CEP_MEMORIA 1

// `cep_endereco.tipo`: CEP inexistente.
#define CEP_TIPO_INEXISTENTE 0

// `cep_endereco.tipo`: endereço completo (logradouro, complemento, bairro, cidade, UF).
#define CEP_TIPO_ENDERECO 1

// `cep_endereco.tipo`: CEP geral de localidade (faixa do município): só cidade e UF.
#define CEP_TIPO_FAIXA 2

// Tamanho de buffer que basta para qualquer CEP: cada um dos 5 textos tem até 255 bytes (o modo
// memória recusa bases com textos maiores), 1.275 no total. Com ele, `CEP_BUFFER_PEQUENO` não
// acontece na prática.
#define CEP_BUFFER_RECOMENDADO 2048

// O que fica por trás de um `cep_motor *` (opaco em C).
typedef struct cep_motor cep_motor;

// Um campo de texto dentro do buffer do chamador: bytes UTF-8 em `buf[inicio .. inicio+tamanho]`,
// sem `\0`. Campo vazio: `tamanho == 0`.
typedef struct cep_campo {
  uint32_t inicio;
  uint32_t tamanho;
} cep_campo;

// Resultado de `cep_buscar`.
//
// Antes de chamar, preencha `tamanho = sizeof(cep_endereco)`: é o que deixa a struct crescer
// em versões futuras sem quebrar quem foi compilado com a antiga.
typedef struct cep_endereco {
  // Entrada: `sizeof(cep_endereco)` de quem chama.
  uint32_t tamanho;
  // `CEP_TIPO_ENDERECO`, `CEP_TIPO_FAIXA` ou `CEP_TIPO_INEXISTENTE`.
  int32_t tipo;
  // O CEP consultado (8 dígitos como inteiro: 01310-100 é 1310100).
  uint32_t cep;
  // Vazio no tipo faixa.
  struct cep_campo logradouro;
  // Ex.: "lado par", "até 999/1000". Vazio na maioria dos CEPs.
  struct cep_campo complemento;
  // Vazio no tipo faixa.
  struct cep_campo bairro;
  struct cep_campo cidade;
  // Sigla, 2 letras.
  struct cep_campo uf;
} cep_endereco;

// Metadados de um handle (`cep_informacoes`).
typedef struct cep_info {
  // Entrada: `sizeof(cep_info)` de quem chama.
  uint32_t tamanho;
  // `CEP_ARQUIVO` ou `CEP_MEMORIA`.
  int32_t modo;
  // CEPs na base, contando os CEPs gerais de localidade.
  uint64_t ceps;
  // Modo memória: bytes das estruturas em memória. Modo arquivo: tamanho do arquivo mapeado.
  uint64_t memoria;
} cep_info;

#ifdef __cplusplus
extern "C" {
#endif // __cplusplus

// Versão da ABI: `(CEP_ABI_MAJOR << 16) | CEP_ABI_MINOR`. O SDK confere a maior ao carregar.
uint32_t cep_abi_versao(void);

// Abre a base em `caminho` (UTF-8, terminado em `\0`) no `modo` (`CEP_ARQUIVO` ou
// `CEP_MEMORIA`) e escreve o handle em `*saida`.
//
// Abrir de novo o mesmo arquivo no mesmo modo devolve o mesmo handle (mesmo ponteiro), sem
// carregar de novo; cada abertura conta uma referência e pede o seu `cep_fechar`. Se o arquivo
// foi trocado no caminho (outro inode, tamanho ou data), abre uma instância nova.
//
// Erros: `CEP_ERRO_ARGUMENTO`, `CEP_ERRO_ARQUIVO`, `CEP_ERRO_FORMATO`, `CEP_ERRO_INTERNO`.
// Em erro, `*saida` recebe NULL.
//
// # Safety
// `caminho` aponta para uma string terminada em `\0`; `saida` é um ponteiro válido.
int32_t cep_abrir(const char *caminho, int32_t modo, struct cep_motor **saida);

// Solta uma referência ao handle. A instância é liberada quando a última referência sai.
// NULL é aceito (não faz nada). Não use o handle depois de fechá-lo.
//
// # Safety
// `m` é NULL ou um handle de `cep_abrir` ainda não fechado.
void cep_fechar(struct cep_motor *m);

// Consulta o `cep` (8 dígitos como inteiro, 0..=99999999).
//
// - Endereço ou faixa: devolve `CEP_OK`, preenche `*r` e escreve os textos em `buf`;
//   `*usado` recebe os bytes escritos.
// - Inexistente: devolve `CEP_INEXISTENTE`, `r->tipo = CEP_TIPO_INEXISTENTE`, `*usado = 0`.
// - Buffer pequeno: devolve `CEP_BUFFER_PEQUENO`, `*usado` recebe o tamanho necessário e nada
//   é escrito em `buf`. `CEP_BUFFER_RECOMENDADO` bytes sempre bastam.
//
// `buf` pode ser NULL se `cap == 0`. `usado` pode ser NULL. Segura para várias threads com o
// mesmo handle.
//
// # Safety
// `m` é um handle aberto; `r` aponta para um `cep_endereco` com `tamanho` preenchido; `buf`
// tem `cap` bytes graváveis.
int32_t cep_buscar(const struct cep_motor *m,
                   uint32_t cep,
                   struct cep_endereco *r,
                   uint8_t *buf,
                   size_t cap,
                   size_t *usado);

// Converte um CEP em texto ("01310-100", "01310100", " 01.310-100 ") para o inteiro de
// `cep_buscar`. Aceita exatamente 8 dígitos, com `-`, `.` e espaços como separadores.
// Erro: `CEP_ERRO_ARGUMENTO`. O texto é UTF-8 com tamanho; não precisa de `\0`.
//
// # Safety
// `texto` tem `tamanho` bytes legíveis (pode ser NULL se `tamanho == 0`); `cep` é válido.
int32_t cep_normalizar(const uint8_t *texto, size_t tamanho, uint32_t *cep);

// Metadados do handle. Preencha `i->tamanho = sizeof(cep_info)` antes.
//
// # Safety
// `m` é um handle aberto; `i` é válido.
int32_t cep_informacoes(const struct cep_motor *m, struct cep_info *i);

// Mensagem do último erro nesta thread (UTF-8, terminada em `\0`; "" se não houve erro).
// O ponteiro vale até a próxima chamada à biblioteca na mesma thread: copie se for guardar.
// Só tem sentido logo depois de uma função devolver código de erro.
const char *cep_ultimo_erro(void);

#ifdef __cplusplus
}  // extern "C"
#endif  // __cplusplus

#endif  /* CEP_H */
