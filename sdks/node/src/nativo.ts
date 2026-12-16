/**
 * Camada fina sobre a ABI em C (cep-ffi/include/cep.h) via koffi.
 *
 * Tudo aqui espelha o cabeçalho: constantes, structs e assinaturas. As structs são passadas
 * como `Buffer` (ponteiro `void *` do lado do koffi) e lidas por offset, para reaproveitar a
 * mesma memória em toda consulta sem criar objetos intermediários.
 */
import * as fs from 'node:fs';
import * as path from 'node:path';
import koffi from 'koffi';

// --- Constantes de cep.h ---------------------------------------------------------------
export const CEP_ABI_MAJOR = 1;

export const CEP_OK = 0;
export const CEP_INEXISTENTE = 1;
export const CEP_ERRO_ARQUIVO = -1;
export const CEP_ERRO_FORMATO = -2;
export const CEP_ERRO_ARGUMENTO = -3;
export const CEP_BUFFER_PEQUENO = -4;
export const CEP_ERRO_INTERNO = -99;

export const CEP_ARQUIVO = 0;
export const CEP_MEMORIA = 1;

export const CEP_TIPO_INEXISTENTE = 0;
export const CEP_TIPO_ENDERECO = 1;
export const CEP_TIPO_FAIXA = 2;

export const CEP_BUFFER_RECOMENDADO = 2048;

// --- Localização da biblioteca ---------------------------------------------------------

function nomeDaBiblioteca(): string {
  if (process.platform === 'win32') return 'cep.dll';
  if (process.platform === 'darwin') return 'libcep.dylib';
  return 'libcep.so';
}

/**
 * Nome do pacote nativo da plataforma atual, no padrão do napi-rs
 * (`@motor-de-cep/node-darwin-arm64`, `@motor-de-cep/node-linux-x64-gnu`...). Quando os
 * pacotes forem publicados, entram em `optionalDependencies` e o npm instala só o da máquina.
 */
export function pacoteDaPlataforma(): string {
  let alvo = `${process.platform}-${process.arch}`;
  if (process.platform === 'linux') alvo += '-gnu'; // musl: a decidir (ADR-0005)
  if (process.platform === 'win32') alvo += '-msvc';
  return `@motor-de-cep/node-${alvo}`;
}

/** Ordem de busca: CEP_LIB > pacote da plataforma > build local do repositório. */
export function localizarBiblioteca(): string {
  const doAmbiente = process.env.CEP_LIB;
  if (doAmbiente) {
    if (!fs.existsSync(doAmbiente)) {
      throw new Error(`CEP_LIB aponta para um arquivo que não existe: ${doAmbiente}`);
    }
    return doAmbiente;
  }

  const nome = nomeDaBiblioteca();
  try {
    const raiz = path.dirname(require.resolve(`${pacoteDaPlataforma()}/package.json`));
    const candidato = path.join(raiz, nome);
    if (fs.existsSync(candidato)) return candidato;
  } catch {
    // pacote da plataforma não instalado: segue para o build local
  }

  // dist/src/nativo.js -> sdks/node -> raiz do repositório
  const raizDoPacote = path.resolve(__dirname, '..', '..');
  const local = path.resolve(raizDoPacote, '..', '..', 'cep-ffi', 'target', 'release', nome);
  if (fs.existsSync(local)) return local;

  throw new Error(
    `Biblioteca nativa do motor de CEP não encontrada. Defina CEP_LIB com o caminho de ${nome} ` +
      `ou compile com "cargo build --release" em cep-ffi (procurado em ${local}).`,
  );
}

// --- Carga e assinaturas ---------------------------------------------------------------

export const caminhoDaBiblioteca = localizarBiblioteca();
const lib = koffi.load(caminhoDaBiblioteca);

koffi.opaque('cep_motor');

const tipoCampo = koffi.struct('cep_campo', { inicio: 'uint32_t', tamanho: 'uint32_t' });
const tipoEndereco = koffi.struct('cep_endereco', {
  tamanho: 'uint32_t',
  tipo: 'int32_t',
  cep: 'uint32_t',
  logradouro: tipoCampo,
  complemento: tipoCampo,
  bairro: tipoCampo,
  cidade: tipoCampo,
  uf: tipoCampo,
});
const tipoInfo = koffi.struct('cep_info', {
  tamanho: 'uint32_t',
  modo: 'int32_t',
  ceps: 'uint64_t',
  memoria: 'uint64_t',
});

/** sizeof(cep_endereco) e sizeof(cep_info), como o compilador C calcularia. */
export const TAMANHO_ENDERECO = koffi.sizeof(tipoEndereco);
export const TAMANHO_INFO = koffi.sizeof(tipoInfo);

/** Offsets (em bytes) dos campos de texto de cep_endereco, na ordem do resultado. */
export const OFFSET = {
  tipo: koffi.offsetof(tipoEndereco, 'tipo'),
  cep: koffi.offsetof(tipoEndereco, 'cep'),
  logradouro: koffi.offsetof(tipoEndereco, 'logradouro'),
  complemento: koffi.offsetof(tipoEndereco, 'complemento'),
  bairro: koffi.offsetof(tipoEndereco, 'bairro'),
  cidade: koffi.offsetof(tipoEndereco, 'cidade'),
  uf: koffi.offsetof(tipoEndereco, 'uf'),
  infoModo: koffi.offsetof(tipoInfo, 'modo'),
  infoCeps: koffi.offsetof(tipoInfo, 'ceps'),
  infoMemoria: koffi.offsetof(tipoInfo, 'memoria'),
};

/** O handle opaco: no koffi 3 um ponteiro opaco chega como valor externo/bigint. */
export type Handle = unknown;

export const nativo = {
  abiVersao: lib.func('uint32_t cep_abi_versao(void)') as () => number,
  abrir: lib.func('int32_t cep_abrir(const char *caminho, int32_t modo, _Out_ cep_motor **saida)') as (
    caminho: string,
    modo: number,
    saida: [Handle],
  ) => number,
  fechar: lib.func('void cep_fechar(cep_motor *m)') as (m: Handle) => void,
  buscar: lib.func(
    'int32_t cep_buscar(const cep_motor *m, uint32_t cep, void *r, void *buf, size_t cap, void *usado)',
  ) as (m: Handle, cep: number, r: Buffer, buf: Buffer, cap: number, usado: BigUint64Array) => number,
  normalizar: lib.func('int32_t cep_normalizar(const void *texto, size_t tamanho, void *cep)') as (
    texto: Buffer | null,
    tamanho: number,
    cep: Uint32Array,
  ) => number,
  informacoes: lib.func('int32_t cep_informacoes(const cep_motor *m, void *i)') as (m: Handle, i: Buffer) => number,
  ultimoErro: lib.func('const char *cep_ultimo_erro(void)') as () => string | null,
};

/** Endereço numérico do handle nativo (para provar que duas aberturas são a mesma instância). */
export function enderecoDoHandle(h: Handle): bigint {
  return koffi.address(h);
}

// --- Versão: recusa carregar uma biblioteca com versão maior diferente -----------------

export const versaoAbi = nativo.abiVersao() >>> 0;
const maior = versaoAbi >>> 16;
if (maior !== CEP_ABI_MAJOR) {
  throw new Error(
    `Versão da ABI incompatível em ${caminhoDaBiblioteca}: maior ${maior}, este SDK espera ${CEP_ABI_MAJOR}.`,
  );
}
export const versaoAbiTexto = `${maior}.${versaoAbi & 0xffff}`;
