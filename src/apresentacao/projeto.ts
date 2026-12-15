// Apresentação do projeto (?apresentacao=projeto): a história do banco de dados ao motor, com os
// números medidos em dados/bancos.json, seguida dos melhores quadros do modo de vídeo.
// O roteiro de fala, slide a slide, está em docs/apresentacao/roteiro.md.
import type { Dados, ItemBanco, Medida } from "../tipos";
import { selo } from "../componentes/selo";
import { formatarBytes, formatarInteiro, formatarPercentual, formatarTempo, formatarVezes } from "../formato";
import { larguraBarra } from "../componentes/comparacao";
import { montarQuadros, type Quadro } from "./quadros";

/** Quadros do modo de vídeo que entram na apresentação, nesta ordem. */
const DO_VIDEO = (id: string) => id === "consulta" || id.startsWith("passo-") || id === "total-lido";

function barras(itens: ItemBanco[], valor: (it: ItemBanco) => Medida, formatar: (v: number) => string, log: boolean): string {
  const max = Math.max(...itens.map((it) => valor(it).valor));
  return `<ul class="qb">${itens
    .map((it) => {
      const m = valor(it);
      return `
      <li class="qb__item qb__item--${it.tipo}" data-item="${it.id}">
        <p class="qb__nome">${it.titulo} <span class="qb__desc">${it.descricao}</span></p>
        <span class="qb__trilho"><span class="qb__barra" style="width:${larguraBarra(m.valor, max, log)}%"></span></span>
        <p class="qb__valor">${formatar(m.valor)}${selo(m)}</p>
      </li>`;
    })
    .join("")}</ul>`;
}

export function montarProjeto(dados: Dados, cep: string): Quadro[] {
  const { base, bancos: b } = dados;
  const pg = b.postgres;
  const item = (id: string) => b.itens.find((i) => i.id === id)!;
  const motor = item("motor");
  const memoria = item("memoria");
  const colunares = b.itens.filter((i) => i.tipo === "colunas");
  const menorColunar = colunares.reduce((a, c) => (c.tamanho.valor < a.tamanho.valor ? c : a));
  const emDisco = b.itens.filter((i) => i.id !== "memoria");
  const repeticao = 1 - b.textoDistinto.valor / b.textoTotal.valor;
  const cabecalho = pg.linhaMedia.valor - pg.dadosMedia.valor;
  const video = montarQuadros(dados, cep);
  const cascataFinal = video.filter((q) => q.id.startsWith("cascata-")).at(-1)!;
  const doVideo = (id: string) => video.find((q) => q.id === id)!;

  return [
    {
      id: "p-abertura",
      html: `<div class="q q-abertura">
        <p class="q-sobre">Estruturas de dados no lugar de um banco de dados</p>
        <h1>Todos os CEPs<br />do Brasil</h1>
        <p class="q-sub"><span class="q-num">${formatarInteiro(base.totalCeps.valor)}</span>${selo(base.totalCeps)} CEPs, com rua, complemento, bairro, cidade e UF. Onde guardar?</p>
      </div>`,
    },
    {
      id: "p-banco",
      html: `<div class="q">
        <p class="q-sobre">Imagine salvar tudo num banco de dados</p>
        <p class="q-grande"><span class="q-num">${formatarBytes(pg.total.valor)}</span>${selo(pg.total)}</p>
        <p class="q-sub">no PostgreSQL ${pg.versao}: ${formatarBytes(pg.tabela.valor)} de tabela${selo(pg.tabela)} e ${formatarBytes(pg.indice.valor)} de índice${selo(pg.indice)}, para um CSV de ${formatarBytes(dados.comparacao.itens.find((i) => i.id === "csv")!.tamanho.valor)}.</p>
      </div>`,
    },
    {
      id: "p-tuplas",
      html: `<div class="q q-tuplas">
        <p class="q-rotulo">O banco guarda tuplas: cada linha leva o texto inteiro</p>
        <table class="qt">
          <tr><td>01001-000</td><td>Praça da Sé</td><td class="qt__rep">Sé</td><td class="qt__rep">São Paulo</td><td class="qt__rep">SP</td></tr>
          <tr><td>01001-001</td><td>Praça da Sé</td><td class="qt__rep">Sé</td><td class="qt__rep">São Paulo</td><td class="qt__rep">SP</td></tr>
          <tr><td>01002-000</td><td>Rua Direita</td><td class="qt__rep">Sé</td><td class="qt__rep">São Paulo</td><td class="qt__rep">SP</td></tr>
        </table>
        <ul class="qr">${b.repetidos
          .map(
            (r) => `<li><span class="qr__texto">"${r.texto}"</span><span class="qr__vezes"><span class="q-num">${formatarInteiro(r.vezes.valor)}</span>${selo(r.vezes)} vezes</span><span class="qr__coluna">${r.coluna}</span></li>`,
          )
          .join("")}</ul>
      </div>`,
    },
    {
      id: "p-repeticao",
      html: `<div class="q">
        <p class="q-sobre">Quanto disso é repetição</p>
        <p class="q-grande"><span class="q-num q-num--destaque">${formatarPercentual(repeticao)}</span></p>
        <p class="q-sub">dos ${formatarBytes(b.textoTotal.valor)}${selo(b.textoTotal)} de texto da base. Os textos distintos somam só ${formatarBytes(b.textoDistinto.valor)}${selo(b.textoDistinto)}.
        E cada linha ainda paga ${cabecalho} bytes de cabeçalho: ${pg.linhaMedia.valor} bytes por linha${selo(pg.linhaMedia)}, ${pg.dadosMedia.valor} de dados${selo(pg.dadosMedia)}.</p>
      </div>`,
    },
    {
      id: "p-colunar",
      html: `<div class="q q-barras">
        <p class="q-rotulo">A alternativa: um banco por colunas</p>
        <p class="q-titulo">Valores iguais ficam lado a lado e o banco comprime: <strong>${formatarVezes(pg.total.valor, menorColunar.tamanho.valor)} menor</strong> que o PostgreSQL.</p>
        ${barras(b.itens.filter((i) => i.tipo !== "motor"), (i) => i.tamanho, formatarBytes, false)}
        <p class="q-nota">Tamanho em disco, escala linear. Com chave primária, o DuckDB guarda também um índice para achar o CEP depressa.</p>
      </div>`,
    },
    {
      id: "p-porem",
      html: `<div class="q q-abertura">
        <p class="q-sobre">Porém</p>
        <h1><span class="q-num q-num--destaque">${formatarBytes(motor.tamanho.valor)}</span>${selo(motor.tamanho)}</h1>
        <p class="q-sub">A base inteira, sem perder um campo: ${formatarVezes(pg.total.valor, motor.tamanho.valor)} menor que o PostgreSQL e ${formatarVezes(menorColunar.tamanho.valor, motor.tamanho.valor)} menor que o melhor banco por colunas.</p>
      </div>`,
    },
    {
      id: "p-tamanhos",
      html: `<div class="q q-barras">
        <p class="q-rotulo">Tamanho em disco</p>
        ${barras(emDisco, (i) => i.tamanho, formatarBytes, false)}
        <p class="q-nota">Escala linear. Todos com a mesma base: ${formatarInteiro(b.linhas.valor)} CEPs${selo(b.linhas)}.</p>
      </div>`,
    },
    {
      id: "p-memoria",
      html: `<div class="q q-como">
        <p class="q-sobre">Dois jeitos de consultar a mesma base</p>
        <ul class="qc">
          <li><p class="qc__d">Direto do arquivo</p><p class="q-num qm__n">${formatarBytes(motor.tamanho.valor)}</p><p class="qc__d">em disco, sem descompactar nada. Cada consulta: <strong>${formatarTempo(motor.consulta.valor)}</strong>${selo(motor.consulta)}.</p></li>
          <li><p class="qc__d">A base inteira em memória</p><p class="q-num qm__n">${formatarBytes(memoria.tamanho.valor)}</p><p class="qc__d">de RAM, num arranjo feito para o cache do processador. Cada consulta: <strong>${formatarTempo(memoria.consulta.valor)}</strong>${selo(memoria.consulta)}.</p></li>
        </ul>
        <p class="q-nota">Os dois tamanhos foram medidos${selo(memoria.tamanho)}: o arquivo é o que se distribui; a memória é o modo mais rápido.</p>
      </div>`,
    },
    {
      id: "p-velocidade",
      html: `<div class="q q-barras">
        <p class="q-rotulo">Tempo de uma consulta por CEP</p>
        <p class="q-titulo">Em memória, <strong>${formatarVezes(item("postgres").consulta.valor, memoria.consulta.valor)} mais rápido</strong> que o PostgreSQL; lendo do arquivo, ${formatarVezes(item("postgres").consulta.valor, motor.consulta.valor)}.</p>
        ${barras(b.itens, (i) => i.consulta, formatarTempo, true)}
        <p class="q-nota">Escala logarítmica: barra maior = mais lento. Uma consulta por vez, com CEPs sorteados. PostgreSQL pelo cliente em Rust, DuckDB pelo Python no mesmo processo, ClickHouse pelo clickhouse-benchmark (média).</p>
      </div>`,
    },
    {
      id: "p-como",
      html: `<div class="q q-como">
        <p class="q-rotulo">Como</p>
        <ul class="qc">
          <li><p class="qc__t">Rust do começo ao fim</p><p class="qc__d">Compilado para a máquina, sem coletor de lixo e sem pausas. O motor, a API HTTP e as medições.</p></li>
          <li><p class="qc__t">Um algoritmo para cada coluna</p><p class="qc__d">Elias-Fano e lacunas para os CEPs, dicionários, front-coding e Huffman para os nomes, corridas e bitpack para os números.</p></li>
          <li><p class="qc__t">Sem copiar dados</p><p class="qc__d">O arquivo é mapeado na memória (mmap) e lido no lugar. A resposta sai das fatias de bytes, sem montar a base de novo.</p></li>
          <li><p class="qc__t">Feito para o cache</p><p class="qc__d">Linha de 6 bytes, índice de bits e busca em lote com prefetch: o processador acha o CEP sem esperar a memória.</p></li>
        </ul>
      </div>`,
    },
    ...video.filter((q) => DO_VIDEO(q.id)),
    cascataFinal,
    doVideo("composicao"),
    doVideo("api"),
    {
      id: "p-fecho",
      html: `<div class="q q-fecho">
        <h1>Um arquivo de <span class="q-num q-num--destaque">${formatarBytes(motor.tamanho.valor)}</span></h1>
        <p class="q-sub">${formatarVezes(pg.total.valor, motor.tamanho.valor)} menor que o PostgreSQL. Carregado em ${formatarBytes(memoria.tamanho.valor)} de memória, ${formatarVezes(item("postgres").consulta.valor, memoria.consulta.valor)} mais rápido. Todo número medido, com o comando para reproduzir.</p>
      </div>`,
    },
  ];
}
