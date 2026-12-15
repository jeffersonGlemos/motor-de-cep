// Contrato de dados (TDD-001 §3). Todo número publicado é uma Medida com origem.

export type Origem = {
  commit: string | null;
  comando: string | null;
  data: string;
  fonte: "handoff" | "medicao" | "ilustrativo";
};

export type Unidade = "bytes" | "ns" | "ceps" | "faixas" | "req/s";

export type Medida = {
  valor: number;
  unidade: Unidade;
  conferido: boolean;
  origem: Origem;
};

export type Base = {
  versaoBase: string;
  totalCeps: Medida;
  totalFaixas: Medida;
  /** CEPs lidos de volta do arquivo que não batem com a base de origem (esperado: 0) */
  divergencias: Medida;
  tamanhoArquivo: Medida;
  /** Onde ficam os bytes do arquivo final, da maior seção para a menor (soma = tamanhoArquivo). */
  secoes: SecaoArquivo[];
};

export type SecaoArquivo = {
  id: string;
  titulo: string;
  descricao: string;
  bytes: Medida;
};

export type Etapa = {
  id: string;
  titulo: string;
  explicacao: string;
  exemplo: string;
  tamanhoDepois: Medida;
};

export type Cascata = { etapas: Etapa[] };

export type Passo = {
  tecnica: string;
  descricao: string;
  bytesLidos: Medida;
};

export type Resultado =
  | { tipo: "endereco"; logradouro: string; complemento?: string; bairro: string; cidade: string; uf: string }
  | { tipo: "faixa"; cidade: string; uf: string }
  | { tipo: "inexistente" };

export type Rastro = {
  cep: string;
  /** false enquanto o endereço não for conferido na saída do ultra-cep */
  conferido: boolean;
  resultado: Resultado;
  passos: Passo[];
};

export type ItemComparacao = {
  id: "csv" | "banco" | "motor" | "memoria";
  titulo: string;
  descricao: string;
  tamanho: Medida;
  consultaP50: Medida;
};

export type Comparacao = {
  maquina: string;
  metodo: string;
  itens: ItemComparacao[];
};

/** Vazão da API HTTP (`cep servir`) por número de núcleos do servidor. */
export type RodadaApi = {
  nucleos: number;
  nucleosGerador: number;
  reqPorSegundo: Medida;
  p50: Medida;
  p99: Medida;
  /** Com 16 requisições por envio (pipelining). */
  pipeline: Medida;
};

export type Api = {
  maquina: string;
  metodo: string;
  evidencia: string;
  rodadas: RodadaApi[];
};

/** Um jeito de guardar a base: banco por linhas, banco por colunas ou o motor. */
export type ItemBanco = {
  id: string;
  tipo: "linhas" | "colunas" | "motor";
  titulo: string;
  descricao: string;
  /** Em disco; no motor em memória, a RAM ocupada. */
  tamanho: Medida;
  /** Tempo de uma consulta por CEP. */
  consulta: Medida;
};

/** Bancos de dados com a mesma base (bench/colunares.sh), para a apresentação. */
export type Bancos = {
  maquina: string;
  metodo: string;
  evidencia: string;
  linhas: Medida;
  /** Bytes de texto de todos os campos de todas as linhas, e só dos textos distintos. */
  textoTotal: Medida;
  textoDistinto: Medida;
  repetidos: Array<{ texto: string; coluna: string; vezes: Medida }>;
  postgres: { versao: string; total: Medida; tabela: Medida; indice: Medida; linhaMedia: Medida; dadosMedia: Medida };
  itens: ItemBanco[];
};

export type Dados = {
  base: Base;
  cascata: Cascata;
  comparacao: Comparacao;
  api: Api;
  bancos: Bancos;
  rastros: Map<string, Rastro>;
};
