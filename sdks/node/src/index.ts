/**
 * SDK de Node.js do motor de CEP.
 *
 *   const { abrir } = require('@motor-de-cep/node');
 *   const cep = abrir('/dados/base.cep', { modo: 'memoria' });
 *   cep.buscar('01310-100'); // { tipo: 'endereco', cep: '01310-100', logradouro: 'AVENIDA PAULISTA', ... }
 *
 * Uma instância por caminho e modo no módulo (singleton); por baixo, o registro do motor
 * garante o mesmo handle nativo no processo inteiro, inclusive entre worker_threads.
 */
import * as fs from 'node:fs';
import * as path from 'node:path';
import {
  CEP_ARQUIVO,
  CEP_BUFFER_PEQUENO,
  CEP_BUFFER_RECOMENDADO,
  CEP_ERRO_ARGUMENTO,
  CEP_INEXISTENTE,
  CEP_MEMORIA,
  CEP_OK,
  CEP_TIPO_ENDERECO,
  CEP_TIPO_FAIXA,
  Handle,
  OFFSET,
  TAMANHO_ENDERECO,
  TAMANHO_INFO,
  caminhoDaBiblioteca,
  enderecoDoHandle,
  nativo,
  versaoAbiTexto,
} from './nativo';

export type Modo = 'arquivo' | 'memoria';

export interface OpcoesAbrir {
  /** `arquivo` (mmap, padrão) ou `memoria` (decodifica uma vez, consulta ~20x mais rápida). */
  modo?: Modo;
}

export interface Endereco {
  /** `endereco`: logradouro completo. `faixa`: CEP geral de localidade (só cidade e UF). */
  tipo: 'endereco' | 'faixa';
  /** O CEP consultado, sempre no formato `00000-000`. */
  cep: string;
  logradouro: string;
  complemento: string;
  bairro: string;
  cidade: string;
  uf: string;
}

export interface Info {
  caminho: string;
  modo: Modo;
  /** CEPs na base, contando os CEPs gerais de localidade. */
  ceps: number;
  /** Modo memória: bytes das estruturas em memória. Modo arquivo: tamanho do arquivo mapeado. */
  memoria: number;
  /** Versão da ABI carregada (`maior.menor`). */
  abi: string;
  /** Caminho da biblioteca nativa carregada. */
  biblioteca: string;
}

/** Erro vindo da ABI, com o código de cep.h (`CEP_ERRO_*`). */
export class CepErro extends Error {
  readonly codigo: number;
  constructor(mensagem: string, codigo: number) {
    super(mensagem);
    this.name = 'CepErro';
    this.codigo = codigo;
  }
}

function erroDaAbi(contexto: string, codigo: number): CepErro {
  const detalhe = nativo.ultimoErro() || '';
  return new CepErro(detalhe ? `${contexto}: ${detalhe}` : `${contexto} (código ${codigo})`, codigo);
}

// --- Buffers reaproveitados (um conjunto por instância do módulo, isto é, por thread) ---

const structEndereco = Buffer.alloc(TAMANHO_ENDERECO);
const u32Endereco = new Uint32Array(structEndereco.buffer, structEndereco.byteOffset, TAMANHO_ENDERECO / 4);
const i32Endereco = new Int32Array(structEndereco.buffer, structEndereco.byteOffset, TAMANHO_ENDERECO / 4);
let textos = Buffer.alloc(CEP_BUFFER_RECOMENDADO);
const usado = new BigUint64Array(1);
const textoCep = Buffer.alloc(64);
const cepNormalizado = new Uint32Array(1);

/** @internal Só para testes: troca o buffer de textos (para exercitar CEP_BUFFER_PEQUENO). */
export function _definirBufferDeTextos(tamanho: number): void {
  textos = Buffer.alloc(tamanho);
}

/** @internal Tamanho atual do buffer de textos. */
export function _tamanhoBufferDeTextos(): number {
  return textos.length;
}

const I_TIPO = OFFSET.tipo / 4;
const I_CEP = OFFSET.cep / 4;
const I_CAMPOS = [OFFSET.logradouro, OFFSET.complemento, OFFSET.bairro, OFFSET.cidade, OFFSET.uf].map((o) => o / 4);

/** Converte "01310-100", "01310100", " 01.310-100 " ou 1310100 para o inteiro da ABI. */
export function normalizar(cep: string | number): number {
  if (typeof cep === 'number') {
    if (Number.isInteger(cep) && cep >= 0 && cep <= 99_999_999) return cep;
    throw new CepErro(`CEP inválido: ${cep}`, CEP_ERRO_ARGUMENTO);
  }
  if (typeof cep !== 'string') {
    throw new CepErro(`CEP inválido: esperado texto ou número, veio ${typeof cep}`, CEP_ERRO_ARGUMENTO);
  }
  let bytes: Buffer;
  let tamanho: number;
  if (Buffer.byteLength(cep) <= textoCep.length) {
    tamanho = textoCep.write(cep, 'utf8');
    bytes = textoCep;
  } else {
    bytes = Buffer.from(cep, 'utf8');
    tamanho = bytes.length;
  }
  const rc = nativo.normalizar(tamanho ? bytes : null, tamanho, cepNormalizado);
  if (rc !== CEP_OK) throw new CepErro(`CEP inválido: "${cep}"`, rc);
  return cepNormalizado[0];
}

function formatar(cep: number): string {
  const s = String(cep).padStart(8, '0');
  return `${s.slice(0, 5)}-${s.slice(5)}`;
}

function campo(i: number): string {
  const inicio = u32Endereco[I_CAMPOS[i]];
  const tamanho = u32Endereco[I_CAMPOS[i] + 1];
  return tamanho === 0 ? '' : textos.toString('utf8', inicio, inicio + tamanho);
}

function modoNativo(modo: Modo): number {
  if (modo === 'arquivo') return CEP_ARQUIVO;
  if (modo === 'memoria') return CEP_MEMORIA;
  throw new CepErro(`Modo desconhecido: ${String(modo)} (use 'arquivo' ou 'memoria')`, CEP_ERRO_ARGUMENTO);
}

function abrirHandle(caminho: string, modo: Modo): Handle {
  const saida: [Handle] = [null];
  const rc = nativo.abrir(caminho, modoNativo(modo), saida);
  if (rc !== CEP_OK) throw erroDaAbi(`Não foi possível abrir ${caminho}`, rc);
  return saida[0];
}

/** Caminho canônico quando o arquivo existe; senão o absoluto (o erro vem do motor). */
function canonico(caminho: string): string {
  try {
    return fs.realpathSync(caminho);
  } catch {
    return path.resolve(caminho);
  }
}

const abertos = new Map<string, Cep>();
const chave = (caminho: string, modo: Modo) => `${modo}\0${caminho}`;

export class Cep {
  #handle: Handle;
  #caminho: string;
  readonly modo: Modo;

  /** Use `abrir()`; o construtor é interno. */
  private constructor(handle: Handle, caminho: string, modo: Modo) {
    this.#handle = handle;
    this.#caminho = caminho;
    this.modo = modo;
  }

  /** @internal */
  static _criar(handle: Handle, caminho: string, modo: Modo): Cep {
    return new Cep(handle, caminho, modo);
  }

  get caminho(): string {
    return this.#caminho;
  }

  get aberto(): boolean {
    return this.#handle !== null;
  }

  #h(): Handle {
    if (this.#handle === null) throw new CepErro('Base já fechada', CEP_ERRO_ARGUMENTO);
    return this.#handle;
  }

  /**
   * Consulta um CEP. Devolve o endereço (ou a faixa do município) ou `null` se não existe.
   * Lança `CepErro` se o CEP é mal formado.
   */
  buscar(cep: string | number): Endereco | null {
    const n = normalizar(cep);
    const h = this.#h();
    u32Endereco[0] = TAMANHO_ENDERECO;
    let rc = nativo.buscar(h, n, structEndereco, textos, textos.length, usado);
    if (rc === CEP_BUFFER_PEQUENO) {
      // Não acontece com CEP_BUFFER_RECOMENDADO, mas o contrato permite: cresce e repete.
      textos = Buffer.alloc(Number(usado[0]));
      u32Endereco[0] = TAMANHO_ENDERECO;
      rc = nativo.buscar(h, n, structEndereco, textos, textos.length, usado);
    }
    if (rc === CEP_INEXISTENTE) return null;
    if (rc !== CEP_OK) throw erroDaAbi(`Falha ao buscar ${formatar(n)}`, rc);

    const tipo = i32Endereco[I_TIPO];
    if (tipo !== CEP_TIPO_ENDERECO && tipo !== CEP_TIPO_FAIXA) {
      throw new CepErro(`Tipo de resultado desconhecido: ${tipo}`, rc);
    }
    return {
      tipo: tipo === CEP_TIPO_FAIXA ? 'faixa' : 'endereco',
      cep: formatar(u32Endereco[I_CEP]),
      logradouro: campo(0),
      complemento: campo(1),
      bairro: campo(2),
      cidade: campo(3),
      uf: campo(4),
    };
  }

  /** Metadados da base aberta. */
  info(): Info {
    // ArrayBuffer próprio (alinhado a 8) para ler os uint64 na ordem de bytes nativa.
    const mem = new ArrayBuffer(TAMANHO_INFO);
    new Uint32Array(mem)[0] = TAMANHO_INFO;
    const rc = nativo.informacoes(this.#h(), Buffer.from(mem));
    if (rc !== CEP_OK) throw erroDaAbi('Falha ao ler informações da base', rc);
    const u64 = new BigUint64Array(mem);
    return {
      caminho: this.#caminho,
      modo: new Int32Array(mem)[OFFSET.infoModo / 4] === CEP_MEMORIA ? 'memoria' : 'arquivo',
      ceps: Number(u64[OFFSET.infoCeps / 8]),
      memoria: Number(u64[OFFSET.infoMemoria / 8]),
      abi: versaoAbiTexto,
      biblioteca: caminhoDaBiblioteca,
    };
  }

  /**
   * Troca a base sem parar: abre a nova (ou o mesmo caminho, se o arquivo foi trocado por
   * `rename`), troca a referência e só então fecha a antiga. Se abrir falhar, a antiga segue.
   */
  recarregar(novoCaminho?: string): void {
    const atual = this.#h();
    const destino = novoCaminho ? canonico(novoCaminho) : this.#caminho;
    const novo = abrirHandle(destino, this.modo);
    // Node é síncrono no thread: esta troca não intercala com nenhuma consulta.
    this.#handle = novo;
    if (destino !== this.#caminho) {
      if (abertos.get(chave(this.#caminho, this.modo)) === this) abertos.delete(chave(this.#caminho, this.modo));
      this.#caminho = destino;
      if (!abertos.has(chave(destino, this.modo))) abertos.set(chave(destino, this.modo), this);
    }
    nativo.fechar(atual);
  }

  /** Solta o handle. Depois disso, `abrir()` do mesmo caminho e modo cria uma instância nova. */
  fechar(): void {
    if (this.#handle === null) return;
    const h = this.#handle;
    this.#handle = null;
    if (abertos.get(chave(this.#caminho, this.modo)) === this) abertos.delete(chave(this.#caminho, this.modo));
    nativo.fechar(h);
  }

  /** @internal Endereço do handle nativo (diagnóstico e testes de instância única). */
  _enderecoNativo(): bigint {
    return enderecoDoHandle(this.#h());
  }
}

/**
 * Abre a base `.cep`. Idempotente: o mesmo caminho e modo devolvem a mesma instância
 * enquanto ela não for fechada.
 */
export function abrir(caminho: string, opcoes: OpcoesAbrir = {}): Cep {
  const modo = opcoes.modo ?? 'arquivo';
  modoNativo(modo);
  const c = canonico(caminho);
  const k = chave(c, modo);
  const existente = abertos.get(k);
  if (existente?.aberto) return existente;
  const cep = Cep._criar(abrirHandle(c, modo), c, modo);
  abertos.set(k, cep);
  return cep;
}

/** Versão da ABI da biblioteca carregada (`maior.menor`). */
export const versao = versaoAbiTexto;

export { CEP_BUFFER_RECOMENDADO } from './nativo';
