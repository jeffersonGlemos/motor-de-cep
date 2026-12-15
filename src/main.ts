import { carregarDados } from "./dados";
import { formatarBytes, formatarInteiro } from "./formato";
import { montarConsulta } from "./componentes/consulta";
import { desenharCaminho } from "./componentes/caminho";
import { montarCascata } from "./componentes/cascata";
import { montarComparacao } from "./componentes/comparacao";
import { montarComposicao } from "./componentes/composicao";
import { montarApi } from "./componentes/api";
import { selo } from "./componentes/selo";
import { validarDados } from "./validar";
import { iniciarApresentacao } from "./apresentacao/apresentacao";

const dados = carregarDados();
const erros = validarDados(dados);
if (erros.length) throw new Error(`Dados inválidos:\n${erros.join("\n")}`);

const { base } = dados;
const app = document.querySelector<HTMLElement>("#app")!;
const params = new URLSearchParams(location.search);

if (["1", "projeto"].includes(params.get("apresentacao") ?? "")) iniciarApresentacao(app, dados, params);
else montarPagina();

function montarPagina() {

app.innerHTML = `
  <header class="abertura">
    <p class="abertura__sobretitulo">Estruturas de dados no lugar de um banco de dados</p>
    <h1 class="abertura__titulo">
      <span class="numero">${formatarInteiro(base.totalCeps.valor)}</span> CEPs${selo(base.totalCeps)}<br />
      em <span class="numero numero--destaque">${formatarBytes(base.tamanhoArquivo.valor)}</span>${selo(base.tamanhoArquivo)}
    </h1>
    <p class="abertura__texto">
      Todos os CEPs do Brasil, com ${formatarInteiro(base.totalFaixas.valor)} faixas de município${selo(base.totalFaixas)}, cabem num único arquivo. Ele é consultado direto do disco, sem servidor e sem banco
      de dados. Digite um CEP e veja o que o motor faz para encontrá-lo.
    </p>
  </header>
  <section class="secao" aria-labelledby="t-consulta">
    <h2 id="t-consulta" class="secao__titulo">Consulte um CEP</h2>
    <div id="consulta"></div>
    <div id="caminho" class="painel" hidden aria-live="polite"></div>
  </section>
  <section class="secao" aria-labelledby="t-cascata">
    <h2 id="t-cascata" class="secao__titulo">Como a base encolhe, técnica por técnica</h2>
    <p class="secao__texto">Toque numa etapa para ver o que ela faz. As setas do teclado andam entre as etapas.</p>
    <div id="cascata" class="cascata"></div>
  </section>
  <section class="secao" aria-labelledby="t-composicao">
    <h2 id="t-composicao" class="secao__titulo">Onde ficam os ${formatarBytes(base.tamanhoArquivo.valor)}</h2>
    <p class="secao__texto">Nada foi resumido: rua, complemento, bairro, cidade e UF de todos os ${formatarInteiro(base.totalCeps.valor)} CEPs${selo(base.totalCeps)} estão aqui. Cada CEP foi lido de volta do arquivo e comparado com a base original: ${formatarInteiro(base.divergencias.valor)} diferenças${selo(base.divergencias)}. O arquivo encolhe porque deixa de repetir: cada nome distinto é guardado uma vez só.</p>
    <p class="secao__texto">O arquivo final, seção por seção. Passe o mouse numa barra para ver o detalhe.</p>
    <div id="composicao" class="comp"></div>
  </section>
  <section class="secao" aria-labelledby="t-comparacao">
    <h2 id="t-comparacao" class="secao__titulo">E se fosse um banco de dados?</h2>
    <p class="secao__texto">A mesma base de três jeitos: o CSV original, uma tabela num banco de dados e o arquivo do motor.</p>
    <div id="comparacao" class="comp"></div>
  </section>
  <section class="secao" aria-labelledby="t-api">
    <h2 id="t-api" class="secao__titulo">E como API na rede?</h2>
    <p class="secao__texto">O mesmo motor atrás de um servidor HTTP próprio: <code>GET /cep/01310100</code> responde o endereço em JSON.</p>
    <div id="api" class="comp"></div>
  </section>
  <footer class="rodape">
    <p class="rodape__fonte">
      Fonte dos dados: ${base.versaoBase} (github.com/SeuAliado/OpenCEP).
      Um registro por CEP, com rua, complemento, bairro, cidade e UF, como a base os traz.
    </p>
    <a class="rodape__video" href="?apresentacao=projeto">Apresentação do projeto</a>
    <a class="rodape__video" href="?apresentacao=1">Modo de vídeo (16:9)</a>
  </footer>`;

const caminho = app.querySelector<HTMLElement>("#caminho")!;
const consultar = montarConsulta(app.querySelector<HTMLElement>("#consulta")!, dados, (rastro) =>
  desenharCaminho(caminho, rastro, base),
);

montarCascata(app.querySelector<HTMLElement>("#cascata")!, dados.cascata, base);
montarComparacao(app.querySelector<HTMLElement>("#comparacao")!, dados.comparacao);
montarComposicao(app.querySelector<HTMLElement>("#composicao")!, base);
montarApi(app.querySelector<HTMLElement>("#api")!, dados.api);

const inicial = params.get("cep");
if (inicial) consultar(inicial);
}
