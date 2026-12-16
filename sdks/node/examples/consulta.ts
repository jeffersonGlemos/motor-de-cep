// Exemplo: node dist/examples/consulta.js [caminho.cep] [cep...]
import * as path from 'node:path';
import { abrir, CepErro } from '../src/index';

const caminho = process.argv[2] ?? path.resolve(__dirname, '..', '..', '..', '..', 'cep-ffi', 'testes', 'amostra.cep');
const ceps = process.argv.slice(3).length ? process.argv.slice(3) : ['01310-100', '37805-555', '99999-999', '1234'];

// Abra uma vez no início do processo; chamar abrir() de novo devolve a mesma instância.
const cep = abrir(caminho, { modo: 'memoria' });
console.log(cep.info());

for (const c of ceps) {
  try {
    const r = cep.buscar(c);
    if (r === null) console.log(`${c}: não existe`);
    else if (r.tipo === 'faixa') console.log(`${c}: CEP geral de ${r.cidade}/${r.uf}`);
    else console.log(`${c}: ${r.logradouro}${r.complemento ? ` (${r.complemento})` : ''}, ${r.bairro}, ${r.cidade}/${r.uf}`);
  } catch (e) {
    if (e instanceof CepErro) console.log(`${c}: ${e.message}`);
    else throw e;
  }
}

cep.fechar();
