// Regras do contrato de dados. Usadas pelos testes (A3, A6) e pela página.
import type { Dados, Medida } from "./tipos";

/** Aceita "01310-100", "01310100" ou " 01310 100 "; devolve 8 dígitos ou null. */
export function normalizarCep(entrada: string): string | null {
  const digitos = entrada.replace(/\D/g, "");
  return digitos.length === 8 ? digitos : null;
}

export function formatarCep(cep: string): string {
  return `${cep.slice(0, 5)}-${cep.slice(5)}`;
}

/** Todas as Medidas dos dados, com o caminho de cada uma (para mensagens de erro). */
export function todasAsMedidas(d: Dados): Array<[string, Medida]> {
  const lista: Array<[string, Medida]> = [
    ["base.totalCeps", d.base.totalCeps],
    ["base.totalFaixas", d.base.totalFaixas],
    ["base.divergencias", d.base.divergencias],
    ["base.tamanhoArquivo", d.base.tamanhoArquivo],
  ];
  d.base.secoes.forEach((s) => lista.push([`base.secoes.${s.id}`, s.bytes]));
  d.cascata.etapas.forEach((e) => lista.push([`cascata.${e.id}`, e.tamanhoDepois]));
  for (const r of d.api.rodadas) {
    const n = `api.${r.nucleos}nucleos`;
    lista.push([`${n}.reqPorSegundo`, r.reqPorSegundo], [`${n}.p50`, r.p50], [`${n}.p99`, r.p99], [`${n}.pipeline`, r.pipeline]);
  }
  const b = d.bancos;
  lista.push(["bancos.linhas", b.linhas], ["bancos.textoTotal", b.textoTotal], ["bancos.textoDistinto", b.textoDistinto]);
  b.repetidos.forEach((r) => lista.push([`bancos.repetidos.${r.texto}`, r.vezes]));
  for (const [k, m] of Object.entries(b.postgres)) if (typeof m !== "string") lista.push([`bancos.postgres.${k}`, m]);
  for (const it of b.itens) lista.push([`bancos.${it.id}.tamanho`, it.tamanho], [`bancos.${it.id}.consulta`, it.consulta]);
  for (const it of d.comparacao.itens) {
    lista.push([`comparacao.${it.id}.tamanho`, it.tamanho], [`comparacao.${it.id}.consultaP50`, it.consultaP50]);
  }
  for (const r of d.rastros.values()) {
    r.passos.forEach((p, i) => lista.push([`rastros.${r.cep}.passo${i + 1}`, p.bytesLidos]));
  }
  return lista;
}

/** Erros de consistência do contrato. Lista vazia = dados válidos. */
export function validarDados(d: Dados): string[] {
  const erros: string[] = [];
  const etapas = d.cascata.etapas;

  if (etapas.length === 0) erros.push("cascata sem etapas");
  if (etapas[0] && etapas[0].id !== "csv") erros.push("a cascata deve começar pelo CSV original (Q5)");

  for (let i = 1; i < etapas.length; i++) {
    const antes = etapas[i - 1]!.tamanhoDepois.valor;
    const depois = etapas[i]!.tamanhoDepois.valor;
    if (depois >= antes) erros.push(`etapa ${etapas[i]!.id} não reduz o tamanho (${antes} → ${depois})`);
  }

  const ultima = etapas.at(-1);
  if (ultima && ultima.tamanhoDepois.valor !== d.base.tamanhoArquivo.valor) {
    erros.push(
      `a cascata não fecha: última etapa ${ultima.tamanhoDepois.valor} B ≠ arquivo ${d.base.tamanhoArquivo.valor} B (A3)`,
    );
  }

  // A comparação usa os mesmos números da cascata: o CSV é o ponto de partida e o motor é o arquivo final.
  const itens = new Map(d.comparacao.itens.map((it) => [it.id, it]));
  for (const id of ["csv", "banco", "motor", "memoria"] as const) if (!itens.has(id)) erros.push(`comparação sem o item ${id}`);
  const csv = itens.get("csv");
  const motor = itens.get("motor");
  if (csv && etapas[0] && csv.tamanho.valor !== etapas[0].tamanhoDepois.valor) {
    erros.push("comparação: tamanho do CSV difere da 1ª etapa da cascata");
  }
  // Os dois modos do motor leem o mesmo arquivo.
  for (const m of [motor, itens.get("memoria")]) {
    if (m && m.tamanho.valor !== d.base.tamanhoArquivo.valor) {
      erros.push(`comparação: tamanho do item ${m.id} difere do arquivo (base.json)`);
    }
  }
  for (const it of d.comparacao.itens) {
    if (it.tamanho.unidade !== "bytes") erros.push(`comparacao.${it.id}.tamanho: unidade deve ser bytes`);
    if (it.consultaP50.unidade !== "ns") erros.push(`comparacao.${it.id}.consultaP50: unidade deve ser ns`);
  }

  // A composição do arquivo fecha com o tamanho dele.
  const somaSecoes = d.base.secoes.reduce((s, x) => s + x.bytes.valor, 0);
  if (somaSecoes !== d.base.tamanhoArquivo.valor) {
    erros.push(`as seções somam ${somaSecoes} B, mas o arquivo tem ${d.base.tamanhoArquivo.valor} B`);
  }
  if (d.api.rodadas.length === 0) erros.push("api sem rodadas");
  if (d.bancos.linhas.valor !== d.base.totalCeps.valor) erros.push("bancos: a medição é de outra base");
  if (d.bancos.textoDistinto.valor > d.bancos.textoTotal.valor) erros.push("bancos: texto distinto maior que o total");
  for (const it of d.bancos.itens) {
    if (it.tamanho.unidade !== "bytes" || it.consulta.unidade !== "ns") erros.push(`bancos ${it.id}: unidades erradas`);
  }
  for (const r of d.api.rodadas) {
    if (r.reqPorSegundo.unidade !== "req/s" || r.pipeline.unidade !== "req/s") erros.push(`api ${r.nucleos} núcleos: vazão deve ser req/s`);
    if (r.p50.unidade !== "ns" || r.p99.unidade !== "ns") erros.push(`api ${r.nucleos} núcleos: latência deve ser ns`);
  }

  for (const [caminho, m] of todasAsMedidas(d)) {
    if (!Number.isFinite(m.valor) || m.valor < 0) erros.push(`${caminho}: valor inválido`);
    if (m.origem.fonte === "medicao" && (!m.origem.commit || !m.origem.comando)) {
      erros.push(`${caminho}: medição sem commit ou comando (R6)`);
    }
  }

  for (const [chave, r] of d.rastros) {
    if (normalizarCep(r.cep) !== r.cep) erros.push(`rastro ${chave}: CEP deve ter 8 dígitos sem hífen`);
    if (chave !== r.cep) erros.push(`rastro ${chave}: nome do arquivo difere do CEP ${r.cep}`);
    if (r.passos.length === 0) erros.push(`rastro ${r.cep}: sem passos`);
  }

  return erros;
}

/** Números ainda não conferidos (bloqueiam a publicação, A6). */
export function pendentesDeConferencia(d: Dados): string[] {
  const pendentes = todasAsMedidas(d)
    .filter(([, m]) => !m.conferido)
    .map(([c]) => c);
  for (const r of d.rastros.values()) if (!r.conferido) pendentes.push(`rastros.${r.cep}.resultado`);
  return pendentes;
}
