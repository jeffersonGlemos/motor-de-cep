//! Elias-Fano: guarda uma lista crescente de n inteiros menores que u em cerca de
//! n·(2 + log2(u/n)) bits e responde "em que posição está x?" sem descompactar.
//!
//! Cada valor se divide em parte baixa (l bits, guardada em array de largura fixa) e parte
//! alta (guardada em unário: o valor de posição i com parte alta h liga o bit h + i).
//! Para achar o começo do balde h, conta-se h zeros no vetor alto (select0), com uma
//! amostra a cada 256 zeros para não varrer o vetor desde o início.

use crate::bits::{Empacotador, Escritor, Regiao};
use crate::inteiros::{self, Inteiros};
use crate::rastro::Rastro;

const AMOSTRA: u64 = 256;
/// Amostra mais densa para as colunas (corridas, esparso): consultadas em toda busca, valem
/// os poucos bytes a mais para o select0 varrer menos palavras.
pub const AMOSTRA_COLUNA: u64 = 32;

pub fn escrever(e: &mut Escritor, valores: &[u64], universo: u64) {
    escrever_com(e, valores, universo, AMOSTRA)
}

/// Como `escrever`, com uma amostra a cada `amostra` zeros (o select0 varre no máximo
/// `amostra` zeros a partir dela).
pub fn escrever_com(e: &mut Escritor, valores: &[u64], universo: u64, amostra: u64) {
    escrever_tudo(e, valores, universo, amostra, 0)
}

/// Uns por amostra do select1, para ler o valor da posição i (`obter`).
pub const AMOSTRA_UNS: u64 = 8;

/// Como `escrever_com`, com amostras também dos bits ligados (`amostra_uns` > 0), para `obter`.
pub fn escrever_com_obter(e: &mut Escritor, valores: &[u64], universo: u64, amostra: u64) {
    escrever_tudo(e, valores, universo, amostra, AMOSTRA_UNS)
}

fn escrever_tudo(e: &mut Escritor, valores: &[u64], universo: u64, amostra: u64, amostra_uns: u64) {
    let n = valores.len() as u64;
    assert!(valores.windows(2).all(|w| w[0] < w[1]), "a lista precisa ser estritamente crescente");
    assert!(valores.last().is_none_or(|&v| v < universo));
    let l = if n == 0 { 1 } else { ((universo / n).max(2) as f64).log2().floor().max(1.0) as u32 };
    let mascara = (1u64 << l) - 1;

    let baixos: Vec<u64> = valores.iter().map(|v| v & mascara).collect();
    let mut altos: Vec<u64> = Vec::new();
    for (i, v) in valores.iter().enumerate() {
        Empacotador::ligar(&mut altos, (v >> l) + i as u64);
    }
    let bits_altos = n + (universo >> l) + 1;
    altos.resize(bits_altos.div_ceil(64) as usize, 0);

    // Posição do zero número k·amostra (e do um número k·amostra_uns).
    let (mut amostras, mut amostras_uns) = (Vec::new(), Vec::new());
    let (mut zeros, mut uns) = (0u64, 0u64);
    for pos in 0..bits_altos {
        let bit = (altos[(pos / 64) as usize] >> (pos % 64)) & 1;
        if bit == 0 {
            if zeros % amostra == 0 {
                amostras.push(pos);
            }
            zeros += 1;
        } else {
            if amostra_uns > 0 && uns % amostra_uns == 0 {
                amostras_uns.push(pos);
            }
            uns += 1;
        }
    }

    e.u64(n);
    e.u64(universo);
    e.u64(l as u64 | amostra << 8 | amostra_uns << 40);
    inteiros::escrever(e, &baixos, true);
    e.u64(bits_altos);
    e.u64(altos.len() as u64);
    for w in &altos {
        e.u64(*w);
    }
    inteiros::escrever(e, &amostras, true);
    if amostra_uns > 0 {
        inteiros::escrever(e, &amostras_uns, true);
    }
}

pub struct EliasFano<'a> {
    reg: Regiao<'a>,
    pub n: u64,
    universo: u64,
    l: u32,
    amostra: u64,
    baixos: Inteiros<'a>,
    inicio_altos: usize,
    palavras_altos: usize,
    amostras: Inteiros<'a>,
    amostra_uns: u64,
    amostras_uns: Option<Inteiros<'a>>,
}

impl<'a> EliasFano<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let n = reg.u64_cab(pos);
        let universo = reg.u64_cab(pos + 8);
        let cab = reg.u64_cab(pos + 16);
        let (l, amostra, amostra_uns) = ((cab & 0xff) as u32, (cab >> 8) & 0xffff_ffff, cab >> 40);
        // Arquivos da versão 4 não traziam a amostra no cabeçalho.
        let amostra = if amostra == 0 { AMOSTRA } else { amostra };
        let (baixos, p) = Inteiros::abrir(reg, pos + 24);
        let palavras_altos = reg.u64_cab(p + 8) as usize;
        let inicio_altos = p + 16;
        let (amostras, mut fim) = Inteiros::abrir(reg, inicio_altos + palavras_altos * 8);
        let amostras_uns = (amostra_uns > 0).then(|| {
            let (a, f) = Inteiros::abrir(reg, fim);
            fim = f;
            a
        });
        (Self { reg, n, universo, l, amostra, baixos, inicio_altos, palavras_altos, amostras, amostra_uns, amostras_uns }, fim)
    }

    /// O valor da posição `i` (exige as amostras de uns: `escrever_com_obter`).
    pub fn obter(&self, i: u64, r: &mut Rastro) -> u64 {
        let amostras = self.amostras_uns.as_ref().expect("Elias-Fano sem amostras de uns");
        let k = i / self.amostra_uns;
        let pos = amostras.get(k, r);
        let mut falta = i - k * self.amostra_uns;
        let mut w = (pos / 64) as usize;
        let mut palavra = self.reg.u64_em(self.inicio_altos + w * 8, r) & (u64::MAX << (pos % 64));
        let p1 = loop {
            let c = palavra.count_ones() as u64;
            if falta < c {
                break w as u64 * 64 + selecionar_na_palavra(palavra, falta as u32) as u64;
            }
            falta -= c;
            w += 1;
            palavra = self.reg.u64_em(self.inicio_altos + w * 8, r);
        };
        ((p1 - i) << self.l) | self.baixos.get(i, r)
    }

    /// Posição (0-indexada) do zero número `j` no vetor alto.
    fn select0(&self, j: u64, r: &mut Rastro) -> u64 {
        let k = j / self.amostra;
        let pos = self.amostras.get(k, r);
        let mut falta = j - k * self.amostra; // zeros a pular a partir de `pos` (que é um zero)
        let mut w = (pos / 64) as usize;
        let mut palavra = !self.reg.u64_em(self.inicio_altos + w * 8, r) & (u64::MAX << (pos % 64));
        loop {
            let c = palavra.count_ones() as u64;
            if falta < c {
                return w as u64 * 64 + selecionar_na_palavra(palavra, falta as u32) as u64;
            }
            falta -= c;
            w += 1;
            debug_assert!(w < self.palavras_altos);
            palavra = !self.reg.u64_em(self.inicio_altos + w * 8, r);
        }
    }

    #[inline]
    fn bit_alto(&self, pos: u64, r: &mut Rastro) -> bool {
        (self.reg.u64_em(self.inicio_altos + (pos / 64) as usize * 8, r) >> (pos % 64)) & 1 == 1
    }

    /// Todos os valores, em ordem.
    pub fn valores(&self) -> Vec<u64> {
        let r = &mut Rastro::desligado();
        let mut v = Vec::with_capacity(self.n as usize);
        let mut i = 0u64;
        for w in 0..self.palavras_altos {
            let mut p = self.reg.u64_em(self.inicio_altos + w * 8, r);
            while p != 0 && i < self.n {
                let pos = w as u64 * 64 + p.trailing_zeros() as u64;
                v.push(((pos - i) << self.l) | self.baixos.get(i, r));
                i += 1;
                p &= p - 1;
            }
        }
        v
    }

    /// Quantos valores da lista são ≤ `x` (o rank). Os baldes anteriores ao de `x` só têm
    /// valores menores; no balde de `x`, conta os de parte baixa ≤ a de `x`.
    pub fn contar_ate(&self, x: u64, r: &mut Rastro) -> u64 {
        if self.n == 0 {
            return 0;
        }
        if x >= self.universo {
            return self.n;
        }
        let h = x >> self.l;
        let baixo = x & ((1u64 << self.l) - 1);
        let mut pos = if h == 0 { 0 } else { self.select0(h - 1, r) + 1 };
        let mut i = pos - h;
        while self.bit_alto(pos, r) && self.baixos.get(i, r) <= baixo {
            pos += 1;
            i += 1;
        }
        i
    }

    /// O maior valor ≤ `x` e a posição dele (o predecessor), se houver.
    pub fn anterior(&self, x: u64, r: &mut Rastro) -> Option<(u64, u64)> {
        if self.n == 0 {
            return None;
        }
        let x = x.min(self.universo - 1);
        let h = x >> self.l;
        let baixo = x & ((1u64 << self.l) - 1);
        let inicio = if h == 0 { 0 } else { self.select0(h - 1, r) + 1 };
        let (mut pos, mut i) = (inicio, inicio - h);
        while self.bit_alto(pos, r) && self.baixos.get(i, r) <= baixo {
            pos += 1;
            i += 1;
        }
        if i == 0 {
            return None;
        }
        if pos > inicio {
            // O predecessor está no balde de x.
            return Some((i - 1, (h << self.l) | self.baixos.get(i - 1, r)));
        }
        // Num balde anterior: o bit ligado mais próximo antes do começo do balde de x.
        let mut w = (pos / 64) as usize;
        let mut palavra = self.reg.u64_em(self.inicio_altos + w * 8, r) & ((1u64 << (pos % 64)) - 1);
        while palavra == 0 {
            w -= 1;
            palavra = self.reg.u64_em(self.inicio_altos + w * 8, r);
        }
        let p1 = w as u64 * 64 + 63 - palavra.leading_zeros() as u64;
        Some((i - 1, ((p1 - (i - 1)) << self.l) | self.baixos.get(i - 1, r)))
    }

    /// Posição de `x` na lista, se estiver nela.
    pub fn posicao(&self, x: u64, r: &mut Rastro) -> Option<u64> {
        if x >= self.universo || self.n == 0 {
            return None;
        }
        let h = x >> self.l;
        let baixo = x & ((1u64 << self.l) - 1);
        let mut pos = if h == 0 { 0 } else { self.select0(h - 1, r) + 1 };
        let mut i = pos - h; // uns antes de `pos` = pos − zeros antes de `pos`
        while self.bit_alto(pos, r) {
            let b = self.baixos.get(i, r);
            if b == baixo {
                return Some(i);
            }
            if b > baixo {
                return None;
            }
            pos += 1;
            i += 1;
        }
        None
    }
}

/// Posição do bit ligado número `r` (0-indexado) dentro da palavra (`r` < bits ligados).
/// Sem laço de até 63 voltas: a contagem acumulada por byte (SWAR) diz em que byte está o bit,
/// e uma tabela de 256 × 8 diz a posição dentro do byte.
#[inline]
fn selecionar_na_palavra(w: u64, r: u32) -> u32 {
    const UNS: u64 = 0x0101_0101_0101_0101;
    let c = w - ((w >> 1) & 0x5555_5555_5555_5555);
    let c = (c & 0x3333_3333_3333_3333) + ((c >> 2) & 0x3333_3333_3333_3333);
    let c = (c + (c >> 4)) & 0x0f0f_0f0f_0f0f_0f0f;
    // Byte i: bits ligados nos bytes 0..=i (no máximo 64, cabe em 7 bits).
    let acum = c.wrapping_mul(UNS);
    // Bit alto de cada byte ligado onde acum ≥ r + 1; os bytes antes do nosso ficam desligados.
    let maiores = ((acum | (UNS << 7)) - (r as u64 + 1) * UNS) & (UNS << 7);
    let byte = 8 - maiores.count_ones();
    let antes = if byte == 0 { 0 } else { ((acum >> (8 * (byte - 1))) & 0xff) as u32 };
    let b = ((w >> (8 * byte)) & 0xff) as usize;
    8 * byte + SELECIONAR_NO_BYTE[b][(r - antes) as usize] as u32
}

/// [byte][k] = posição do k-ésimo bit ligado do byte.
const SELECIONAR_NO_BYTE: [[u8; 8]; 256] = {
    let mut t = [[0u8; 8]; 256];
    let mut b = 0;
    while b < 256 {
        let (mut k, mut i) = (0, 0);
        while i < 8 {
            if (b >> i) & 1 == 1 {
                t[b][k] = i as u8;
                k += 1;
            }
            i += 1;
        }
        b += 1;
    }
    t
};

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn selecionar_na_palavra_confere_com_o_laco() {
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        for i in 0..20_000 {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            let w = match i % 4 { 0 => x, 1 => x & (x >> 3), 2 => !x, _ => x & 0x8000_0000_0000_0001 | 1 << (i % 64) };
            let mut p = w;
            for r in 0..w.count_ones() {
                assert_eq!(selecionar_na_palavra(w, r), p.trailing_zeros(), "w {w:#x} r {r}");
                p &= p - 1;
            }
        }
    }

    fn montar(vals: &[u64], universo: u64) -> Vec<u8> {
        let mut e = Escritor::default();
        escrever(&mut e, vals, universo);
        e.buf
    }

    #[test]
    fn acha_todos_e_rejeita_ausentes() {
        let mut vals = Vec::new();
        let mut x = 7u64;
        for _ in 0..20_000 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            vals.push(x % 100_000_000);
        }
        vals.sort_unstable();
        vals.dedup();
        let buf = montar(&vals, 100_000_000);
        let (ef, fim) = EliasFano::abrir(Regiao::new(&buf, 0), 0);
        assert_eq!(fim, buf.len());
        let mut r = Rastro::desligado();
        for (i, &v) in vals.iter().enumerate() {
            assert_eq!(ef.posicao(v, &mut r), Some(i as u64), "valor {v}");
        }
        let conjunto: std::collections::HashSet<u64> = vals.iter().copied().collect();
        for c in (0..100_000_000u64).step_by(9_973) {
            assert_eq!(ef.posicao(c, &mut r).is_some(), conjunto.contains(&c), "cep {c}");
            let k = vals.partition_point(|&v| v <= c) as u64;
            assert_eq!(ef.contar_ate(c, &mut r), k);
            assert_eq!(ef.anterior(c, &mut r), (k > 0).then(|| (k - 1, vals[k as usize - 1])));
        }
        let mut e = Escritor::default();
        escrever_com_obter(&mut e, &vals, 100_000_000, 32);
        let (ef, fim) = EliasFano::abrir(Regiao::new(&e.buf, 0), 0);
        assert_eq!(fim, e.buf.len());
        for (i, &v) in vals.iter().enumerate() {
            assert_eq!(ef.obter(i as u64, &mut r), v);
            assert_eq!(ef.posicao(v, &mut r), Some(i as u64));
        }
        assert_eq!(ef.posicao(100_000_000, &mut r), None);
    }

    #[test]
    fn selecao_dentro_da_palavra() {
        let mut x = 99u64;
        for _ in 0..20_000 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let w = x & x.rotate_left(17) | (x >> 61);
            let w = if w == 0 { 1 } else { w };
            let pos: Vec<u32> = (0..64).filter(|&b| (w >> b) & 1 == 1).collect();
            for (r, &p) in pos.iter().enumerate() {
                assert_eq!(selecionar_na_palavra(w, r as u32), p, "w {w:#x} r {r}");
            }
        }
        assert_eq!(selecionar_na_palavra(u64::MAX, 63), 63);
        assert_eq!(selecionar_na_palavra(1 << 63, 0), 63);
    }

    #[test]
    fn listas_pequenas_e_bordas() {
        for vals in [vec![], vec![0], vec![0, 1, 2, 3], vec![99_999_999], vec![5, 6, 64, 65, 4096]] {
            let buf = montar(&vals, 100_000_000);
            let (ef, _) = EliasFano::abrir(Regiao::new(&buf, 0), 0);
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(ef.posicao(v, &mut r), Some(i as u64));
            }
            assert_eq!(ef.valores(), vals);
            assert_eq!(ef.posicao(7, &mut r).is_some(), vals.contains(&7));
            for x in [0u64, 4, 5, 6, 7, 63, 64, 65, 66, 4095, 4096, 4097, 99_999_999, 100_000_000] {
                let esperado = vals.iter().filter(|&&v| v <= x).count() as u64;
                assert_eq!(ef.contar_ate(x, &mut r), esperado, "{vals:?} x {x}");
                let ant = vals.iter().enumerate().rev().find(|(_, v)| **v <= x).map(|(i, &v)| (i as u64, v));
                assert_eq!(ef.anterior(x, &mut r), ant, "{vals:?} x {x}");
            }
        }
    }

    #[test]
    fn ocupa_perto_do_limite_teorico() {
        let vals: Vec<u64> = (0..900_000u64).map(|i| i * 111).collect();
        let buf = montar(&vals, 100_000_000);
        let bits_por_valor = buf.len() as f64 * 8.0 / vals.len() as f64;
        assert!(bits_por_valor < 9.5, "{bits_por_valor} bits por valor");
    }
}
