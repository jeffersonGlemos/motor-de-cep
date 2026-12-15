// Roteiro do modo de vídeo (R7, C5): uma lista de quadros montada a partir dos dados.
import type { Dados, Rastro } from "../tipos";
import { calcularGanhos, detalheHtml, svgCascata } from "../componentes/cascata";
import { selo, seloResultado } from "../componentes/selo";
import { comparacaoHtml } from "../componentes/comparacao";
import { composicaoHtml } from "../componentes/composicao";
import { apiHtml } from "../componentes/api";
import { formatarBytes, formatarInteiro, formatarPercentual } from "../formato";
import { formatarCep } from "../validar";

export type Quadro = { id: string; html: string };

const umaCasa = new Intl.NumberFormat("pt-BR", { maximumFractionDigits: 1 });

function cabecalhoResultado(r: Rastro): string {
  const res = r.resultado;
  const marca = seloResultado(r.conferido);
  if (res.tipo === "endereco")
    return `<p class="q-res__principal">${res.logradouro}${res.complemento ? `<span class="q-res__complemento">, ${res.complemento}</span>` : ""}</p><p class="q-res__sec">${res.bairro} · ${res.cidade}/${res.uf} ${marca}</p>`;
  if (res.tipo === "faixa")
    return `<p class="q-res__principal">${res.cidade}/${res.uf}</p><p class="q-res__sec">CEP geral do município, pela faixa ${marca}</p>`;
  return `<p class="q-res__principal">CEP inexistente</p><p class="q-res__sec">Nenhuma linha e nenhuma faixa ${marca}</p>`;
}

function quadroPasso(r: Rastro, ate: number): string {
  const passos = r.passos
    .slice(0, ate + 1)
    .map(
      (p, i) => `
      <li class="q-passo${i === ate ? " is-novo" : ""}">
        <span class="q-passo__n">${i + 1}</span>
        <div><p class="q-passo__tecnica">${p.tecnica}</p><p class="q-passo__desc">${p.descricao}</p></div>
        <p class="q-passo__bytes">${p.bytesLidos.valor > 0 ? formatarBytes(p.bytesLidos.valor) : "—"}</p>
      </li>`,
    )
    .join("");
  return `
    <div class="q q-caminho">
      <div class="q-res"><p class="q-res__cep">${formatarCep(r.cep)}</p>${cabecalhoResultado(r)}</div>
      <p class="q-rotulo">O caminho da busca · passo ${ate + 1} de ${r.passos.length}</p>
      <ol class="q-passos">${passos}</ol>
    </div>`;
}

export function montarQuadros(dados: Dados, cep: string): Quadro[] {
  const { base, cascata } = dados;
  const rastro = dados.rastros.get(cep);
  if (!rastro) throw new Error(`CEP ${cep} não está na amostra`);
  const ganhos = calcularGanhos(cascata);
  const totalLido = rastro.passos.reduce((s, p) => s + p.bytesLidos.valor, 0);
  const passoComSelo = rastro.passos.find((p) => !p.bytesLidos.conferido);
  const vezes = ganhos[0]!.depois / ganhos.at(-1)!.depois;

  const quadros: Quadro[] = [
    {
      id: "abertura",
      html: `<div class="q q-abertura">
        <p class="q-sobre">Estruturas de dados no lugar de um banco de dados</p>
        <h1><span class="q-num">${formatarInteiro(base.totalCeps.valor)}</span> CEPs${selo(base.totalCeps)}</h1>
        <h1 class="q-atraso">em <span class="q-num q-num--destaque">${formatarBytes(base.tamanhoArquivo.valor)}</span>${selo(base.tamanhoArquivo)}</h1>
      </div>`,
    },
    {
      id: "consulta",
      html: `<div class="q q-consulta">
        <p class="q-sobre">Uma consulta</p>
        <p class="q-digitando" style="--n:9">${formatarCep(rastro.cep)}</p>
      </div>`,
    },
    ...rastro.passos.map((_, i) => ({ id: `passo-${i + 1}`, html: quadroPasso(rastro, i) })),
    {
      id: "total-lido",
      html: `<div class="q q-total">
        <p class="q-sobre">Quanto o motor leu</p>
        <p class="q-grande"><span class="q-num q-num--destaque">${formatarBytes(totalLido)}</span>${passoComSelo ? selo(passoComSelo.bytesLidos) : ""}</p>
        <p class="q-sub">de um arquivo de ${formatarBytes(base.tamanhoArquivo.valor)}${selo(base.tamanhoArquivo)}: ${formatarPercentual(totalLido / base.tamanhoArquivo.valor)} da base</p>
      </div>`,
    },
    ...ganhos.map((g, i) => ({
      id: `cascata-${g.etapa.id}`,
      html: `<div class="q q-cascata">
        <p class="q-rotulo">Como a base encolhe</p>
        <div class="q-cascata__corpo">
          <div class="q-cascata__grafico">${svgCascata(ganhos, i)}</div>
          <div class="q-cascata__detalhe">${detalheHtml(g, i, ganhos.length)}</div>
        </div>
      </div>`,
    })),
    {
      id: "composicao",
      html: `<div class="q q-comparacao">
        <p class="q-rotulo">Onde ficam os ${formatarBytes(base.tamanhoArquivo.valor)}</p>
        <div class="comp">${composicaoHtml(base)}</div>
      </div>`,
    },
    {
      id: "comparacao",
      html: `<div class="q q-comparacao">
        <p class="q-rotulo">E se fosse um banco de dados?</p>
        <div class="comp">${comparacaoHtml(dados.comparacao)}</div>
      </div>`,
    },
    {
      id: "api",
      html: `<div class="q q-comparacao">
        <p class="q-rotulo">E como API na rede?</p>
        <div class="comp">${apiHtml(dados.api)}</div>
      </div>`,
    },
    {
      id: "fecho",
      html: `<div class="q q-fecho">
        <h1><span class="q-num q-num--destaque">${umaCasa.format(vezes)}×</span> menor que o CSV</h1>
        <p class="q-sub">Um arquivo. Sem servidor. Sem banco de dados.</p>
      </div>`,
    },
  ];
  return quadros;
}
