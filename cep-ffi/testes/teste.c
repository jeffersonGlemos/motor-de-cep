/*
 * Teste da ABI em C (ADR-0005), usando só o cep.h. Roda com `testes/rodar.sh`.
 * Cobre: versão, os 3 tipos de resultado nos 2 modos, buffer pequeno, normalização,
 * instância única (mesmo ponteiro), recarregar (arquivo trocado por rename), arquivo
 * inexistente e corrompido, argumentos inválidos e consultas em várias threads.
 */
#include "cep.h"

#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int falhas = 0;
#define CONFERE(c)                                                         \
  do {                                                                     \
    if (!(c)) {                                                            \
      fprintf(stderr, "FALHOU %s:%d: %s (%s)\n", __FILE__, __LINE__, #c,  \
              cep_ultimo_erro());                                          \
      falhas++;                                                            \
    }                                                                      \
  } while (0)

static const char *dir;
static char caminho[1024], caminho_v2[1024], caminho_troca[1024], caminho_ruim[1024];

static int campo_eh(const uint8_t *buf, cep_campo c, const char *esperado) {
  return c.tamanho == strlen(esperado) && memcmp(buf + c.inicio, esperado, c.tamanho) == 0;
}

static void copiar(const char *de, const char *para) {
  FILE *a = fopen(de, "rb"), *b = fopen(para, "wb");
  char x[8192];
  size_t n;
  while ((n = fread(x, 1, sizeof x, a)) > 0) fwrite(x, 1, n, b);
  fclose(a);
  fclose(b);
}

static void testar_modo(int modo) {
  cep_motor *m = NULL;
  CONFERE(cep_abrir(caminho, modo, &m) == CEP_OK && m != NULL);

  cep_info info = {.tamanho = sizeof info};
  CONFERE(cep_informacoes(m, &info) == CEP_OK);
  CONFERE(info.modo == modo && info.ceps == 7 && info.memoria > 0); /* 7 CEPs, 1 geral */

  uint8_t buf[CEP_BUFFER_RECOMENDADO];
  size_t usado = 0;
  cep_endereco r = {.tamanho = sizeof r};

  /* Endereço com complemento. */
  CONFERE(cep_buscar(m, 1310200, &r, buf, sizeof buf, &usado) == CEP_OK);
  CONFERE(r.tipo == CEP_TIPO_ENDERECO && r.cep == 1310200);
  CONFERE(campo_eh(buf, r.logradouro, "AVENIDA PAULISTA"));
  CONFERE(campo_eh(buf, r.complemento, "lado par"));
  CONFERE(campo_eh(buf, r.bairro, "BELA VISTA"));
  CONFERE(campo_eh(buf, r.cidade, "São Paulo"));
  CONFERE(campo_eh(buf, r.uf, "SP"));
  CONFERE(usado == strlen("AVENIDA PAULISTAlado parBELA VISTASão PauloSP"));

  /* UTF-8 no logradouro. */
  CONFERE(cep_buscar(m, 22021001, &r, buf, sizeof buf, &usado) == CEP_OK);
  CONFERE(campo_eh(buf, r.logradouro, "AVENIDA ATLÂNTICA") && campo_eh(buf, r.uf, "RJ"));

  /* Faixa: o CEP geral e um CEP sem linha dentro da faixa do município. */
  CONFERE(cep_buscar(m, 37800000, &r, buf, sizeof buf, &usado) == CEP_OK);
  CONFERE(r.tipo == CEP_TIPO_FAIXA && r.logradouro.tamanho == 0 && r.bairro.tamanho == 0);
  CONFERE(campo_eh(buf, r.cidade, "Guaxupé") && campo_eh(buf, r.uf, "MG"));
  CONFERE(cep_buscar(m, 37805555, &r, buf, sizeof buf, &usado) == CEP_OK && r.tipo == CEP_TIPO_FAIXA);

  /* Inexistente. */
  CONFERE(cep_buscar(m, 99999999, &r, buf, sizeof buf, &usado) == CEP_INEXISTENTE);
  CONFERE(r.tipo == CEP_TIPO_INEXISTENTE && usado == 0);
  CONFERE(cep_buscar(m, 0, &r, buf, sizeof buf, &usado) == CEP_INEXISTENTE);

  /* Buffer pequeno: diz quanto precisa e não escreve. */
  uint8_t pequeno[4] = {7, 7, 7, 7};
  CONFERE(cep_buscar(m, 1310100, &r, pequeno, sizeof pequeno, &usado) == CEP_BUFFER_PEQUENO);
  CONFERE(usado == strlen("AVENIDA PAULISTABELA VISTASão PauloSP") && pequeno[0] == 7);
  CONFERE(cep_buscar(m, 1310100, &r, NULL, 0, &usado) == CEP_BUFFER_PEQUENO && usado > 0);

  /* Argumentos inválidos. */
  CONFERE(cep_buscar(m, 100000000, &r, buf, sizeof buf, &usado) == CEP_ERRO_ARGUMENTO);
  cep_endereco velho = {.tamanho = 4};
  CONFERE(cep_buscar(m, 1310100, &velho, buf, sizeof buf, &usado) == CEP_ERRO_ARGUMENTO);
  CONFERE(cep_buscar(NULL, 1310100, &r, buf, sizeof buf, &usado) == CEP_ERRO_ARGUMENTO);
  CONFERE(strlen(cep_ultimo_erro()) > 0);

  /* Instância única: abrir de novo devolve o mesmo ponteiro, e fechar um não invalida o outro. */
  cep_motor *m2 = NULL;
  CONFERE(cep_abrir(caminho, modo, &m2) == CEP_OK && m2 == m);
  cep_fechar(m2);
  CONFERE(cep_buscar(m, 1310100, &r, buf, sizeof buf, &usado) == CEP_OK);

  /* O outro modo é outra instância. */
  cep_motor *outro = NULL;
  CONFERE(cep_abrir(caminho, 1 - modo, &outro) == CEP_OK && outro != m);
  cep_fechar(outro);

  cep_fechar(m);
}

/* recarregar(): a base é trocada no mesmo caminho por rename; abrir de novo dá uma instância
 * nova com os dados novos, e a antiga continua respondendo até ser fechada. */
static void testar_recarregar(int modo) {
  copiar(caminho, caminho_troca);
  cep_motor *velho = NULL, *novo = NULL;
  CONFERE(cep_abrir(caminho_troca, modo, &velho) == CEP_OK);

  char tmp[1100];
  snprintf(tmp, sizeof tmp, "%s.tmp", caminho_troca);
  copiar(caminho_v2, tmp);
  CONFERE(rename(tmp, caminho_troca) == 0);

  CONFERE(cep_abrir(caminho_troca, modo, &novo) == CEP_OK && novo != velho);
  uint8_t buf[CEP_BUFFER_RECOMENDADO];
  cep_endereco r = {.tamanho = sizeof r};
  CONFERE(cep_buscar(novo, 1310100, &r, buf, sizeof buf, NULL) == CEP_OK);
  CONFERE(campo_eh(buf, r.logradouro, "AVENIDA PAULISTA (V2)"));
  CONFERE(cep_buscar(velho, 1310100, &r, buf, sizeof buf, NULL) == CEP_OK);
  CONFERE(campo_eh(buf, r.logradouro, "AVENIDA PAULISTA"));
  cep_fechar(velho);
  cep_fechar(novo);
}

static void testar_erros(void) {
  cep_motor *m = (cep_motor *)1;
  CONFERE(cep_abrir("/nao/existe.cep", CEP_ARQUIVO, &m) == CEP_ERRO_ARQUIVO && m == NULL);
  CONFERE(strstr(cep_ultimo_erro(), "/nao/existe.cep") != NULL);
  CONFERE(cep_abrir(caminho, 7, &m) == CEP_ERRO_ARGUMENTO);
  CONFERE(cep_abrir(NULL, CEP_ARQUIVO, &m) == CEP_ERRO_ARGUMENTO);

  /* Arquivo que não é base. */
  FILE *f = fopen(caminho_ruim, "wb");
  fputs("isto não é um arquivo .cep, só texto qualquer com mais de quarenta bytes", f);
  fclose(f);
  CONFERE(cep_abrir(caminho_ruim, CEP_MEMORIA, &m) == CEP_ERRO_FORMATO);

  /* Base cortada ao meio: um pânico lá dentro vira CEP_ERRO_FORMATO, não derruba o processo. */
  FILE *a = fopen(caminho, "rb");
  uint8_t x[8192];
  size_t n = fread(x, 1, sizeof x, a);
  fclose(a);
  f = fopen(caminho_ruim, "wb");
  fwrite(x, 1, n / 2, f);
  fclose(f);
  CONFERE(cep_abrir(caminho_ruim, CEP_ARQUIVO, &m) == CEP_ERRO_FORMATO);
  CONFERE(cep_abrir(caminho_ruim, CEP_MEMORIA, &m) == CEP_ERRO_FORMATO);

  uint32_t c = 0;
  CONFERE(cep_normalizar((const uint8_t *)"01310-100", 9, &c) == CEP_OK && c == 1310100);
  CONFERE(cep_normalizar((const uint8_t *)" 37.800-000 ", 12, &c) == CEP_OK && c == 37800000);
  CONFERE(cep_normalizar((const uint8_t *)"1310-100", 8, &c) == CEP_ERRO_ARGUMENTO);
  CONFERE(cep_normalizar((const uint8_t *)"01310x100", 9, &c) == CEP_ERRO_ARGUMENTO);
  cep_fechar(NULL);
}

/* Várias threads abrindo e consultando ao mesmo tempo: todas recebem o mesmo handle. */
#define THREADS 8
static cep_motor *handles[THREADS];
static int erros_thread[THREADS];

static void *consultar(void *arg) {
  int i = (int)(intptr_t)arg;
  cep_motor *m = NULL;
  if (cep_abrir(caminho, CEP_MEMORIA, &m) != CEP_OK) {
    erros_thread[i]++;
    return NULL;
  }
  handles[i] = m;
  uint8_t buf[CEP_BUFFER_RECOMENDADO];
  cep_endereco r = {.tamanho = sizeof r};
  for (int k = 0; k < 20000; k++) {
    uint32_t cep = (k & 1) ? 1310200 : 37805555;
    if (cep_buscar(m, cep, &r, buf, sizeof buf, NULL) != CEP_OK) erros_thread[i]++;
    if ((k & 1) && !campo_eh(buf, r.complemento, "lado par")) erros_thread[i]++;
    if (!(k & 1) && !campo_eh(buf, r.cidade, "Guaxupé")) erros_thread[i]++;
  }
  return NULL;
}

static void testar_threads(void) {
  pthread_t t[THREADS];
  for (int i = 0; i < THREADS; i++) pthread_create(&t[i], NULL, consultar, (void *)(intptr_t)i);
  for (int i = 0; i < THREADS; i++) pthread_join(t[i], NULL);
  for (int i = 0; i < THREADS; i++) {
    CONFERE(erros_thread[i] == 0);
    CONFERE(handles[i] == handles[0]);
  }
  for (int i = 0; i < THREADS; i++) cep_fechar(handles[i]);
}

int main(int argc, char **argv) {
  dir = argc > 1 ? argv[1] : "testes";
  snprintf(caminho, sizeof caminho, "%s/amostra.cep", dir);
  snprintf(caminho_v2, sizeof caminho_v2, "%s/amostra-v2.cep", dir);
  const char *tmpdir = getenv("TMPDIR") ? getenv("TMPDIR") : "/tmp";
  snprintf(caminho_troca, sizeof caminho_troca, "%s/cep-ffi-troca-%d.cep", tmpdir, (int)getpid());
  snprintf(caminho_ruim, sizeof caminho_ruim, "%s/cep-ffi-ruim-%d.cep", tmpdir, (int)getpid());

  uint32_t v = cep_abi_versao();
  CONFERE((v >> 16) == CEP_ABI_MAJOR && (v & 0xffff) == CEP_ABI_MINOR);

  testar_modo(CEP_ARQUIVO);
  testar_modo(CEP_MEMORIA);
  testar_recarregar(CEP_ARQUIVO);
  testar_recarregar(CEP_MEMORIA);
  testar_erros();
  testar_threads();

  remove(caminho_troca);
  remove(caminho_ruim);
  if (falhas) {
    fprintf(stderr, "%d falha(s)\n", falhas);
    return 1;
  }
  printf("ok: ABI %u.%u, todos os testes em C passaram\n", v >> 16, v & 0xffff);
  return 0;
}
