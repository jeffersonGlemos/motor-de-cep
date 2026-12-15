const inteiro = new Intl.NumberFormat("pt-BR");
const umaCasa = new Intl.NumberFormat("pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

export function formatarInteiro(n: number): string {
  return inteiro.format(n);
}

/** Bytes em unidades decimais (MB = 10⁶), como o handoff usa. Espaço não separável: "77,0 MB" não quebra no meio. */
export function formatarBytes(b: number): string {
  if (b >= 1e6) return `${umaCasa.format(b / 1e6)}\u00a0MB`;
  if (b >= 1e3) return `${umaCasa.format(b / 1e3)}\u00a0KB`;
  return `${inteiro.format(b)}\u00a0${b === 1 ? "byte" : "bytes"}`;
}

export function formatarPercentual(fracao: number): string {
  const p = fracao * 100;
  const casas = p >= 1 ? 1 : Math.min(6, Math.max(2, 1 - Math.floor(Math.log10(p))));
  return `${new Intl.NumberFormat("pt-BR", { maximumFractionDigits: casas }).format(p)}%`;
}

/** Tempo a partir de nanossegundos, na unidade mais legível. */
export function formatarTempo(ns: number): string {
  const f = (v: number) => new Intl.NumberFormat("pt-BR", { maximumFractionDigits: v < 10 ? 1 : 0 }).format(v);
  if (ns >= 1e9) return `${f(ns / 1e9)}\u00a0s`;
  if (ns >= 1e6) return `${f(ns / 1e6)}\u00a0ms`;
  if (ns >= 1e3) return `${f(ns / 1e3)}\u00a0µs`;
  return `${f(ns)}\u00a0ns`;
}

/** "84.444×" ou "6,6×": quantas vezes a é maior que b. */
export function formatarVezes(a: number, b: number): string {
  const v = a / b;
  return `${new Intl.NumberFormat("pt-BR", { maximumFractionDigits: v < 10 ? 1 : 0 }).format(v)}×`;
}
