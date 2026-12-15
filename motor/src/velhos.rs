//! Ids repetidos da coluna em ordem de ocorrência, com tamanho variável.
//!
//! Na coluna em ordem de ocorrência, a linha que repete um texto já visto guarda o id dele.
//! Esse id tem dois jeitos de ser pequeno: ou o texto é popular e apareceu cedo (id baixo:
//! "Rua São José" surge logo nos primeiros CEPs), ou apareceu há pouco (a distância
//! d = próximo id novo − id é pequena: a mesma rua alguns CEPs antes). Cada id vai pelo jeito
//! mais curto: um código de Huffman diz qual jeito e quantos bits tem o número, e vêm os bits
//! dele sem o 1 de cima. Em vez dos ~20 bits fixos do bitpack, a média fica em ~16 nas ruas
//! e em ~8 nos complementos.
//!
//! Acesso aleatório: os ids vão em grupos de `GRUPO`; um array diz onde começa cada grupo
//! (relativo ao início do seu supergrupo de `SUPER` grupos, que fica num 2º array). Ler o id j
//! é pular os códigos do grupo até ele.

use crate::bits::{largura, Escritor, Regiao};
use crate::huffman::{self, Bits, LeitorBits, Tabela, MAX_BITS};
use crate::inteiros::{self, abrir_bytes, escrever_bytes, Inteiros};
use crate::rastro::Rastro;

/// Ids por grupo nas colunas grandes (ruas); nas pequenas (valores das corridas, do esparso),
/// grupos curtos: pular menos códigos por consulta custa pouco espaço ali.
/// `CEP_GRUPO_VELHOS` muda (investigação).
pub const GRUPO: usize = 16;
const GRUPO_CURTO: usize = 4;
const GRANDE: usize = 400_000;
/// Bits da tabela rápida de leitura (2 KB); códigos mais longos vão pela tabela completa.
const RAPIDA: u32 = 10;
/// Grupos por supergrupo.
const SUPER: usize = 8;
/// Símbolos: 0..32 = distância com b bits; 32..64 = id com b bits.
const ID: u8 = 32;

fn grupo(n: usize) -> usize {
    let padrao = if n > GRANDE { GRUPO } else { GRUPO_CURTO };
    std::env::var("CEP_GRUPO_VELHOS").ok().and_then(|v| v.parse().ok()).unwrap_or(padrao)
}

/// (símbolo, bits extras, valor dos extras) de um id repetido, sabendo o próximo id novo.
fn codigo(id: u64, prox: u64) -> (u8, u32, u64) {
    debug_assert!(id < prox);
    let d = prox - id;
    // Bits de cada jeito (o id 0 tem 0 bits; d ≥ 1 sempre).
    let (bd, bid) = (largura(d), if id == 0 { 0 } else { largura(id) });
    let (base, v, b) = if bd < bid { (0u8, d, bd) } else { (ID, id, bid) };
    let extra = b.saturating_sub(1);
    (base + b as u8, extra, v & ((1u64 << extra) - 1))
}

/// Entrada da tabela rápida (ver `Velhos::tab`).
fn entrada(s: u8, l: u8) -> u16 {
    l as u16 | ((s % ID) as u16) << 4 | ((s < ID) as u16) << 9
}

/// `velhos`: (id, próximo id novo naquela linha) de cada linha que repete um texto.
pub fn escrever(e: &mut Escritor, velhos: &[(u64, u64)]) {
    let g = grupo(velhos.len());
    let mut freq = [0u64; 256];
    for &(id, prox) in velhos {
        freq[codigo(id, prox).0 as usize] += 1;
    }
    let len = huffman::comprimentos(&freq);
    let cod = huffman::codigos(&len);
    let mut bits = Bits::default();
    let (mut supers, mut rels) = (Vec::new(), Vec::new());
    for (j, &(id, prox)) in velhos.iter().enumerate() {
        if j % g == 0 {
            if (j / g) % SUPER == 0 {
                supers.push(bits.posicao());
            }
            rels.push(bits.posicao() - supers.last().unwrap());
        }
        let (s, extra, v) = codigo(id, prox);
        let (c, l) = cod[s as usize];
        bits.push(c, l);
        if extra > 0 {
            // Extras de até 26 bits: em duas partes para caber no push de 32.
            bits.push((v & 0xffff) as u32, extra.min(16) as u8);
            if extra > 16 {
                bits.push((v >> 16) as u32, (extra - 16) as u8);
            }
        }
    }
    e.u64(velhos.len() as u64);
    e.u64(g as u64);
    e.bytes(&len);
    inteiros::escrever(e, &supers, true);
    inteiros::escrever(e, &rels, true);
    escrever_bytes(e, &bits.terminar());
}

pub struct Velhos<'a> {
    pub n: u64,
    grupo: u64,
    /// Pelos próximos RAPIDA bits: comprimento do código (4 bits, 0 = mais longo que RAPIDA),
    /// bits do número (5) e se é distância (1).
    tab: Box<[u16]>,
    completa: Tabela,
    supers: Inteiros<'a>,
    rels: Inteiros<'a>,
    bytes: Regiao<'a>,
}

impl<'a> Velhos<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let n = reg.u64_cab(pos);
        let grupo = reg.u64_cab(pos + 8);
        let len: [u8; 256] = reg.dados[pos + 16..pos + 16 + 256].try_into().unwrap();
        let completa = Tabela::nova(&len);
        let tab = (0..1u64 << RAPIDA)
            .map(|i| {
                let (s, l) = completa.ler(i);
                if l as u32 > RAPIDA { 0 } else { entrada(s, l) }
            })
            .collect();
        let (supers, p) = Inteiros::abrir(reg, pos + 16 + 256);
        let (rels, p) = Inteiros::abrir(reg, p);
        let (bytes, fim) = abrir_bytes(reg, p);
        (Self { n, grupo, tab, completa, supers, rels, bytes }, fim)
    }

    /// O id repetido número `j`, sabendo o próximo id novo naquela linha.
    pub fn get(&self, j: u64, prox: u64, r: &mut Rastro) -> u64 {
        let g = j / self.grupo;
        let inicio = self.supers.get(g / SUPER as u64, r) + self.rels.get(g, r);
        let mut l = LeitorBits::novo(self.bytes.dados, inicio);
        for _ in 0..j % self.grupo {
            l.garantir(MAX_BITS + 26);
            let (len, b, _) = self.ler(l.acc);
            l.pular(len + b.saturating_sub(1));
        }
        l.garantir(MAX_BITS + 26);
        let (len, b, distancia) = self.ler(l.acc);
        l.pular(len);
        let v = if b == 0 {
            0
        } else {
            let extra = b - 1;
            let resto = l.acc & ((1u64 << extra) - 1);
            l.pular(extra);
            (1u64 << extra) | resto
        };
        let (de, ate) = ((inicio / 8) as usize, l.posicao().div_ceil(8) as usize);
        r.leu(self.bytes.base + de, ate.max(de + 1) - de);
        if distancia { prox - v } else { v }
    }

    /// (comprimento do código, bits do número, é distância) pelos próximos bits.
    #[inline(always)]
    fn ler(&self, acc: u64) -> (u32, u32, bool) {
        let mut e = self.tab[(acc & ((1 << RAPIDA) - 1)) as usize];
        if e == 0 {
            let (s, l) = self.completa.ler(acc);
            e = entrada(s, l);
        }
        ((e & 0xf) as u32, ((e >> 4) & 0x1f) as u32, e >> 9 == 1)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta() {
        let mut velhos = Vec::new();
        let mut x = 12345u64;
        let mut prox = 1u64;
        for i in 0..20_000u64 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            prox += (x >> 60) % 3;
            let id = match i % 4 {
                0 => prox - 1 - (x >> 40) % prox.min(5),
                1 => (x >> 33) % prox,
                2 => 0,
                _ => (x >> 20) % prox.min(300),
            };
            velhos.push((id, prox));
        }
        let mut e = Escritor::default();
        escrever(&mut e, &velhos);
        let (v, fim) = Velhos::abrir(Regiao::new(&e.buf, 0), 0);
        assert_eq!(fim, e.buf.len());
        let mut r = Rastro::desligado();
        for (j, &(id, prox)) in velhos.iter().enumerate() {
            assert_eq!(v.get(j as u64, prox, &mut r), id, "j {j}");
        }
    }
}
