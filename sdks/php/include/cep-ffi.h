/* GERADO por bin/gerar-cabecalho.php a partir de cep-ffi/include/cep.h. Não edite. */

typedef struct cep_motor cep_motor;

typedef struct cep_campo {
  uint32_t inicio;
  uint32_t tamanho;
} cep_campo;

typedef struct cep_endereco {
  uint32_t tamanho;
  int32_t tipo;
  uint32_t cep;
  struct cep_campo logradouro;
  struct cep_campo complemento;
  struct cep_campo bairro;
  struct cep_campo cidade;
  struct cep_campo uf;
} cep_endereco;

typedef struct cep_info {
  uint32_t tamanho;
  int32_t modo;
  uint64_t ceps;
  uint64_t memoria;
} cep_info;

uint32_t cep_abi_versao(void);

int32_t cep_abrir(const char *caminho, int32_t modo, struct cep_motor **saida);

void cep_fechar(struct cep_motor *m);

int32_t cep_buscar(const struct cep_motor *m,
                   uint32_t cep,
                   struct cep_endereco *r,
                   uint8_t *buf,
                   size_t cap,
                   size_t *usado);

int32_t cep_normalizar(const uint8_t *texto, size_t tamanho, uint32_t *cep);

int32_t cep_informacoes(const struct cep_motor *m, struct cep_info *i);

const char *cep_ultimo_erro(void);
