// Carrega o contrato de dados no build: tudo vai no pacote, sem carregamento visível depois (R7).
import type { Api, Bancos, Base, Cascata, Comparacao, Dados, Rastro } from "./tipos";
import base from "../dados/base.json";
import cascata from "../dados/cascata.json";
import comparacao from "../dados/comparacao.json";
import api from "../dados/api.json";
import bancos from "../dados/bancos.json";

const arquivos = import.meta.glob<Rastro>("../dados/rastros/*.json", { eager: true, import: "default" });

export function carregarDados(): Dados {
  const rastros = new Map<string, Rastro>();
  for (const [caminho, rastro] of Object.entries(arquivos)) {
    const nome = caminho.split("/").pop()!.replace(/\.json$/, "");
    rastros.set(nome, rastro);
  }
  return { base: base as Base, cascata: cascata as Cascata, comparacao: comparacao as Comparacao, api: api as Api, bancos: bancos as Bancos, rastros };
}
