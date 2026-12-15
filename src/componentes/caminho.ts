import type { Base, Rastro } from "../tipos";
import { formatarBytes, formatarPercentual } from "../formato";
import { formatarCep } from "../validar";
import { selo, seloResultado } from "./selo";

function resultadoHtml(r: Rastro): string {
  const res = r.resultado;
  const marca = seloResultado(r.conferido);
  switch (res.tipo) {
    case "endereco":
      return `<p class="resultado__principal">${res.logradouro}${res.complemento ? `<span class="resultado__complemento">, ${res.complemento}</span>` : ""}</p>
              <p class="resultado__secundario">${res.bairro} · ${res.cidade}/${res.uf} ${marca}</p>`;
    case "faixa":
      return `<p class="resultado__principal">${res.cidade}/${res.uf}</p>
              <p class="resultado__secundario">CEP geral do município, achado pela faixa ${marca}</p>`;
    case "inexistente":
      return `<p class="resultado__principal">CEP inexistente</p>
              <p class="resultado__secundario">Nenhuma linha e nenhuma faixa cobrem este CEP ${marca}</p>`;
  }
}

export function desenharCaminho(raiz: HTMLElement, rastro: Rastro | null, base: Base): void {
  if (!rastro) {
    raiz.hidden = true;
    raiz.innerHTML = "";
    return;
  }
  const total = rastro.passos.reduce((s, p) => s + p.bytesLidos.valor, 0);
  const arquivo = base.tamanhoArquivo;
  const algumSemConferencia = rastro.passos.find((p) => !p.bytesLidos.conferido);

  raiz.hidden = false;
  raiz.innerHTML = `
    <div class="resultado" data-resultado="${rastro.resultado.tipo}">
      <p class="resultado__cep">${formatarCep(rastro.cep)}</p>
      ${resultadoHtml(rastro)}
    </div>
    <h3 class="caminho__titulo">O caminho da busca</h3>
    <ol class="caminho">
      ${rastro.passos
        .map(
          (p, i) => `
        <li class="passo" style="--i:${i}">
          <span class="passo__n">${i + 1}</span>
          <div class="passo__corpo">
            <p class="passo__tecnica">${p.tecnica}</p>
            <p class="passo__descricao">${p.descricao}</p>
          </div>
          <p class="passo__bytes">${p.bytesLidos.valor > 0 ? formatarBytes(p.bytesLidos.valor) : "—"}</p>
        </li>`,
        )
        .join("")}
    </ol>
    <p class="caminho__total">
      Leu <strong>${formatarBytes(total)}</strong> de um arquivo de
      <strong>${formatarBytes(arquivo.valor)}</strong>${selo(arquivo)}
      — ${formatarPercentual(total / arquivo.valor)} da base.
     ${algumSemConferencia ? selo(algumSemConferencia.bytesLidos) : ""}
    </p>`;
}
