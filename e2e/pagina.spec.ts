import { expect, test, type Page } from "@playwright/test";

const EVID = "docs/evidencias";
const HOJE = new Date().toISOString().slice(0, 10);

async function semRolagemHorizontal(page: Page) {
  const ok = await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth);
  expect(ok, "a página não pode rolar na horizontal").toBe(true);
}

for (const [nome, viewport] of [
  ["1920", { width: 1920, height: 1080 }],
  ["360", { width: 360, height: 800 }],
] as const) {
  test(`consulta e caminho em ${nome} px (A5, R1, R2)`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/");

    await page.getByLabel("Digite um CEP").fill("01310100");
    await expect(page.getByLabel("Digite um CEP")).toHaveValue("01310-100");
    await page.getByRole("button", { name: "Buscar" }).click();

    await expect(page.locator(".resultado__principal")).toHaveText("Avenida Paulista, de 612 a 1510 - lado par");
    await expect(page.locator(".passo")).toHaveCount(5);
    await expect(page.locator("[data-selo]"), "números medidos não levam selo").toHaveCount(0);
    await semRolagemHorizontal(page);
    await page.screenshot({ path: `${EVID}/${HOJE}-impl-consulta-${nome}.png`, fullPage: true });
  });
}

test("CEP fora da amostra mostra aviso e não desenha caminho (D1)", async ({ page }) => {
  await page.goto("/");
  await page.getByLabel("Digite um CEP").fill("12345678");
  await page.getByRole("button", { name: "Buscar" }).click();
  await expect(page.locator("#cep-ajuda")).toContainText("não está na amostra");
  await expect(page.locator("#caminho")).toBeHidden();
});

test("CEP incompleto mostra erro (R1)", async ({ page }) => {
  await page.goto("/");
  await page.getByLabel("Digite um CEP").fill("0131");
  await page.getByRole("button", { name: "Buscar" }).click();
  await expect(page.locator("#cep-ajuda")).toHaveText("O CEP tem 8 dígitos, como 01310-100.");
});

test("CEP de faixa e CEP inexistente (R1)", async ({ page }) => {
  await page.goto("/?cep=37800-000");
  await expect(page.locator(".resultado__principal")).toHaveText("Guaxupé/MG");
  await page.locator(".chip", { hasText: "00000-000" }).click();
  await expect(page.locator(".resultado__principal")).toHaveText("CEP inexistente");
});

for (const [nome, viewport] of [
  ["1920", { width: 1920, height: 1080 }],
  ["360", { width: 360, height: 800 }],
] as const) {
  test(`cascata em ${nome} px (A5, R3, R4)`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.emulateMedia({ reducedMotion: "reduce" });
    await page.goto("/");

    const cascata = page.locator("#cascata");
    await expect(cascata.locator(".cascata__resumo")).toContainText("vezes menor");
    await expect(cascata.locator(".cascata__etapa")).toHaveCount(12);
    await expect(cascata.locator(".cascata__detalhe-titulo")).toHaveText("CSV original");

    await cascata.locator('.cascata__etapa[data-etapa="front-coding"]').click();
    await expect(cascata.locator(".cascata__detalhe-titulo")).toHaveText("Front-coding");
    await expect(cascata.locator(".cascata__detalhe-ganho")).toContainText("−");

    await page.keyboard.press("ArrowRight");
    await expect(cascata.locator(".cascata__detalhe-titulo")).toHaveText("Huffman");

    await semRolagemHorizontal(page);
    await cascata.scrollIntoViewIfNeeded();
    await cascata.screenshot({ path: `${EVID}/${HOJE}-impl-cascata-${nome}.png` });
  });
}

test("modo de vídeo: 16:9, teclado e sem rede depois da abertura (R7, C5)", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/?apresentacao=1");

  const palco = page.locator(".palco");
  await expect(palco).toHaveAttribute("data-quadro", "abertura");
  await expect(page.locator(".palco__rascunho"), "com tudo medido, sem marca de rascunho").toHaveCount(0);

  const caixa = (await palco.boundingBox())!;
  expect(caixa.width / caixa.height).toBeCloseTo(16 / 9, 2);

  const requisicoes: string[] = [];
  page.on("request", (r) => requisicoes.push(r.url()));

  const total = Number(await palco.getAttribute("data-total"));
  const fotos: Record<string, string> = { abertura: "1", "passo-3": "", "total-lido": "", "cascata-front-coding": "", composicao: "", comparacao: "", api: "", fecho: "" };
  await page.screenshot({ path: `${EVID}/${HOJE}-impl-video-01-abertura.png` });
  for (let i = 2; i <= total; i++) {
    await page.keyboard.press("ArrowRight");
    await expect(palco).toHaveAttribute("data-indice", String(i));
    const id = (await palco.getAttribute("data-quadro"))!;
    if (id in fotos && id !== "abertura") {
      await page.screenshot({ path: `${EVID}/${HOJE}-impl-video-${String(i).padStart(2, "0")}-${id}.png` });
    }
  }
  await expect(palco).toHaveAttribute("data-quadro", "fecho");

  await page.keyboard.press("ArrowRight");
  await expect(palco).toHaveAttribute("data-indice", String(total));
  await page.keyboard.press("ArrowLeft");
  await expect(palco).toHaveAttribute("data-indice", String(total - 1));
  await page.keyboard.press("Home");
  await expect(palco).toHaveAttribute("data-quadro", "abertura");

  expect(requisicoes, "nenhum carregamento depois da abertura").toEqual([]);
});

for (const [nome, viewport] of [
  ["1920", { width: 1920, height: 1080 }],
  ["360", { width: 360, height: 800 }],
] as const) {
  test(`comparação em ${nome} px (A5, R5)`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.goto("/");
    const comp = page.locator("#comparacao");
    await expect(comp.locator(".comp__resumo")).toContainText("mais rápido");
    await expect(comp.locator(".comp__item")).toHaveCount(8);
    await expect(comp.locator(".comp__metodo")).toContainText("Máquina");
    await semRolagemHorizontal(page);
    await comp.scrollIntoViewIfNeeded();
    await comp.screenshot({ path: `${EVID}/${HOJE}-impl-comparacao-${nome}.png` });
  });

  test(`composição do arquivo e API em ${nome} px`, async ({ page }) => {
    await page.setViewportSize(viewport);
    await page.goto("/");
    const composicao = page.locator("#composicao");
    // Uma barra por seção do arquivo, a maior (ruas) primeiro.
    await expect(composicao.locator(".composicao__item")).toHaveCount(7);
    await expect(composicao.locator(".composicao__item").first()).toHaveAttribute("data-secao", "logradouro");
    const api = page.locator("#api");
    await expect(api.locator(".comp__resumo")).toContainText("1 núcleo");
    await expect(api.locator(".api__item")).toHaveCount(6);
    await semRolagemHorizontal(page);
    await composicao.scrollIntoViewIfNeeded();
    await composicao.screenshot({ path: `${EVID}/${HOJE}-impl-composicao-${nome}.png` });
    await api.scrollIntoViewIfNeeded();
    await api.screenshot({ path: `${EVID}/${HOJE}-impl-api-${nome}.png` });
  });
}

test("apresentação do projeto: do banco de dados ao motor, sem transbordar o palco", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/?apresentacao=projeto");
  const palco = page.locator(".palco");
  await expect(palco).toHaveAttribute("data-quadro", "p-abertura");
  const requisicoes: string[] = [];
  page.on("request", (r) => requisicoes.push(r.url()));
  const total = Number(await palco.getAttribute("data-total"));
  const vistos: string[] = [];
  for (let i = 1; i <= total; i++) {
    if (i > 1) await page.keyboard.press("ArrowRight");
    await expect(palco).toHaveAttribute("data-indice", String(i));
    const id = (await palco.getAttribute("data-quadro"))!;
    vistos.push(id);
    const transborda = await page.evaluate(() => {
      const q = document.querySelector(".palco__quadro")!;
      return q.scrollHeight > q.clientHeight + 1 || q.scrollWidth > q.clientWidth + 1;
    });
    expect(transborda, `o quadro ${id} não pode passar do palco`).toBe(false);
    if (id === "p-colunar") await expect(page.locator(".qb__item"), "PostgreSQL, DuckDB (2) e ClickHouse").toHaveCount(4);
    if (id.startsWith("p-")) await page.screenshot({ path: `${EVID}/${HOJE}-impl-projeto-${String(i).padStart(2, "0")}-${id.slice(2)}.png` });
  }
  expect(vistos.slice(0, 4)).toEqual(["p-abertura", "p-banco", "p-tuplas", "p-repeticao"]);
  expect(vistos).toEqual(expect.arrayContaining(["p-colunar", "p-velocidade", "consulta", "composicao", "api"]));
  expect(vistos.at(-1)).toBe("p-fecho");
  expect(requisicoes, "nenhum carregamento depois da abertura").toEqual([]);
});
