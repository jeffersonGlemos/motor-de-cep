// Worker de teste: importa o SDK do zero (módulo e singleton próprios deste thread),
// abre a base e devolve o endereço do handle nativo.
import { parentPort, workerData } from 'node:worker_threads';
import { abrir } from '../src/index';

const cep = abrir(workerData.caminho, { modo: workerData.modo });
const resultado = cep.buscar('01310-100');
parentPort!.postMessage({ endereco: cep._enderecoNativo().toString(), logradouro: resultado?.logradouro });
// Segura o handle até o principal mandar fechar, para os dois workers coexistirem.
parentPort!.once('message', () => {
  cep.fechar();
  parentPort!.postMessage('fechado');
});
