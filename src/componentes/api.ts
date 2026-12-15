// Vazão da API HTTP (`cep servir`) por número de núcleos do servidor: duas métricas, cada uma na sua escala.
import type { Api, Medida, RodadaApi } from "../tipos";
import { formatarTempo } from "../formato";
import { selo } from "./selo";

const vazao = new Intl.NumberFormat("pt-BR", { notation: "compact", maximumFractionDigits: 1 });

export function formatarVazao(v: number): string {
  return `${vazao.format(v)}/s`;
}

function nucleos(n: number): string {
  return `${n} ${n === 1 ? "núcleo" : "núcleos"}`;
}

function metrica(titulo: string, nota: string, rodadas: RodadaApi[], medida: (r: RodadaApi) => Medida, detalhe?: (r: RodadaApi) => string): string {
  const max = Math.max(...rodadas.map((r) => medida(r).valor));
  return `
    <div class="comp__metrica">
      <p class="comp__titulo">${titulo} <span class="comp__nota">${nota}</span></p>
      <ul class="comp__barras">
        ${rodadas
          .map(
            (r) => `
          <li class="comp__item api__item" data-nucleos="${r.nucleos}"
              title="Servidor com ${nucleos(r.nucleos)}, gerador de carga com ${nucleos(r.nucleosGerador)}">
            <span class="comp__nome">${nucleos(r.nucleos)}</span>
            <span class="comp__trilho"><span class="comp__barra" style="width:${Math.max(2, (medida(r).valor / max) * 100)}%"></span></span>
            <span class="comp__valor">${formatarVazao(medida(r).valor)}${detalhe ? ` <span class="comp__detalhe">${detalhe(r)}</span>` : ""}${selo(medida(r))}</span>
          </li>`,
          )
          .join("")}
      </ul>
    </div>`;
}

export function apiHtml(api: Api): string {
  const um = api.rodadas.find((r) => r.nucleos === 1) ?? api.rodadas[0]!;
  const melhor = api.rodadas.reduce((a, b) => (b.reqPorSegundo.valor > a.reqPorSegundo.valor ? b : a));
  return `
    <p class="comp__resumo">
      Com <strong>1 núcleo</strong>, a API responde <strong>${vazao.format(um.reqPorSegundo.valor)}</strong> requisições por segundo,
      cada uma em ${formatarTempo(um.p50.valor)} na mediana${melhor !== um ? `; o máximo medido foi <strong>${vazao.format(melhor.reqPorSegundo.valor)}</strong> por segundo, com ${nucleos(melhor.nucleos)}` : ""}.
    </p>
    <div class="comp__grade">
      ${metrica("Uma requisição por vez", "requisições por segundo · escala linear · mediana da resposta ao lado", api.rodadas, (r) => r.reqPorSegundo, (r) => `${formatarTempo(r.p50.valor)}`)}
      ${metrica("16 requisições por envio", "pipelining: o custo da rede se divide entre elas", api.rodadas, (r) => r.pipeline)}
    </div>
    <p class="comp__metodo">
      <strong>Como medimos:</strong> ${api.metodo}. Servidor e gerador de carga dividem a mesma máquina: quanto mais núcleos
      o servidor ganha, menos sobram para o gerador, que passa a ser o limite. <strong>Máquina:</strong> ${api.maquina}.
    </p>`;
}

export function montarApi(raiz: HTMLElement, api: Api): void {
  raiz.innerHTML = apiHtml(api);
}
