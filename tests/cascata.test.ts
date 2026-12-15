import { describe, expect, it } from "vitest";
import { calcularGanhos } from "../src/componentes/cascata";
import { carregarDados } from "../src/dados";

const { cascata, base } = carregarDados();

describe("calcularGanhos (R3)", () => {
  const ganhos = calcularGanhos(cascata);

  it("a primeira etapa é o ponto de partida, sem economia", () => {
    expect(ganhos[0]!.etapa.id).toBe("csv");
    expect(ganhos[0]!.economia).toBe(0);
  });

  it("a soma das economias leva do CSV exatamente ao arquivo final (A3)", () => {
    const total = ganhos.reduce((s, g) => s + g.economia, 0);
    expect(ganhos[0]!.depois - total).toBe(base.tamanhoArquivo.valor);
  });

  it("cada fração é a economia sobre o tamanho anterior", () => {
    for (const g of ganhos.slice(1)) expect(g.fracao).toBeCloseTo(g.economia / g.antes, 12);
  });
});

describe("textos da cascata (R4)", () => {
  it.each(cascata.etapas.map((e) => [e.id, e] as const))("%s: explicação com até 3 frases e exemplo", (_id, e) => {
    const frases = e.explicacao.split(/(?<=[.!?])\s+/).filter(Boolean);
    expect(frases.length).toBeLessThanOrEqual(3);
    expect(e.exemplo.length).toBeGreaterThan(0);
  });
});
