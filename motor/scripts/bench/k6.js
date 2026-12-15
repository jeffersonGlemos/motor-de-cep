// k6: cada iteração pede um CEP sorteado da lista (todos existem na base) e confere 200.
import http from "k6/http";
import { check } from "k6";
import { SharedArray } from "k6/data";

const ceps = new SharedArray("ceps", () => open("/b/ceps8.txt").split("\n").filter((l) => l.length === 8));

export const options = {
  vus: Number(__ENV.VUS || 256),
  duration: __ENV.DURACAO || "15s",
  discardResponseBodies: false,
  summaryTrendStats: ["avg", "min", "med", "p(90)", "p(99)", "max"],
};

export default function () {
  const cep = ceps[Math.floor(Math.random() * ceps.length)];
  const r = http.get(`http://127.0.0.1:8080/cep/${cep}`);
  check(r, { "status 200": (x) => x.status === 200, "tem cidade": (x) => x.body.includes('"cidade"') });
}
