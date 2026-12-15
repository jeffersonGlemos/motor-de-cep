import { describe, expect, it } from "vitest";
import { montarQuadros } from "../src/apresentacao/quadros";
import { carregarDados } from "../src/dados";

const dados = carregarDados();

describe("roteiro do modo de vídeo (R7)", () => {
  it("monta abertura, consulta, um quadro por passo, total, um por etapa e fecho", () => {
    const rastro = dados.rastros.get("01310100")!;
    const ids = montarQuadros(dados, "01310100").map((q) => q.id);
    expect(ids[0]).toBe("abertura");
    expect(ids[1]).toBe("consulta");
    expect(ids.filter((id) => id.startsWith("passo-"))).toHaveLength(rastro.passos.length);
    expect(ids.filter((id) => id.startsWith("cascata-"))).toHaveLength(dados.cascata.etapas.length);
    expect(ids.at(-1)).toBe("fecho");
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("funciona para todos os CEPs da amostra", () => {
    for (const cep of dados.rastros.keys()) expect(montarQuadros(dados, cep).length).toBeGreaterThan(4);
  });

  it("recusa CEP fora da amostra", () => {
    expect(() => montarQuadros(dados, "12345678")).toThrow(/amostra/);
  });
});
