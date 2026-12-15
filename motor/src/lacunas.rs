//! Lacunas com Huffman: a lista crescente de CEPs guardada pela diferença entre vizinhos.
//! Os CEPs andam de 10 em 10, de 1 em 1, de 2 em 2 (lado par e ímpar)... poucas diferenças
//! respondem por quase tudo, então cada uma vira um código de Huffman de 2 a 4 bits, contra os
//! ~8 bits por CEP do Elias-Fano.
//!
//! Para não decodificar a lista desde o começo, ela vai em blocos de `bloco` CEPs: cada bloco
//! guarda o 1º CEP inteiro (a "cabeça") e onde começam os seus bits. Um diretório pelos bits
//! altos do CEP diz entre quais cabeças procurar; a busca binária nas cabeças acha o bloco e
//! só esse bloco é decodificado.
//!
//! Na leitura, uma 2ª tabela pelos mesmos 12 bits devolve de uma vez a soma de todas as
//! diferenças curtas que cabem neles (até 4): o bloco anda várias posições por consulta à tabela.
//!
//! Com contexto, há 8 tabelas de Huffman (CONTEXTOS) e a de cada lacuna é escolhida pela lacuna anterior
//! (1º do bloco: a tabela do começo; depois, uma tabela para cada uma das lacunas mais comuns e uma
//! para as demais): na base OpenCEP, depois de um passo de 10 vem outro de 10 em 76% das vezes, e
//! depois de 1 vem outro de 1 em 73%. Cada tabela dá códigos mais curtos para o
//! que costuma vir depois daquele passo. E o diretório + cabeças viram um Elias-Fano das cabeças:
//! achar o bloco é achar o predecessor de x nele.
//!
//! Símbolos: diferença d < 224 vira o símbolo d. Diferença maior vira o símbolo 224 + b
//! (b = bits de d) seguido dos b − 1 bits de baixo de d (o bit de cima é sempre 1).

use crate::bits::{largura, Escritor, Regiao};
use crate::elias_fano::{self, EliasFano};
use crate::huffman::{self, Bits, LeitorBits, Tabela, MAX_BITS};
use crate::inteiros::{self, abrir_bytes, escrever_bytes, Inteiros};
use crate::rastro::Rastro;

const DIRETO: u64 = 224;
/// Bits do CEP que o diretório descarta: um balde do diretório cobre 2^DESLOC = 4.096 CEPs.
const DESLOC: u32 = 12;
/// Tabelas no modo com contexto: a do começo do bloco, uma para cada uma das lacunas mais
/// comuns e uma para as demais. `CEP_CONTEXTOS` muda (investigação).
pub const CONTEXTOS: usize = 8;

fn contextos() -> usize {
    std::env::var("CEP_CONTEXTOS").ok().and_then(|v| v.parse().ok()).unwrap_or(CONTEXTOS)
}

fn desloc() -> u32 {
    std::env::var("CEP_DESLOC").ok().and_then(|v| v.parse().ok()).unwrap_or(DESLOC)
}
pub const BLOCO: usize = 64;

/// Tamanho do bloco; `CEP_BLOCO_CHAVES` muda (investigação).
pub fn bloco() -> usize {
    std::env::var("CEP_BLOCO_CHAVES").ok().and_then(|v| v.parse().ok()).unwrap_or(BLOCO)
}

fn simbolo(d: u64) -> (u8, u32, u64) {
    if d < DIRETO {
        (d as u8, 0, 0)
    } else {
        let b = largura(d);
        ((DIRETO as u32 + b) as u8, b - 1, d & ((1u64 << (b - 1)) - 1))
    }
}

/// Tabela da próxima lacuna, dada a lacuna `d` que acabou de passar.
#[inline(always)]
fn proximo(mapa: &[u8; 256], d: u64) -> usize {
    mapa[d.min(255) as usize] as usize
}

/// Mapa lacuna → tabela seguinte: as `nctx − 2` lacunas mais comuns ganham tabela própria
/// (1, 2...), as demais ficam com a última; a tabela 0 é a do começo do bloco.
fn montar_mapa(valores: &[u64], bloco: usize, nctx: usize) -> [u8; 256] {
    let mut mapa = [0u8; 256];
    if nctx == 1 {
        return mapa;
    }
    let mut freq = [0u64; DIRETO as usize];
    for (i, w) in valores.windows(2).enumerate() {
        let d = w[1] - w[0];
        if (i + 1) % bloco != 0 && d < DIRETO {
            freq[d as usize] += 1;
        }
    }
    let mut ordem: Vec<usize> = (1..DIRETO as usize).collect();
    ordem.sort_by_key(|&d| (std::cmp::Reverse(freq[d]), d));
    mapa.iter_mut().for_each(|m| *m = (nctx - 1) as u8);
    for (k, &d) in ordem.iter().take(nctx - 2).enumerate() {
        mapa[d] = (k + 1) as u8;
    }
    mapa
}

/// `contexto`: 8 tabelas escolhidas pela lacuna anterior e Elias-Fano das cabeças.
pub fn escrever(e: &mut Escritor, valores: &[u64], universo: u64, bloco: usize, contexto: bool) {
    assert!(valores.windows(2).all(|w| w[0] < w[1]), "a lista precisa ser estritamente crescente");
    assert!(valores.last().is_none_or(|&v| v < universo));
    // `CEP_LAC_MODO` = "ef" (só o Elias-Fano) ou "ctx" (só as tabelas): investigação.
    let modo = std::env::var("CEP_LAC_MODO").unwrap_or_default();
    let usar_ef = contexto && modo != "ctx";
    let dois_niveis = usar_ef && std::env::var("CEP_INICIOS").map_or(INICIOS_DOIS_NIVEIS, |v| v == "dois");
    let nctx = if contexto && modo != "ef" { contextos().min(MAX_CONTEXTOS) } else { 1 };
    let mapa = montar_mapa(valores, bloco, nctx);
    let mut freq = vec![[0u64; 256]; nctx];
    let mut ctx = 0;
    for (i, &v) in valores.iter().enumerate() {
        if i % bloco == 0 {
            ctx = 0;
        } else {
            let d = v - valores[i - 1];
            freq[ctx][simbolo(d).0 as usize] += 1;
            ctx = proximo(&mapa, d);
        }
    }
    let lens: Vec<[u8; 256]> = freq.iter().map(huffman::comprimentos).collect();
    let cods: Vec<[(u32, u8); 256]> = lens.iter().map(huffman::codigos).collect();
    let mut bits = Bits::default();
    let (mut cabecas, mut inicios) = (Vec::new(), Vec::new());
    for (i, &v) in valores.iter().enumerate() {
        if i % bloco == 0 {
            cabecas.push(v);
            inicios.push(bits.posicao());
            ctx = 0;
        } else {
            let d = v - valores[i - 1];
            let (s, extra, resto) = simbolo(d);
            let (c, l) = cods[ctx][s as usize];
            bits.push(c, l);
            if extra > 0 {
                bits.push(resto as u32, extra as u8);
            }
            ctx = proximo(&mapa, d);
        }
    }
    let desl = desloc();
    e.u64(valores.len() as u64);
    e.u64(universo);
    e.u64(bloco as u64);
    e.u64(desl as u64 | (nctx as u64) << 32 | (usar_ef as u64) << 40 | (dois_niveis as u64) << 41);
    for len in &lens {
        e.bytes(len);
    }
    if nctx > 1 {
        e.bytes(&mapa);
    }
    if usar_ef {
        elias_fano::escrever_com(e, &cabecas, universo, elias_fano::AMOSTRA_COLUNA);
    } else {
        // dir[k] = 1º bloco com cabeça ≥ k·2^DESLOC.
        let baldes = (universo >> desl) as usize + 2;
        let mut dir = Vec::with_capacity(baldes);
        let mut b = 0usize;
        for k in 0..baldes as u64 {
            while b < cabecas.len() && cabecas[b] < k << desl {
                b += 1;
            }
            dir.push(b as u64);
        }
        inteiros::escrever(e, &dir, true);
        inteiros::escrever(e, &cabecas, true);
    }
    if dois_niveis {
        // Onde começa cada bloco, em dois níveis: o início de cada grupo de 16 blocos inteiro e,
        // por bloco, a distância até o início do seu grupo (~15 bits em vez de ~23). Duas leituras
        // independentes, sem select.
        let abs: Vec<u64> = inicios.iter().step_by(GRUPO_INICIOS).copied().collect();
        let rel: Vec<u64> = inicios.iter().enumerate().map(|(b, &x)| x - abs[b / GRUPO_INICIOS]).collect();
        inteiros::escrever(e, &abs, true);
        inteiros::escrever(e, &rel, true);
    } else if usar_ef {
        // Onde começa cada bloco: crescente, então também cabe num Elias-Fano (~9 bits em vez
        // de ~23 por bloco), lido pela posição.
        // Somar a posição do bloco deixa a lista estritamente crescente (bloco sem bits).
        let total = bits.posicao() + inicios.len() as u64 + 1;
        let estritos: Vec<u64> = inicios.iter().enumerate().map(|(b, &x)| x + b as u64).collect();
        elias_fano::escrever_com_obter(e, &estritos, total, elias_fano::AMOSTRA_COLUNA);
    } else {
        inteiros::escrever(e, &inicios, true);
    }
    escrever_bytes(e, &bits.terminar());
}

enum Indice<'a> {
    /// Diretório pelos bits altos do CEP e cabeças em bitpack.
    Diretorio { desl: u32, dir: Inteiros<'a>, cabecas: Inteiros<'a> },
    /// Cabeças num Elias-Fano: o bloco é o predecessor.
    Ef(EliasFano<'a>),
}

enum Inicios<'a> {
    Lista(Inteiros<'a>),
    Ef(EliasFano<'a>),
    DoisNiveis { abs: Inteiros<'a>, rel: Inteiros<'a> },
}

/// Entrada da tabela, num u32: soma das diferenças curtas que cabem nos 12 bits (9 bits),
/// quantas (3), bits usados (4), a tabela seguinte (3) e, para ler um símbolo só, o 1º símbolo
/// (8) e o comprimento dele (4). quantas = 0 se o 1º código for de diferença longa.
/// Uma tabela só por contexto (16 KB): com 8 contextos, cabem todas no cache L1.
#[inline(always)]
fn multi(e: u32) -> (u64, u64, u32, usize) {
    ((e & 0x1ff) as u64, ((e >> 9) & 7) as u64, (e >> 12) & 0xf, ((e >> 16) & 7) as usize)
}

#[inline(always)]
fn primeiro(e: u32) -> (u64, u32) {
    (((e >> 19) & 0xff) as u64, e >> 27)
}

/// Contextos no máximo (3 bits na entrada).
const MAX_CONTEXTOS: usize = 8;

pub struct Lacunas<'a> {
    pub n: u64,
    universo: u64,
    bloco: u64,
    contextos: usize,
    mapa: [u8; 256],
    /// Todas as tabelas numa só, indexada por (tabela << JANELA | próximos JANELA bits): uma
    /// indireção a menos que um vetor de tabelas. Ver `multi` e `primeiro`.
    multis: Box<[u32]>,
    janela: u32,
    /// As tabelas completas (12 bits), para os códigos mais longos que a janela (raros).
    tabelas: Vec<Tabela>,
    indice: Indice<'a>,
    inicios: Inicios<'a>,
    bytes: Regiao<'a>,
}

impl<'a> Lacunas<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let n = reg.u64_cab(pos);
        let universo = reg.u64_cab(pos + 8);
        let bloco = reg.u64_cab(pos + 16);
        let cab = reg.u64_cab(pos + 24);
        let desl = cab as u32;
        let contextos = ((cab >> 32) as u8 as usize).max(1);
        assert!(contextos <= MAX_CONTEXTOS, "lacunas com {contextos} contextos");
        let usar_ef = (cab >> 40) & 1 == 1;
        let dois_niveis = (cab >> 41) & 1 == 1;
        let mut p = pos + 32;
        let mut lens = Vec::new();
        for _ in 0..contextos {
            let len: [u8; 256] = reg.dados[p..p + 256].try_into().unwrap();
            lens.push(len);
            p += 256;
        }
        let mut mapa = [0u8; 256];
        if contextos > 1 {
            mapa.copy_from_slice(&reg.dados[p..p + 256]);
            p += 256;
        }
        let tabelas: Vec<Tabela> = lens.iter().map(Tabela::nova).collect();
        let janela = janela();
        let multis: Box<[u32]> = (0..contextos).flat_map(|c| tabela_multipla(&tabelas, c, &mapa, janela)).collect();
        let (indice, p) = if usar_ef {
            let (ef, p) = EliasFano::abrir(reg, p);
            (Indice::Ef(ef), p)
        } else {
            let (dir, p) = Inteiros::abrir(reg, p);
            let (cabecas, p) = Inteiros::abrir(reg, p);
            (Indice::Diretorio { desl, dir, cabecas }, p)
        };
        let (inicios, p) = if dois_niveis {
            let (abs, p) = Inteiros::abrir(reg, p);
            let (rel, p) = Inteiros::abrir(reg, p);
            (Inicios::DoisNiveis { abs, rel }, p)
        } else if usar_ef {
            let (ef, p) = EliasFano::abrir(reg, p);
            (Inicios::Ef(ef), p)
        } else {
            let (a, p) = Inteiros::abrir(reg, p);
            (Inicios::Lista(a), p)
        };
        let (bytes, fim) = abrir_bytes(reg, p);
        (Self { n, universo, bloco, contextos, mapa, multis, janela, tabelas, indice, inicios, bytes }, fim)
    }

    /// Bit onde começa o bloco `b`.
    #[inline]
    fn inicio(&self, b: u64, r: &mut Rastro) -> u64 {
        match &self.inicios {
            Inicios::Lista(a) => a.get(b, r),
            Inicios::Ef(ef) => ef.obter(b, r) - b,
            Inicios::DoisNiveis { abs, rel } => abs.get(b / GRUPO_INICIOS as u64, r) + rel.get(b, r),
        }
    }

    fn blocos(&self) -> u64 {
        self.n.div_ceil(self.bloco)
    }

    fn cabeca(&self, b: u64, r: &mut Rastro) -> u64 {
        match &self.indice {
            Indice::Diretorio { cabecas, .. } => cabecas.get(b, r),
            Indice::Ef(_) => unreachable!("só usada na leitura completa do formato com diretório"),
        }
    }

    /// Entrada da tabela `ctx` pelos próximos 12 bits de `acc`.
    #[inline(always)]
    fn entrada<T: Copy>(&self, t: &[T], ctx: usize, acc: u64) -> T {
        let i = ctx << self.janela | (acc & ((1 << self.janela) - 1)) as usize;
        debug_assert!(ctx < self.contextos);
        // ctx < contextos e a tabela tem contextos · 2^janela entradas: nunca sai dos limites.
        unsafe { *t.get_unchecked(i) }
    }

    /// Uma diferença, a partir da entrada `e` já lida para os próximos bits.
    #[inline(always)]
    fn diferenca(&self, l: &mut LeitorBits, e: u32, ctx: usize) -> u64 {
        let (mut s, len) = primeiro(e);
        if len == 0 {
            // Código mais longo que a janela: a tabela completa.
            let (s2, len2) = self.tabelas[ctx].ler(l.acc);
            s = s2 as u64;
            l.pular(len2 as u32);
        } else {
            l.pular(len);
        }
        if s < DIRETO {
            s
        } else {
            let extra = (s - DIRETO - 1) as u32;
            l.garantir(extra);
            let resto = l.acc & ((1u64 << extra) - 1);
            l.pular(extra);
            (1u64 << extra) | resto
        }
    }

    /// Todos os valores, em ordem (para carregar a lista inteira na memória).
    pub fn valores(&self) -> Vec<u64> {
        let r = &mut Rastro::desligado();
        let cabecas: Vec<u64> = match &self.indice {
            Indice::Ef(ef) => ef.valores(),
            Indice::Diretorio { .. } => (0..self.blocos()).map(|b| self.cabeca(b, r)).collect(),
        };
        let mut v = Vec::with_capacity(self.n as usize);
        for (b, &cabeca) in cabecas.iter().enumerate() {
            let b = b as u64;
            let mut x = cabeca;
            v.push(x);
            let mut l = LeitorBits::novo(self.bytes.dados, self.inicio(b, r));
            let mut ctx = 0;
            for _ in 1..self.bloco.min(self.n - b * self.bloco) {
                l.garantir(MAX_BITS);
                let e = self.entrada(&self.multis, ctx, l.acc);
                let d = self.diferenca(&mut l, e, ctx);
                ctx = proximo(&self.mapa, d);
                x += d;
                v.push(x);
            }
        }
        v
    }

    /// Posição de `x` na lista, se estiver nela.
    pub fn posicao(&self, x: u64, r: &mut Rastro) -> Option<u64> {
        if x >= self.universo || self.n == 0 {
            return None;
        }
        let (b, mut v) = match &self.indice {
            Indice::Ef(ef) => ef.anterior(x, r)?,
            Indice::Diretorio { desl, dir, cabecas } => {
                let k = x >> desl;
                let (lo, hi) = (dir.get(k, r), dir.get(k + 1, r));
                // 1º bloco do balde com cabeça > x; o bloco de x é o anterior.
                let lo = cabecas.primeiro_maior_em(lo, hi, x, r);
                if lo == 0 {
                    return None;
                }
                (lo - 1, cabecas.get(lo - 1, r))
            }
        };
        let base = b * self.bloco;
        if v == x {
            return Some(base);
        }
        let inicio = self.inicio(b, r);
        let mut l = LeitorBits::novo(self.bytes.dados, inicio);
        let fim = self.bloco.min(self.n - base);
        let mut achou = None;
        let mut j = 1;
        let mut ctx = 0;
        while j < fim {
            // Atalho: várias diferenças de uma vez, se o trecho inteiro ainda fica antes de x.
            l.garantir(MAX_BITS);
            let e = self.entrada(&self.multis, ctx, l.acc);
            let (soma, qtd, usados, seguinte) = multi(e);
            if qtd > 0 && j + qtd <= fim && v + soma < x {
                v += soma;
                j += qtd;
                ctx = seguinte;
                l.pular(usados);
                continue;
            }
            let d = self.diferenca(&mut l, e, ctx);
            ctx = proximo(&self.mapa, d);
            v += d;
            if v >= x {
                if v == x {
                    achou = Some(base + j);
                }
                break;
            }
            j += 1;
        }
        let (de, ate) = ((inicio / 8) as usize, l.posicao().div_ceil(8) as usize);
        r.leu(self.bytes.base + de, ate.max(de + 1) - de);
        achou
    }
}

const MAX_MULTI: u32 = 4;
/// Blocos por grupo nos inícios em dois níveis.
const GRUPO_INICIOS: usize = 16;
/// Inícios em dois níveis (true) ou em Elias-Fano (false). `CEP_INICIOS` = "dois" | "ef".
const INICIOS_DOIS_NIVEIS: bool = true;
/// Bits que indexam a tabela de leitura: 10 deixa cada contexto em 4 KB (as 8 tabelas cabem no
/// L1 junto com o resto da consulta) e ainda pega até 4 lacunas por consulta à tabela.
/// `CEP_JANELA` muda (investigação; só a leitura, o arquivo é o mesmo).
const JANELA: u32 = 10;

fn janela() -> u32 {
    std::env::var("CEP_JANELA").ok().and_then(|v| v.parse().ok()).unwrap_or(JANELA).min(MAX_BITS)
}

/// Tabela múltipla da tabela `c`: cada código lido troca a tabela do seguinte.
fn tabela_multipla(tabs: &[Tabela], c: usize, mapa: &[u8; 256], janela: u32) -> Vec<u32> {
    (0..1u64 << janela)
        .map(|i| {
            let (mut soma, mut qtd, mut usados, mut ctx) = (0u32, 0u32, 0u32, c);
            let (s1, l1) = tabs[c].ler(i);
            // Comprimento 0 = o 1º código não cabe na janela (lido pela tabela completa).
            let (s1, l1) = if l1 as u32 <= janela { (s1, l1) } else { (0, 0) };
            while qtd < MAX_MULTI {
                let (s, l) = tabs[ctx].ler(i >> usados);
                // Só vale se o código inteiro está dentro dos bits conhecidos.
                if l == 0 || usados + l as u32 > janela || s as u64 >= DIRETO || soma + s as u32 > 0x1ff {
                    break;
                }
                soma += s as u32;
                qtd += 1;
                usados += l as u32;
                ctx = proximo(mapa, s as u64);
            }
            soma | qtd << 9 | usados << 12 | (ctx as u32) << 16 | (s1 as u32) << 19 | (l1 as u32) << 27
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn montar(vals: &[u64], bloco: usize, contexto: bool) -> Vec<u8> {
        let mut e = Escritor::default();
        escrever(&mut e, vals, 100_000_000, bloco, contexto);
        e.buf
    }

    #[test]
    fn acha_todos_e_rejeita_ausentes() {
        let mut vals = Vec::new();
        let mut x = 7u64;
        let mut v = 0u64;
        for i in 0..50_000u64 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            // Lacunas pequenas na maioria, algumas enormes (troca de cidade).
            v += match i % 50 {
                0 => 1 + (x >> 40) % 150_000,
                _ => [1, 2, 5, 10, 10, 20][(x >> 33) as usize % 6],
            };
            vals.push(v);
        }
        for (bloco, contexto) in [(1usize, false), (7, false), (64, false), (1, true), (7, true), (64, true)] {
            let buf = montar(&vals, bloco, contexto);
            let (lc, fim) = Lacunas::abrir(Regiao::new(&buf, 0), 0);
            assert_eq!(fim, buf.len());
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(lc.posicao(v, &mut r), Some(i as u64), "bloco {bloco}, valor {v}");
            }
            assert_eq!(lc.valores(), vals);
            let conjunto: std::collections::HashSet<u64> = vals.iter().copied().collect();
            for c in (0..*vals.last().unwrap() + 10).step_by(997) {
                assert_eq!(lc.posicao(c, &mut r).is_some(), conjunto.contains(&c), "cep {c}");
            }
            assert_eq!(lc.posicao(100_000_000, &mut r), None);
        }
    }

    #[test]
    fn listas_pequenas_e_bordas() {
        for vals in [vec![], vec![0], vec![0, 1, 2, 3], vec![99_999_999], vec![5, 6, 64, 65, 4096, 99_999_999]] {
          for contexto in [false, true] {
            let buf = montar(&vals, 4, contexto);
            let (lc, _) = Lacunas::abrir(Regiao::new(&buf, 0), 0);
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(lc.posicao(v, &mut r), Some(i as u64));
            }
            assert_eq!(lc.posicao(7, &mut r).is_some(), vals.contains(&7));
            assert_eq!(lc.valores(), vals);
          }
        }
    }

    #[test]
    fn lacunas_regulares_custam_menos_que_o_elias_fano() {
        let vals: Vec<u64> = (0..200_000u64).map(|i| 1_000_000 + i * 10 + (i % 3)).collect();
        let lc = montar(&vals, 64, false).len();
        assert!(montar(&vals, 64, true).len() < lc);
        let mut e = Escritor::default();
        crate::elias_fano::escrever(&mut e, &vals, 100_000_000);
        assert!(lc * 3 < e.len(), "lacunas {lc} vs Elias-Fano {}", e.len());
    }
}
