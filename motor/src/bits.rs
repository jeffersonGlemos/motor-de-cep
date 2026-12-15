//! Leitura e escrita de bits: palavras de 64 bits em little-endian, arrays de inteiros
//! de largura fixa (bitpack) e um escritor de seções alinhadas a 8 bytes.

use crate::rastro::Rastro;

/// Bits necessários para representar `v` (no mínimo 1).
pub fn largura(v: u64) -> u32 {
    (64 - v.leading_zeros()).max(1)
}

/// Pede ao processador a linha de cache de `dados[i]` (e a seguinte) sem esperar por ela:
/// só uma dica, não lê nada nem pode falhar (fora dos limites, não faz nada).
#[inline(always)]
pub fn prebuscar(dados: &[u8], i: usize) {
    if i < dados.len() {
        let p = dados.as_ptr().wrapping_add(i);
        #[cfg(target_arch = "aarch64")]
        // SEGURANÇA: prfm é só uma dica de cache; não acessa a memória de forma observável.
        unsafe {
            core::arch::asm!("prfm pldl1keep, [{0}]", "prfm pldl1keep, [{0}, #64]", in(reg) p, options(nostack, preserves_flags, readonly));
        }
        #[cfg(target_arch = "x86_64")]
        // SEGURANÇA: prefetch é só uma dica de cache.
        unsafe {
            core::arch::x86_64::_mm_prefetch(p as *const i8, core::arch::x86_64::_MM_HINT_T0);
            core::arch::x86_64::_mm_prefetch(p.wrapping_add(64) as *const i8, core::arch::x86_64::_MM_HINT_T0);
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _ = p;
    }
}

/// Visão de uma região do arquivo, com o deslocamento absoluto para o rastro.
#[derive(Clone, Copy)]
pub struct Regiao<'a> {
    pub dados: &'a [u8],
    pub base: usize,
}

impl<'a> Regiao<'a> {
    pub fn new(dados: &'a [u8], base: usize) -> Self {
        Self { dados, base }
    }

    pub fn sub(&self, inicio: usize, fim: usize) -> Regiao<'a> {
        Regiao { dados: &self.dados[inicio..fim], base: self.base + inicio }
    }

    #[inline]
    pub fn u64_em(&self, byte: usize, r: &mut Rastro) -> u64 {
        r.leu(self.base + byte, 8);
        u64::from_le_bytes(self.dados[byte..byte + 8].try_into().unwrap())
    }

    #[inline]
    pub fn u32_em(&self, byte: usize, r: &mut Rastro) -> u32 {
        r.leu(self.base + byte, 4);
        u32::from_le_bytes(self.dados[byte..byte + 4].try_into().unwrap())
    }

    #[inline]
    pub fn bytes(&self, inicio: usize, tamanho: usize, r: &mut Rastro) -> &'a [u8] {
        r.leu(self.base + inicio, tamanho);
        &self.dados[inicio..inicio + tamanho]
    }

    /// Lê o cabeçalho u64 sem registrar no rastro (metadado lido uma vez na abertura).
    pub fn u64_cab(&self, byte: usize) -> u64 {
        u64::from_le_bytes(self.dados[byte..byte + 8].try_into().unwrap())
    }
}

/// Escreve valores u64 e bytes; alinha seções em 8 bytes.
#[derive(Default)]
pub struct Escritor {
    pub buf: Vec<u8>,
}

impl Escritor {
    pub fn u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }
    pub fn bytes(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }
    pub fn alinhar(&mut self) {
        while self.buf.len() % 8 != 0 {
            self.buf.push(0);
        }
    }
    pub fn len(&self) -> usize {
        self.buf.len()
    }
}

/// Acumula valores de `largura` bits em palavras de 64 bits.
pub struct Empacotador {
    pub palavras: Vec<u64>,
    pub bits: u64,
}

impl Empacotador {
    pub fn new() -> Self {
        Self { palavras: Vec::new(), bits: 0 }
    }

    pub fn push(&mut self, v: u64, largura: u32) {
        debug_assert!(largura == 64 || v < (1u64 << largura));
        let off = (self.bits % 64) as u32;
        if off == 0 {
            self.palavras.push(0);
        }
        let n = self.palavras.len();
        self.palavras[n - 1] |= v << off;
        if off + largura > 64 {
            self.palavras.push(v >> (64 - off));
        }
        self.bits += largura as u64;
    }

    /// Liga o bit `pos` (usado pelo vetor alto do Elias-Fano).
    pub fn ligar(palavras: &mut Vec<u64>, pos: u64) {
        let w = (pos / 64) as usize;
        if palavras.len() <= w {
            palavras.resize(w + 1, 0);
        }
        palavras[w] |= 1u64 << (pos % 64);
    }
}

/// Lê o valor `i` de um array empacotado que começa em `byte_inicio` da região.
/// Até 56 bits: uma só leitura de 8 bytes a partir do byte onde o valor começa (sem desvio
/// condicional; o array termina com uma palavra de folga, então os 8 bytes sempre existem).
#[inline(always)]
pub fn ler_empacotado(reg: &Regiao, byte_inicio: usize, i: u64, largura: u32, r: &mut Rastro) -> u64 {
    let bit = i * largura as u64;
    if largura <= 56 {
        let b = byte_inicio + (bit / 8) as usize;
        r.leu(reg.base + b, 8);
        let w = u64::from_le_bytes(reg.dados[b..b + 8].try_into().unwrap());
        return (w >> (bit % 8)) & ((1u64 << largura) - 1);
    }
    let w = (bit / 64) as usize;
    let off = (bit % 64) as u32;
    let mut v = reg.u64_em(byte_inicio + w * 8, r) >> off;
    if off + largura > 64 {
        v |= reg.u64_em(byte_inicio + (w + 1) * 8, r) << (64 - off);
    }
    if largura == 64 { v } else { v & ((1u64 << largura) - 1) }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn empacota_e_le_qualquer_largura() {
        for largura in [1u32, 3, 7, 13, 31, 33, 63, 64] {
            let max = if largura == 64 { u64::MAX } else { (1u64 << largura) - 1 };
            let vals: Vec<u64> = (0..500u64).map(|i| (i.wrapping_mul(0x9E3779B97F4A7C15)) & max).collect();
            let mut e = Empacotador::new();
            for &v in &vals {
                e.push(v, largura);
            }
            let mut bytes = Vec::new();
            for p in &e.palavras {
                bytes.extend_from_slice(&p.to_le_bytes());
            }
            bytes.extend_from_slice(&[0; 8]);
            let reg = Regiao::new(&bytes, 0);
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(ler_empacotado(&reg, 0, i as u64, largura, &mut r), v, "largura {largura}, i {i}");
            }
        }
    }
}
