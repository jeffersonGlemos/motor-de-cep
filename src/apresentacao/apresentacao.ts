// Modo de vídeo (R7, C5, TDD-001 D4): palco 16:9 fixo, avanço pelo teclado.
import type { Dados } from "../tipos";
import { pendentesDeConferencia } from "../validar";
import { montarQuadros } from "./quadros";
import { montarProjeto } from "./projeto";

const LARGURA = 1920;
const ALTURA = 1080;

export function iniciarApresentacao(app: HTMLElement, dados: Dados, params: URLSearchParams): void {
  document.body.classList.add("modo-video");
  const pendentes = pendentesDeConferencia(dados);
  const rascunho = params.get("rascunho") === "1";

  if (pendentes.length && !rascunho) {
    app.innerHTML = `
      <div class="bloqueio" role="alert">
        <p class="bloqueio__titulo">O modo de vídeo está bloqueado</p>
        <p>${pendentes.length} números ainda estão <strong>a conferir</strong> (handoff ou ilustrativos).
           Gravar agora publicaria números que ninguém mediu.</p>
        <p>Para ensaiar, abra com <code>?apresentacao=1&amp;rascunho=1</code>: o vídeo sai com a marca "rascunho".</p>
      </div>`;
    return;
  }

  const cep = (params.get("cep") ?? "01310100").replace(/\D/g, "");
  // ?apresentacao=projeto: a apresentação do projeto; ?apresentacao=1: o roteiro do vídeo.
  const quadros = params.get("apresentacao") === "projeto" ? montarProjeto(dados, cep) : montarQuadros(dados, cep);
  let atual = Math.min(Math.max(0, Number(params.get("quadro") ?? 1) - 1), quadros.length - 1);

  app.innerHTML = `
    <div class="palco-fundo">
      <div class="palco" style="width:${LARGURA}px;height:${ALTURA}px">
        <div class="palco__quadro"></div>
        ${pendentes.length ? `<p class="palco__rascunho">Rascunho · ${pendentes.length} números a conferir</p>` : ""}
        <div class="palco__progresso"><span></span></div>
      </div>
    </div>`;

  const palco = app.querySelector<HTMLElement>(".palco")!;
  const quadro = app.querySelector<HTMLElement>(".palco__quadro")!;
  const barra = app.querySelector<HTMLElement>(".palco__progresso span")!;

  function ajustarEscala() {
    const escala = Math.min(window.innerWidth / LARGURA, window.innerHeight / ALTURA);
    palco.style.transform = `translate(-50%, -50%) scale(${escala})`;
  }

  function mostrar(i: number) {
    atual = Math.min(Math.max(0, i), quadros.length - 1);
    const q = quadros[atual]!;
    quadro.innerHTML = q.html;
    palco.dataset.quadro = q.id;
    palco.dataset.indice = String(atual + 1);
    palco.dataset.total = String(quadros.length);
    barra.style.width = `${((atual + 1) / quadros.length) * 100}%`;
    const url = new URL(location.href);
    url.searchParams.set("quadro", String(atual + 1));
    history.replaceState(null, "", url);
  }

  window.addEventListener("keydown", (e) => {
    if (["ArrowRight", " ", "PageDown", "Enter"].includes(e.key)) mostrar(atual + 1);
    else if (["ArrowLeft", "PageUp", "Backspace"].includes(e.key)) mostrar(atual - 1);
    else if (e.key === "Home") mostrar(0);
    else if (e.key === "End") mostrar(quadros.length - 1);
    else if (e.key === "f") void (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen());
    else if (e.key === "Escape" && !document.fullscreenElement) location.search = "";
    else return;
    e.preventDefault();
  });
  window.addEventListener("resize", ajustarEscala);
  ajustarEscala();
  mostrar(atual);
}
