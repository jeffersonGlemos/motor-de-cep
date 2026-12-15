#!/usr/bin/env python3
"""Gera os dados da página (dados/*.json) a partir das medições do motor.

Uso:
  python3 motor/scripts/gerar_dados.py --dados ./dados-opencep --base opencep \
      --commit <hash do motor> --comando "<comando de medição>"

Lê:  <dados>/saida/relatorio.json (cep medir), <dados>/saida/banco.json (cep medir-banco),
     <dados>/ceps.tsv e municipios.tsv (para os exemplos da cascata).
Escreve: dados/base.json, cascata.json, comparacao.json, api.json, bancos.json e rastros/<cep>.json.
A vazão da API vem da evidência mais recente docs/evidencias/*-api-http-linux.json (bench/bench.sh).
Todo número sai com fonte "medicao", conferido, e com o commit e o comando que o geraram.
"""

import argparse
import bisect
import heapq
import json
import math
import re
from datetime import date
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
UNIVERSO = 100_000_000
BLOCO_FC = 16
BLOCO_LACUNAS = 64
DIRETO_LACUNAS = 224
VERSAO_BASE = {
    "opencep": "OpenCEP 2.0.1 (base dos Correios reunida pelo projeto OpenCEP, licença MIT), de julho de 2024",
    "cnefe": "CNEFE do Censo 2022 (IBGE), publicado em 2024",
}


def ler_tsv(caminho):
    with open(caminho, encoding="utf-8") as f:
        for linha in f:
            yield linha.rstrip("\n").split("\t")


def campo(s):
    if len(s) >= 2 and s[0] == '"' and s[-1] == '"':
        return s[1:-1].replace('""', '"')
    return s


def formatar_cep(cep):
    return f"{cep:08d}"[:5] + "-" + f"{cep:08d}"[5:]


def inteiro(n):
    return f"{n:,}".replace(",", ".")


def arvore_huffman(freq, primeiro_interno):
    """Profundidade de cada folha; `freq` é uma lista indexada pelo símbolo. Desempate igual ao
    do motor: menor (frequência, índice), com os nós internos numerados a partir de
    `primeiro_interno`."""
    heap = [(f, i) for i, f in enumerate(freq) if f > 0]
    heapq.heapify(heap)
    filhos = {}
    prox = primeiro_interno
    while len(heap) > 1:
        fa, a = heapq.heappop(heap)
        fb, b = heapq.heappop(heap)
        filhos[prox] = (a, b)
        heapq.heappush(heap, (fa + fb, prox))
        prox += 1
    prof = {}
    pilha = [(heap[0][1], 0)]
    while pilha:
        no, d = pilha.pop()
        if no in filhos:
            pilha += [(filhos[no][0], d + 1), (filhos[no][1], d + 1)]
        else:
            prof[no] = max(d, 1)
    return prof


def bits_letra(freq_bytes, maximo=12):
    """Comprimentos do Huffman por byte, limitados como no motor (huffman::comprimentos)."""
    freq = [freq_bytes.get(b, 0) for b in range(256)]
    prof = arvore_huffman(freq, 256)
    if max(prof.values()) > maximo:
        prof = {k: min(v, maximo) for k, v in prof.items()}
        while sum(2 ** (maximo - v) for v in prof.values()) > 2 ** maximo:
            s = min((k for k in sorted(prof) if prof[k] < maximo), key=lambda k: freq[k])
            prof[s] += 1
    return prof


def bits_palavra(freq_palavras, maximo=24):
    """Comprimentos do Huffman por palavra (huffman::comprimentos_grandes): achata as
    frequências até caber em `maximo` bits."""
    vocab = sorted(freq_palavras, key=lambda w: w.encode())
    f = [freq_palavras[w] for w in vocab]
    while True:
        prof = arvore_huffman(f, len(f))
        if max(prof.values()) <= maximo:
            return {vocab[i]: d for i, d in prof.items()}
        f = [max(1, x // 2) for x in f]


def sufixos(nomes, separar):
    """Front-coding em blocos de 16: o que cada nome emite (letras ou palavras)."""
    ant = None
    for i, nome in enumerate(nomes):
        partes = separar(nome)
        k = 0
        if i % BLOCO_FC and ant is not None:
            while k < min(len(partes), len(ant)) and partes[k] == ant[k]:
                k += 1
        yield partes[k:]
        ant = partes


# Seções do arquivo .cep: título e frase curta para o gráfico de composição.
TITULO_SECAO = {
    "logradouro": ("Ruas", "Os nomes das ruas no dicionário e o número da rua de cada CEP."),
    "complemento": ("Complementos", "\"lado par\", \"de 612 a 1510\" e afins, só onde existem."),
    "bairro": ("Bairros", "Os nomes dos bairros e as corridas de CEPs seguidos no mesmo bairro."),
    "chaves": ("CEPs", "A lista dos CEPs, guardada como o passo de um para o seguinte."),
    "nomes dos municípios": ("Cidades", "Os nomes das {cidades} cidades, uma vez cada."),
    "faixas": ("Faixas de município", "Onde começa e termina cada faixa de CEPs de uma cidade."),
    "cabeçalho": ("Cabeçalho", "Versão do formato e técnicas ligadas."),
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dados", required=True)
    ap.add_argument("--base", choices=sorted(VERSAO_BASE), default="opencep")
    ap.add_argument("--commit", required=True)
    ap.add_argument("--comando", required=True)
    ap.add_argument("--api", help="evidência JSON do bench/bench.sh (padrão: a mais recente em docs/evidencias)")
    ap.add_argument("--bancos", help="evidência JSON do bench/colunares.sh (padrão: a mais recente em docs/evidencias)")
    a = ap.parse_args()
    dados = Path(a.dados)
    rel = json.load(open(dados / "saida/relatorio.json", encoding="utf-8"))
    banco = json.load(open(dados / "saida/banco.json", encoding="utf-8"))
    # A data da medição é a da evidência do relatório que o medir.sh gravou (igual ao relatório
    # usado aqui); regerar os dados outro dia não muda quando os números foram medidos.
    hoje = date.today().isoformat()
    for ev_rel in sorted((RAIZ / "docs/evidencias").glob("*-medicao-relatorio.json"), reverse=True):
        if json.load(open(ev_rel, encoding="utf-8")) == rel:
            hoje = ev_rel.name[:10]
            break
    origem = {"commit": a.commit, "comando": a.comando, "data": hoje, "fonte": "medicao"}

    def medida(valor, unidade):
        return {"valor": int(valor), "unidade": unidade, "conferido": True, "origem": origem}

    # Base para os exemplos.
    muns = {int(c[0]): (c[1], c[2]) for c in ler_tsv(dados / "municipios.tsv")}
    regs = []
    for c in ler_tsv(dados / "ceps.tsv"):
        regs.append((int(c[0]), campo(c[1]), campo(c[2]), int(c[3]), c[4] == "1",
                     campo(c[6]) if len(c) > 6 else ""))
    regs.sort()
    linhas = [r for r in regs if not r[4]]

    # Exemplo de RLE: a maior corrida de bairro em CEPs seguidos.
    corrida, bairro, atual = 0, "", 0
    for k, r in enumerate(linhas):
        atual = atual + 1 if k > 0 and linhas[k - 1][2] == r[2] else 1
        if atual > corrida:
            corrida, bairro = atual, r[2]

    # Exemplo de front-coding: dois nomes vizinhos no dicionário com prefixo longo.
    logrs = sorted({r[1] for r in linhas})
    par = None
    for k in range(1, len(logrs)):
        x, y = logrs[k - 1], logrs[k]
        if x.upper().startswith("RUA DOUTOR ") and y.upper().startswith("RUA DOUTOR ") and k % BLOCO_FC != 0:
            comum = next((j for j, (p, q) in enumerate(zip(x, y)) if p != q), min(len(x), len(y)))
            if comum >= 12:
                par = (x, y, comum)
                break
    bits_logr = max(1, (len(logrs) - 1).bit_length())

    # Palavras: quantas palavras distintas formam os nomes de rua, e as mais comuns.
    contagem = {}
    for nome in logrs:
        for w in nome.split(" "):
            contagem[w] = contagem.get(w, 0) + 1

    # Huffman por letra (bytes dos sufixos do front-coding dos nomes de rua).
    f_letra = {}
    for suf in sufixos(logrs, lambda x: x.encode()):
        for b in suf:
            f_letra[b] = f_letra.get(b, 0) + 1
    simbolos = len(f_letra)
    b_letra = bits_letra(f_letra)
    raras = sorted((b for b in f_letra if chr(b).isalpha() and b < 128), key=lambda b: f_letra[b])[:2]
    ex_letra = (
        f"\"a\" → {b_letra[ord('a')]} bits, \"e\" → {b_letra[ord('e')]} bits, espaço → {b_letra[ord(' ')]} bits; "
        f"\"{chr(raras[0])}\" → {b_letra[raras[0]]} bits, \"{chr(raras[1])}\" → {b_letra[raras[1]]} bits; antes, 8 bits cada"
    )

    # Huffman por palavra (palavras emitidas pelo front-coding por palavra).
    f_pal = {}
    for suf in sufixos(logrs, lambda x: x.split(" ")):
        for w in suf:
            f_pal[w] = f_pal.get(w, 0) + 1
    b_pal = bits_palavra(f_pal)
    comuns = sorted(f_pal, key=lambda w: -f_pal[w])[:2]
    pal_paulista = [(w, b_pal[w]) for w in "Avenida Paulista".split(" ")]
    ex_pal = (
        f"\"{comuns[0]}\" → {b_pal[comuns[0]]} bits, \"{comuns[1]}\" → {b_pal[comuns[1]]} bits; "
        + " + ".join(f"\"{w}\" ({b} bits)" for w, b in pal_paulista)
        + f" = {sum(b for _, b in pal_paulista)} bits para \"Avenida Paulista\", contra {8 * len('Avenida Paulista')} em texto"
    )

    # Complemento: quantas linhas têm.
    com_complemento = sum(1 for r in linhas if r[5])

    # Exemplo de Elias-Fano para 01310-100 (mesma conta do motor).
    n = len(linhas)
    l = max(1, math.floor(math.log2(max(2, UNIVERSO // n))))
    alta, baixa = 1310100 >> l, 1310100 & ((1 << l) - 1)

    # Ordem de ocorrência: ruas que aparecem num CEP só e linhas que repetem uma rua já vista.
    uso_rua = {}
    for r in linhas:
        uso_rua[r[1]] = uso_rua.get(r[1], 0) + 1
    ruas_unicas = sum(1 for v in uso_rua.values() if v == 1)
    repetidas = n - len(uso_rua)
    ordem_rua = {}
    for r in linhas:
        ordem_rua.setdefault(r[1], len(ordem_rua))
    ceps_paulista = [r[0] for r in linhas if r[1] == next(x[1] for x in linhas if x[0] == 1310100)]

    # Lacunas: diferença entre CEPs vizinhos, códigos de Huffman como no motor (lacunas.rs).
    ceps_l = [r[0] for r in linhas]
    def simbolo_lacuna(d):
        return d if d < DIRETO_LACUNAS else DIRETO_LACUNAS + d.bit_length()
    f_lac = {}
    cont_lac = {}
    for i in range(1, n):
        d = ceps_l[i] - ceps_l[i - 1]
        cont_lac[d] = cont_lac.get(d, 0) + 1
        if i % BLOCO_LACUNAS:
            f_lac[simbolo_lacuna(d)] = f_lac.get(simbolo_lacuna(d), 0) + 1
    b_lac = bits_letra(f_lac)
    top_lac = sorted(cont_lac, key=lambda d: -cont_lac[d])[:3]
    # Lacuna seguinte dada a anterior (o contexto das lacunas): % de vezes que a mais comum se repete.
    seguida = {}
    for i in range(2, n):
        ant, dep = ceps_l[i - 1] - ceps_l[i - 2], ceps_l[i] - ceps_l[i - 1]
        if ant in top_lac[:2]:
            seguida.setdefault(ant, {}).setdefault(dep, 0)
            seguida[ant][dep] += 1
    rep_lac = {k: round(100 * v.get(k, 0) / sum(v.values())) for k, v in seguida.items()}
    # Exemplo: o 1º par a partir da Paulista com a lacuna mais comum.
    k_ex = next(i for i in range(ceps_l.index(1310100), n - 1) if ceps_l[i + 1] - ceps_l[i] == top_lac[0])
    de_ex, para_ex = ceps_l[k_ex], ceps_l[k_ex + 1]

    # Exemplo de faixa: a de Guaxupé (CEP geral 37800-000).
    faixas = []
    for r in regs:
        if faixas and faixas[-1][2] == r[3]:
            faixas[-1][1] = r[0]
        else:
            faixas.append([r[0], r[0], r[3]])
    assert len(faixas) == rel["faixas"], "faixas diferentes das do motor"
    # A faixa com mais CEPs: o exemplo que mais mostra o ganho.
    todos = [r[0] for r in regs]
    ceps_na = lambda f: bisect.bisect_right(todos, f[1]) - bisect.bisect_left(todos, f[0])
    fx = max(faixas, key=ceps_na)
    nome_fx = "{}/{}".format(*muns[fx[2]])
    ceps_fx = ceps_na(fx)

    # Exemplos com a Paulista (o nome vem como a base escreve: maiúsculas no CNEFE).
    paulista = next(r[1] for r in regs if r[0] == 1310100)
    p = next(r for r in regs if r[0] == 1310100)
    linha_csv = f"01310100;{p[1]};{p[5]};{p[2]};{muns[p[3]][0]};{muns[p[3]][1]}"

    etapas_rel = {e["id"]: e["bytes"] for e in rel["etapas"]}
    assert rel["etapas"][-1]["bytes"] == rel["tamanho_arquivo"]
    secoes_etapa = {e["id"]: {x["secao"]: x["bytes"] for x in e["secoes"]} for e in rel["etapas"] if "secoes" in e}
    # Bits por CEP na etapa "lacunas" (uma tabela só); a etapa "lacunas-contexto" encolhe mais.
    bits_por_cep = secoes_etapa["lacunas"]["chaves"] * 8 / n
    bits_por_cep_ctx = secoes_etapa["lacunas-contexto"]["chaves"] * 8 / n
    textos = {
        "csv": (
            "CSV original",
            "O ponto de partida: uma linha de texto por CEP, com rua, complemento, bairro, cidade e UF escritos "
            "por extenso. É o que a maioria importa num banco de dados.",
            linha_csv,
        ),
        "dicionario": (
            "Colunas com dicionário",
            "Cada coluna é guardada separada, e cada texto distinto vira um número que aponta para uma lista única. "
            f"Os {inteiro(n)} CEPs com rua usam só {inteiro(len(logrs))} nomes de rua diferentes.",
            f"\"{paulista}\" → nº {inteiro(logrs.index(paulista))} da lista de ruas",
        ),
        "huffman": (
            "Huffman",
            f"Os nomes usam só {simbolos} símbolos diferentes, e uns aparecem muito mais que outros. Cada símbolo vira "
            "um código de tamanho variável: os comuns ganham poucos bits, os raros ganham mais. O mesmo vale para os "
            "números do front-coding.",
            ex_letra,
        ),
        # Os bits do exemplo são do Huffman simples por palavra; no motor, o tipo (Rua, Avenida...)
        # sai junto com o par do front-coding e as letras do vocabulário usam Huffman de ordem 1.
        "palavras": (
            "Huffman por palavra",
            f"Os {inteiro(len(logrs))} nomes de rua são combinações de {inteiro(len(contagem))} palavras. "
            "Cada palavra vira um código de Huffman, e o texto dela fica uma vez só, num vocabulário "
            "onde o código de cada letra depende da letra anterior. "
            "Onde a palavra não ganha (cidades), continua o Huffman por letra.",
            ex_pal,
        ),
        "front-coding": (
            "Front-coding",
            "Os nomes ficam em ordem alfabética, e cada nome guarda só quanto aproveita do anterior e o pedaço que muda. "
            "A cada 16 nomes, um vai inteiro, para a leitura poder começar dali.",
            f"\"{par[1]}\" depois de \"{par[0]}\" → ({par[2]}, \"{par[1][par[2]:]}\")",
        ),
        "rle-bitpack": (
            "RLE ou bitpack, por coluna",
            "Cada coluna escolhe a compressão que a deixa menor. Se o mesmo valor se repete em CEPs seguidos, "
            "guarda-se o valor e onde a corrida começa (corridas); se não, cada número usa só os bits de que precisa (bitpack); "
            "se quase todo CEP tem o mesmo valor, só as exceções são guardadas (esparso). "
            "Os números mais citados ganham uma tabela curta, com menos bits.",
            f"bairro: {bairro} em {inteiro(corrida)} CEPs seguidos → uma corrida só; rua: {bits_logr} bits por CEP, não 32; "
            f"complemento: só {inteiro(com_complemento)} CEPs têm, os demais nem ocupam espaço",
        ),
        "elias-fano": (
            "Elias-Fano",
            f"A lista ordenada de {inteiro(n)} CEPs vira uma parte baixa de {l} bits por CEP e uma parte alta em unário, "
            "perto do mínimo teórico de bits. E dá para achar um CEP sem descompactar nada.",
            f"01310100 → parte alta {inteiro(alta)} (em unário) + parte baixa {baixa} ({l} bits)",
        ),
        "faixas": (
            "Faixas de município",
            f"CEPs seguidos da mesma cidade formam uma faixa: {inteiro(len(faixas))} faixas cobrem o Brasil. "
            "Com elas, o município sai da faixa, e os CEPs gerais de cidades pequenas deixam de ter linha própria.",
            f"{formatar_cep(fx[0])} a {formatar_cep(fx[1])} → {nome_fx} ({inteiro(ceps_fx)} CEPs numa faixa só)",
        ),
        "ocorrencia": (
            "Ruas na ordem dos CEPs",
            f"{inteiro(ruas_unicas)} ruas aparecem num CEP só. Com a lista de ruas na ordem em que elas surgem nos CEPs, "
            "a linha de uma rua nova não precisa guardar número: ele é a quantidade de ruas novas antes dela. "
            f"Basta 1 bit por linha dizendo \"nova\"; só as {inteiro(repetidas)} linhas que repetem uma rua guardam o número.",
            f"{formatar_cep(ceps_paulista[0])} {paulista}: rua nova → 1 bit; "
            f"{formatar_cep(ceps_paulista[1])}, a mesma rua → guarda o nº {inteiro(ordem_rua[paulista])}",
        ),
        "lacunas": (
            "Lacunas com Huffman",
            "Em vez do CEP, guarda-se quanto ele anda desde o anterior. "
            + ", ".join(f"+{d} em {round(100 * cont_lac[d] / n)}%" for d in top_lac)
            + " dos CEPs: cada lacuna vira um código de Huffman de poucos bits. A cada 64 CEPs um vai inteiro, "
            "para a busca começar dali.",
            f"{formatar_cep(de_ex)} → {formatar_cep(para_ex)}: lacuna de {top_lac[0]} → {b_lac[simbolo_lacuna(top_lac[0])]} bits; "
            f"média de {bits_por_cep:.1f} bits por CEP, contra 32 de um número inteiro".replace(".", ","),
        ),
        "lacunas-contexto": (
            "Lacunas pelo contexto",
            f"Depois de um passo de {top_lac[0]}, vem outro de {top_lac[0]} em {rep_lac[top_lac[0]]}% das vezes; "
            f"depois de {top_lac[1]}, outro de {top_lac[1]} em {rep_lac[top_lac[1]]}%. Em vez de uma tabela de Huffman só, "
            "há 8, e a de cada lacuna é escolhida pela lacuna anterior: o que é previsível custa menos bits. "
            "O índice dos blocos também fica num Elias-Fano.",
            f"média de {bits_por_cep:.1f} → {bits_por_cep_ctx:.1f} bits por CEP".replace(".", ","),
        ),
        "contexto": (
            "Previsão pelo vizinho",
            "O que dá para deduzir não precisa ser guardado. Nos complementos, \"de 691/692\" vira \"de 691\" + "
            "uma marca: o 692 é sempre o número anterior + 1.",
            "\"de 691/692 a 1398/1399\" → \"de 691⁺ a 1398⁺\"",
        ),
    }
    cascata = {
        "etapas": [
            {"id": id_, "titulo": textos[id_][0], "explicacao": textos[id_][1], "exemplo": textos[id_][2],
             "tamanhoDepois": medida(etapas_rel[id_], "bytes")}
            for id_ in ["csv", "dicionario", "front-coding", "huffman", "palavras", "rle-bitpack", "elias-fano", "faixas",
                        "ocorrencia", "lacunas", "lacunas-contexto", "contexto"]
        ]
    }

    base = {
        "versaoBase": VERSAO_BASE[a.base],
        "totalCeps": medida(rel["ceps"], "ceps"),
        "totalFaixas": medida(rel["faixas"], "faixas"),
        # CEPs que, lidos de volta do arquivo, não batem com a base: a prova de que nada se perde.
        "divergencias": medida(rel["divergencias"], "ceps"),
        "tamanhoArquivo": medida(rel["tamanho_arquivo"], "bytes"),
        # Onde ficam os bytes do arquivo final, seção por seção (a última etapa da cascata).
        "secoes": [
            {"id": x["secao"], "titulo": TITULO_SECAO[x["secao"]][0], "descricao": TITULO_SECAO[x["secao"]][1].format(cidades=inteiro(len(muns))),
             "bytes": medida(x["bytes"], "bytes")}
            for x in sorted(rel["etapas"][-1]["secoes"], key=lambda x: -x["bytes"])
        ],
    }
    assert sum(x["bytes"]["valor"] for x in base["secoes"]) == rel["tamanho_arquivo"], "seções não somam o arquivo"

    # API HTTP: vazão medida com wrk no Linux, por número de núcleos do servidor.
    caminho_api = Path(a.api) if a.api else max((RAIZ / "docs/evidencias").glob("*-api-http-linux.json"))
    ev = json.load(open(caminho_api, encoding="utf-8"))
    origem_api = {"commit": ev["commit"], "comando": "motor/scripts/bench/bench.sh", "data": ev["data"], "fonte": "medicao"}
    def medida_api(valor, unidade):
        return {"valor": int(valor), "unidade": unidade, "conferido": True, "origem": origem_api}
    api = {
        # "Linux 7.2.12-orbstack-… aarch64, 10 núcleos" → "Linux aarch64 (OrbStack), 10 núcleos".
        "maquina": re.sub(r"Linux \S+ (\S+), ", lambda m: f"Linux {m.group(1)}"
                          + (" (OrbStack, no mesmo Apple M4 da comparação)" if "orbstack" in ev["maquina"] else "") + ", ",
                          ev["maquina"]),
        "metodo": (f"{ev['gerador'].split(' Copyright')[0]}, {ev['conexoes']} conexões abertas, {ev['segundos']} s por rodada, "
                   f"mediana de {ev['repeticoes']} rodadas; servidor e gerador em núcleos separados da mesma máquina "
                   "(taskset), pelo loopback; cada requisição pede um CEP sorteado da base"),
        "evidencia": f"docs/evidencias/{caminho_api.name}",
        "rodadas": [
            {"nucleos": r["nucleos"], "nucleosGerador": r["nucleosGerador"],
             "reqPorSegundo": medida_api(r["reqPorSegundo"], "req/s"),
             "p50": medida_api(r["p50Ns"], "ns"), "p99": medida_api(r["p99Ns"], "ns"),
             "pipeline": medida_api(r["pipeline16ReqPorSegundo"], "req/s")}
            for r in ev["rodadas"]
        ],
    }
    assert all(r["respostasNao2xx"] == 0 for r in ev["rodadas"]), "benchmark da API com respostas de erro"

    maq = rel["maquina"]
    memoria = round(maq["memoria_bytes"] / 2**30)
    tm, tc, tb = rel["tempo"]["motor"], rel["tempo"]["csv"], banco["tempo"]
    tq = rel["tempo"]["memoria"]
    mb_ram = round(tq["memoria_bytes"] / 1e6)
    comparacao = {
        "maquina": f"{maq['cpu']} ({maq['modelo']}), {memoria} GB de memória, macOS (Darwin {maq['so'].split()[-1]})",
        "metodo": (
            f"os mesmos CEPs sorteados em todas as opções; mediana de {inteiro(tm['consultas'])} consultas em cada modo do motor, "
            f"{inteiro(tb['consultas'])} no banco e {inteiro(tc['consultas'])} no CSV, depois de aquecer; "
            f"banco: PostgreSQL {banco['versao'].split()[0]} em contêiner Docker, tabela com chave primária no CEP, "
            "consultado pela rede local do contêiner; tamanho do banco = tabela + índice"
        ),
        "itens": [
            {"id": "csv", "titulo": "CSV", "descricao": "O arquivo CSV, lido linha a linha até achar o CEP.",
             "tamanho": medida(etapas_rel["csv"], "bytes"), "consultaP50": medida(tc["p50"], "ns")},
            {"id": "banco", "titulo": "Banco de dados",
             "descricao": "A base importada no PostgreSQL, com índice no CEP, consultada pela rede local.",
             "tamanho": medida(banco["tamanho_bytes"], "bytes"), "consultaP50": medida(tb["p50"], "ns")},
            {"id": "motor", "titulo": "Motor de CEP",
             "descricao": "O arquivo compacto mapeado na memória (mmap) e lido direto, sem carregar nada antes.",
             "tamanho": medida(rel["tamanho_arquivo"], "bytes"), "consultaP50": medida(tm["p50"], "ns")},
            {"id": "memoria", "titulo": "Motor em memória",
             "descricao": (f"O mesmo arquivo, descompactado uma vez na abertura ({tq['carga_ms']} ms, {mb_ram} MB de RAM) "
                           "num arranjo feito para o cache do processador."),
             "tamanho": medida(rel["tamanho_arquivo"], "bytes"), "consultaP50": medida(tq["p50"], "ns")},
        ],
    }

    # Bancos de dados, por linhas e por colunas (bench/colunares.sh), para a apresentação.
    caminho_bancos = Path(a.bancos) if a.bancos else max((RAIZ / "docs/evidencias").glob("*-bancos-colunares.json"))
    eb = json.load(open(caminho_bancos, encoding="utf-8"))
    origem_b = {"commit": eb["commit"], "comando": eb["comando"], "data": eb["data"], "fonte": "medicao"}
    def mb(valor, unidade):
        return {"valor": int(valor), "unidade": unidade, "conferido": True, "origem": origem_b}
    rp, pg, dk, ck = eb["repeticao"], eb["postgres"], eb["duckdb"], eb["clickhouse"]
    cols = rp["colunas"]
    assert rp["linhas"] == rel["ceps"], "a evidência dos bancos é de outra base"
    texto_total = sum(c["bytesTotal"] for c in cols.values())
    texto_distinto = sum(c["bytesDistintos"] for c in cols.values())
    bancos = {
        "maquina": f"{maq['cpu']} ({maq['modelo']}), bancos em contêiner Docker",
        "metodo": (
            "o mesmo CSV em todos; tempo de uma consulta por CEP, uma de cada vez, com CEPs sorteados: "
            "PostgreSQL pelo cliente em Rust (mediana), DuckDB dentro do processo pelo Python (mediana, inclui a chamada do Python), "
            f"ClickHouse pelo clickhouse-benchmark (média, porque os percentis dele são arredondados em 1 ms)"
        ),
        "evidencia": f"docs/evidencias/{caminho_bancos.name}",
        "linhas": mb(rp["linhas"], "ceps"),
        "textoTotal": mb(texto_total, "bytes"),
        "textoDistinto": mb(texto_distinto, "bytes"),
        "repetidos": [
            {"texto": "SP", "coluna": "UF", "vezes": mb(cols["uf"]["vezes"], "ceps")},
            {"texto": "São Paulo", "coluna": "cidade", "vezes": mb(rp["saoPaulo"], "ceps")},
            {"texto": "Centro", "coluna": "bairro", "vezes": mb(cols["bairro"]["vezes"], "ceps")},
            {"texto": "MT", "coluna": "UF", "vezes": mb(rp["cidadesMT"], "ceps")},
        ],
        "postgres": {
            "versao": pg["versao"].split()[0],
            "total": mb(pg["total"], "bytes"), "tabela": mb(pg["tabela"], "bytes"), "indice": mb(pg["indice"], "bytes"),
            "linhaMedia": mb(pg["mediaLinhaBytes"], "bytes"), "dadosMedia": mb(pg["mediaDadosBytes"], "bytes"),
        },
        "itens": [
            {"id": "postgres", "tipo": "linhas", "titulo": f"PostgreSQL {pg['versao'].split()[0]}",
             "descricao": "por linhas, com chave primária no CEP", "tamanho": mb(pg["total"], "bytes"),
             "consulta": medida(banco["tempo"]["p50"], "ns")},
            {"id": "duckdb-pk", "tipo": "colunas", "titulo": f"DuckDB {dk['versao']}",
             "descricao": "por colunas, com chave primária no CEP", "tamanho": mb(dk["comChavePrimaria"]["bytes"], "bytes"),
             "consulta": mb(dk["comChavePrimaria"]["p50Ns"], "ns")},
            {"id": "duckdb", "tipo": "colunas", "titulo": f"DuckDB {dk['versao']}",
             "descricao": "por colunas, sem índice", "tamanho": mb(dk["semIndice"]["bytes"], "bytes"),
             "consulta": mb(dk["semIndice"]["p50Ns"], "ns")},
            {"id": "clickhouse", "tipo": "colunas", "titulo": f"ClickHouse {'.'.join(ck['versao'].split('.')[:2])}",
             "descricao": "por colunas, ordenado pelo CEP", "tamanho": mb(ck["tabelas"]["ceps"]["bytesNoDisco"], "bytes"),
             "consulta": mb(ck["benchmark"]["mediaNs"], "ns")},
            {"id": "motor", "tipo": "motor", "titulo": "Motor de CEP", "descricao": "lendo direto do arquivo (mmap)",
             "tamanho": medida(rel["tamanho_arquivo"], "bytes"), "consulta": medida(tm["p50"], "ns")},
            {"id": "memoria", "tipo": "motor", "titulo": "Motor em memória", "descricao": "a base inteira descompactada na RAM",
             "tamanho": medida(tq["memoria_bytes"], "bytes"), "consulta": medida(tq["p50"], "ns")},
        ],
    }

    # Rastros.
    pasta = RAIZ / "dados/rastros"
    for p in pasta.glob("*.json"):
        p.unlink()
    total_paginas = math.ceil(rel["tamanho_arquivo"] / maq["tamanho_pagina"])
    kb_pagina = maq["tamanho_pagina"] // 1024
    for r in rel["rastros"]:
        res = r["resultado"]
        achou = res["tipo"] == "endereco"
        desc = {
            "Lacunas com Huffman": (
                f"Acha no Elias-Fano das cabeças o bloco de {BLOCO_LACUNAS} CEPs onde ele está e soma as lacunas desde o 1º CEP do "
                "bloco até chegar nele: a posição no bloco é a linha."
                if achou else "Procura o CEP no bloco de lacunas onde ele estaria: ele não tem linha própria."
            ),
            "RLE ou bitpack": "Lê na linha o número da rua ({logradouro}), o do complemento ({complemento}) e o do bairro ({bairro}).".format(
                **{f["coluna"]: f["formato"] for f in rel["formatos"]}),
            "Faixas de município": (
                "Acha a faixa de CEPs que contém este e, com ela, o município."
                if achou else (
                    f"Busca binária nas {inteiro(len(faixas))} faixas: o CEP cai na faixa de {res['cidade']}/{res['uf']}."
                    if res["tipo"] == "faixa" else
                    f"Busca binária nas {inteiro(len(faixas))} faixas: nenhuma cobre este CEP."
                )
            ),
            "Front-coding e Huffman": (
                "Decodifica a rua palavra por palavra e o complemento, o bairro e a cidade letra por letra, "
                "cada um a partir do início do seu bloco no dicionário."
                if achou else "Decodifica o nome da cidade no dicionário de municípios."
            ),
        }
        passos = [
            {"tecnica": p["tecnica"], "descricao": desc[p["tecnica"]], "bytesLidos": medida(p["bytes"], "bytes")}
            for p in r["passos"]
        ]
        passos.append({
            "tecnica": "mmap",
            "descricao": (
                f"Tudo foi lido direto do arquivo mapeado na memória: o sistema trouxe só {r['paginas']} "
                f"das {inteiro(total_paginas)} páginas de {kb_pagina} KB do arquivo."
            ),
            "bytesLidos": medida(0, "bytes"),
        })
        resultado = dict(res)
        if resultado["tipo"] == "inexistente":
            resultado = {"tipo": "inexistente"}
        rastro = {"cep": r["cep"], "conferido": True, "resultado": resultado, "passos": passos}
        (pasta / f"{r['cep']}.json").write_text(json.dumps(rastro, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    for nome, obj in [("base", base), ("cascata", cascata), ("comparacao", comparacao), ("api", api), ("bancos", bancos)]:
        (RAIZ / f"dados/{nome}.json").write_text(json.dumps(obj, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"dados gerados: {len(rel['rastros'])} rastros, arquivo de {inteiro(rel['tamanho_arquivo'])} bytes")


if __name__ == "__main__":
    main()
