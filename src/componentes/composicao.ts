// Onde ficam os bytes do arquivo final: uma barra por seção, em % do arquivo (escala linear).
import type { Base } from "../tipos";
import { formatarBytes, formatarPercentual } from "../formato";
import { selo } from "./selo";

export function composicaoHtml(base: Base): string {
  const total = base.tamanhoArquivo.valor;
  const maior = base.secoes[0];
  return `
    <p class="comp__resumo">
      ${maior ? `<strong>${formatarPercentual(maior.bytes.valor / total)}</strong> do arquivo são ${maior.titulo.toLowerCase()}:` : ""}
      o resto da base cabe em <strong>${formatarBytes(total - (maior?.bytes.valor ?? 0))}</strong>.
    </p>
    <ul class="comp__barras composicao">
      ${base.secoes
        .map((s, i) => {
          const fracao = s.bytes.valor / total;
          return `
        <li class="comp__item composicao__item${i === 0 ? " composicao__item--maior" : ""}" data-secao="${s.id}"
            title="${s.titulo}: ${formatarBytes(s.bytes.valor)} (${formatarPercentual(fracao)} do arquivo)">
          <span class="comp__nome">${s.titulo} <span class="composicao__desc">${s.descricao}</span></span>
          <span class="comp__trilho"><span class="comp__barra" style="width:${Math.max(0.6, fracao * 100)}%"></span></span>
          <span class="comp__valor">${formatarBytes(s.bytes.valor)} <span class="comp__detalhe">${formatarPercentual(fracao)}</span>${selo(s.bytes)}</span>
        </li>`;
        })
        .join("")}
    </ul>`;
}

export function montarComposicao(raiz: HTMLElement, base: Base): void {
  raiz.innerHTML = composicaoHtml(base);
}
