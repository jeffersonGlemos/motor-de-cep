import { test, describe } from 'node:test';
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { Worker } from 'node:worker_threads';
import { abrir, CepErro, Modo, normalizar, versao, _definirBufferDeTextos, _tamanhoBufferDeTextos } from '../src/index';

const TESTES = path.resolve(__dirname, '..', '..', '..', '..', 'cep-ffi', 'testes');
const AMOSTRA = path.join(TESTES, 'amostra.cep');
const AMOSTRA_V2 = path.join(TESTES, 'amostra-v2.cep');

test('versão da ABI tem maior 1', () => {
  assert.match(versao, /^1\.\d+$/);
});

for (const modo of ['arquivo', 'memoria'] as Modo[]) {
  describe(`modo ${modo}`, () => {
    test('endereço completo', () => {
      const cep = abrir(AMOSTRA, { modo });
      assert.deepEqual(cep.buscar('01310-100'), {
        tipo: 'endereco',
        cep: '01310-100',
        logradouro: 'AVENIDA PAULISTA',
        complemento: '',
        bairro: 'BELA VISTA',
        cidade: 'São Paulo',
        uf: 'SP',
      });
      assert.equal(cep.buscar('01310-200')?.complemento, 'lado par');
      const rio = cep.buscar('22021001');
      assert.equal(rio?.logradouro, 'AVENIDA ATLÂNTICA');
      assert.equal(rio?.cidade, 'Rio de Janeiro');
      assert.equal(rio?.uf, 'RJ');
    });

    test('faixa de município (CEP geral e CEP dentro da faixa)', () => {
      const cep = abrir(AMOSTRA, { modo });
      for (const c of ['37800-000', '37805-555']) {
        const r = cep.buscar(c);
        assert.equal(r?.tipo, 'faixa', c);
        assert.equal(r?.cidade, 'Guaxupé');
        assert.equal(r?.uf, 'MG');
        assert.equal(r?.logradouro, '');
        assert.equal(r?.bairro, '');
      }
      assert.equal(cep.buscar('37805-555')?.cep, '37805-555');
    });

    test('inexistente devolve null', () => {
      assert.equal(abrir(AMOSTRA, { modo }).buscar('99999999'), null);
    });

    test('info()', () => {
      const i = abrir(AMOSTRA, { modo }).info();
      assert.equal(i.modo, modo);
      assert.ok(i.ceps > 0);
      assert.ok(i.memoria > 0);
    });
  });
}

test('CEP_BUFFER_PEQUENO: o SDK cresce o buffer e repete a consulta', () => {
  _definirBufferDeTextos(4);
  try {
    assert.equal(abrir(AMOSTRA).buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA');
    assert.ok(_tamanhoBufferDeTextos() > 4, 'buffer cresceu para o tamanho pedido em *usado');
  } finally {
    _definirBufferDeTextos(2048);
  }
});

test('CEP mal formado lança CepErro com código -3', () => {
  const cep = abrir(AMOSTRA);
  for (const ruim of ['', '123', '0131010', '013101000', 'abcde-fgh', '01310-10x', -1, 1.5, 100_000_000]) {
    assert.throws(() => cep.buscar(ruim as string), (e: unknown) => e instanceof CepErro && e.codigo === -3, String(ruim));
  }
  assert.equal(normalizar(' 01.310-100 '), 1310100);
  assert.equal(normalizar(1310100), 1310100);
});

test('arquivo inexistente e modo desconhecido lançam erro', () => {
  assert.throws(() => abrir('/nao/existe.cep'), (e: unknown) => e instanceof CepErro && e.codigo === -1);
  assert.throws(() => abrir(AMOSTRA, { modo: 'disco' as Modo }), CepErro);
});

test('singleton: abrir duas vezes devolve a mesma instância e o mesmo handle', () => {
  for (const modo of ['arquivo', 'memoria'] as Modo[]) {
    const a = abrir(AMOSTRA, { modo });
    const b = abrir(path.join(TESTES, '.', 'amostra.cep'), { modo });
    assert.strictEqual(a, b);
    assert.equal(a._enderecoNativo(), b._enderecoNativo());
  }
  assert.notStrictEqual(abrir(AMOSTRA, { modo: 'arquivo' }), abrir(AMOSTRA, { modo: 'memoria' }));
});

test('fechar: a instância fica inutilizável e abrir de novo cria outra', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cep-node-'));
  const base = path.join(dir, 'base.cep');
  fs.copyFileSync(AMOSTRA, base);
  const a = abrir(base, { modo: 'memoria' });
  a.fechar();
  a.fechar(); // idempotente
  assert.throws(() => a.buscar('01310-100'), CepErro);
  const b = abrir(base, { modo: 'memoria' });
  assert.notStrictEqual(a, b);
  assert.equal(b.buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA');
  b.fechar();
  fs.rmSync(dir, { recursive: true });
});

for (const modo of ['arquivo', 'memoria'] as Modo[]) {
  test(`recarregar após rename da v2 sobre uma cópia (modo ${modo})`, () => {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cep-node-'));
    const base = path.join(dir, 'base.cep');
    fs.copyFileSync(AMOSTRA, base);
    const cep = abrir(base, { modo });
    const antes = cep._enderecoNativo();
    assert.equal(cep.buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA');

    // Troca segura: gera ao lado e renomeia por cima (nunca sobrescrever no lugar).
    fs.copyFileSync(AMOSTRA_V2, base + '.tmp');
    fs.renameSync(base + '.tmp', base);
    assert.equal(cep.buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA', 'antes de recarregar segue a antiga');

    cep.recarregar();
    assert.notEqual(cep._enderecoNativo(), antes, 'handle novo');
    assert.equal(cep.buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA (V2)');
    assert.strictEqual(abrir(base, { modo }), cep, 'o singleton continua sendo o mesmo objeto');
    cep.fechar();
    fs.rmSync(dir, { recursive: true });
  });
}

test('recarregar(novoCaminho) troca de arquivo e atualiza o singleton', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cep-node-'));
  const v1 = path.join(dir, 'v1.cep');
  const v2 = path.join(dir, 'v2.cep');
  fs.copyFileSync(AMOSTRA, v1);
  fs.copyFileSync(AMOSTRA_V2, v2);
  const cep = abrir(v1);
  cep.recarregar(v2);
  assert.equal(cep.buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA (V2)');
  assert.equal(cep.caminho, fs.realpathSync(v2));
  assert.strictEqual(abrir(v2), cep);
  assert.notStrictEqual(abrir(v1), cep);
  abrir(v1).fechar();
  cep.fechar();
  fs.rmSync(dir, { recursive: true });
});

test('recarregar com caminho inválido mantém a base antiga', () => {
  const cep = abrir(AMOSTRA);
  assert.throws(() => cep.recarregar('/nao/existe.cep'), CepErro);
  assert.equal(cep.buscar('01310-100')?.logradouro, 'AVENIDA PAULISTA');
});

function rodarWorker(caminho: string, modo: Modo) {
  const w = new Worker(path.join(__dirname, 'worker.js'), { workerData: { caminho, modo } });
  const primeira = new Promise<{ endereco: string; logradouro: string }>((ok, falha) => {
    w.once('message', ok);
    w.once('error', falha);
  });
  return { w, primeira };
}

test('worker_threads: dois workers em modo memória recebem o MESMO handle nativo', async () => {
  // Cópia própria para nenhum outro teste segurar a base: a instância nasce num worker.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'cep-node-'));
  const base = path.join(dir, 'base.cep');
  fs.copyFileSync(AMOSTRA, base);

  const a = rodarWorker(base, 'memoria');
  const b = rodarWorker(base, 'memoria');
  const [ra, rb] = await Promise.all([a.primeira, b.primeira]);
  assert.equal(ra.logradouro, 'AVENIDA PAULISTA');
  assert.equal(rb.logradouro, 'AVENIDA PAULISTA');
  assert.equal(ra.endereco, rb.endereco, 'singletons de módulo separados, mesma instância no motor');

  // E o thread principal, com um terceiro singleton de módulo, também recebe a mesma.
  const principal = abrir(base, { modo: 'memoria' });
  assert.equal(principal._enderecoNativo().toString(), ra.endereco);
  principal.fechar();

  for (const { w } of [a, b]) {
    const fim = new Promise((ok) => w.once('message', ok));
    w.postMessage('fechar');
    await fim;
    await w.terminate();
  }
  fs.rmSync(dir, { recursive: true });
});
