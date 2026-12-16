// Benchmark do SDK de Node pelo roteiro comum (sdks/BENCH.md).
//
//   CEP_BASE=/caminho/base.cep npm run bench
//
// Lê as consultas de CEP_CONSULTAS (padrão cep-ffi/target/consultas.txt), mede as 8 chaves pela
// API pública e grava sdks/node/dados/bench.json. CEP_RODADAS (padrão 15) só serve para conferir
// que o bench roda; a medição publicada usa 15 rodadas.
import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { abrir, type Cep } from '../src/index';
import { nativo } from '../src/nativo';

const SDK = path.resolve(__dirname, '..', '..'); // sdks/node (o bench roda de dist/bench)
const RAIZ = path.resolve(SDK, '..', '..');
const COMANDO = 'sdks/node: npm run bench';
const MAQUINA = 'Apple M4 (Mac16,10), 16 GB, macOS 27.2.1';

const base = process.env.CEP_BASE;
if (!base) {
  console.error('Defina CEP_BASE com o caminho da base nacional (ver sdks/BENCH.md).');
  process.exit(2);
}
const arquivoConsultas = process.env.CEP_CONSULTAS ?? path.join(RAIZ, 'cep-ffi', 'target', 'consultas.txt');
const RODADAS = Number(process.env.CEP_RODADAS ?? 15);

const numeros = fs
  .readFileSync(arquivoConsultas, 'utf8')
  .split('\n')
  .filter((l) => l.length > 0)
  .map(Number);
const N = numeros.length;
// As strings "00000-000" ficam montadas antes de medir.
const textos = numeros.map((c) => {
  const s = String(c).padStart(8, '0');
  return `${s.slice(0, 5)}-${s.slice(5)}`;
});

function mediana(xs: number[]): number {
  const s = [...xs].sort((a, b) => a - b);
  return s[s.length >> 1];
}

let acumulador = 0; // soma algo de cada resultado para o JIT não descartar o trabalho

/** Uma passada de aquecimento e RODADAS passadas medidas; ns por consulta (mediana). */
function rodadas(passada: () => number): number {
  acumulador += passada();
  const ns: number[] = [];
  for (let r = 0; r < RODADAS; r++) {
    const t0 = process.hrtime.bigint();
    acumulador += passada();
    ns.push(Number(process.hrtime.bigint() - t0) / N);
  }
  return mediana(ns);
}

function porNumero(cep: Cep): number {
  let s = 0;
  for (let i = 0; i < N; i++) s += cep.buscar(numeros[i])?.cidade.length ?? 0;
  return s;
}

function porTexto(cep: Cep): number {
  let s = 0;
  for (let i = 0; i < N; i++) s += cep.buscar(textos[i])?.cidade.length ?? 0;
  return s;
}

/** Mediana de `vezes` execuções de `f`, em `escala` (1e3 = µs, 1e6 = ms). */
function repetir(vezes: number, escala: number, f: () => void): number {
  const xs: number[] = [];
  for (let i = 0; i < vezes; i++) {
    const t0 = process.hrtime.bigint();
    f();
    xs.push(Number(process.hrtime.bigint() - t0) / escala);
  }
  return mediana(xs);
}

const medidas: Record<string, { valor: number; unidade: string }> = {};
function por(chave: string, valor: number, unidade: string): void {
  console.log(`${chave.padStart(22)}: ${valor.toFixed(1)} ${unidade}`);
  medidas[chave] = { valor: Math.round(valor * 10) / 10, unidade };
}

console.log(`Node ${process.versions.node}, ${N} consultas de ${arquivoConsultas}, ${RODADAS} rodadas`);
console.log(`base: ${base}\n`);

// Carga do modo memória sem outra instância viva: abre, mede, fecha.
const carga = repetir(5, 1e6, () => abrir(base, { modo: 'memoria' }).fechar());

const memoria = abrir(base, { modo: 'memoria' });
const arquivo = abrir(base, { modo: 'arquivo' });
const info = memoria.info();

por('vazia', rodadas(() => {
  let s = 0;
  for (let i = 0; i < N; i++) s += nativo.abiVersao();
  return s;
}), 'ns');
por('numero_memoria', rodadas(() => porNumero(memoria)), 'ns');
por('numero_arquivo', rodadas(() => porNumero(arquivo)), 'ns');
por('texto_memoria', rodadas(() => porTexto(memoria)), 'ns');
por('texto_arquivo', rodadas(() => porTexto(arquivo)), 'ns');
por('carga_memoria', carga, 'ms');
// Com a base já aberta no modo memória, abrir() devolve a mesma instância (singleton), sem fechar.
por('reabrir', repetir(1000, 1e3, () => {
  if (abrir(base, { modo: 'memoria' }) !== memoria) throw new Error('reabrir não devolveu a mesma instância');
}), 'µs');
arquivo.fechar();
// Sem outra referência viva ao modo arquivo: cada abrir() mapeia a base de novo (o caso do FPM sem preload).
por('abrir_fechar_arquivo', repetir(200, 1e3, () => abrir(base, { modo: 'arquivo' }).fechar()), 'µs');
memoria.fechar();

console.log(`\n(acumulador ${acumulador})`);

function texto(cmd: string, args: string[]): string {
  try {
    return execFileSync(cmd, args, { cwd: RAIZ, encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
}

const versaoKoffi = (require('koffi') as { version: string }).version;
const hoje = new Date();
const data = `${hoje.getFullYear()}-${String(hoje.getMonth() + 1).padStart(2, '0')}-${String(hoje.getDate()).padStart(2, '0')}`;
const origem = { commit: texto('git', ['rev-parse', '--short', 'HEAD']), comando: COMANDO, data, fonte: 'medicao' };

const saida = {
  sdk: 'node',
  linguagem: `Node.js ${process.versions.node}`,
  ponte: `koffi ${versaoKoffi}`,
  maquina: MAQUINA,
  base: { ceps: info.ceps, bytes: fs.statSync(base).size },
  metodo: `${N / 1000} mil CEPs sorteados (cep-ffi/examples/consultas.rs), ${RODADAS} rodadas, mediana; ver sdks/BENCH.md`,
  rodadas: RODADAS,
  consultas: N,
  medidas: Object.fromEntries(
    Object.entries(medidas).map(([k, m]) => [k, { valor: m.valor, unidade: m.unidade, conferido: true, origem }]),
  ),
};

const destino = path.join(SDK, 'dados', 'bench.json');
fs.mkdirSync(path.dirname(destino), { recursive: true });
fs.writeFileSync(destino, JSON.stringify(saida, null, 2) + '\n');
console.log(`gravado em ${path.relative(RAIZ, destino)}`);
