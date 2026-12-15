import { describe, expect, it } from "vitest";
import { larguraBarra, resumoComparacao } from "../src/componentes/comparacao";
import { carregarDados } from "../src/dados";
import { formatarTempo, formatarVezes } from "../src/formato";
import { validarDados } from "../src/validar";

const dados = carregarDados();

describe("comparação (R5)", () => {
  it("usa os mesmos números da cascata e do arquivo", () => {
    const quebrado = structuredClone(dados);
    quebrado.comparacao.itens.find((i) => i.id === "motor")!.tamanho.valor += 1;
    expect(validarDados(quebrado).join()).toMatch(/motor difere do arquivo/);
  });

  it("informa máquina e método", () => {
    expect(dados.comparacao.maquina.length).toBeGreaterThan(0);
    expect(dados.comparacao.metodo.length).toBeGreaterThan(0);
  });

  it("resume em vezes contra o banco de dados", () => {
    const r = resumoComparacao(dados.comparacao);
    expect(r.menorQueBanco).toMatch(/×$/);
    expect(r.maisRapidoQueBanco).toMatch(/×$/);
  });
});

describe("escalas e formatos", () => {
  it("escala log: 10× a mais anda a mesma distância", () => {
    const a = larguraBarra(1e3, 1e9, true);
    const b = larguraBarra(1e4, 1e9, true);
    const c = larguraBarra(1e5, 1e9, true);
    expect(b - a).toBeCloseTo(c - b, 10);
    expect(larguraBarra(1e9, 1e9, true)).toBe(100);
  });

  it.each([
    [450, "450\u00a0ns"],
    [310_000, "310\u00a0µs"],
    [38_000_000, "38\u00a0ms"],
    [2_500_000_000, "2,5\u00a0s"],
  ])("formatarTempo(%d) = %s", (ns, txt) => expect(formatarTempo(ns)).toBe(txt));

  it("formatarVezes", () => {
    expect(formatarVezes(112, 16.9)).toBe("6,6×");
    expect(formatarVezes(310_000, 450)).toBe("689×");
  });
});
