// Gera os infográficos do README (docs/imagens/infografico-*.png) a partir dos dados medidos
// (dados/bancos.json e dados/comparacao.json). Nenhum número é digitado aqui: tudo sai dos JSON.
//
//   node scripts/infograficos.mjs
//
// Precisa do Playwright (já é dependência de desenvolvimento) com o Chromium instalado.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { chromium } from "@playwright/test";

const RAIZ = join(dirname(fileURLToPath(import.meta.url)), "..");
const ler = (p) => JSON.parse(readFileSync(join(RAIZ, p), "utf8"));
const bancos = ler("dados/bancos.json");
const comparacao = ler("dados/comparacao.json");
const base = ler("dados/base.json");

const csv = comparacao.itens.find((i) => i.id === "csv");
const item = (id) => bancos.itens.find((i) => i.id === id);

// Cada opção: nome, detalhe, tamanho (bytes), consulta (ns) e se é o motor (destaque).
const opcoes = [
  { id: "memoria", nome: "Motor em memória", det: "base inteira na RAM, feita para o cache", motor: true },
  { id: "motor", nome: "Motor, direto do arquivo", det: "mmap, sem descompactar nada", motor: true },
  { id: "postgres", nome: "PostgreSQL 17", det: "por linhas, chave primária no CEP" },
  { id: "duckdb-pk", nome: "DuckDB 2.0", det: "por colunas, com chave primária" },
  { id: "duckdb", nome: "DuckDB 2.0", det: "por colunas, sem índice" },
  { id: "clickhouse", nome: "ClickHouse 25.8", det: "por colunas, MergeTree" },
].map((o) => ({ ...o, tamanho: item(o.id).tamanho.valor, consulta: item(o.id).consulta.valor }));
opcoes.push({
  id: "csv", nome: "CSV", det: "texto, lido linha a linha",
  tamanho: csv.tamanho.valor, consulta: csv.consultaP50.valor,
});

const nf = (v, casas = 1) => v.toLocaleString("pt-BR", { minimumFractionDigits: casas, maximumFractionDigits: casas });
const mb = (b) => `${nf(b / 1e6)} MB`;
const tempo = (ns) =>
  ns < 1e3 ? `${nf(ns, 0)} ns` : ns < 1e6 ? `${nf(ns / 1e3, ns < 1e4 ? 1 : 0)} µs` : `${nf(ns / 1e6, ns < 1e7 ? 2 : 0)} ms`;
const vezes = (a, b) => `${Math.round(a / b).toLocaleString("pt-BR")}×`;
const porSeg = (ns) => {
  const s = 1e9 / ns;
  return s >= 1e6 ? `${nf(s / 1e6)} milhões/s` : s >= 1e3 ? `${nf(s / 1e3)} mil/s` : `${nf(s, 0)}/s`;
};

const pg = opcoes.find((o) => o.id === "postgres");
const mem = opcoes.find((o) => o.id === "memoria");
const arq = opcoes.find((o) => o.id === "motor");
const data = item("postgres").consulta.origem.data;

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
  .v { text-align: right; font: 700 26px/1 "SF Mono", Menlo, monospace; }
  .x { text-align: right; font-size: 15px; color: #8a909a; margin-top: 6px; }
  .m .x { color: #e8e6e1; }
  .nota { color: #747b86; font-size: 15px; margin-top: 26px; line-height: 1.45; }
  .cards { display: grid; grid-template-columns: repeat(4, 1fr); gap: 18px; margin-top: 10px; }
  .card { background: #151920; border: 1px solid #232934; border-radius: 16px; padding: 26px 24px; }
  .card .g { font: 700 54px/1 "SF Mono", Menlo, monospace; color: #f2b134; letter-spacing: -.02em; }
  .card .t { font-size: 19px; margin-top: 14px; color: #e8e6e1; font-weight: 600; }
  .card .c { font-size: 15px; margin-top: 6px; color: #8a909a; }
`;

function barras(lista, valor, rotulo, comparar, escalaLog) {
  const max = Math.max(...lista.map(valor));
  const min = Math.min(...lista.map(valor));
  const largura = (v) =>
    escalaLog
      ? 3 + 97 * (Math.log10(v) - Math.log10(min) + 0.15) / (Math.log10(max) - Math.log10(min) + 0.15)
      : Math.max(0.8, (100 * v) / max);
  return lista
    .map(
      (o) => `<div class="linha${o.motor ? " m" : ""}">
        <div><div class="n">${o.nome}</div><div class="d">${o.det}</div></div>
        <div class="trilho"><div class="barra" style="width:${largura(valor(o)).toFixed(2)}%"></div></div>
        <div><div class="v">${rotulo(valor(o))}</div><div class="x">${comparar(o)}</div></div>
      </div>`,
    )
    .join("");
}

const pagina = (corpo) => `<!doctype html><html lang="pt-BR"><meta charset="utf-8"><style>${CSS}</style><div class="q">${corpo}</div></html>`;

const porTempo = [...opcoes].sort((a, b) => a.consulta - b.consulta);
const porTamanho = [...opcoes].sort((a, b) => a.tamanho - b.tamanho);

const infograficos = {
  "infografico-tempo": pagina(`
    <p class="rot">Tempo de uma consulta por CEP</p>
    <h1>Em memória, <em>${vezes(pg.consulta, mem.consulta)} mais rápido</em> que o PostgreSQL</h1>
    <p class="sub">Uma consulta por vez, mediana, os mesmos CEPs sorteados em todas as opções. Barra maior = mais lento.</p>
    ${barras(porTempo, (o) => o.consulta, tempo, (o) => (o.id === "memoria" ? porSeg(o.consulta) + " num núcleo" : o.id === "motor" ? `${vezes(pg.consulta, o.consulta)} mais rápido que o PostgreSQL` : `${vezes(o.consulta, mem.consulta)} mais lento`), true)}
    <p class="nota">Escala logarítmica: a diferença real é muito maior do que as barras mostram. ClickHouse: média do clickhouse-benchmark. Apple M4, ${data}. PostgreSQL pelo cliente em Rust, DuckDB pelo Python no mesmo processo, ClickHouse pelo clickhouse-benchmark. Método e evidências: docs/benchmarks.</p>`),
  "infografico-tamanho": pagina(`
    <p class="rot">Espaço para guardar todos os CEPs</p>
    <h1>O arquivo inteiro: <em>${mb(arq.tamanho)}</em>, ${vezes(pg.tamanho, arq.tamanho)} menor que o PostgreSQL</h1>
    <p class="sub">${base.totalCeps.valor.toLocaleString("pt-BR")} CEPs com rua, complemento, bairro, cidade e UF. Nada resumido: 0 divergências na conferência.</p>
    ${barras(porTamanho, (o) => o.tamanho, mb, (o) => (o.id === "motor" ? "em disco" : o.id === "memoria" ? "de RAM" : `${nf(o.tamanho / arq.tamanho)}× o arquivo`), false)}
    <p class="nota">Escala linear. PostgreSQL: tabela + índice. DuckDB e ClickHouse: arquivo do banco depois da carga. Apple M4, ${data}.</p>`),
  "infografico-resumo": pagina(`
    <p class="rot">Motor de CEP · em números</p>
    <h1>Todos os CEPs do Brasil, <em>sem banco de dados</em></h1>
    <p class="sub">Estruturas de dados escolhidas coluna a coluna, em Rust, com cada número medido.</p>
    <div class="cards">
      <div class="card"><div class="g">${mb(arq.tamanho).replace(" MB", "")}<span style="font-size:28px"> MB</span></div><div class="t">a base inteira</div><div class="c">${vezes(pg.tamanho, arq.tamanho)} menor que o PostgreSQL</div></div>
      <div class="card"><div class="g">${nf(mem.consulta, 0)}<span style="font-size:28px"> ns</span></div><div class="t">por consulta, em memória</div><div class="c">${vezes(pg.consulta, mem.consulta)} mais rápido que o PostgreSQL</div></div>
      <div class="card"><div class="g">${nf(arq.consulta, 0)}<span style="font-size:28px"> ns</span></div><div class="t">direto do arquivo</div><div class="c">${vezes(pg.consulta, arq.consulta)} mais rápido, sem carregar nada</div></div>
      <div class="card"><div class="g">0</div><div class="t">divergências</div><div class="c">${base.totalCeps.valor.toLocaleString("pt-BR")} CEPs conferidos com a base</div></div>
    </div>
    <p class="nota">Apple M4, ${data}. Comparação com PostgreSQL 17, DuckDB 2.0 e ClickHouse 25.8 na mesma base (OpenCEP 2.0.1, dados dos Correios).</p>`),
};

const navegador = await chromium.launch({ channel: "chromium" });
const pg2 = await navegador.newPage({ deviceScaleFactor: 2, viewport: { width: 1200, height: 800 } });
for (const [nome, html] of Object.entries(infograficos)) {
  await pg2.setContent(html);
  const q = await pg2.$(".q");
  await q.screenshot({ path: join(RAIZ, "docs/imagens", `${nome}.png`) });
  console.log(`docs/imagens/${nome}.png`);
}
await navegador.close();
