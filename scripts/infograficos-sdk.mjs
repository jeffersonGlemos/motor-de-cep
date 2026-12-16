// Gera os infográficos de cada SDK (sdks/<sdk>/imagens/infografico-*.png) e o comparativo entre
// eles (sdks/imagens/infografico-sdks.png) a partir dos dados medidos pelo roteiro comum
// (sdks/BENCH.md): sdks/<sdk>/dados/bench.json, cep-ffi/dados/bench.json (referência em Rust e
// C) e dados/bancos.json (PostgreSQL). Nenhum número é digitado aqui: tudo sai dos JSON.
//
//   node scripts/infograficos-sdk.mjs            # todos os SDKs com dados/bench.json
//   node scripts/infograficos-sdk.mjs node php   # só estes
//
// Mesmo visual de scripts/infograficos.mjs. Precisa do Playwright com o Chromium instalado.
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { chromium } from "@playwright/test";

const RAIZ = join(dirname(fileURLToPath(import.meta.url)), "..");
const ler = (p) => JSON.parse(readFileSync(join(RAIZ, p), "utf8"));

const NOMES = { node: "Node.js", php: "PHP", csharp: "C#", java: "Java" };
const TODOS = Object.keys(NOMES);
const pedidos = process.argv.slice(2).length ? process.argv.slice(2) : TODOS;
const sdks = pedidos.filter((s) => existsSync(join(RAIZ, "sdks", s, "dados/bench.json")));

const ref = ler("cep-ffi/dados/bench.json");
const pgItem = ler("dados/bancos.json").itens.find((i) => i.id === "postgres");
const pg = { ns: pgItem.consulta.valor, data: pgItem.consulta.origem.data };

const v = (b, chave) => {
  const m = b.medidas[chave];
  if (!m) throw new Error(`${b.sdk}: falta medidas.${chave}`);
  return m.valor;
};

const nf = (x, casas = 1) => x.toLocaleString("pt-BR", { minimumFractionDigits: casas, maximumFractionDigits: casas });
const tempo = (ns) =>
  ns < 10 ? `${nf(ns, 1)} ns` : ns < 1e3 ? `${nf(ns, 0)} ns` : ns < 1e6 ? `${nf(ns / 1e3, ns < 1e4 ? 2 : 0)} µs` : `${nf(ns / 1e6, ns < 1e7 ? 2 : 0)} ms`;
const vezes = (a, b) => {
  const r = a / b;
  return `${r < 10 ? nf(r, 1) : Math.round(r).toLocaleString("pt-BR")}×`;
};
const porSeg = (ns) => {
  const s = 1e9 / ns;
  return s >= 1e6 ? `${nf(s / 1e6)} milhões/s` : s >= 1e3 ? `${nf(s / 1e3)} mil/s` : `${nf(s, 0)}/s`;
};

const CSS = `
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body { background: #0e1116; color: #e8e6e1; font: 400 22px/1.35 "Inter", "Helvetica Neue", Arial, sans-serif; }
  .q { width: 1200px; padding: 56px 64px 44px; background:
       radial-gradient(900px 420px at 100% 0%, rgba(242,177,52,.10), transparent 70%), #0e1116; }
  .rot { font: 600 17px/1 "SF Mono", Menlo, monospace; letter-spacing: .16em; text-transform: uppercase; color: #f2b134; }
  h1 { font-size: 46px; line-height: 1.12; font-weight: 700; margin: 14px 0 8px; letter-spacing: -.01em; }
  h1 em { font-style: normal; color: #f2b134; }
  .sub { color: #9aa0a9; font-size: 21px; margin-bottom: 34px; }
  .linha { display: grid; grid-template-columns: 330px 1fr 190px; align-items: center; gap: 18px; padding: 11px 0; border-top: 1px solid #1f242d; }
  .linha:first-of-type { border-top: 0; }
  .n { font-weight: 650; font-size: 22px; }
  .d { color: #8a909a; font-size: 15px; margin-top: 2px; }
  .trilho { height: 26px; background: #161a21; border-radius: 0 6px 6px 0; position: relative; }
  .barra { height: 100%; border-radius: 0 5px 5px 0; background: #4a515d; min-width: 6px; }
  .m .barra { background: #f2b134; box-shadow: 0 0 22px rgba(242,177,52,.45); }
  .r .barra { background: #8a6a2a; }
  .v { text-align: right; font: 700 26px/1 "SF Mono", Menlo, monospace; }
  .x { text-align: right; font-size: 15px; color: #8a909a; margin-top: 6px; }
  .m .x { color: #e8e6e1; }
  .nota { color: #747b86; font-size: 15px; margin-top: 26px; line-height: 1.45; }
  .cards { display: grid; grid-template-columns: repeat(4, 1fr); gap: 18px; margin-top: 10px; }
  .card { background: #151920; border: 1px solid #232934; border-radius: 16px; padding: 26px 24px; }
  .card .g { font: 700 54px/1 "SF Mono", Menlo, monospace; color: #f2b134; letter-spacing: -.02em; }
  .card .g span { font-size: 28px; }
  .card .t { font-size: 19px; margin-top: 14px; color: #e8e6e1; font-weight: 600; }
  .card .c { font-size: 15px; margin-top: 6px; color: #8a909a; }
`;

// classe: "m" (destaque: o SDK), "r" (referência Rust/C) ou "" (outros).
function barras(lista, escalaLog) {
  const max = Math.max(...lista.map((o) => o.ns));
  const min = Math.min(...lista.map((o) => o.ns));
  const largura = (x) =>
    escalaLog
      ? 3 + (97 * (Math.log10(x) - Math.log10(min) + 0.15)) / (Math.log10(max) - Math.log10(min) + 0.15)
      : Math.max(0.8, (100 * x) / max);
  return lista
    .map(
      (o) => `<div class="linha ${o.classe ?? ""}">
        <div><div class="n">${o.nome}</div><div class="d">${o.det}</div></div>
        <div class="trilho"><div class="barra" style="width:${largura(o.ns).toFixed(2)}%"></div></div>
        <div><div class="v">${o.rotulo ?? tempo(o.ns)}</div><div class="x">${o.cmp ?? ""}</div></div>
      </div>`,
    )
    .join("");
}

const pagina = (corpo) => `<!doctype html><html lang="pt-BR"><meta charset="utf-8"><style>${CSS}</style><div class="q">${corpo}</div></html>`;
const rodape = (b) =>
  `${b.maquina}. ${b.linguagem}, ${b.ponte}. ${b.consultas.toLocaleString("pt-BR")} CEPs sorteados da base nacional (${b.base.ceps.toLocaleString("pt-BR")} CEPs), média por consulta, mediana de ${b.rodadas} rodadas, ${b.medidas.vazia.origem.data} (commit ${b.medidas.vazia.origem.commit}). Roteiro: sdks/BENCH.md. Tudo medido num Mac mini M4 (Apple Silicon, arm64); medições em x86-64 ainda por vir.`;

function doSdk(sdk) {
  const b = ler(`sdks/${sdk}/dados/bench.json`);
  const L = NOMES[sdk];
  const mem = v(b, "numero_memoria");
  const arq = v(b, "numero_arquivo");
  const rMem = v(ref, "rust_memoria");
  const rArq = v(ref, "rust_arquivo");
  const cMem = v(ref, "numero_memoria");
  const ponte = Math.max(0, mem - cMem);

  const lista = [
    { nome: `${L}, em memória`, det: "buscar(número) da API, objeto pronto", ns: mem, classe: "m", cmp: porSeg(mem) + " num núcleo" },
    { nome: `${L}, em memória, texto`, det: 'buscar("01310-100"), com a validação', ns: v(b, "texto_memoria"), classe: "m", cmp: `${vezes(pg.ns, v(b, "texto_memoria"))} mais rápido que o PostgreSQL` },
    { nome: `${L}, direto do arquivo`, det: "mmap, sem carregar nada", ns: arq, classe: "m", cmp: `${vezes(pg.ns, arq)} mais rápido que o PostgreSQL` },
    { nome: "Rust direto, em memória", det: "o motor sem ponte nenhuma: o piso", ns: rMem, classe: "r", cmp: `a ponte ${L} soma ${tempo(Math.max(0, mem - rMem))}` },
    { nome: "Rust direto, arquivo", det: "o motor sem ponte, modo arquivo", ns: rArq, classe: "r", cmp: "o piso do modo arquivo" },
    { nome: "PostgreSQL 17", det: "chave primária no CEP, cliente em Rust", ns: pg.ns, cmp: `${vezes(pg.ns, mem)} mais lento` },
  ].sort((a, b2) => a.ns - b2.ns);

  const fronteira = [
    { nome: "Chamada vazia", det: `cep_abi_versao() pela ponte do ${L}`, ns: v(b, "vazia"), classe: "m", cmp: "só atravessar a fronteira" },
    { nome: "Chamada vazia em C", det: "a mesma função, chamada por C/Rust", ns: Math.max(v(ref, "vazia"), 0.1), classe: "r", cmp: "referência" },
    { nome: "Consulta pela ABI em C", det: "cep_buscar, textos no buffer, sem objeto", ns: cMem, classe: "r", cmp: "referência, em memória" },
    { nome: `Consulta no ${L}`, det: "buscar(número): ponte + strings + objeto", ns: mem, classe: "m", cmp: `${tempo(ponte)} além da ABI` },
  ];

  const pags = {
    "infografico-tempo": pagina(`
      <p class="rot">SDK ${L} · tempo de uma consulta por CEP</p>
      <h1>Em ${L}, <em>${vezes(pg.ns, mem)} mais rápido</em> que o PostgreSQL</h1>
      <p class="sub">A mesma base e as mesmas consultas do motor em Rust, chamadas de dentro do ${L}. Barra maior = mais lento.</p>
      ${barras(lista, true)}
      <p class="nota">Escala logarítmica. PostgreSQL: mediana por consulta medida no repositório raiz (${pg.data}). ${rodape(b)}</p>`),
    "infografico-fronteira": pagina(`
      <p class="rot">SDK ${L} · quanto custa a ponte</p>
      <h1>A ponte do ${L} soma <em>${tempo(ponte)}</em> a cada consulta</h1>
      <p class="sub">O motor responde em C; o resto é atravessar a fronteira e montar as strings e o objeto do ${L}.</p>
      ${barras(fronteira, true)}
      <p class="nota">Escala logarítmica. Consulta em memória, por número. ${rodape(b)}</p>`),
    "infografico-resumo": pagina(`
      <p class="rot">SDK ${L} · em números</p>
      <h1>Todos os CEPs do Brasil, <em>dentro do ${L}</em></h1>
      <p class="sub">${b.ponte} sobre a ABI em C do motor. Uma instância por processo, sem banco de dados.</p>
      <div class="cards">
        <div class="card"><div class="g">${tempo(mem).replace(/ (ns|µs|ms)$/, "<span> $1</span>")}</div><div class="t">por consulta, em memória</div><div class="c">${vezes(pg.ns, mem)} mais rápido que o PostgreSQL</div></div>
        <div class="card"><div class="g">${tempo(arq).replace(/ (ns|µs|ms)$/, "<span> $1</span>")}</div><div class="t">direto do arquivo</div><div class="c">sem carregar nada, memória compartilhada</div></div>
        <div class="card"><div class="g">${nf(v(b, "carga_memoria"), 0)}<span> ms</span></div><div class="t">para carregar em memória</div><div class="c">uma vez por processo</div></div>
        <div class="card"><div class="g">${tempo(v(b, "reabrir") * 1e3).replace(/ (ns|µs|ms)$/, "<span> $1</span>")}</div><div class="t">para abrir de novo</div><div class="c">devolve a mesma instância</div></div>
      </div>
      <p class="nota">${rodape(b)}</p>`),
  };
  return Object.fromEntries(Object.entries(pags).map(([nome, html]) => [`sdks/${sdk}/imagens/${nome}.png`, html]));
}

function comparativo() {
  const todos = TODOS.filter((s) => existsSync(join(RAIZ, "sdks", s, "dados/bench.json"))).map((s) => ({ s, b: ler(`sdks/${s}/dados/bench.json`) }));
  if (todos.length < 2) return {};
  const lista = [
    { nome: "Rust direto", det: "o motor sem ponte: o piso", ns: v(ref, "rust_memoria"), classe: "r", cmp: "referência" },
    { nome: "C pela ABI", det: "cep_buscar com o buffer", ns: v(ref, "numero_memoria"), classe: "r", cmp: "referência" },
    ...todos.map(({ s, b }) => ({ nome: NOMES[s], det: b.ponte, ns: v(b, "numero_memoria"), classe: "m", cmp: `${vezes(pg.ns, v(b, "numero_memoria"))} mais rápido que o PostgreSQL` })),
    { nome: "PostgreSQL 17", det: "chave primária no CEP, cliente em Rust", ns: pg.ns, cmp: "mediana por consulta" },
  ].sort((a, b2) => a.ns - b2.ns);
  const b0 = todos[0].b;
  return {
    "sdks/imagens/infografico-sdks.png": pagina(`
      <p class="rot">SDKs · uma consulta em memória, por linguagem</p>
      <h1>Toda linguagem fica <em>abaixo de ${tempo(Math.max(...todos.map(({ b }) => v(b, "numero_memoria"))))}</em> por CEP</h1>
      <p class="sub">A mesma base, as mesmas ${b0.consultas.toLocaleString("pt-BR")} consultas, o mesmo roteiro. Barra maior = mais lento.</p>
      ${barras(lista, true)}
      <p class="nota">Escala logarítmica. ${b0.maquina}. Média por consulta, mediana de ${b0.rodadas} rodadas; versões e pontes em sdks/&lt;sdk&gt;/dados/bench.json. Roteiro: sdks/BENCH.md. Tudo medido num Mac mini M4 (Apple Silicon, arm64); medições em x86-64 ainda por vir.</p>`),
  };
}

const paginas = Object.assign({}, ...sdks.map(doSdk), comparativo());
const navegador = await chromium.launch({ channel: "chromium" });
const aba = await navegador.newPage({ deviceScaleFactor: 2, viewport: { width: 1200, height: 800 } });
for (const [arquivo, html] of Object.entries(paginas)) {
  mkdirSync(dirname(join(RAIZ, arquivo)), { recursive: true });
  await aba.setContent(html);
  await (await aba.$(".q")).screenshot({ path: join(RAIZ, arquivo) });
  console.log(arquivo);
}
await navegador.close();
