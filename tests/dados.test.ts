import { describe, expect, it } from "vitest";
import { carregarDados } from "../src/dados";
import { normalizarCep, pendentesDeConferencia, todasAsMedidas, validarDados } from "../src/validar";

const dados = carregarDados();

describe("contrato de dados (TDD-001 §3)", () => {
  it("é válido: cascata decrescente, começa no CSV e fecha com o arquivo (A3)", () => {
    expect(validarDados(dados)).toEqual([]);
  });

  it("detecta cascata que não fecha com o tamanho do arquivo (A3)", () => {
    const quebrado = structuredClone(dados);
    quebrado.cascata.etapas.at(-1)!.tamanhoDepois.valor += 1;
    expect(validarDados(quebrado).join()).toMatch(/não fecha/);
  });

  it("tem rastros para endereço, faixa e CEP inexistente (A1)", () => {
    const tipos = new Set([...dados.rastros.values()].map((r) => r.resultado.tipo));
    expect(tipos).toEqual(new Set(["endereco", "faixa", "inexistente"]));
  });

  it("todos os números publicados vêm de medição, com commit e comando (R6, A6)", () => {
    expect(pendentesDeConferencia(dados)).toEqual([]);
    for (const [caminho, m] of todasAsMedidas(dados)) {
      expect(m.origem.fonte, caminho).toBe("medicao");
      expect(m.origem.commit, caminho).toBeTruthy();
    }
  });

  it("um número sem conferência volta a bloquear a publicação (A6)", () => {
    const rascunho = structuredClone(dados);
    rascunho.base.totalCeps.conferido = false;
    expect(pendentesDeConferencia(rascunho)).toContain("base.totalCeps");
  });
});

describe("normalizarCep (R1)", () => {
  it.each([
    ["01310-100", "01310100"],
    ["01310100", "01310100"],
    [" 01310 100 ", "01310100"],
    ["1310-100", null],
    ["013101000", null],
    ["", null],
  ])("%j → %j", (entrada, esperado) => expect(normalizarCep(entrada)).toBe(esperado));
});
