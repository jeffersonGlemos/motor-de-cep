import type { Medida } from "../tipos";

const TEXTO_FONTE: Record<Medida["origem"]["fonte"], string> = {
  handoff: "Número do handoff, ainda não medido no motor.",
  ilustrativo: "Valor ilustrativo: será trocado pela medição no motor.",
  medicao: "Medido no motor.",
};

/** Selo "a conferir" para números sem conferência (TDD-001 D4). Vazio se conferido. */
export function selo(m: Pick<Medida, "conferido" | "origem">): string {
  if (m.conferido) return "";
  const rotulo = m.origem.fonte === "ilustrativo" ? "ilustrativo" : "a conferir";
  return ` <span class="selo" data-selo title="${TEXTO_FONTE[m.origem.fonte]}">${rotulo}</span>`;
}

export function seloResultado(conferido: boolean): string {
  return conferido
    ? ""
    : ` <span class="selo" data-selo title="Endereço de exemplo: será conferido na saída do motor.">exemplo</span>`;
}
