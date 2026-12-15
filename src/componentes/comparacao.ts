// Comparação com o caminho tradicional (R5, C4): tamanho em disco e tempo de uma consulta.
import type { Comparacao, ItemComparacao } from "../tipos";
import { formatarBytes, formatarTempo, formatarVezes } from "../formato";

const vazao = new Intl.NumberFormat("pt-BR", { notation: "compact", maximumFractionDigits: 1 });

/** Consultas por segundo, uma de cada vez, a partir da mediana do tempo (em ns). */
export function consultasPorSegundo(ns: number): number {
  return 1e9 / ns;
}
import { selo } from "./selo";

type Metrica = {
  titulo: string;
  nota: string;
  valor: (it: ItemComparacao) => number;
  formatar: (v: number) => string;
  /** Texto pequeno ao lado do valor (ex.: o tempo de uma consulta). */
  detalhe?: (it: ItemComparacao) => string;
  medida: (it: ItemComparacao) => ItemComparacao["tamanho"];
  log: boolean;
};

const METRICAS: Metrica[] = [
  {
    titulo: "Tamanho em disco",
    nota: "escala linear",
    valor: (it) => it.tamanho.valor,
    formatar: formatarBytes,
    medida: (it) => it.tamanho,
    log: false,
  },
  {
    titulo: "Consultas por segundo",
    nota: "escala linear: barra maior = mais rápido · uma consulta de cada vez, pela mediana do tempo",
    valor: (it) => consultasPorSegundo(it.consultaP50.valor),
    formatar: (v) => `${vazao.format(v)}/s`,
    detalhe: (it) => formatarTempo(it.consultaP50.valor),
    medida: (it) => it.consultaP50,
    log: false,
  },
];

/** Largura da barra em %, linear ou logarítmica (com piso de 1 ns e 2% de largura mínima). */
export function larguraBarra(v: number, max: number, log: boolean): number {
  if (!log) return Math.max(2, (v / max) * 100);
  const piso = 1;
  return Math.max(2, (Math.log10(Math.max(v, piso)) / Math.log10(Math.max(max, piso * 10))) * 100);
}

function metricaHtml(m: Metrica, itens: ItemComparacao[]): string {
  const max = Math.max(...itens.map(m.valor));
  return `
    <div class="comp__metrica">
      <p class="comp__titulo">${m.titulo} <span class="comp__nota">${m.nota}</span></p>
      <ul class="comp__barras">
        ${itens
          .map(
            (it) => `
          <li class="comp__item comp__item--${it.id}" data-item="${it.id}">
            <span class="comp__nome">${it.titulo}</span>
            <span class="comp__trilho"><span class="comp__barra" style="width:${larguraBarra(m.valor(it), max, m.log)}%"></span></span>
            <span class="comp__valor">${m.formatar(m.valor(it))}${m.detalhe ? ` <span class="comp__detalhe">${m.detalhe(it)} cada</span>` : ""}${selo(m.medida(it))}</span>
          </li>`,
          )
          .join("")}
      </ul>
    </div>`;
}

export function resumoComparacao(c: Comparacao): {
  menorQueBanco: string;
  maisRapidoQueBanco: string;
  arquivoMaisRapidoQueBanco: string;
} {
  const banco = c.itens.find((i) => i.id === "banco")!;
  const arquivo = c.itens.find((i) => i.id === "motor")!;
  const memoria = c.itens.find((i) => i.id === "memoria")!;
  return {
    menorQueBanco: formatarVezes(banco.tamanho.valor, arquivo.tamanho.valor),
    maisRapidoQueBanco: formatarVezes(banco.consultaP50.valor, memoria.consultaP50.valor),
    arquivoMaisRapidoQueBanco: formatarVezes(banco.consultaP50.valor, arquivo.consultaP50.valor),
  };
}

export function comparacaoHtml(c: Comparacao): string {
  const r = resumoComparacao(c);
  // O resumo herda o selo de qualquer número não conferido que ele usa.
  const pendente = c.itens
    .filter((i) => i.id !== "csv")
    .flatMap((i) => [i.tamanho, i.consultaP50])
    .find((m) => !m.conferido);
  return `
    <p class="comp__resumo">
      Contra o banco de dados: <strong>${r.menorQueBanco} menor</strong> em disco e
      <strong>${r.maisRapidoQueBanco} mais rápido</strong> por consulta em memória
      (${r.arquivoMaisRapidoQueBanco} lendo direto do arquivo).
     ${pendente ? selo(pendente) : ""}
    </p>
    <div class="comp__grade">${METRICAS.map((m) => metricaHtml(m, c.itens)).join("")}</div>
    <dl class="comp__legenda">
      ${c.itens.map((it) => `<div><dt>${it.titulo}</dt><dd>${it.descricao}</dd></div>`).join("")}
    </dl>
    <p class="comp__metodo"><strong>Máquina:</strong> ${c.maquina}. <strong>Método:</strong> ${c.metodo}.</p>`;
}

export function montarComparacao(raiz: HTMLElement, c: Comparacao): void {
  raiz.innerHTML = comparacaoHtml(c);
}
