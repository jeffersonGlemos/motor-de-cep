import type { Dados, Rastro } from "../tipos";
import { formatarCep, normalizarCep } from "../validar";

export type AoConsultar = (rastro: Rastro | null, cepDigitado: string | null) => void;

export function montarConsulta(raiz: HTMLElement, dados: Dados, aoConsultar: AoConsultar): (cep: string) => void {
  const amostra = [...dados.rastros.keys()].sort();
  raiz.innerHTML = `
    <form class="consulta" autocomplete="off" novalidate>
      <label for="cep" class="consulta__rotulo">Digite um CEP</label>
      <div class="consulta__linha">
        <input id="cep" name="cep" class="consulta__campo" inputmode="numeric"
               placeholder="00000-000" maxlength="9" aria-describedby="cep-ajuda" />
        <button type="submit" class="consulta__botao">Buscar</button>
      </div>
      <p id="cep-ajuda" class="consulta__ajuda" aria-live="polite"></p>
      <div class="consulta__amostra">
        <span>Experimente:</span>
        ${amostra.map((c) => `<button type="button" class="chip" data-cep="${c}">${formatarCep(c)}</button>`).join("")}
      </div>
    </form>`;

  const form = raiz.querySelector("form")!;
  const campo = raiz.querySelector<HTMLInputElement>("#cep")!;
  const ajuda = raiz.querySelector<HTMLParagraphElement>("#cep-ajuda")!;

  // Máscara 00000-000 enquanto digita.
  campo.addEventListener("input", () => {
    const d = campo.value.replace(/\D/g, "").slice(0, 8);
    campo.value = d.length > 5 ? `${d.slice(0, 5)}-${d.slice(5)}` : d;
  });

  function consultar(entrada: string) {
    const cep = normalizarCep(entrada);
    campo.value = cep ? formatarCep(cep) : entrada;
    if (!cep) {
      ajuda.textContent = "O CEP tem 8 dígitos, como 01310-100.";
      ajuda.dataset.estado = "erro";
      aoConsultar(null, null);
      return;
    }
    const rastro = dados.rastros.get(cep) ?? null;
    if (rastro) {
      ajuda.textContent = "";
      delete ajuda.dataset.estado;
    } else {
      ajuda.textContent = `O ${formatarCep(cep)} não está na amostra desta página. Experimente um dos CEPs abaixo.`;
      ajuda.dataset.estado = "aviso";
    }
    aoConsultar(rastro, cep);
  }

  form.addEventListener("submit", (e) => {
    e.preventDefault();
    consultar(campo.value);
  });
  raiz.querySelectorAll<HTMLButtonElement>(".chip").forEach((b) =>
    b.addEventListener("click", () => consultar(b.dataset.cep!)),
  );

  return consultar;
}
