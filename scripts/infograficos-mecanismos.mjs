// Gera docs/imagens/infografico-mecanismos.png: uma peça por mecanismo, com a ilustração
// (docs/imagens/mecanismos/) e o ganho medido. Os bytes saem das etapas da cascata em
// docs/evidencias/2026-12-12-medicao-relatorio.json (as mesmas de dados/cascata.json); os tempos,
// do mesmo relatório.
//
//   node scripts/infograficos-mecanismos.mjs
//
// Mesmo visual de scripts/infograficos-docs.mjs. Precisa do Playwright com o Chromium instalado.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { chromium } from "@playwright/test";

const RAIZ = join(dirname(fileURLToPath(import.meta.url)), "..");
const ler = (p) => JSON.parse(readFileSync(join(RAIZ, p), "utf8"));
const rel = ler("docs/evidencias/2026-12-12-medicao-relatorio.json");
const imagem = (nome) =>
  `data:image/jpeg;base64,${readFileSync(join(RAIZ, "docs/imagens/mecanismos", `${nome}.jpg`)).toString("base64")}`;

const nf = (x, casas = 0) => x.toLocaleString("pt-BR", { minimumFractionDigits: casas, maximumFractionDigits: casas });
const mb = (b) => (b < 1e6 ? `${nf(b / 1e3, 0)} KB` : `${nf(b / 1e6, 1)} MB`);
const ns = (x) => (x < 1e3 ? `${nf(x, 0)} ns` : `${nf(x / 1e3, 2)} µs`);
const MAQ = "Apple M4 (Mac16,10), 16 GB, macOS";

// Quanto cada etapa da cascata tirou do arquivo, em bytes.
const csv = rel.etapas[0].bytes;
const final = rel.tamanho_arquivo;
const tirou = Object.fromEntries(rel.etapas.slice(1).map((e, i) => [e.id, rel.etapas[i].bytes - e.bytes]));
const soma = (ids) => ids.reduce((s, id) => s + tirou[id], 0);
const tm = rel.tempo;
const rastro = rel.rastros.find((r) => r.cep === "01310100");
const lidos = rastro.passos.reduce((s, p) => s + p.bytes, 0);

const tamanho = (nome, titulo, ids, oque, exemplo) => ({
  nome, titulo, oque, exemplo,
  ganho: `−${mb(soma(ids))}`,
  rodape: `${nf((100 * soma(ids)) / (csv - final), soma(ids) < 1e5 ? 2 : 1)}% de tudo que a cascata tirou`,
});

const pecas = [
  tamanho("dicionario", "Dicionário", ["dicionario"],
    "Cada texto distinto fica uma vez numa lista; a linha guarda só o número dele.",
    "1.198.922 CEPs com rua, 641.057 nomes diferentes"),
  tamanho("front-coding", "Front-coding", ["front-coding"],
    "Em ordem alfabética, cada nome guarda só o pedaço que difere do anterior.",
    "“Rua Doutor Abdalla…” → (13, “dalla Dualibi”)"),
  tamanho("huffman", "Huffman", ["huffman", "palavras"],
    "Símbolos e palavras comuns ganham códigos curtos; os raros, longos.",
    "“Avenida Paulista”: 22 bits contra 128"),
  tamanho("corridas", "Corridas e bitpack", ["rle-bitpack"],
    "Valor repetido em CEPs seguidos vira uma corrida; o resto usa só os bits que precisa.",
    "Plano Diretor Sul em 2.119 CEPs seguidos: uma corrida"),
  tamanho("lacunas", "Lacunas", ["elias-fano", "lacunas", "lacunas-contexto"],
    "Em vez do CEP inteiro, o passo desde o anterior, com um ponto de partida a cada 64.",
    "32 bits por CEP → 3,0 bits"),
  tamanho("previsao", "Previsão", ["ocorrencia", "contexto"],
    "O que dá para deduzir dos vizinhos não é guardado.",
    "Rua nova na ordem dos CEPs: 1 bit, sem número"),
  tamanho("faixas", "Faixas de município", ["faixas"],
    "CEPs seguidos da mesma cidade formam uma faixa; a cidade sai dela.",
    "5.882 faixas cobrem o Brasil"),
  {
    nome: "mmap", titulo: "mmap", oque: "O sistema traz do disco só as páginas que a consulta toca.",
    exemplo: `01310-100: ${rastro.passos.length} leituras pequenas`,
    ganho: `${nf(lidos)} bytes`, rodape: `lidos de ${nf(final)} · ${ns(tm.motor.p50)} por consulta`,
  },
  {
    nome: "memoria", titulo: "Modo em memória", oque: "Decodificado uma vez em linhas de 6 bytes, com prefetch.",
    exemplo: `${mb(tm.memoria.memoria_bytes)} de memória, carga em ${nf(tm.memoria.carga_ms)} ms`,
    ganho: ns(tm.memoria.p50), rodape: `por consulta, ${nf(tm.motor.p50 / tm.memoria.p50, 0)}× mais rápido que o modo arquivo`,
  },
];

const CSS = `
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body { background: #0e1116; color: #e8e6e1; font: 400 22px/1.35 "Inter", "Helvetica Neue", Arial, sans-serif; }
  .q { width: 1200px; padding: 56px 56px 44px; background:
       radial-gradient(900px 420px at 100% 0%, rgba(242,177,52,.10), transparent 70%), #0e1116; }
  .rot { font: 600 17px/1 "SF Mono", Menlo, monospace; letter-spacing: .16em; text-transform: uppercase; color: #f2b134; }
  h1 { font-size: 44px; line-height: 1.12; font-weight: 700; margin: 14px 0 8px; letter-spacing: -.01em; }
  h1 em { font-style: normal; color: #f2b134; }
  .sub { color: #9aa0a9; font-size: 21px; margin-bottom: 30px; }
  .nota { color: #747b86; font-size: 15px; margin-top: 26px; line-height: 1.45; }
  .grade { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
  .p { background: #151920; border: 1px solid #232934; border-radius: 14px; overflow: hidden; display: flex; flex-direction: column; }
  .p img { width: 100%; aspect-ratio: 16/9; object-fit: cover; display: block; }
  .c { padding: 14px 16px 16px; display: flex; flex-direction: column; gap: 6px; flex: 1; }
  .k { font: 600 12px/1 "SF Mono", Menlo, monospace; letter-spacing: .14em; color: #6b717b; }
  .t { font-weight: 650; font-size: 21px; }
  .d { color: #9aa0a9; font-size: 15px; line-height: 1.4; }
  .e { color: #c9c4b8; font-size: 14px; font-family: "SF Mono", Menlo, monospace; line-height: 1.4; }
  .g { font: 700 28px/1.1 "SF Mono", Menlo, monospace; color: #f2b134; margin-top: auto; padding-top: 6px; }
  .r { color: #8a909a; font-size: 13px; }
  .heroi { margin-top: 16px; display: grid; grid-template-columns: 540px 1fr; gap: 28px; align-items: center;
           background: #1a1810; border: 1px solid #f2b134; border-radius: 14px; overflow: hidden;
           box-shadow: 0 0 26px rgba(242,177,52,.22); }
  .heroi img { width: 100%; display: block; }
  .heroi .n { white-space: nowrap; font: 700 44px/1 "SF Mono", Menlo, monospace; color: #f2b134; }
  .heroi .t { font-size: 26px; margin-top: 10px; }
  .heroi .d { font-size: 17px; margin-top: 8px; padding-right: 28px; }
`;

const cartao = (p, i) => `<div class="p"><img src="${imagem(p.nome)}">
  <div class="c"><div class="k">PEÇA ${i + 1}</div><div class="t">${p.titulo}</div><div class="d">${p.oque}</div>
  <div class="e">${p.exemplo}</div><div class="g">${p.ganho}</div><div class="r">${p.rodape}</div></div></div>`;

const html = `<!doctype html><meta charset="utf-8"><style>${CSS}</style>
<div class="q"><div class="rot">Arquitetura · peça por peça</div>
  <h1>Nove peças pequenas, <em>um arquivo de ${mb(final)}</em></h1>
  <div class="sub">Sete peças encolhem o arquivo, e o ganho de cada uma foi medido; duas fazem a consulta ser rápida.</div>
  <div class="grade">${pecas.map(cartao).join("")}</div>
  <div class="heroi"><img src="${imagem("encaixe")}"><div>
    <div class="n">${mb(csv)} → ${mb(final)}</div>
    <div class="t">As peças encaixadas: ${nf(csv / final, 1)}× menor</div>
    <div class="d">Nenhuma peça sozinha chega lá. Cada uma trabalha no que a anterior deixou, e o arquivo continua consultável sem descompactar nada: ${nf(rel.divergencias)} divergências nos ${nf(rel.ceps)} CEPs.</div>
  </div></div>
  <div class="nota">Ganho de tamanho = bytes que a técnica tirou na cascata de <code>cep medir</code> (huffman inclui o Huffman por palavra; lacunas inclui Elias-Fano e o contexto; previsão inclui as ruas na ordem dos CEPs). Tempos: mediana por consulta. ${MAQ}. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json. Ilustrações: Gemini (Nano Banana).</div>
</div>`;

const navegador = await chromium.launch();
const pg = await navegador.newPage({ viewport: { width: 1200, height: 800 }, deviceScaleFactor: 2 });
await pg.setContent(html, { waitUntil: "load" });
const saida = join(RAIZ, "docs/imagens/infografico-mecanismos.png");
await pg.locator(".q").screenshot({ path: saida });
await navegador.close();
console.log("docs/imagens/infografico-mecanismos.png");
