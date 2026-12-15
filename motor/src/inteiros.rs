//! Array de inteiros de largura fixa. Sem compactação a largura é 32 bits (o `u32` ingênuo);
//! com bitpack, cada valor usa só os bits do maior valor.

use crate::bits::{largura, ler_empacotado, Empacotador, Escritor, Regiao};
use crate::rastro::Rastro;

pub fn escrever(e: &mut Escritor, valores: &[u64], compactar: bool) {
    let max = valores.iter().copied().max().unwrap_or(0);
    let larg = if compactar { largura(max) } else { 32 };
    assert!(larg <= 32 || compactar, "valor não cabe em u32");
    let mut p = Empacotador::new();
    for &v in valores {
        p.push(v, larg);
    }
    e.u64(valores.len() as u64);
    e.u64(larg as u64);
    e.u64(p.palavras.len() as u64);
    for w in p.palavras {
        e.u64(w);
    }
    e.u64(0); // palavra de folga: a leitura de um valor pode espiar a palavra seguinte
}

#[derive(Clone, Copy)]
pub struct Inteiros<'a> {
    reg: Regiao<'a>,
    inicio: usize,
    pub n: u64,
    pub largura: u32,
}

impl<'a> Inteiros<'a> {
    /// Lê o array que começa em `pos`; devolve a visão e a posição seguinte.
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let n = reg.u64_cab(pos);
        let larg = reg.u64_cab(pos + 8) as u32;
        let palavras = reg.u64_cab(pos + 16) as usize;
        let inicio = pos + 24;
        (Self { reg, inicio, n, largura: larg }, inicio + (palavras + 1) * 8)
    }

    #[inline]
    pub fn get(&self, i: u64, r: &mut Rastro) -> u64 {
        debug_assert!(i < self.n);
        ler_empacotado(&self.reg, self.inicio, i, self.largura, r)
    }

    /// Primeira posição com valor > `alvo` (o array precisa estar em ordem crescente).
    pub fn primeiro_maior(&self, alvo: u64, r: &mut Rastro) -> u64 {
        self.primeiro_maior_em(0, self.n, alvo, r)
    }

    /// Primeira posição em `lo..hi` com valor > `alvo` (`hi` se nenhuma). Busca binária sem
    /// desvio: a metade escolhida vira uma soma condicional (csel), não um salto que o processador
    /// erra metade das vezes.
    #[inline]
    pub fn primeiro_maior_em(&self, lo: u64, hi: u64, alvo: u64, r: &mut Rastro) -> u64 {
        let (mut base, mut tam) = (lo, hi - lo);
        if tam == 0 {
            return lo;
        }
        while tam > 1 {
            let metade = tam / 2;
            base += metade * (self.get(base + metade - 1, r) <= alvo) as u64;
            tam -= metade;
        }
        base + (self.get(base, r) <= alvo) as u64
    }
}

/// Sequência crescente (deslocamentos de início de bloco ou de palavra) em dois níveis: a cada
/// `bloco` valores um absoluto, e para cada valor só a distância até o absoluto do seu bloco.
/// As distâncias dentro de um bloco são pequenas (centenas de bits), então cabem em ~10 bits em
/// vez dos ~23 do valor inteiro; a leitura continua sendo dois acessos diretos.
/// Sem `compactar` (etapas de comparação), vira um array simples (bloco 0).
pub fn escrever_crescentes(e: &mut Escritor, valores: &[u64], compactar: bool) {
    debug_assert!(valores.windows(2).all(|w| w[0] <= w[1]));
    if !compactar {
        e.u64(0);
        return escrever(e, valores, false);
    }
    // Escolhe o bloco que deixa o total menor.
    let mut melhor: Option<Escritor> = None;
    for bloco in [1usize, 4, 8, 16, 32, 64, 128] {
        let mut a = Escritor::default();
        a.u64(bloco as u64);
        if bloco == 1 {
            escrever(&mut a, valores, true);
        } else {
            let abs: Vec<u64> = valores.iter().step_by(bloco).copied().collect();
            let rel: Vec<u64> = valores.iter().enumerate().map(|(i, &v)| v - abs[i / bloco]).collect();
            escrever(&mut a, &abs, true);
            escrever(&mut a, &rel, true);
        }
        if melhor.as_ref().is_none_or(|m| a.len() < m.len()) {
            melhor = Some(a);
        }
    }
    e.bytes(&melhor.unwrap().buf);
}

/// Leitura de `escrever_crescentes`.
#[derive(Clone, Copy)]
pub struct Crescentes<'a> {
    /// 0 ou 1: só `abs`, um valor por posição.
    bloco: u64,
    abs: Inteiros<'a>,
    rel: Option<Inteiros<'a>>,
    pub n: u64,
}

impl<'a> Crescentes<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let bloco = reg.u64_cab(pos);
        let (abs, p) = Inteiros::abrir(reg, pos + 8);
        if bloco <= 1 {
            return (Self { bloco, abs, rel: None, n: abs.n }, p);
        }
        let (rel, p) = Inteiros::abrir(reg, p);
        (Self { bloco, abs, rel: Some(rel), n: rel.n }, p)
    }

    #[inline]
    pub fn get(&self, i: u64, r: &mut Rastro) -> u64 {
        match &self.rel {
            None => self.abs.get(i, r),
            Some(rel) => self.abs.get(i / self.bloco, r) + rel.get(i, r),
        }
    }
}

/// Blob de bytes: [tamanho u64][bytes][alinhamento].
pub fn escrever_bytes(e: &mut Escritor, b: &[u8]) {
    e.u64(b.len() as u64);
    e.bytes(b);
    e.alinhar();
}

pub fn abrir_bytes<'a>(reg: Regiao<'a>, pos: usize) -> (Regiao<'a>, usize) {
    let n = reg.u64_cab(pos) as usize;
    let inicio = pos + 8;
    (reg.sub(inicio, inicio + n), (inicio + n).div_ceil(8) * 8)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta_com_e_sem_compactacao() {
        let vals: Vec<u64> = (0..1000).map(|i| (i * 37) % 5000).collect();
        for compactar in [false, true] {
            let mut e = Escritor::default();
            escrever(&mut e, &vals, compactar);
            let reg = Regiao::new(&e.buf, 0);
            let (a, fim) = Inteiros::abrir(reg, 0);
            assert_eq!(fim, e.buf.len());
            assert_eq!(a.largura, if compactar { 13 } else { 32 });
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(a.get(i as u64, &mut r), v);
            }
        }
    }

    #[test]
    fn crescentes_ida_e_volta() {
        let vals: Vec<u64> = (0..5000u64).scan(0u64, |acc, i| { *acc += (i * 7919) % 40; Some(*acc) }).collect();
        for compactar in [false, true] {
            let mut e = Escritor::default();
            escrever_crescentes(&mut e, &vals, compactar);
            let (c, fim) = Crescentes::abrir(Regiao::new(&e.buf, 0), 0);
            assert_eq!(fim, e.buf.len());
            assert_eq!(c.n, vals.len() as u64);
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(c.get(i as u64, &mut r), v);
            }
        }
    }

    #[test]
    fn busca_binaria() {
        let vals = [2u64, 5, 5, 9, 20];
        let mut e = Escritor::default();
        escrever(&mut e, &vals, true);
        let (a, _) = Inteiros::abrir(Regiao::new(&e.buf, 0), 0);
        let mut r = Rastro::desligado();
        assert_eq!(a.primeiro_maior(1, &mut r), 0);
        assert_eq!(a.primeiro_maior(5, &mut r), 3);
        assert_eq!(a.primeiro_maior(20, &mut r), 5);
    }
}
