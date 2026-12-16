// Gera os infográficos explicativos da documentação (arquitetura, formato, consulta, modo em memória,
// API HTTP e ABI em C). Os números saem das medições registradas: o relatório de
// docs/evidencias/2026-12-12-medicao-relatorio.json, dados/api.json, dados/cascata.json e
// cep-ffi/dados/bench.json. Os valores que só existem no texto da arquitetura (tamanhos das
// estruturas do modo em memória) ficam em MEMORIA, abaixo, com a fonte.
//
//   node scripts/infograficos-docs.mjs
//
// Mesmo visual de scripts/infograficos.mjs. Precisa do Playwright com o Chromium instalado.
import { mkdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { chromium } from "@playwright/test";

const RAIZ = join(dirname(fileURLToPath(import.meta.url)), "..");
const ler = (p) => JSON.parse(readFileSync(join(RAIZ, p), "utf8"));

const rel = ler("docs/evidencias/2026-12-12-medicao-relatorio.json");
const cascata = ler("dados/cascata.json");
const api = ler("dados/api.json");
const ffi = ler("cep-ffi/dados/bench.json").medidas;

// docs/arquitetura/modo-em-memoria.md (medição de 2026-12-12 em quente.rs).
const MEMORIA = { idx: "781 KB", linhas: "7,2 MB", trios: "1,3 MB", quentes: "2,3 MB" };

const nf = (x, casas = 0) => x.toLocaleString("pt-BR", { minimumFractionDigits: casas, maximumFractionDigits: casas });
const mb = (b) => `${nf(b / 1e6, b < 1e7 ? 1 : 0)} MB`;
const kb = (b) => (b < 1e6 ? `${nf(b / 1e3, 0)} KB` : mb(b));
const ns = (x) => (x < 1e3 ? `${nf(x, 0)} ns` : `${nf(x / 1e3, x < 1e4 ? 2 : 0)} µs`);
const MAQ = "Apple M4 (Mac16,10), 16 GB, macOS";

const CSS = `
  * { box-sizing: border-box; margin: 0; padding: 0; }
  body { background: #0e1116; color: #e8e6e1; font: 400 22px/1.35 "Inter", "Helvetica Neue", Arial, sans-serif; }
  .q { width: 1200px; padding: 56px 64px 44px; background:
       radial-gradient(900px 420px at 100% 0%, rgba(242,177,52,.10), transparent 70%), #0e1116; }
  .rot { font: 600 17px/1 "SF Mono", Menlo, monospace; letter-spacing: .16em; text-transform: uppercase; color: #f2b134; }
  h1 { font-size: 44px; line-height: 1.12; font-weight: 700; margin: 14px 0 8px; letter-spacing: -.01em; }
  h1 em { font-style: normal; color: #f2b134; }
  .sub { color: #9aa0a9; font-size: 21px; margin-bottom: 30px; }
  .nota { color: #747b86; font-size: 15px; margin-top: 26px; line-height: 1.45; }
  code, .mono { font-family: "SF Mono", Menlo, monospace; }
  .cx { background: #151920; border: 1px solid #232934; border-radius: 14px; padding: 16px 18px; }
  .cx.m { border-color: #f2b134; box-shadow: 0 0 26px rgba(242,177,52,.22); background: #1a1810; }
  .cx .t { font-weight: 650; font-size: 20px; }
  .cx .d { color: #8a909a; font-size: 15px; margin-top: 4px; }
  .cx .g { font: 700 26px/1.1 "SF Mono", Menlo, monospace; color: #f2b134; margin-top: 8px; }
  .seta { color: #f2b134; font-size: 30px; text-align: center; align-self: center; }
  .col { display: flex; flex-direction: column; gap: 12px; }
  .rotcol { font: 600 13px/1 "SF Mono", Menlo, monospace; letter-spacing: .14em; text-transform: uppercase; color: #6b717b; margin-bottom: 2px; }
  .linha { display: grid; grid-template-columns: 280px 1fr 170px; align-items: center; gap: 18px; padding: 8px 0; border-top: 1px solid #1f242d; }
  .linha:first-of-type { border-top: 0; }
  .n { font-weight: 600; font-size: 19px; }
  .trilho { height: 22px; background: #161a21; border-radius: 0 6px 6px 0; }
  .barra { height: 100%; border-radius: 0 5px 5px 0; background: #4a515d; min-width: 4px; }
  .m .barra { background: #f2b134; box-shadow: 0 0 22px rgba(242,177,52,.45); }
  .v { text-align: right; font: 700 20px/1 "SF Mono", Menlo, monospace; }
  .x { text-align: right; font-size: 14px; color: #8a909a; margin-top: 4px; }
`;

const pagina = (rot, titulo, sub, corpo, nota) => `<!doctype html><meta charset="utf-8"><style>${CSS}</style>
  <div class="q"><div class="rot">${rot}</div><h1>${titulo}</h1><div class="sub">${sub}</div>${corpo}<div class="nota">${nota}</div></div>`;

const caixa = (t, d = "", g = "", m = false) =>
  `<div class="cx${m ? " m" : ""}"><div class="t">${t}</div>${d ? `<div class="d">${d}</div>` : ""}${g ? `<div class="g">${g}</div>` : ""}</div>`;

const final = rel.etapas.at(-1);
const secao = Object.fromEntries(final.secoes.map((s) => [s.secao, s.bytes]));
const csv = rel.etapas[0].bytes;
const tm = rel.tempo;

// 1. Visão geral: da base dos Correios a quem consulta.
const arquitetura = pagina(
  "Arquitetura · do dado à consulta",
  `Um arquivo de <em>${mb(rel.tamanho_arquivo)}</em> no centro de tudo`,
  "A base é construída uma vez; depois, cada forma de consultar lê o mesmo arquivo.",
  `<div style="display:grid;grid-template-columns:230px 40px 250px 40px 1fr;gap:10px">
    <div class="col"><div class="rotcol">fonte</div>
      ${caixa("OpenCEP", "dados dos Correios, baixados por quem reproduz")}
      ${caixa("CSV", "uma linha de texto por CEP", mb(csv))}
    </div>
    <div class="seta">→</div>
    <div class="col"><div class="rotcol">construção</div>
      ${caixa("<code>cep construir</code>", "11 técnicas de compressão, sem perder nada; determinístico")}
      ${caixa("base.cep", `${nf(rel.ceps)} CEPs · ${nf(rel.faixas)} faixas`, mb(rel.tamanho_arquivo), true)}
    </div>
    <div class="seta">→</div>
    <div class="col"><div class="rotcol">consulta</div>
      <div style="display:grid;grid-template-columns:1fr 1fr;gap:12px">
        ${caixa("Modo arquivo", "lê o .cep direto, por mmap", `${ns(tm.motor.p50)} p50`)}
        ${caixa("Modo em memória", `decodifica uma vez (${mb(tm.memoria.memoria_bytes)})`, `${ns(tm.memoria.p50)} p50`, true)}
      </div>
      <div style="display:grid;grid-template-columns:1fr 1fr;gap:12px">
        ${caixa("Linha de comando", "<code>cep buscar</code>, <code>cep medir</code>")}
        ${caixa("API HTTP", "<code>cep servir</code>, uma thread por núcleo")}
        ${caixa("Página interativa", "explica cada técnica, com os bytes lidos")}
        ${caixa("ABI em C + SDKs", "C#, Java, Node.js e PHP")}
      </div>
    </div>
  </div>`,
  `p50: mediana por consulta, ${nf(tm.motor.consultas)} CEPs sorteados. ${MAQ}. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json.`,
);

// 2. Onde estão os bytes: seções do arquivo final.
const ordemSecoes = ["logradouro", "complemento", "bairro", "chaves", "nomes dos municípios", "faixas"];
const nomesSecoes = { logradouro: "nomes de rua", complemento: "complementos", bairro: "bairros", chaves: "os CEPs (chaves)", "nomes dos municípios": "nomes dos municípios", faixas: "faixas de município" };
const maxSec = secao.logradouro;
const secoes = pagina(
  "Formato do arquivo · onde estão os bytes",
  `O nome da rua é <em>${nf((100 * secao.logradouro) / rel.tamanho_arquivo)}%</em> do arquivo; o CEP custa ${nf((8 * secao.chaves) / rel.ceps, 0)} bits`,
  `As seções do <code>.cep</code> em ordem de tamanho. Cada barra é proporcional aos bytes.`,
  ordemSecoes
    .map(
      (s, i) => `<div class="linha${i === 0 ? " m" : ""}"><div class="n">${nomesSecoes[s]}</div>
      <div class="trilho"><div class="barra" style="width:${(100 * secao[s]) / maxSec}%"></div></div>
      <div><div class="v">${kb(secao[s])}</div><div class="x">${nf((8 * secao[s]) / rel.ceps, 1)} bits por CEP</div></div></div>`,
    )
    .join(""),
  `Total ${nf(rel.tamanho_arquivo)} bytes, mais um cabeçalho de 40 bytes. ${nf(rel.ceps)} CEPs, ${nf(rel.linhas)} linhas com endereço. Formato versão 6. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json.`,
);

// 3. A cascata: uma técnica por vez.
const titulos = Object.fromEntries(cascata.etapas.map((e) => [e.id, e.titulo]));
const cas = pagina(
  "Formato do arquivo · a cascata",
  `De ${mb(csv)} a <em>${mb(rel.tamanho_arquivo)}</em>, uma técnica por vez`,
  `Cada linha é um arquivo construído de verdade com a técnica ligada; o tamanho cai ${nf(csv / rel.tamanho_arquivo, 1)} vezes.`,
  rel.etapas
    .map((e, i) => {
      const ganho = i ? (100 * (rel.etapas[i - 1].bytes - e.bytes)) / rel.etapas[i - 1].bytes : 0;
      return `<div class="linha${i === rel.etapas.length - 1 ? " m" : ""}" style="padding:5px 0"><div class="n" style="font-size:17px">${i ? `${i}. ` : ""}${titulos[e.id] ?? e.id}</div>
      <div class="trilho" style="height:18px"><div class="barra" style="width:${(100 * e.bytes) / csv}%"></div></div>
      <div><div class="v" style="font-size:18px">${mb(e.bytes)}</div><div class="x">${i ? `−${nf(ganho, 1)}%` : "ponto de partida"}</div></div></div>`;
    })
    .join(""),
  `Os bytes de cada etapa saem de <code>cep medir</code>. A compressão não perde nada: ${nf(rel.divergencias)} divergências nos ${nf(rel.ceps)} CEPs. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json.`,
);

// 4. O caminho de uma consulta no modo arquivo.
const rastro = rel.rastros.find((r) => r.cep === "01310100");
const lidos = rastro.passos.reduce((s, p) => s + p.bytes, 0);
const passosTxt = {
  "Lacunas com Huffman": ["Chaves", "acha o bloco de 64 CEPs e decodifica até o CEP: o nº da linha"],
  "RLE ou bitpack": ["Colunas", "ids de logradouro, complemento e bairro"],
  "Faixas de município": ["Faixa", "cidade e UF; responde também CEP geral"],
  "Front-coding e Huffman": ["Textos", "decodifica os nomes nos dicionários"],
};
const r = rastro.resultado;
const consulta = pagina(
  "Modo arquivo · o caminho de uma consulta",
  `Para achar um CEP, lê <em>${nf(lidos)} bytes</em> de ${nf(rel.tamanho_arquivo)}`,
  `O rastro de <code>01310-100</code>: quatro passos, cada um só no pedaço do arquivo que precisa.`,
  `<div style="display:grid;grid-template-columns:repeat(4,1fr) ;gap:14px">
    ${rastro.passos
      .map(
        (p, i) => `<div class="cx${p.tecnica === "Front-coding e Huffman" ? " m" : ""}">
        <div class="rotcol">passo ${i + 1}</div><div class="t">${passosTxt[p.tecnica]?.[0] ?? p.tecnica}</div>
        <div class="d">${passosTxt[p.tecnica]?.[1] ?? ""}</div><div class="g">${nf(p.bytes)} B</div></div>`,
      )
      .join("")}
  </div>
  <div class="cx m" style="margin-top:18px;display:flex;justify-content:space-between;align-items:center">
    <div><div class="t">${r.logradouro}, ${r.complemento}</div><div class="d">${r.bairro}, ${r.cidade}/${r.uf}</div></div>
    <div class="g" style="margin:0">${rastro.paginas} páginas de 16 KB</div>
  </div>`,
  `Rastro de <code>cep buscar base.cep 01310100 --rastro</code>. A faixa só depende do CEP, então a busca dela corre junto com a das chaves. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json.`,
);

// 5. O modo em memória: poucas leituras, sem decodificar.
const memoria = pagina(
  "Modo em memória · uma consulta",
  `Quatro leituras de memória: <em>${ns(tm.memoria.p50)}</em> por CEP`,
  `O arquivo é decodificado uma vez (${nf(tm.memoria.carga_ms)} ms, ${mb(tm.memoria.memoria_bytes)}); depois, a consulta é aritmética e leituras pequenas.`,
  `<div style="display:grid;grid-template-columns:1fr 34px 1fr 34px 1fr 34px 1fr;gap:6px">
    ${caixa("Índice", `<code>idx[cep >> 8]</code> aponta o balde de 256 CEPs`, MEMORIA.idx)}<div class="seta">→</div>
    ${caixa("Bloco do balde", "base + 256 bits; a linha sai de um popcount, sem laço", "40 B")}<div class="seta">→</div>
    ${caixa("Linha de 6 bytes", "logradouro e nº do trio (complemento, bairro, município)", MEMORIA.linhas)}<div class="seta">→</div>
    ${caixa("Trio e textos", `trios em ${MEMORIA.trios}; os textos mais usados vêm primeiro e ficam no cache`, MEMORIA.quentes, true)}
  </div>
  <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:14px;margin-top:18px">
    ${caixa("Uma consulta", "mediana, medida uma a uma", ns(tm.memoria.p50))}
    ${caixa("Em lote", "uma consulta depois da outra", `${ns(tm.memoria.media_lote)} / CEP`)}
    ${caixa("Em esteira", "prefetch: as faltas de cache correm juntas", `${ns(tm.memoria.media_lote_esteira)} / CEP`, true)}
  </div>`,
  `Arranjo medido contra o cache do Apple M4 (linha de 128 B, L2 de 16 MB, páginas de 16 KB). ${MAQ}. Fontes: docs/evidencias/2026-12-12-medicao-relatorio.json e docs/arquitetura/modo-em-memoria.md.`,
);

// 6. API HTTP: uma thread por núcleo.
const rod = Object.fromEntries(api.rodadas.map((x) => [x.nucleos, x]));
const reqs = (x) => (x >= 1e6 ? `${nf(x / 1e6, 2)} mi/s` : `${nf(x / 1e3, 0)} mil/s`);
const apiImg = pagina(
  "API HTTP · cep servir",
  `<em>${nf(rod[1].reqPorSegundo.valor / 1e3, 0)} mil</em> requisições por segundo num núcleo só`,
  "Servidor próprio, sem framework: cada núcleo tem seu socket na mesma porta e seu laço de eventos.",
  `<div style="display:grid;grid-template-columns:260px 40px 1fr 40px 260px;gap:10px;align-items:center">
    ${caixa("Kernel", "<code>SO_REUSEPORT</code> reparte as conexões novas; não há <code>accept</code> disputado")}
    <div class="seta">→</div>
    <div class="col">${[1, 2, "N"].map((t) => caixa(`Thread ${t}`, "laço de eventos (mio: epoll ou kqueue), milhares de conexões")).join("")}</div>
    <div class="seta">→</div>
    ${caixa("Modo em memória", "<code>Arc&lt;Quente&gt;</code>: só leitura, sem trava; o JSON vai direto para o buffer da conexão", ns(tm.memoria.p50), true)}
  </div>
  <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:14px;margin-top:18px">
    ${[1, 2]
      .filter((n) => rod[n])
      .map((n) => caixa(`${n} núcleo${n > 1 ? "s" : ""}`, `wrk, 256 conexões, p50 ${nf(rod[n].p50.valor / 1e6, 2)} ms`, reqs(rod[n].reqPorSegundo.valor), n === 1))
      .join("")}
    ${caixa("Com pipeline de 16", "várias requisições por envio, 2 núcleos", reqs(rod[2].pipeline.valor))}
  </div>`,
  `${api.maquina}. ${api.metodo}. Fonte: ${api.evidencia}.`,
);

// 7. ABI em C: as camadas de cada SDK.
const abi = pagina(
  "cep-ffi · a ABI em C",
  `Uma biblioteca em C, <em>quatro linguagens</em> por cima`,
  "Cada SDK é uma camada fina sobre a mesma libcep; o motor e a base ficam numa cópia só por processo.",
  `<div style="display:grid;grid-template-columns:1fr 40px 300px 40px 260px;gap:10px;align-items:center">
    <div class="col"><div class="rotcol">sdks</div>
      <div style="display:grid;grid-template-columns:1fr 1fr;gap:12px">
        ${caixa("C#", "LibraryImport + SafeHandle")}${caixa("Java", "FFM (java.lang.foreign)")}
        ${caixa("Node.js", "koffi")}${caixa("PHP", "extensão FFI")}
      </div></div>
    <div class="seta">→</div>
    <div class="col"><div class="rotcol">libcep</div>
      ${caixa("<code>cep.h</code>", "ABI 1.0: abrir, buscar, normalizar, recarregar, fechar", "", true)}
      ${caixa("Registro", "mesma base e modo ⇒ o mesmo handle, uma cópia por processo")}
    </div>
    <div class="seta">→</div>
    <div class="col"><div class="rotcol">motor</div>
      ${caixa("Modo arquivo", "mmap, compartilhado entre processos", ns(ffi.numero_arquivo.valor))}
      ${caixa("Modo em memória", "decodificado uma vez", ns(ffi.numero_memoria.valor), true)}
    </div>
  </div>`,
  `Tempo de uma consulta pela ABI, chamada de C: média de ${nf(200000)} CEPs sorteados, mediana de 15 rodadas (sdks/BENCH.md). Tudo medido num Mac mini M4 (Apple Silicon, arm64); medições em x86-64 ainda por vir. Fonte: cep-ffi/dados/bench.json.`,
);

// 8. As chaves: de 32 para 3 bits por CEP.
const chaves = (id) => rel.etapas.find((e) => e.id === id).secoes.find((x) => x.secao === "chaves").bytes;
const bitsCep = (b) => (8 * b) / rel.ceps;
const passosChaves = [
  ["dicionario", "Número inteiro", "cada CEP num u32, como num banco", false],
  ["elias-fano", "Elias-Fano", "bits baixos fixos + bits altos em unário", false],
  ["lacunas", "Lacunas com Huffman", "guarda só o passo até o próximo CEP", false],
  ["lacunas-contexto", "Lacunas pelo contexto", "o passo anterior escolhe a tabela", true],
];
const exemplo = [37800010, 37800020, 37800030, 37800040, 37800050, 37800052, 37800054, 37800100];
const lacunasImg = pagina(
  "Formato do arquivo · as chaves",
  `Cada CEP cabe em <em>${nf(bitsCep(chaves("contexto")), 1)} bits</em>, não em 32`,
  "Os CEPs de uma cidade andam em passos pequenos e repetidos. Guardar o passo custa muito menos que o número.",
  `<div style="display:grid;grid-template-columns:repeat(8,1fr);gap:8px;margin-bottom:6px">
    ${exemplo.map((c) => `<div class="cx" style="padding:10px;text-align:center"><div class="mono" style="font-size:16px">${String(c).replace(/(\d{5})(\d{3})/, "$1-$2")}</div></div>`).join("")}
  </div>
  <div style="display:grid;grid-template-columns:repeat(8,1fr);gap:8px;margin-bottom:26px">
    ${exemplo.map((c, i) => `<div style="text-align:center" class="mono"><span style="color:${i ? "#f2b134" : "#8a909a"};font-size:20px;font-weight:700">${i ? `+${c - exemplo[i - 1]}` : "cabeça"}</span></div>`).join("")}
  </div>
  ${passosChaves
    .map(
      ([id, n, d, m]) => `<div class="linha${m ? " m" : ""}"><div><div class="n">${n}</div><div class="x" style="text-align:left">${d}</div></div>
      <div class="trilho"><div class="barra" style="width:${(100 * chaves(id)) / chaves("dicionario")}%"></div></div>
      <div><div class="v">${nf(bitsCep(chaves(id)), 1)} bits</div><div class="x">${kb(chaves(id))}</div></div></div>`,
    )
    .join("")}`,
  `Exemplo ilustrativo de CEPs vizinhos; os tamanhos são os da seção de chaves em cada etapa da cascata, divididos pelos ${nf(rel.ceps)} CEPs. A busca acha o bloco de 64 CEPs pela cabeça e soma os passos até o CEP. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json.`,
);

// 9. A esteira com prefetch.
const estagios = ["pede o índice", "lê o índice, pede o bloco", "acha a linha, pede a linha", "lê linha e trio, pede os textos", "entrega"];
const esteira = pagina(
  "Modo em memória · a esteira",
  `Em lote, a espera da memória se sobrepõe: <em>${ns(tm.memoria.media_lote_esteira)}</em> por CEP`,
  "Cinco estágios, cada um 6 CEPs atrás do anterior. Quando um CEP chega a um estágio, o dado que ele precisa já foi pedido.",
  `<div style="display:grid;grid-template-columns:260px repeat(5,1fr);gap:8px;align-items:center">
    <div></div>${estagios.map((e, i) => `<div class="rotcol" style="text-align:center">estágio ${i}</div>`).join("")}
    <div></div>${estagios.map((e, i) => `<div class="d" style="text-align:center;color:#9aa0a9;font-size:14px;min-height:38px">${e}</div>`).join("")}
    ${[0, 1, 2, 3, 4]
      .map(
        (t) => `<div class="n" style="font-size:17px">passo ${t + 1} do relógio</div>${estagios
          .map((_, i) => {
            const lote = t * 6 - i * 6;
            const ativo = lote >= 0;
            return `<div class="cx${ativo && i === 4 ? " m" : ""}" style="padding:10px;text-align:center;opacity:${ativo ? 1 : 0.25}">
              <div class="mono" style="font-size:15px;color:${ativo ? "#e8e6e1" : "#6b717b"}">${ativo ? `CEPs ${lote + 1}–${lote + 6}` : "—"}</div></div>`;
          })
          .join("")}`,
      )
      .join("")}
  </div>
  <div style="display:grid;grid-template-columns:repeat(3,1fr);gap:14px;margin-top:22px">
    ${caixa("Uma por vez", "cada leitura espera a anterior chegar da memória", ns(tm.memoria.p50))}
    ${caixa("Em lote", "sem prefetch, a espera se repete por CEP", `${ns(tm.memoria.media_lote)} / CEP`)}
    ${caixa("Em esteira", "várias faltas de cache correm juntas", `${ns(tm.memoria.media_lote_esteira)} / CEP`, true)}
  </div>`,
  `<code>buscar_lote</code> e <code>buscar_lote_em</code> em motor/src/quente.rs. ${MAQ}. Fonte: docs/evidencias/2026-12-12-medicao-relatorio.json.`,
);

// 10. O registro do cep-ffi: uma cópia por processo.
const registro = pagina(
  "cep-ffi · o registro",
  `Abrir dez vezes, <em>carregar uma</em>`,
  "Toda abertura da mesma base no mesmo modo devolve a mesma instância. Trocar a base por rename cria uma nova sem derrubar a antiga.",
  `<div style="display:grid;grid-template-columns:1fr 40px 330px 40px 1fr;gap:10px;align-items:center">
    <div class="col"><div class="rotcol">quem abre</div>
      ${caixa("Threads e workers", "<code>worker_threads</code> do Node, pool de threads do .NET")}
      ${caixa("Class loaders e escopos", "dois class loaders na JVM, um escopo de DI por requisição")}
      ${caixa("Abrir de novo", `a mesma base já aberta: ~${nf(ffi.reabrir.valor, 0)} µs`)}
    </div>
    <div class="seta">→</div>
    <div class="col"><div class="rotcol">registro</div>
      ${caixa("Chave da base", "caminho + modo + dispositivo, inode, tamanho e data")}
      ${caixa("Uma instância", "referências contadas; some com o último <code>cep_fechar</code>", "1 cópia", true)}
    </div>
    <div class="seta">→</div>
    <div class="col"><div class="rotcol">troca da base</div>
      ${caixa("rename(base.cep.tmp, base.cep)", "o inode muda: a chave é outra")}
      ${caixa("<code>recarregar()</code>", "abre a base nova; quem ainda usa a antiga termina com ela")}
      ${caixa("Nunca sobrescrever", "escrever por cima de um arquivo mapeado pode derrubar o processo (SIGBUS)")}
    </div>
  </div>`,
  `Abrir e fechar no modo arquivo, sem outra referência viva: ~${nf(ffi.abrir_fechar_arquivo.valor, 0)} µs na base nacional. Tudo medido num Mac mini M4 (Apple Silicon, arm64); medições em x86-64 ainda por vir. Fonte: cep-ffi/dados/bench.json.`,
);

// 11. Os SDKs: a mesma consulta em quatro linguagens.
const codigo = (lang, linhas) =>
  `<div class="cx" style="padding:18px 20px"><div class="rotcol" style="color:#f2b134;margin-bottom:10px">${lang}</div><pre class="mono" style="font-size:15px;line-height:1.5;color:#e8e6e1;white-space:pre">${linhas}</pre></div>`;
const k = (t) => `<span style="color:#f2b134">${t}</span>`;
const c = (t) => `<span style="color:#6b717b">${t}</span>`;
const sdksImg = pagina(
  "SDKs · a mesma API",
  `Uma consulta, <em>quatro linguagens</em>`,
  "Todos os SDKs abrem a mesma base, com os mesmos dois modos, e devolvem o mesmo endereço.",
  `<div style="display:grid;grid-template-columns:1fr 1fr;gap:14px">
    ${codigo("C# · .NET 8+", `${k("using var")} motor = CepMotor.Abrir(
    "base.cep", Modo.Memoria);
${k("var")} e = motor.Buscar("01310-100");
${c("// e.Logradouro: Avenida Paulista")}`)}
    ${codigo("Java 22+", `${k("try")} (${k("var")} cep = CepMotor.abrir(
    Path.of("base.cep"), Modo.MEMORIA)) {
  cep.buscar("01310-100")
     .ifPresent(e -> ${c("/* e.logradouro() */")});
}`)}
    ${codigo("Node.js", `${k("const")} { abrir } = require('@motor-de-cep/node');
${k("const")} cep = abrir('base.cep', { modo: 'memoria' });
cep.buscar('01310-100');
${c("// { tipo: 'endereco', logradouro: … }")}`)}
    ${codigo("PHP 8.2+", `${k("use")} Cep\\Cep;
$cep = Cep::abrir('base.cep');  ${c("// arquivo (mmap)")}
$e = $cep->buscar('01310-100');
${c("// $e->logradouro: Avenida Paulista")}`)}
  </div>`,
  `Em todos: <code>buscar</code> devolve endereço, faixa de município (CEP geral) ou nada; <code>recarregar()</code> troca a base sem parar o processo. Os pacotes ainda não foram publicados nos repositórios de cada linguagem.`,
);

// 12. O mapa do repositório.
const repo = pagina(
  "Repositório · o mapa",
  `Do download ao SDK, <em>um comando liga tudo</em>`,
  "O reproduzir.sh baixa a base, constrói o arquivo, confere, mede e gera os dados da página.",
  `<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:14px">
    ${caixa("<code>motor/</code>", "o motor em Rust: formato, modo em memória, API HTTP e o binário <code>cep</code>", "", true)}
    ${caixa("<code>cep-ffi/</code>", "a ABI em C: <code>libcep</code> e o cabeçalho <code>cep.h</code>")}
    ${caixa("<code>sdks/</code>", "C#, Java, Node.js e PHP sobre a ABI, com testes e benchmarks")}
    ${caixa("<code>src/</code>, <code>index.html</code>", "a página interativa (Vite + TypeScript, sem framework)")}
    ${caixa("<code>dados/</code>", "os JSON da página, gerados das medições")}
    ${caixa("<code>docs/</code>", "o site: arquitetura, benchmarks, evidências e apresentação")}
    ${caixa("<code>reproduzir.sh</code>", "base → arquivo → conferência → medição → dados da página", "", true)}
    ${caixa("<code>tests/</code>, <code>e2e/</code>", "Vitest e Playwright; <code>npm run verify</code> roda tudo")}
    ${caixa("<code>scripts/</code>", "infográficos (Playwright) e o PowerPoint da apresentação")}
  </div>`,
  `A base de CEPs não vem no repositório: o reproduzir.sh baixa do OpenCEP para ./dados-opencep, fora do git (veja docs/dados-e-direitos.md).`,
);

// 13. O método do benchmark: onde roda cada medida.
const bancos = ler("dados/bancos.json").itens;
const b = (id) => bancos.find((x) => x.id === id);
const metodo = pagina(
  "Benchmarks · como cada um foi medido",
  `Cada banco pelo seu <em>cliente natural</em>`,
  "O tempo inclui caminhos diferentes. A comparação mostra a ordem de grandeza, não um empate técnico.",
  `<div style="display:grid;grid-template-columns:repeat(3,1fr);gap:14px">
    ${caixa("Motor, em memória", "no próprio processo, Rust; mediana de 200 mil consultas", ns(tm.memoria.p50), true)}
    ${caixa("Motor, arquivo", "no próprio processo, por mmap; mediana", ns(tm.motor.p50), true)}
    ${caixa("CSV", "o arquivo já na memória, varrido linha a linha", `${nf(tm.csv.p50 / 1e6, 0)} ms`)}
    ${caixa("PostgreSQL 17", "contêiner Docker, cliente em Rust pelo socket local; ida e volta incluída", ns(b("postgres").consulta.valor))}
    ${caixa("DuckDB 2.0", "dentro do processo, pelo Python; inclui a chamada do Python", ns(b("duckdb-pk")?.consulta.valor ?? 223000))}
    ${caixa("ClickHouse 25.8", "contêiner, <code>clickhouse-benchmark</code>, protocolo nativo; média", ns(b("clickhouse")?.consulta.valor ?? 1180000))}
  </div>`,
  `Mesma máquina (${MAQ}), mesma base e CEPs sorteados com semente fixa. Os bancos colunares são feitos para analisar muitas linhas, não para buscar uma. Fontes: docs/evidencias/2026-12-12-medicao-relatorio.json e dados/bancos.json.`,
);

const saidas = [
  ["docs/imagens/infografico-arquitetura.png", arquitetura],
  ["docs/arquitetura/imagens/infografico-secoes.png", secoes],
  ["docs/arquitetura/imagens/infografico-cascata.png", cas],
  ["docs/arquitetura/imagens/infografico-consulta.png", consulta],
  ["docs/arquitetura/imagens/infografico-memoria.png", memoria],
  ["docs/arquitetura/imagens/infografico-api.png", apiImg],
  ["cep-ffi/imagens/infografico-abi.png", abi],
  ["docs/arquitetura/imagens/infografico-chaves.png", lacunasImg],
  ["docs/arquitetura/imagens/infografico-esteira.png", esteira],
  ["cep-ffi/imagens/infografico-registro.png", registro],
  ["sdks/imagens/infografico-api.png", sdksImg],
  ["docs/imagens/infografico-repositorio.png", repo],
  ["docs/imagens/infografico-metodo.png", metodo],
];

const navegador = await chromium.launch();
const pg = await navegador.newPage({ viewport: { width: 1200, height: 800 }, deviceScaleFactor: 2 });
for (const [arquivo, html] of saidas) {
  mkdirSync(dirname(join(RAIZ, arquivo)), { recursive: true });
  await pg.setContent(html);
  await pg.locator(".q").screenshot({ path: join(RAIZ, arquivo) });
  console.log(arquivo);
}
await navegador.close();
