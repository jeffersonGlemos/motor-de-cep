// Cascata de tamanho (R3, R4): do CSV original ao arquivo final, uma etapa por técnica.
import type { Base, Cascata, Etapa } from "../tipos";
import { formatarBytes, formatarPercentual } from "../formato";
import { selo } from "./selo";

export type Ganho = { etapa: Etapa; antes: number; depois: number; economia: number; fracao: number };

/** Ganho de cada etapa sobre a anterior. A primeira (CSV) não tem ganho. */
export function calcularGanhos(c: Cascata): Ganho[] {
  return c.etapas.map((etapa, i) => {
    const depois = etapa.tamanhoDepois.valor;
    const antes = i === 0 ? depois : c.etapas[i - 1]!.tamanhoDepois.valor;
    const economia = antes - depois;
    return { etapa, antes, depois, economia, fracao: antes ? economia / antes : 0 };
  });
}

const umaCasa = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 });
const NS = "http://www.w3.org/2000/svg";

/** Quebra o rótulo em linhas de até `max` letras; palavra com hífen pode quebrar depois dele. */
function quebrarRotulo(texto: string, max = 14): string[] {
  const linhas: string[] = [];
  const pedacos = texto.split(" ").flatMap((p) => (p.length > max && p.includes("-") ? p.replace(/-/g, "-\u0000").split("\u0000") : [p]));
  for (const palavra of pedacos) {
    const ultima = linhas.at(-1);
    const junta = ultima === undefined ? "" : ultima + (ultima.endsWith("-") ? "" : " ") + palavra;
    if (ultima !== undefined && junta.length <= max) linhas[linhas.length - 1] = junta;
    else linhas.push(palavra);
  }
  return linhas;
}

/** Desktop: cascata vertical em SVG. A parte removida de cada etapa fica tracejada. */
export function svgCascata(ganhos: Ganho[], selecionada: number): string {
  const L = 880, A = 380, topo = 40, base = 300, esq = 8;
  const max = ganhos[0]!.depois;
  const passo = (L - esq * 2) / ganhos.length;
  const largura = passo * 0.62;
  const y = (v: number) => base - (v / max) * (base - topo);

  const barras = ganhos
    .map((g, i) => {
      const x = esq + i * passo + (passo - largura) / 2;
      const cx = x + largura / 2;
      const ativa = i === selecionada;
      // Parte removida baixa demais para caber o percentual dentro: os rótulos sobem para cima dela.
      const alturaRemovida = y(g.depois) - y(g.antes);
      const apertado = i > 0 && alturaRemovida < 80;
      const yValor = apertado ? y(g.antes) - 10 : y(g.depois) - 10;
      const economiaTexto = `−${formatarPercentual(g.fracao)}`;
      const removido =
        i === 0
          ? ""
          : `<rect class="cascata__removido" x="${x}" y="${y(g.antes)}" width="${largura}" height="${alturaRemovida}" rx="4"/>
             <text class="cascata__economia" x="${cx}" text-anchor="middle"
                   ${apertado ? `y="${yValor}" dy="-1.6em"` : `y="${(y(g.antes) + y(g.depois)) / 2 + 5}"`}>${economiaTexto}</text>`;
      // ~7 px por letra no corpo de 13 px: com muitas etapas, a linha do rótulo encurta para caber no passo.
      const rotulo = quebrarRotulo(g.etapa.titulo, Math.max(8, Math.min(14, Math.floor(passo / 7))))
        .map((l, k) => `<tspan x="${cx}" dy="${k === 0 ? 0 : "1.3em"}">${l}</tspan>`)
        .join("");
      return `
        <g class="cascata__etapa${ativa ? " is-ativa" : ""}" data-indice="${i}" data-etapa="${g.etapa.id}"
           role="button" tabindex="0" aria-pressed="${ativa}" aria-label="${g.etapa.titulo}: ${formatarBytes(g.depois)}">
          <rect class="cascata__alvo" x="${esq + i * passo}" y="0" width="${passo}" height="${A}" />
          ${removido}
          <rect class="cascata__barra" x="${x}" y="${y(g.depois)}" width="${largura}" height="${base - y(g.depois)}" rx="4"/>
          <text class="cascata__valor" x="${cx}" y="${yValor}" text-anchor="middle">${formatarBytes(g.depois)}</text>
          <text class="cascata__rotulo" x="${cx}" y="${base + 26}" text-anchor="middle">${rotulo}</text>
        </g>`;
    })
    .join("");

  // Linha que liga o topo de cada barra ao começo da próxima (o "degrau" da cascata).
  const degraus = ganhos
    .slice(0, -1)
    .map((g, i) => {
      const x1 = esq + i * passo + (passo + largura) / 2;
      const x2 = esq + (i + 1) * passo + (passo - largura) / 2;
      return `<line class="cascata__degrau" x1="${x1}" x2="${x2}" y1="${y(g.depois)}" y2="${y(g.depois)}"/>`;
    })
    .join("");

  return `<svg class="cascata__svg" viewBox="0 0 ${L} ${A}" xmlns="${NS}" role="group" aria-label="Cascata de tamanho">
    <line class="cascata__eixo" x1="0" x2="${L}" y1="${base}" y2="${base}"/>${degraus}${barras}</svg>`;
}

/** Celular: barras horizontais empilhadas, uma por etapa. */
function listaCascata(ganhos: Ganho[], selecionada: number): string {
  const max = ganhos[0]!.depois;
  return `<ol class="cascata__lista" aria-label="Cascata de tamanho">${ganhos
    .map(
      (g, i) => `
      <li>
        <button type="button" class="cascata__etapa cascata__linha${i === selecionada ? " is-ativa" : ""}"
                data-indice="${i}" data-etapa="${g.etapa.id}" aria-pressed="${i === selecionada}">
          <span class="cascata__linha-topo">
            <span class="cascata__linha-titulo">${g.etapa.titulo}</span>
            <span class="cascata__linha-valor">${formatarBytes(g.depois)}</span>
          </span>
          <span class="cascata__trilho">
            <span class="cascata__removido-h" style="width:${(g.antes / max) * 100}%"></span>
            <span class="cascata__barra-h" style="width:${(g.depois / max) * 100}%"></span>
          </span>
          ${i > 0 ? `<span class="cascata__linha-economia">−${formatarBytes(g.economia)} (−${formatarPercentual(g.fracao)})</span>` : ""}
        </button>
      </li>`,
    )
    .join("")}</ol>`;
}

export function detalheHtml(g: Ganho, i: number, total: number): string {
  const ganho =
    i === 0
      ? `<p class="cascata__detalhe-ganho">Ponto de partida: <strong>${formatarBytes(g.depois)}</strong>${selo(g.etapa.tamanhoDepois)}</p>`
      : `<p class="cascata__detalhe-ganho">${formatarBytes(g.antes)} → <strong>${formatarBytes(g.depois)}</strong>${selo(g.etapa.tamanhoDepois)}
           <span class="cascata__detalhe-economia">−${formatarBytes(g.economia)} (−${formatarPercentual(g.fracao)})</span></p>`;
  return `
    <p class="cascata__detalhe-passo">Etapa ${i + 1} de ${total}</p>
    <h3 class="cascata__detalhe-titulo">${g.etapa.titulo}</h3>
    ${ganho}
    <p class="cascata__detalhe-texto">${g.etapa.explicacao}</p>
    <p class="cascata__detalhe-exemplo"><span>Exemplo</span><code>${g.etapa.exemplo}</code></p>`;
}

export function montarCascata(raiz: HTMLElement, cascata: Cascata, base: Base): { selecionar: (i: number) => void } {
  const ganhos = calcularGanhos(cascata);
  const primeiro = ganhos[0]!;
  const ultimo = ganhos.at(-1)!;
  const vezes = primeiro.depois / ultimo.depois;
  const celular = window.matchMedia("(max-width: 640px)");
  let selecionada = 0;

  function desenhar() {
    raiz.innerHTML = `
      <p class="cascata__resumo">
        Do CSV de <strong>${formatarBytes(primeiro.depois)}</strong>${selo(primeiro.etapa.tamanhoDepois)}
        ao arquivo de <strong>${formatarBytes(base.tamanhoArquivo.valor)}</strong>${selo(base.tamanhoArquivo)}:
        <strong class="cascata__vezes">${umaCasa.format(vezes)} vezes menor</strong>.
      </p>
      <div class="cascata__grafico">${celular.matches ? listaCascata(ganhos, selecionada) : svgCascata(ganhos, selecionada)}</div>
      <div class="cascata__detalhe painel" aria-live="polite">
        ${detalheHtml(ganhos[selecionada]!, selecionada, ganhos.length)}
      </div>`;

    raiz.querySelectorAll<HTMLElement | SVGGElement>(".cascata__etapa").forEach((el) => {
      const i = Number(el.getAttribute("data-indice"));
      el.addEventListener("click", () => selecionar(i));
      el.addEventListener("keydown", (e) => {
        const ev = e as KeyboardEvent;
        if (ev.key === "Enter" || ev.key === " ") {
          ev.preventDefault();
          selecionar(i);
        }
      });
    });
  }

  function selecionar(i: number) {
    selecionada = Math.max(0, Math.min(ganhos.length - 1, i));
    desenhar();
    raiz.querySelector<HTMLElement>(`.cascata__etapa[data-indice="${selecionada}"]`)?.focus({ preventScroll: true });
  }

  raiz.addEventListener("keydown", (e) => {
    if (e.key === "ArrowRight" || e.key === "ArrowDown") selecionar(selecionada + 1);
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") selecionar(selecionada - 1);
    else return;
    e.preventDefault();
  });
  celular.addEventListener("change", desenhar);
  desenhar();
  return { selecionar };
}
