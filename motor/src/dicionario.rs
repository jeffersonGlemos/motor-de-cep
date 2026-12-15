//! Dicionário de textos: cada texto distinto ganha um número (a posição na ordem alfabética).
//! Sem front-coding, os textos ficam um atrás do outro com um array de deslocamentos.
//! Com front-coding, a cada bloco de 16 textos o primeiro vai inteiro e os demais guardam
//! só quanto compartilham com o anterior e o sufixo que muda.
//! Com Huffman, esses números e os caracteres dos sufixos viram códigos de tamanho variável.
//! Por palavra: os nomes de rua são combinações de poucas palavras ("RUA", "DOUTOR", "SÃO"...).
//! O front-coding passa a contar palavras inteiras, cada palavra vira um código de Huffman
//! (as comuns com poucos bits) e o texto de cada palavra fica uma vez só, num vocabulário.
//! Cada nome abre com um símbolo que junta (palavras em comum, palavras novas) e, se o nome não
//! aproveita nada do anterior, a 1ª palavra quando ela é comum (o tipo: RUA, AVENIDA...).
//! As letras do vocabulário usam Huffman de ordem 1 (o código depende da letra anterior) e os
//! deslocamentos (início de bloco, início de palavra) ficam em dois níveis (`Crescentes`).

use crate::bits::{self, Escritor, Regiao};
use crate::inteiros::{self, abrir_bytes, escrever_bytes, escrever_crescentes, Crescentes, Inteiros};
use crate::huffman::{self, Bits, Canonico, LeitorBits, Multi, Tabela};
use crate::rastro::Rastro;

pub const BLOCO: usize = 16;


/// Textos distintos em ordem; o id de um texto é a sua posição.
pub fn ordenar(textos: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = textos.into_iter().collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// `bloco_huffman`: textos por bloco no formato com Huffman (bloco menor = leitura mais rápida,
/// arquivo um pouco maior).
pub fn escrever(e: &mut Escritor, textos: &[String], front_coding: bool, huff: bool, compactar: bool, bloco_huffman: usize) {
    escrever_com(e, textos, front_coding, huff, false, compactar, bloco_huffman)
}

/// Como `escrever`, com a opção de codificar por palavra (`palavras`, exige Huffman).
pub fn escrever_com(
    e: &mut Escritor,
    textos: &[String],
    front_coding: bool,
    huff: bool,
    palavras: bool,
    compactar: bool,
    bloco_huffman: usize,
) {
    if huff && palavras {
        return escrever_palavras(e, textos, compactar, bloco_huffman);
    }
    if huff {
        assert!(front_coding, "Huffman aqui codifica o front-coding");
        return escrever_huffman(e, textos, compactar, bloco_huffman);
    }
    if !front_coding {
        e.u64(0);
        let mut bytes = Vec::new();
        let mut offs = vec![0u64];
        for t in textos {
            bytes.extend_from_slice(t.as_bytes());
            offs.push(bytes.len() as u64);
        }
        inteiros::escrever(e, &offs, compactar);
        escrever_bytes(e, &bytes);
        return;
    }
    e.u64(1);
    e.u64(textos.len() as u64);
    let mut bytes = Vec::new();
    let mut inicios = Vec::new();
    for (i, t) in textos.iter().enumerate() {
        let t = t.as_bytes();
        if i % BLOCO == 0 {
            inicios.push(bytes.len() as u64);
            varint(&mut bytes, t.len() as u64);
            bytes.extend_from_slice(t);
        } else {
            let ant = textos[i - 1].as_bytes();
            let comum = ant.iter().zip(t).take_while(|(a, b)| a == b).count();
            varint(&mut bytes, comum as u64);
            varint(&mut bytes, (t.len() - comum) as u64);
            bytes.extend_from_slice(&t[comum..]);
        }
    }
    inteiros::escrever(e, &inicios, compactar);
    escrever_bytes(e, &bytes);
}

/// Pares (prefixo comum, sufixo) de cada texto, como no front-coding.
fn pares(textos: &[String], bloco: usize) -> Vec<(usize, &[u8])> {
    textos
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let t = t.as_bytes();
            if i % bloco == 0 {
                (0, t)
            } else {
                let ant = textos[i - 1].as_bytes();
                let comum = ant.iter().zip(t).take_while(|(a, b)| a == b).count();
                (comum, &t[comum..])
            }
        })
        .collect()
}

fn escrever_huffman(e: &mut Escritor, textos: &[String], compactar: bool, bloco: usize) {
    let p = pares(textos, bloco);
    let (mut f_car, mut f_com, mut f_tam) = ([0u64; 256], [0u64; 256], [0u64; 256]);
    for (i, (comum, suf)) in p.iter().enumerate() {
        assert!(*comum < 256 && suf.len() < 256, "texto longo demais para o dicionário");
        if i % bloco != 0 {
            f_com[*comum] += 1;
        }
        f_tam[suf.len()] += 1;
        for &b in *suf {
            f_car[b as usize] += 1;
        }
    }
    let (l_car, l_com, l_tam) = (huffman::comprimentos(&f_car), huffman::comprimentos(&f_com), huffman::comprimentos(&f_tam));
    let (c_car, c_com, c_tam) = (huffman::codigos(&l_car), huffman::codigos(&l_com), huffman::codigos(&l_tam));
    let mut w = Bits::default();
    let mut inicios = Vec::new();
    for (i, (comum, suf)) in p.iter().enumerate() {
        if i % bloco == 0 {
            inicios.push(w.posicao());
        } else {
            let (c, l) = c_com[*comum];
            w.push(c, l);
        }
        let (c, l) = c_tam[suf.len()];
        w.push(c, l);
        for &b in *suf {
            let (c, l) = c_car[b as usize];
            w.push(c, l);
        }
    }
    e.u64(2);
    e.u64(textos.len() as u64);
    e.u64(bloco as u64);
    for l in [&l_car, &l_com, &l_tam] {
        e.bytes(&l[..]);
    }
    escrever_crescentes(e, &inicios, compactar);
    escrever_bytes(e, &w.terminar());
}

const MAX_PALAVRAS: usize = 64;
const MAX_BITS_PALAVRA: u32 = 24;
/// Ocorrências mínimas de um caractere para ele ter tabela própria no modelo de ordem 1.
const MIN_CONTEXTO: u64 = 64;
/// Vezes mínimas que (novas, 1ª palavra) aparece para virar símbolo de abertura.
const MIN_TRIPLO: u64 = 16;
const SEM_PALAVRA: u32 = u32::MAX;

fn escrever_palavras(e: &mut Escritor, textos: &[String], compactar: bool, bloco: usize) {
    // Front-coding por palavra: (palavras em comum com o anterior, palavras novas).
    let toks: Vec<Vec<&str>> = textos.iter().map(|t| t.split(' ').collect()).collect();
    let mut pares: Vec<(usize, &[&str])> = Vec::with_capacity(toks.len());
    for (i, w) in toks.iter().enumerate() {
        assert!(w.len() < MAX_PALAVRAS, "nome com palavras demais: {}", textos[i]);
        let comum = if i % bloco == 0 { 0 } else { toks[i - 1].iter().zip(w).take_while(|(a, b)| a == b).count() };
        pares.push((comum, &w[comum..]));
    }
    // Símbolo de abertura de cada nome: o par (palavras em comum, palavras novas) e, quando o
    // nome não aproveita nada do anterior, também a 1ª palavra se ela for comum ("RUA",
    // "AVENIDA"...). O tipo de logradouro sai junto com o par, num código só, em vez de num
    // código próprio: uma leitura a menos e ~1 bit a menos por nome.
    let mut lista_pares: Vec<(usize, usize)> = pares.iter().map(|(c, n)| (*c, n.len())).collect();
    lista_pares.sort_unstable();
    lista_pares.dedup();
    let mut f_tri: std::collections::HashMap<(usize, &str), u64> = std::collections::HashMap::new();
    for (comum, novas) in &pares {
        if *comum == 0 && !novas.is_empty() {
            *f_tri.entry((novas.len(), novas[0])).or_insert(0) += 1;
        }
    }
    let mut tri: Vec<((usize, &str), u64)> = f_tri.into_iter().filter(|x| x.1 >= MIN_TRIPLO).collect();
    tri.sort_unstable_by_key(|&(k, f)| (std::cmp::Reverse(f), k));
    tri.truncate(256usize.saturating_sub(lista_pares.len()));
    let absorvidas: std::collections::HashSet<(usize, &str)> = tri.iter().map(|x| x.0).collect();
    assert!(lista_pares.len() + absorvidas.len() <= 256, "pares (comum, novas) demais");
    // Palavras que vão por código próprio (as absorvidas pela abertura ficam de fora).
    let fora = |comum: usize, novas: &[&str]| -> usize {
        (comum == 0 && !novas.is_empty() && absorvidas.contains(&(novas.len(), novas[0]))) as usize
    };
    // Vocabulário: frequência de cada palavra emitida.
    let mut freq: std::collections::HashMap<&str, u64> = std::collections::HashMap::new();
    for (comum, novas) in &pares {
        for w in *novas {
            freq.entry(w).or_insert(0);
        }
        for w in &novas[fora(*comum, novas)..] {
            *freq.get_mut(w).unwrap() += 1;
        }
    }
    let mut vocab: Vec<&str> = freq.keys().copied().collect();
    vocab.sort_unstable();
    let f: Vec<u64> = vocab.iter().map(|w| freq[w]).collect();
    let len = huffman::comprimentos_grandes(&f, MAX_BITS_PALAVRA);
    // Ids na ordem (comprimento do código, palavra): o código canônico dá o id direto.
    let mut ordem: Vec<usize> = (0..vocab.len()).collect();
    ordem.sort_by_key(|&i| (len[i], vocab[i]));
    let vocab: Vec<&str> = ordem.iter().map(|&i| vocab[i]).collect();
    let len_ord: Vec<u8> = ordem.iter().map(|&i| len[i]).collect();
    let id: std::collections::HashMap<&str, usize> = vocab.iter().enumerate().map(|(i, w)| (*w, i)).collect();
    let cod_pal = Canonico::codigos(&len_ord);
    let mut cont = vec![0u64; MAX_BITS_PALAVRA as usize + 1];
    for &l in &len_ord {
        cont[l as usize] += 1;
    }

    // Vocabulário: cada palavra com tamanho + caracteres; o código de cada caractere depende do
    // anterior (modelo de ordem 1).
    let mut f_vtam = [0u64; 256];
    let mut f_par = Box::new([[0u64; 256]; 256]);
    for w in &vocab {
        assert!(w.len() < 256, "palavra longa demais");
        f_vtam[w.len()] += 1;
        let mut ant = 0usize;
        for &b in w.as_bytes() {
            f_par[ant][b as usize] += 1;
            ant = b as usize;
        }
    }
    let modelo = huffman::ModeloO1::novo(&f_par, MIN_CONTEXTO);
    let c_car = modelo.codigos();
    let l_vtam = huffman::comprimentos(&f_vtam);
    let c_vtam = huffman::codigos(&l_vtam);
    let mut wv = Bits::default();
    let mut offs = Vec::with_capacity(vocab.len());
    for w in &vocab {
        offs.push(wv.posicao());
        let (c, l) = c_vtam[w.len()];
        wv.push(c, l);
        let mut ant = 0usize;
        for &b in w.as_bytes() {
            let (c, l) = c_car[modelo.mapa[ant] as usize][b as usize];
            wv.push(c, l);
            ant = b as usize;
        }
    }

    // Nomes: o símbolo de abertura (par e, se for o caso, a 1ª palavra) e os códigos das
    // palavras restantes. O par junto custa menos que os dois separados (o comum diz muito sobre
    // quantas palavras faltam). No 1º nome do bloco o comum é 0.
    let mut aberturas: Vec<(usize, usize, Option<usize>)> = lista_pares.iter().map(|&(c, n)| (c, n, None)).collect();
    aberturas.extend(absorvidas.iter().map(|&(n, w)| (0, n, Some(id[w]))));
    aberturas.sort_unstable();
    let simbolo: std::collections::HashMap<(usize, usize, Option<usize>), usize> =
        aberturas.iter().enumerate().map(|(i, a)| (*a, i)).collect();
    let abertura = |comum: usize, novas: &[&str]| -> usize {
        let p = if fora(comum, novas) == 1 { Some(id[novas[0]]) } else { None };
        simbolo[&(comum, novas.len(), p)]
    };
    let mut f_ab = [0u64; 256];
    for (comum, novas) in &pares {
        f_ab[abertura(*comum, novas)] += 1;
    }
    let l_ab = huffman::comprimentos(&f_ab);
    let c_ab = huffman::codigos(&l_ab);
    let mut w = Bits::default();
    let mut inicios = Vec::new();
    for (i, (comum, novas)) in pares.iter().enumerate() {
        if i % bloco == 0 {
            inicios.push(w.posicao());
        }
        let (c, l) = c_ab[abertura(*comum, novas)];
        w.push(c, l);
        for p in &novas[fora(*comum, novas)..] {
            let (c, l) = cod_pal[id[p]];
            w.push(c, l);
        }
    }

    e.u64(3);
    e.u64(textos.len() as u64);
    e.u64(bloco as u64);
    for l in [&l_ab, &l_vtam] {
        e.bytes(&l[..]);
    }
    // Aberturas: comum | novas << 8 | (1ª palavra + 1) << 16 (0 = sem palavra).
    let tab_ab: Vec<u64> = aberturas
        .iter()
        .map(|&(c, n, p)| {
            assert!(c < 256 && n < 256);
            c as u64 | (n as u64) << 8 | p.map_or(0, |p| p as u64 + 1) << 16
        })
        .collect();
    inteiros::escrever(e, &tab_ab, true);
    modelo.escrever(e);
    inteiros::escrever(e, &cont, true);
    escrever_crescentes(e, &inicios, compactar);
    escrever_bytes(e, &w.terminar());
    escrever_crescentes(e, &offs, compactar);
    escrever_bytes(e, &wv.terminar());
}

fn varint(b: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        b.push((v as u8) | 0x80);
        v >>= 7;
    }
    b.push(v as u8);
}

fn ler_varint(reg: &Regiao, pos: &mut usize, r: &mut Rastro) -> u64 {
    let mut v = 0u64;
    let mut desloc = 0;
    loop {
        let b = reg.bytes(*pos, 1, r)[0];
        *pos += 1;
        v |= ((b & 0x7f) as u64) << desloc;
        if b < 0x80 {
            return v;
        }
        desloc += 7;
    }
}

pub enum Dicionario<'a> {
    Cru { offs: Inteiros<'a>, bytes: Regiao<'a> },
    Frontal { n: u64, inicios: Inteiros<'a>, bytes: Regiao<'a> },
    Huffman { n: u64, bloco: u64, inicios: Crescentes<'a>, bytes: Regiao<'a>, t: Box<[Tabela; 3]>, m: Box<Multi> },
    Palavras(Box<Palavras<'a>>),
}

pub struct Palavras<'a> {
    n: u64,
    bloco: u64,
    /// Tabelas: abertura do nome, tamanho da palavra.
    t: [Tabela; 2],
    /// Aberturas: (palavras em comum, palavras novas, 1ª palavra ou SEM_PALAVRA).
    aberturas: [(u8, u8, u32); 256],
    /// Caracteres do vocabulário (modelo de ordem 1).
    car: huffman::TabelasO1,
    pal: Canonico,
    inicios: Crescentes<'a>,
    nomes: Regiao<'a>,
    offs: Crescentes<'a>,
    vocab: Regiao<'a>,
}

impl<'a> Dicionario<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        match reg.u64_cab(pos) {
            0 => {
                let (offs, p) = Inteiros::abrir(reg, pos + 8);
                let (bytes, fim) = abrir_bytes(reg, p);
                (Dicionario::Cru { offs, bytes }, fim)
            }
            1 => {
                let n = reg.u64_cab(pos + 8);
                let (inicios, p) = Inteiros::abrir(reg, pos + 16);
                let (bytes, fim) = abrir_bytes(reg, p);
                (Dicionario::Frontal { n, inicios, bytes }, fim)
            }
            2 => {
                let n = reg.u64_cab(pos + 8);
                let bloco = reg.u64_cab(pos + 16);
                let mut t = Vec::new();
                let mut p = pos + 24;
                for _ in 0..3 {
                    let len: [u8; 256] = reg.dados[p..p + 256].try_into().unwrap();
                    t.push(Tabela::nova(&len));
                    p += 256;
                }
                let t: Box<[Tabela; 3]> = t.into_boxed_slice().try_into().ok().unwrap();
                let (inicios, p) = Crescentes::abrir(reg, p);
                let (bytes, fim) = abrir_bytes(reg, p);
                // Tabela de vários caracteres por consulta, montada aqui (nada no arquivo).
                let m = Box::new(Multi::nova(&t[0]));
                (Dicionario::Huffman { n, bloco, inicios, bytes, t, m }, fim)
            }
            3 => {
                let n = reg.u64_cab(pos + 8);
                let bloco = reg.u64_cab(pos + 16);
                let mut p = pos + 24;
                let mut tab = || {
                    let len: [u8; 256] = reg.dados[p..p + 256].try_into().unwrap();
                    p += 256;
                    Tabela::nova(&len)
                };
                let t = [tab(), tab()];
                let (tab_ab, p) = Inteiros::abrir(reg, p);
                let mut aberturas = [(0u8, 0u8, SEM_PALAVRA); 256];
                for (i, x) in aberturas.iter_mut().enumerate().take(tab_ab.n as usize) {
                    let v = tab_ab.get(i as u64, &mut Rastro::desligado());
                    *x = (v as u8, (v >> 8) as u8, ((v >> 16) as u32).wrapping_sub(1));
                }
                let (car, p) = huffman::ModeloO1::abrir(reg.dados, p);
                let (cont, p) = Inteiros::abrir(reg, p);
                let cont: Vec<u32> = (0..cont.n).map(|i| cont.get(i, &mut Rastro::desligado()) as u32).collect();
                let (inicios, p) = Crescentes::abrir(reg, p);
                let (nomes, p) = abrir_bytes(reg, p);
                let (offs, p) = Crescentes::abrir(reg, p);
                let (vocab, fim) = abrir_bytes(reg, p);
                let pal = Canonico::nova(cont);
                (Dicionario::Palavras(Box::new(Palavras { n, bloco, t, aberturas, car, pal, inicios, nomes, offs, vocab })), fim)
            }
            f => panic!("formato de dicionário {f} desconhecido"),
        }
    }

    /// Nome do formato e textos por bloco (investigação).
    pub fn formato(&self) -> (&'static str, u64) {
        match self {
            Dicionario::Cru { .. } => ("cru", 1),
            Dicionario::Frontal { .. } => ("front-coding", BLOCO as u64),
            Dicionario::Huffman { bloco, .. } => ("huffman por caractere", *bloco),
            Dicionario::Palavras(p) => ("huffman por palavra", p.bloco),
        }
    }

    pub fn len(&self) -> u64 {
        match self {
            Dicionario::Cru { offs, .. } => offs.n - 1,
            Dicionario::Frontal { n, .. } | Dicionario::Huffman { n, .. } => *n,
            Dicionario::Palavras(p) => p.n,
        }
    }

    pub fn texto(&self, id: u64, r: &mut Rastro) -> String {
        let mut s = String::new();
        self.texto_em(id, &mut s, r);
        s
    }

    /// Escreve o texto `id` em `saida` (reaproveita a memória de `saida`).
    pub fn texto_em(&self, id: u64, saida: &mut String, r: &mut Rastro) {
        let inicio = self.preparar(id, r);
        self.texto_preparado(id, inicio, saida, r);
    }

    /// 1ª metade da leitura do texto `id`: onde começa o bloco dele (bit, ou byte no
    /// front-coding sem Huffman). Já pede ao processador as linhas de cache do bloco, para que
    /// as consultas aos vários dicionários esperem a memória ao mesmo tempo.
    #[inline]
    pub fn preparar(&self, id: u64, r: &mut Rastro) -> u64 {
        match self {
            Dicionario::Cru { .. } => 0,
            Dicionario::Frontal { inicios, bytes, .. } => {
                let i = inicios.get(id / BLOCO as u64, r);
                bits::prebuscar(bytes.dados, i as usize);
                i
            }
            Dicionario::Huffman { bloco, inicios, bytes, .. } => {
                let i = inicios.get(id / bloco, r);
                bits::prebuscar(bytes.dados, (i / 8) as usize);
                i
            }
            Dicionario::Palavras(d) => {
                let i = d.inicios.get(id / d.bloco, r);
                bits::prebuscar(d.nomes.dados, (i / 8) as usize);
                i
            }
        }
    }

    /// 2ª metade: o texto `id`, com `inicio` vindo de `preparar(id)`.
    pub fn texto_preparado(&self, id: u64, inicio: u64, saida: &mut String, r: &mut Rastro) {
        // Os textos do motor são UTF-8 válido (vieram de String); a montagem é feita em bytes.
        let buf = unsafe { saida.as_mut_vec() };
        buf.clear();
        match self {
            Dicionario::Cru { offs, bytes } => {
                let a = offs.get(id, r) as usize;
                let b = offs.get(id + 1, r) as usize;
                buf.extend_from_slice(bytes.bytes(a, b - a, r));
            }
            Dicionario::Frontal { bytes, .. } => {
                let mut pos = inicio as usize;
                let n = ler_varint(bytes, &mut pos, r) as usize;
                buf.extend_from_slice(bytes.bytes(pos, n, r));
                pos += n;
                for _ in 0..id % BLOCO as u64 {
                    let comum = ler_varint(bytes, &mut pos, r) as usize;
                    let resto = ler_varint(bytes, &mut pos, r) as usize;
                    buf.truncate(comum);
                    buf.extend_from_slice(bytes.bytes(pos, resto, r));
                    pos += resto;
                }
            }
            Dicionario::Huffman { bloco, bytes, t, m, .. } => {
                let mut b = LeitorBits::novo(bytes.dados, inicio);
                for k in 0..=id % bloco {
                    if k > 0 {
                        let comum = b.simbolo(&t[1]) as usize;
                        buf.truncate(comum);
                    }
                    let tam = b.simbolo(&t[2]) as usize;
                    b.bytes_multi(m, &t[0], tam, buf);
                }
                let (de, ate) = ((inicio / 8) as usize, b.posicao().div_ceil(8) as usize);
                r.leu(bytes.base + de, ate - de);
            }
            Dicionario::Palavras(d) => {
                // 1. Ids das palavras do nome, refazendo o front-coding do bloco só com ids.
                let mut b = LeitorBits::novo(d.nomes.dados, inicio);
                let mut ids = [0u32; MAX_PALAVRAS];
                let mut k_pal = 0usize;
                for _ in 0..=id % d.bloco {
                    // No 1º nome do bloco o comum é 0.
                    let (comum, mut novas, pal) = d.aberturas[b.simbolo(&d.t[0]) as usize];
                    k_pal = comum as usize;
                    if pal != SEM_PALAVRA {
                        ids[k_pal] = pal;
                        k_pal += 1;
                        novas -= 1;
                    }
                    for _ in 0..novas {
                        ids[k_pal] = d.pal.ler(&mut b);
                        k_pal += 1;
                    }
                }
                let (de, ate) = ((inicio / 8) as usize, b.posicao().div_ceil(8) as usize);
                r.leu(d.nomes.base + de, ate - de);
                // 2. Texto de cada palavra, no vocabulário. Antes, onde cada uma começa, já
                // pedindo as linhas de cache: as palavras esperam a memória juntas.
                let mut inis = [0u64; MAX_PALAVRAS];
                for (j, &p) in ids[..k_pal].iter().enumerate() {
                    let ini = d.offs.get(p as u64, r);
                    bits::prebuscar(d.vocab.dados, (ini / 8) as usize);
                    inis[j] = ini;
                }
                for (j, &ini) in inis[..k_pal].iter().enumerate() {
                    if j > 0 {
                        buf.push(b' ');
                    }
                    let mut v = LeitorBits::novo(d.vocab.dados, ini);
                    let tam = v.simbolo(&d.t[1]);
                    let mut ant = 0u8;
                    for _ in 0..tam {
                        ant = d.car.simbolo(&mut v, ant);
                        buf.push(ant);
                    }
                    let (de, ate) = ((ini / 8) as usize, v.posicao().div_ceil(8) as usize);
                    r.leu(d.vocab.base + de, ate - de);
                }
            }
        }
        debug_assert!(std::str::from_utf8(buf).is_ok());
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta_nos_dois_formatos() {
        let textos = ordenar(
            ["RUA DOUTOR ARNALDO", "RUA DOUTOR ALBERTO", "AVENIDA PAULISTA", "", "RUA A", "RUA AB", "ÁGUA"]
                .iter()
                .map(|s| s.to_string())
                .chain((0..100).map(|i| format!("RUA PROJETADA {i}"))),
        );
        for (fc, huff, pal, comp) in [
            (false, false, false, false),
            (true, false, false, false),
            (true, false, false, true),
            (true, true, false, true),
            (true, true, true, true),
            (true, true, true, false),
        ] {
            let mut e = Escritor::default();
            escrever_com(&mut e, &textos, fc, huff, pal, comp, 8);
            let (d, fim) = Dicionario::abrir(Regiao::new(&e.buf, 0), 0);
            assert_eq!(fim, e.buf.len());
            assert_eq!(d.len(), textos.len() as u64);
            let mut r = Rastro::desligado();
            for (i, t) in textos.iter().enumerate() {
                assert_eq!(&d.texto(i as u64, &mut r), t);
            }
        }
    }

    #[test]
    fn aberturas_com_a_primeira_palavra() {
        // Nomes que não compartilham a 1ª palavra com o anterior: "RUA"/"AVENIDA" viram aberturas.
        let textos: Vec<String> = (0..2000)
            .map(|i| format!("{} {} NUMERO {}", ["RUA", "AVENIDA", "TRAVESSA"][i % 3], ["JOSE", "MARIA", "SAO JOAO"][i % 7 % 3], i))
            .collect();
        let mut e = Escritor::default();
        escrever_com(&mut e, &textos, true, true, true, true, 16);
        let (d, fim) = Dicionario::abrir(Regiao::new(&e.buf, 0), 0);
        assert_eq!(fim, e.buf.len());
        let Dicionario::Palavras(p) = &d else { panic!("esperava o formato por palavra") };
        assert!(p.aberturas.iter().any(|a| a.2 != SEM_PALAVRA));
        let mut r = Rastro::desligado();
        for (i, t) in textos.iter().enumerate() {
            assert_eq!(&d.texto(i as u64, &mut r), t);
        }
    }

    #[test]
    fn front_coding_encolhe_prefixos_repetidos() {
        let textos = ordenar((0..1000).map(|i| format!("RUA DOUTOR PROJETADA NUMERO {i:04}")));
        let mut cru = Escritor::default();
        escrever(&mut cru, &textos, false, false, true, 16);
        let mut fc = Escritor::default();
        escrever(&mut fc, &textos, true, false, true, 16);
        assert!(fc.len() * 3 < cru.len(), "fc {} vs cru {}", fc.len(), cru.len());
        let mut hf = Escritor::default();
        escrever(&mut hf, &textos, true, true, true, 16);
        assert!(hf.len() < fc.len(), "huffman {} vs fc {}", hf.len(), fc.len());
    }
}
