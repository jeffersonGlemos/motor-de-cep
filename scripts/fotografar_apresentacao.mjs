// Fotografa cada slide da apresentação do projeto em 1920×1080 (uso: node scripts/fotografar_apresentacao.mjs <url> <pasta>).
// Chamado pelo scripts/apresentacao_pptx.sh, com a página servida pelo vite preview.
import { chromium } from "@playwright/test";
const [url, pasta] = process.argv.slice(2);
const b = await chromium.launch({ channel: "chromium" });
const p = await b.newPage({ viewport: { width: 1920, height: 1080 }, reducedMotion: "reduce" });
await p.goto(`${url}?apresentacao=projeto`);
const palco = p.locator(".palco");
const total = Number(await palco.getAttribute("data-total"));
for (let i = 1; i <= total; i++) {
  if (i > 1) await p.keyboard.press("ArrowRight");
  await p.waitForFunction((n) => document.querySelector(".palco")?.getAttribute("data-indice") === String(n), i);
  await p.waitForTimeout(150);
  const id = await palco.getAttribute("data-quadro");
  await p.screenshot({ path: `${pasta}/${String(i).padStart(2, "0")}-${id}.png` });
}
console.log(`${total} slides em ${pasta}`);
await b.close();
