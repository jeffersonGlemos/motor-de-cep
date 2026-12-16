// Investigação: variantes do modo em memória, medidas lado a lado no mesmo processo.
// Uso: cargo run --release --example memoria -- base.cep ceps.tsv
mod v0;

use cep_motor::arquivo::{Exportado, UNIVERSO};
use cep_motor::{Motor, Saida, Tipo};
use std::time::Instant;

// ---------------------------------------------------------------- textos

struct Textos {
    bytes: Vec<u8>,
}
impl Textos {
    /// `ordem`: em que ordem os textos entram na arena (para agrupar os mais usados).
    fn novo(textos: &[String], ordem: &[usize]) -> (Self, Vec<u32>) {
        let mut bytes = Vec::new();
        let mut pos = vec![0u32; textos.len()];
        for &i in ordem {
            let t = &textos[i];
            pos[i] = bytes.len() as u32;
            bytes.push(t.len() as u8);
            bytes.extend_from_slice(t.as_bytes());
        }
        bytes.extend_from_slice(&[0; 64]);
        (Self { bytes }, pos)
    }
    #[inline(always)]
    fn get(&self, p: u32) -> &str {
        let p = p as usize;
        unsafe {
            let n = *self.bytes.get_unchecked(p) as usize;
            std::str::from_utf8_unchecked(self.bytes.get_unchecked(p + 1..p + 1 + n))
        }
    }
    #[inline(always)]
    fn pre(&self, p: u32) {
        prefetch(unsafe { self.bytes.as_ptr().add(p as usize) });
    }
}

#[inline(always)]
fn prefetch<T>(p: *const T) {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p, options(nostack, readonly, preserves_flags));
    }
}

fn ordem_freq(ids: &[u32], n: usize, freq: bool) -> Vec<usize> {
    let mut o: Vec<usize> = (0..n).collect();
    if freq {
        let mut uso = vec![0u32; n];
        for &i in ids {
            uso[i as usize] += 1;
        }
        o.sort_by_key(|&i| std::cmp::Reverse(uso[i]));
    }
    o
}

// ---------------------------------------------------------------- índices

trait Indice {
    fn linha(&self, cep: u32) -> Option<usize>;
    fn pre(&self, cep: u32);
    /// Segundo nível: lê o que `pre` trouxe e pré-busca o próximo degrau.
    fn pre1(&self, cep: u32);
    fn mem(&self) -> usize;
}

/// Baldes de 256 + bytes baixos num vetor à parte, contados com NEON.
struct Baldes {
    inicio: Vec<u32>,
    baixos: Vec<u8>,
}
impl Baldes {
    fn novo(ceps: &[u32]) -> Self {
        let baldes = (UNIVERSO >> 8) as usize + 1;
        let mut inicio = Vec::with_capacity(baldes + 1);
        let mut i = 0;
        for b in 0..=baldes as u64 {
            while i < ceps.len() && ((ceps[i] as u64) >> 8) < b {
                i += 1;
            }
            inicio.push(i as u32);
        }
        let mut baixos: Vec<u8> = ceps.iter().map(|&c| c as u8).collect();
        baixos.extend_from_slice(&[0; 32]);
        Self { inicio, baixos }
    }
}

#[inline(always)]
fn contar_menores(p: *const u8, n: usize, alvo: u8) -> usize {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        use std::arch::aarch64::*;
        let v = vdupq_n_u8(alvo);
        let iota = vld1q_u8([0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15].as_ptr());
        let mut acc = vdupq_n_u8(0);
        let mut j = 0;
        while j < n {
            let x = vld1q_u8(p.add(j));
            let ok = vcltq_u8(iota, vdupq_n_u8((n - j).min(16) as u8));
            acc = vsubq_u8(acc, vandq_u8(vcltq_u8(x, v), ok));
            j += 16;
        }
        vaddlvq_u8(acc) as usize
    }
    #[cfg(not(target_arch = "aarch64"))]
    unsafe {
        (0..n).filter(|&j| *p.add(j) < alvo).count()
    }
}

impl Indice for Baldes {
    #[inline(always)]
    fn linha(&self, cep: u32) -> Option<usize> {
        if cep as u64 >= UNIVERSO {
            return None;
        }
        let b = (cep >> 8) as usize;
        let (a, z) = unsafe { (*self.inicio.get_unchecked(b) as usize, *self.inicio.get_unchecked(b + 1) as usize) };
        let alvo = cep as u8;
        let k = a + contar_menores(unsafe { self.baixos.as_ptr().add(a) }, z - a, alvo);
        (k < z && unsafe { *self.baixos.get_unchecked(k) } == alvo).then_some(k)
    }
    #[inline(always)]
    fn pre(&self, cep: u32) {
        prefetch(unsafe { self.inicio.as_ptr().add((cep.min(UNIVERSO as u32 - 1) >> 8) as usize) });
    }
    #[inline(always)]
    fn pre1(&self, cep: u32) {
        let b = (cep.min(UNIVERSO as u32 - 1) >> 8) as usize;
        prefetch(unsafe { self.baixos.as_ptr().add(*self.inicio.get_unchecked(b) as usize) });
    }
    fn mem(&self) -> usize {
        self.inicio.len() * 4 + self.baixos.len()
    }
}

/// Mapa de bits por balde ocupado: idx[cep>>8] → bloco {base, contagens acumuladas, 256 bits}.
#[derive(Clone, Copy, Default)]
#[repr(C, align(8))]
struct Bloco {
    base: u32,
    acum: [u8; 4],
    bits: [u64; 4],
}
struct Bitmap {
    idx: Vec<u16>,
    blocos: Vec<Bloco>,
}
impl Bitmap {
    fn novo(ceps: &[u32]) -> Self {
        let baldes = (UNIVERSO >> 8) as usize + 1;
        let mut idx = vec![0u16; baldes];
        let mut blocos = vec![Bloco::default()];
        for (i, &c) in ceps.iter().enumerate() {
            let b = (c >> 8) as usize;
            if idx[b] == 0 {
                idx[b] = u16::try_from(blocos.len()).expect("baldes ocupados não cabem em 16 bits");
                blocos.push(Bloco { base: i as u32, ..Default::default() });
            }
            let k = &mut blocos[idx[b] as usize];
            let lo = c & 255;
            k.bits[(lo >> 6) as usize] |= 1 << (lo & 63);
        }
        for k in &mut blocos {
            let mut s = 0u32;
            for w in 0..4 {
                k.acum[w] = s as u8;
                s += k.bits[w].count_ones();
            }
        }
        Self { idx, blocos }
    }
}
impl Indice for Bitmap {
    #[inline(always)]
    fn linha(&self, cep: u32) -> Option<usize> {
        if cep as u64 >= UNIVERSO {
            return None;
        }
        let k = unsafe { self.blocos.get_unchecked(*self.idx.get_unchecked((cep >> 8) as usize) as usize) };
        let w = ((cep >> 6) & 3) as usize;
        let bit = cep & 63;
        let palavra = k.bits[w];
        ((palavra >> bit) & 1 == 1).then(|| {
            k.base as usize + k.acum[w] as usize + (palavra & ((1u64 << bit) - 1)).count_ones() as usize
        })
    }
    #[inline(always)]
    fn pre(&self, cep: u32) {
        prefetch(unsafe { self.idx.as_ptr().add((cep.min(UNIVERSO as u32 - 1) >> 8) as usize) });
    }
    #[inline(always)]
    fn pre1(&self, cep: u32) {
        let b = (cep.min(UNIVERSO as u32 - 1) >> 8) as usize;
        prefetch(unsafe { self.blocos.as_ptr().add(*self.idx.get_unchecked(b) as usize) });
    }
    fn mem(&self) -> usize {
        self.idx.len() * 2 + self.blocos.len() * std::mem::size_of::<Bloco>()
    }
}

// ---------------------------------------------------------------- cargas (o que cada linha guarda)

/// Posições já resolvidas: (logradouro, complemento, bairro, município).
type Pos = (u32, u32, u32, u16);

trait Carga {
    fn get(&self, i: usize) -> Pos;
    fn pre(&self, i: usize);
    fn mem(&self) -> usize;
}

/// 16 bytes por linha (o layout atual, sem o byte baixo).
#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct L16 {
    municipio: u16,
    logradouro: u32,
    complemento: u32,
    bairro: u32,
}
struct C16(Vec<L16>);
impl Carga for C16 {
    #[inline(always)]
    fn get(&self, i: usize) -> Pos {
        let l = unsafe { *self.0.get_unchecked(i) };
        (l.logradouro, l.complemento, l.bairro, l.municipio)
    }
    #[inline(always)]
    fn pre(&self, i: usize) {
        prefetch(unsafe { self.0.as_ptr().add(i) });
    }
    fn mem(&self) -> usize {
        self.0.len() * 16
    }
}

fn bits(n: usize) -> u32 {
    usize::BITS - n.leading_zeros()
}

/// 8 bytes por linha: posição do logradouro | posição do complemento | par (bairro, município).
struct C8 {
    linhas: Vec<u64>,
    wl: u32,
    wc: u32,
    pares: Vec<(u32, u16)>,
}
impl Carga for C8 {
    #[inline(always)]
    fn get(&self, i: usize) -> Pos {
        let v = unsafe { *self.linhas.get_unchecked(i) };
        let l = (v & ((1 << self.wl) - 1)) as u32;
        let c = ((v >> self.wl) & ((1 << self.wc) - 1)) as u32;
        let (b, m) = unsafe { *self.pares.get_unchecked((v >> (self.wl + self.wc)) as usize) };
        (l, c, b, m)
    }
    #[inline(always)]
    fn pre(&self, i: usize) {
        prefetch(unsafe { self.linhas.as_ptr().add(i) });
    }
    fn mem(&self) -> usize {
        self.linhas.len() * 8 + self.pares.len() * 8
    }
}

/// 6 bytes por linha: posição do logradouro | trio (complemento, bairro, município).
struct C6 {
    bytes: Vec<u8>,
    wl: u32,
    trios: Vec<u64>,
    wc: u32,
    wb: u32,
}
impl Carga for C6 {
    #[inline(always)]
    fn get(&self, i: usize) -> Pos {
        let v = unsafe { (self.bytes.as_ptr().add(i * 6) as *const u64).read_unaligned() } & ((1 << 48) - 1);
        let l = (v & ((1 << self.wl) - 1)) as u32;
        let t = unsafe { *self.trios.get_unchecked((v >> self.wl) as usize) };
        let c = (t & ((1 << self.wc) - 1)) as u32;
        let b = ((t >> self.wc) & ((1 << self.wb) - 1)) as u32;
        (l, c, b, (t >> (self.wc + self.wb)) as u16)
    }
    #[inline(always)]
    fn pre(&self, i: usize) {
        prefetch(unsafe { self.bytes.as_ptr().add(i * 6) });
    }
    fn mem(&self) -> usize {
        self.bytes.len() + self.trios.len() * 8
    }
}

// ---------------------------------------------------------------- consulta genérica

struct Q<I, C> {
    ind: I,
    carga: C,
    logradouro: Textos,
    complemento: Textos,
    bairro: Textos,
    cidade_uf: Vec<(u32, u32)>,
    municipios: Textos,
    faixas: Vec<(u32, u32, u16)>,
}

struct Base {
    logradouro: Textos,
    complemento: Textos,
    bairro: Textos,
    pl: Vec<u32>,
    pc: Vec<u32>,
    pb: Vec<u32>,
    cidade_uf: Vec<(u32, u32)>,
    municipios: Textos,
    faixas: Vec<(u32, u32, u16)>,
}
fn base(x: &Exportado, freq: bool) -> Base {
    let (logradouro, pl) = Textos::novo(&x.logradouro.1, &ordem_freq(&x.logradouro.0, x.logradouro.1.len(), freq));
    let (complemento, pc) = Textos::novo(&x.complemento.1, &ordem_freq(&x.complemento.0, x.complemento.1.len(), freq));
    let (bairro, pb) = Textos::novo(&x.bairro.1, &ordem_freq(&x.bairro.0, x.bairro.1.len(), freq));
    let partes: Vec<String> = x
        .municipios
        .iter()
        .flat_map(|m| {
            let (c, u) = m.rsplit_once('/').unwrap_or((m.as_str(), ""));
            [c.to_string(), u.to_string()]
        })
        .collect();
    let (municipios, pm) = Textos::novo(&partes, &(0..partes.len()).collect::<Vec<_>>());
    Base {
        logradouro,
        complemento,
        bairro,
        pl,
        pc,
        pb,
        cidade_uf: pm.chunks(2).map(|c| (c[0], c[1])).collect(),
        municipios,
        faixas: x.faixas.iter().map(|&(a, b, m)| (a, b, m as u16)).collect(),
    }
}
fn montar<I, C>(b: Base, ind: I, carga: C) -> Q<I, C> {
    Q {
        ind,
        carga,
        logradouro: b.logradouro,
        complemento: b.complemento,
        bairro: b.bairro,
        cidade_uf: b.cidade_uf,
        municipios: b.municipios,
        faixas: b.faixas,
    }
}

fn c16(x: &Exportado, b: &Base) -> C16 {
    C16((0..x.ceps.len())
        .map(|i| L16 {
            municipio: x.municipio[i] as u16,
            logradouro: b.pl[x.logradouro.0[i] as usize],
            complemento: b.pc[x.complemento.0[i] as usize],
            bairro: b.pb[x.bairro.0[i] as usize],
        })
        .collect())
}
fn c8(x: &Exportado, b: &Base) -> C8 {
    let mut ids = std::collections::HashMap::new();
    let mut pares = Vec::new();
    let wl = bits(b.logradouro.bytes.len());
    let wc = bits(b.complemento.bytes.len());
    let mut linhas = Vec::with_capacity(x.ceps.len());
    for i in 0..x.ceps.len() {
        let par = (b.pb[x.bairro.0[i] as usize], x.municipio[i] as u16);
        let id = *ids.entry(par).or_insert_with(|| {
            pares.push(par);
            pares.len() - 1
        }) as u64;
        linhas.push(b.pl[x.logradouro.0[i] as usize] as u64 | (b.pc[x.complemento.0[i] as usize] as u64) << wl | id << (wl + wc));
    }
    assert!(wl + wc + bits(pares.len()) <= 64);
    C8 { linhas, wl, wc, pares }
}
fn c6(x: &Exportado, b: &Base) -> C6 {
    let mut ids = std::collections::HashMap::new();
    let mut trios = Vec::new();
    let wl = bits(b.logradouro.bytes.len());
    let wc = bits(b.complemento.bytes.len());
    let wb = bits(b.bairro.bytes.len());
    let mut bytes = Vec::with_capacity(x.ceps.len() * 6 + 8);
    for i in 0..x.ceps.len() {
        let t = b.pc[x.complemento.0[i] as usize] as u64 | (b.pb[x.bairro.0[i] as usize] as u64) << wc | (x.municipio[i] as u64) << (wc + wb);
        let id = *ids.entry(t).or_insert_with(|| {
            trios.push(t);
            trios.len() - 1
        }) as u64;
        let v = b.pl[x.logradouro.0[i] as usize] as u64 | id << wl;
        bytes.extend_from_slice(&v.to_le_bytes()[..6]);
    }
    assert!(wl + bits(trios.len()) <= 48 && wc + wb + 13 <= 64);
    bytes.extend_from_slice(&[0; 8]);
    C6 { bytes, wl, trios, wc, wb }
}

enum Resp<'a> {
    E(&'a str, &'a str, &'a str, &'a str, &'a str),
    F(&'a str, &'a str),
    N,
}

trait Busca {
    fn buscar(&self, cep: u32) -> Resp<'_>;
    fn memoria(&self) -> usize;
    fn buscar_em(&self, cep: u32, s: &mut Saida) -> Tipo {
        copiar(self.buscar(cep), s)
    }
    /// Lote: por padrão, uma a uma.
    fn lote(&self, ceps: &[u32], s: &mut Saida, f: &mut dyn FnMut(Tipo, &Saida)) {
        for &c in ceps {
            let t = self.buscar_em(c, s);
            f(t, s);
        }
    }
}

static FALSO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static RAPIDA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Cópia sem desvio que dependa do tamanho: sempre 64 bytes (a arena tem folga), o resto só se passar.
#[inline(always)]
fn cp_rapida(d: &mut String, o: &str) {
    unsafe {
        let v = d.as_mut_vec();
        if v.capacity() < 256 {
            v.reserve(256);
        }
        let n = o.len();
        let dst = v.as_mut_ptr();
        std::ptr::copy_nonoverlapping(o.as_ptr(), dst, 64);
        if n > 64 {
            std::ptr::copy_nonoverlapping(o.as_ptr().add(64), dst.add(64), n - 64);
        }
        v.set_len(n);
    }
}

#[inline(always)]
fn copiar(r: Resp<'_>, s: &mut Saida) -> Tipo {
    if RAPIDA.load(std::sync::atomic::Ordering::Relaxed) { copiar_com(r, s, cp_rapida) } else { copiar_com(r, s, |d, o| { d.clear(); d.push_str(o); }) }
}
#[inline(always)]
fn copiar_com(r: Resp<'_>, s: &mut Saida, cp: impl Fn(&mut String, &str)) -> Tipo {
    match r {
        Resp::E(l, c, b, ci, u) => {
            cp(&mut s.logradouro, l);
            cp(&mut s.complemento, c);
            cp(&mut s.bairro, b);
            cp(&mut s.cidade, ci);
            cp(&mut s.uf, u);
            Tipo::Endereco
        }
        Resp::F(ci, u) => {
            cp(&mut s.cidade, ci);
            cp(&mut s.uf, u);
            Tipo::Faixa
        }
        Resp::N => Tipo::Inexistente,
    }
}

impl<I: Indice, C: Carga> Q<I, C> {
    #[inline(always)]
    fn cidade_uf(&self, m: usize) -> (&str, &str) {
        let (c, u) = unsafe { *self.cidade_uf.get_unchecked(m) };
        (self.municipios.get(c), self.municipios.get(u))
    }
    #[inline(never)]
    fn faixa(&self, cep: u32) -> Option<u16> {
        let i = self.faixas.partition_point(|f| f.0 <= cep);
        (i > 0 && self.faixas[i - 1].1 >= cep).then(|| self.faixas[i - 1].2)
    }
    #[inline(always)]
    fn resolver(&self, i: Option<usize>, cep: u32) -> Resp<'_> {
        self.resolver_pos(i.map(|i| self.carga.get(i)), cep)
    }
    #[inline(always)]
    fn resolver_pos(&self, p: Option<Pos>, cep: u32) -> Resp<'_> {
        match p {
            Some((l, c, b, m)) => {
                // Experimento (FALSO=1): finge que todo logradouro é o mais usado, para ver quanto
                // custa a falta de cache no texto do logradouro. A resposta fica errada.
                let l = if FALSO.load(std::sync::atomic::Ordering::Relaxed) { std::hint::black_box(l) & 0 } else { l };
                let logradouro = self.logradouro.get(l);
                let (ci, u) = self.cidade_uf(m as usize);
                if logradouro.is_empty() {
                    return Resp::F(ci, u);
                }
                Resp::E(logradouro, self.complemento.get(c), self.bairro.get(b), ci, u)
            }
            None => match self.faixa(cep) {
                Some(m) => {
                    let (ci, u) = self.cidade_uf(m as usize);
                    Resp::F(ci, u)
                }
                None => Resp::N,
            },
        }
    }
}

impl<I: Indice, C: Carga> Busca for Q<I, C> {
    #[inline(always)]
    fn buscar(&self, cep: u32) -> Resp<'_> {
        self.resolver(self.ind.linha(cep), cep)
    }
    fn memoria(&self) -> usize {
        self.ind.mem()
            + self.carga.mem()
            + [&self.logradouro, &self.complemento, &self.bairro, &self.municipios].iter().map(|t| t.bytes.len()).sum::<usize>()
            + self.cidade_uf.len() * 8
            + self.faixas.len() * 12
    }
    /// Lote intercalado: cinco estágios em esteira com prefetch, cada um D consultas atrás do outro.
    fn lote(&self, ceps: &[u32], s: &mut Saida, f: &mut dyn FnMut(Tipo, &Saida)) {
        let d: usize = DIST.load(std::sync::atomic::Ordering::Relaxed);
        const R: usize = 64;
        let n = ceps.len();
        let mut linhas = [None::<usize>; R];
        let mut pos = [None::<Pos>; R];
        for k in 0..n + 4 * d {
            if k < n {
                self.ind.pre(ceps[k]);
            }
            if k >= d && k - d < n {
                self.ind.pre1(ceps[k - d]);
            }
            if k >= 2 * d && k - 2 * d < n {
                let j = k - 2 * d;
                let l = self.ind.linha(ceps[j]);
                if let Some(i) = l {
                    self.carga.pre(i);
                }
                linhas[j % R] = l;
            }
            if k >= 3 * d && k - 3 * d < n {
                let j = k - 3 * d;
                let p = linhas[j % R].map(|i| self.carga.get(i));
                if let Some((l, c, b, _)) = p {
                    self.logradouro.pre(l);
                    self.complemento.pre(c);
                    self.bairro.pre(b);
                }
                pos[j % R] = p;
            }
            if k >= 4 * d {
                let j = k - 4 * d;
                let t = copiar(self.resolver_pos(pos[j % R], ceps[j]), s);
                f(t, s);
            }
        }
    }
}

static DIST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(8);

/// A versão de `src/quente.rs`.
struct Novo(cep_motor::Quente);
impl Busca for Novo {
    fn buscar(&self, cep: u32) -> Resp<'_> {
        match self.0.buscar(cep) {
            cep_motor::Consulta::Endereco { logradouro, complemento, bairro, cidade, uf } => Resp::E(logradouro, complemento, bairro, cidade, uf),
            cep_motor::Consulta::Faixa { cidade, uf } => Resp::F(cidade, uf),
            cep_motor::Consulta::Inexistente => Resp::N,
        }
    }
    fn memoria(&self) -> usize {
        self.0.memoria()
    }
    fn buscar_em(&self, cep: u32, s: &mut Saida) -> Tipo {
        self.0.buscar_em(cep, s)
    }
    fn lote(&self, ceps: &[u32], s: &mut Saida, f: &mut dyn FnMut(Tipo, &Saida)) {
        self.0.buscar_lote_em(ceps, s, |_, t, s| f(t, s));
    }
}

// ---------------------------------------------------------------- textos raros junto da linha

/// Logradouros usados por um só CEP ficam dentro do registro da linha (uma falta de cache traz
/// os dois); os usados por vários ficam numa arena pequena e quente.
#[derive(Clone, Copy, Default)]
#[repr(C, align(8))]
struct BlocoI {
    base: u32,
    acum: [u8; 4],
    reg: u32,
    _p: u32,
    bits: [u64; 4],
}
struct QI {
    idx: Vec<u16>,
    blocos: Vec<BlocoI>,
    rel: Vec<u16>,
    regs: Vec<u8>,
    wt: u32,
    trios: Vec<u64>,
    wc: u32,
    wb: u32,
    logradouro: Textos,
    complemento: Textos,
    bairro: Textos,
    cidade_uf: Vec<(u32, u32)>,
    municipios: Textos,
    faixas: Vec<(u32, u32, u16)>,
}
impl QI {
    fn novo(x: &Exportado) -> Self {
        let n = x.ceps.len();
        let mut uso = vec![0u32; x.logradouro.1.len()];
        for &i in &x.logradouro.0 {
            uso[i as usize] += 1;
        }
        let mut ordem: Vec<usize> = (0..uso.len()).filter(|&i| uso[i] > 1).collect();
        ordem.sort_by_key(|&i| std::cmp::Reverse(uso[i]));
        // Arena só dos repetidos; os demais ficam com posição 0 (não usada).
        let mut bytes = Vec::new();
        let mut pl = vec![u32::MAX; uso.len()];
        for &i in &ordem {
            pl[i] = bytes.len() as u32;
            let t = &x.logradouro.1[i];
            bytes.push(t.len() as u8);
            bytes.extend_from_slice(t.as_bytes());
        }
        bytes.extend_from_slice(&[0; 64]);
        let logradouro = Textos { bytes };
        let b = base(x, true);
        let (wc, wb) = (bits(b.complemento.bytes.len()), bits(b.bairro.bytes.len()));
        let mut num = std::collections::HashMap::new();
        let mut trios = Vec::new();
        let tid: Vec<u64> = (0..n)
            .map(|i| {
                let t = b.pc[x.complemento.0[i] as usize] as u64 | (b.pb[x.bairro.0[i] as usize] as u64) << wc | (x.municipio[i] as u64) << (wc + wb);
                *num.entry(t).or_insert_with(|| {
                    trios.push(t);
                    trios.len() as u64 - 1
                })
            })
            .collect();
        let wt = bits(trios.len());
        assert!(wt + bits(logradouro.bytes.len()) <= 47);
        let baldes = (UNIVERSO >> 8) as usize + 1;
        let mut idx = vec![0u16; baldes];
        let mut blocos = vec![BlocoI::default()];
        let mut rel = Vec::with_capacity(n);
        let mut regs: Vec<u8> = Vec::new();
        for (i, &c) in x.ceps.iter().enumerate() {
            let bk = (c >> 8) as usize;
            if idx[bk] == 0 {
                idx[bk] = blocos.len() as u16;
                blocos.push(BlocoI { base: i as u32, reg: regs.len() as u32, ..Default::default() });
            }
            let k = &mut blocos[idx[bk] as usize];
            k.bits[((c >> 6) & 3) as usize] |= 1 << (c & 63);
            rel.push((regs.len() - k.reg as usize) as u16);
            let li = x.logradouro.0[i] as usize;
            let v = if uso[li] > 1 { tid[i] | (pl[li] as u64) << wt } else { tid[i] | 1 << 47 };
            regs.extend_from_slice(&v.to_le_bytes()[..6]);
            if uso[li] == 1 {
                let t = &x.logradouro.1[li];
                regs.push(t.len() as u8);
                regs.extend_from_slice(t.as_bytes());
            }
        }
        regs.extend_from_slice(&[0; 72]);
        for k in &mut blocos {
            let mut s = 0;
            for w in 0..4 {
                k.acum[w] = s as u8;
                s += k.bits[w].count_ones();
            }
        }
        Self {
            idx,
            blocos,
            rel,
            regs,
            wt,
            trios,
            wc,
            wb,
            logradouro,
            complemento: b.complemento,
            bairro: b.bairro,
            cidade_uf: b.cidade_uf,
            municipios: b.municipios,
            faixas: b.faixas,
        }
    }
    #[inline(always)]
    fn registro(&self, cep: u32) -> Option<usize> {
        if cep as u64 >= UNIVERSO {
            return None;
        }
        let k = unsafe { self.blocos.get_unchecked(*self.idx.get_unchecked((cep >> 8) as usize) as usize) };
        let w = ((cep >> 6) & 3) as usize;
        let bit = cep & 63;
        let palavra = k.bits[w];
        ((palavra >> bit) & 1 == 1).then(|| {
            let i = k.base as usize + k.acum[w] as usize + (palavra & ((1u64 << bit) - 1)).count_ones() as usize;
            k.reg as usize + unsafe { *self.rel.get_unchecked(i) } as usize
        })
    }
    #[inline(never)]
    fn faixa(&self, cep: u32) -> Option<u16> {
        let i = self.faixas.partition_point(|f| f.0 <= cep);
        (i > 0 && self.faixas[i - 1].1 >= cep).then(|| self.faixas[i - 1].2)
    }
    #[inline(always)]
    fn cidade_uf(&self, m: usize) -> (&str, &str) {
        let (c, u) = unsafe { *self.cidade_uf.get_unchecked(m) };
        (self.municipios.get(c), self.municipios.get(u))
    }
}
impl Busca for QI {
    #[inline(always)]
    fn buscar(&self, cep: u32) -> Resp<'_> {
        match self.registro(cep) {
            Some(r) => {
                let v = unsafe { (self.regs.as_ptr().add(r) as *const u64).read_unaligned() } & ((1 << 48) - 1);
                let t = unsafe { *self.trios.get_unchecked((v & ((1 << self.wt) - 1)) as usize) };
                // Sem desvio: escolhe o endereço do texto por máscara (o desvio erraria ~45% das vezes).
                let logradouro = unsafe {
                    let dentro = self.regs.as_ptr().add(r + 6) as usize;
                    let fora = self.logradouro.bytes.as_ptr().add(((v >> self.wt) & ((1 << (47 - self.wt)) - 1)) as usize) as usize;
                    let m = 0usize.wrapping_sub((v >> 47) as usize);
                    let p = ((dentro & m) | (fora & !m)) as *const u8;
                    let n = *p as usize;
                    std::str::from_utf8_unchecked(std::slice::from_raw_parts(p.add(1), n))
                };
                let c = (t & ((1 << self.wc) - 1)) as u32;
                let b = ((t >> self.wc) & ((1 << self.wb) - 1)) as u32;
                let (ci, u) = self.cidade_uf((t >> (self.wc + self.wb)) as usize);
                if logradouro.is_empty() {
                    return Resp::F(ci, u);
                }
                Resp::E(logradouro, self.complemento.get(c), self.bairro.get(b), ci, u)
            }
            None => match self.faixa(cep) {
                Some(m) => {
                    let (ci, u) = self.cidade_uf(m as usize);
                    Resp::F(ci, u)
                }
                None => Resp::N,
            },
        }
    }
    fn memoria(&self) -> usize {
        self.idx.len() * 2
            + self.blocos.len() * 48
            + self.rel.len() * 2
            + self.regs.len()
            + self.trios.len() * 8
            + [&self.logradouro, &self.complemento, &self.bairro, &self.municipios].iter().map(|t| t.bytes.len()).sum::<usize>()
            + self.cidade_uf.len() * 8
            + self.faixas.len() * 12
    }
}

struct V0(v0::Quente);
impl Busca for V0 {
    fn buscar(&self, cep: u32) -> Resp<'_> {
        match self.0.buscar(cep) {
            v0::Consulta::Endereco { logradouro, complemento, bairro, cidade, uf } => Resp::E(logradouro, complemento, bairro, cidade, uf),
            v0::Consulta::Faixa { cidade, uf } => Resp::F(cidade, uf),
            v0::Consulta::Inexistente => Resp::N,
        }
    }
    fn memoria(&self) -> usize {
        self.0.memoria()
    }
    fn buscar_em(&self, cep: u32, s: &mut Saida) -> Tipo {
        if RAPIDA.load(std::sync::atomic::Ordering::Relaxed) { copiar(self.buscar(cep), s) } else { self.0.buscar_em(cep, s) }
    }
}

// ---------------------------------------------------------------- medição

struct Sorteio(u64);
impl Sorteio {
    fn prox(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[derive(Default, Clone, Copy)]
struct Medida {
    media: f64,
    p50: u64,
    p99: u64,
    lote: f64,
    lote_sem_copia: f64,
    lote_esteira: f64,
}

fn medir(q: &dyn Busca, consultas: &[u32]) -> Medida {
    let mut s = Saida::default();
    for &c in consultas {
        std::hint::black_box(q.buscar_em(c, &mut s));
    }
    let mut ns = Vec::with_capacity(consultas.len());
    for &c in consultas {
        let t = Instant::now();
        std::hint::black_box(q.buscar_em(std::hint::black_box(c), &mut s));
        ns.push(t.elapsed().as_nanos() as u64);
    }
    let media = ns.iter().sum::<u64>() as f64 / ns.len() as f64;
    ns.sort_unstable();
    let p = |x: f64| ns[((ns.len() - 1) as f64 * x).round() as usize];
    let t = Instant::now();
    for &c in consultas {
        std::hint::black_box(q.buscar_em(std::hint::black_box(c), &mut s));
    }
    let lote = t.elapsed().as_nanos() as f64 / consultas.len() as f64;
    let t = Instant::now();
    for &c in consultas {
        std::hint::black_box(q.buscar(std::hint::black_box(c)));
    }
    let lote_sem_copia = t.elapsed().as_nanos() as f64 / consultas.len() as f64;
    let mut soma = 0usize;
    let t = Instant::now();
    q.lote(consultas, &mut s, &mut |tp, s| {
        soma += tp as usize + s.logradouro.len();
    });
    std::hint::black_box(soma);
    let lote_esteira = t.elapsed().as_nanos() as f64 / consultas.len() as f64;
    Medida { media, p50: p(0.5), p99: p(0.99), lote, lote_sem_copia, lote_esteira }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let f = std::fs::File::open(&args[1]).unwrap();
    let mm = unsafe { memmap2::Mmap::map(&f).unwrap() };
    let m = Motor::abrir(&mm).unwrap();
    let tsv = std::fs::read_to_string(&args[2]).unwrap();
    let mut ceps: Vec<u32> = tsv.lines().map(|l| l.split('\t').next().unwrap().parse().unwrap()).collect();
    ceps.sort_unstable();
    let mut s = Sorteio(0x2545F4914F6CDD1D);
    let consultas: Vec<u32> = (0..200_000).map(|_| ceps[(s.prox() % ceps.len() as u64) as usize]).collect();
    let filtro: Vec<String> = args[3..].to_vec();
    let quer = |n: &str| filtro.is_empty() || filtro.iter().any(|f| f == n);

    let mut variantes: Vec<(&str, Box<dyn Busca>, u128)> = Vec::new();
    macro_rules! var {
        ($nome:expr, $e:expr) => {
            if quer($nome) {
                let t = Instant::now();
                let v: Box<dyn Busca> = Box::new($e);
                variantes.push(($nome, v, t.elapsed().as_millis()));
            }
        };
    }
    var!("v0", V0(v0::Quente::novo(m.exportar().unwrap())));
    var!("novo", Novo(cep_motor::Quente::novo(m.exportar().unwrap())));
    var!("inline", QI::novo(&m.exportar().unwrap()));
    var!("baldes+c16", {
        let x = m.exportar().unwrap();
        let b = base(&x, false);
        let c = c16(&x, &b);
        montar(b, Baldes::novo(&x.ceps), c)
    });
    var!("baldes+c8", {
        let x = m.exportar().unwrap();
        let b = base(&x, false);
        let c = c8(&x, &b);
        montar(b, Baldes::novo(&x.ceps), c)
    });
    var!("baldes+c8+freq", {
        let x = m.exportar().unwrap();
        let b = base(&x, true);
        let c = c8(&x, &b);
        montar(b, Baldes::novo(&x.ceps), c)
    });
    var!("bitmap+c8+freq", {
        let x = m.exportar().unwrap();
        let b = base(&x, true);
        let c = c8(&x, &b);
        montar(b, Bitmap::novo(&x.ceps), c)
    });
    var!("bitmap+c6+freq", {
        let x = m.exportar().unwrap();
        let b = base(&x, true);
        let c = c6(&x, &b);
        montar(b, Bitmap::novo(&x.ceps), c)
    });
    var!("baldes+c6+freq", {
        let x = m.exportar().unwrap();
        let b = base(&x, true);
        let c = c6(&x, &b);
        montar(b, Baldes::novo(&x.ceps), c)
    });

    // Conferência contra v0: todos os CEPs da base e vizinhos.
    let ref0 = V0(v0::Quente::novo(m.exportar().unwrap()));
    let (mut sa, mut sb) = (Saida::default(), Saida::default());
    for (nome, v, _) in &variantes {
        let mut div = 0;
        for &c in ceps.iter().chain(&[0, 1, 99_999_999, 100_000_000, u32::MAX]).flat_map(|c| [*c, c.wrapping_add(1), c.wrapping_sub(1)].into_iter().collect::<Vec<_>>()).collect::<Vec<_>>().iter() {
            let a = ref0.buscar_em(c, &mut sa);
            let b = v.buscar_em(c, &mut sb);
            if a != b || sa.logradouro != sb.logradouro || sa.complemento != sb.complemento || sa.bairro != sb.bairro || sa.cidade != sb.cidade || sa.uf != sb.uf {
                div += 1;
            }
        }
        // O lote tem que dar o mesmo que uma a uma.
        let mut esperado = Vec::new();
        for &c in &consultas[..20_000] {
            let t = v.buscar_em(c, &mut sa);
            esperado.push((t, sa.logradouro.clone(), sa.bairro.clone(), sa.cidade.clone()));
        }
        let mut k = 0;
        v.lote(&consultas[..20_000], &mut sb, &mut |t, s| {
            if esperado[k] != (t, s.logradouro.clone(), s.bairro.clone(), s.cidade.clone()) {
                div += 1;
            }
            k += 1;
        });
        eprintln!("{nome}: {div} divergências");
    }
    drop(ref0);

    if let Some(d) = std::env::var("DIST").ok().and_then(|s| s.parse().ok()) {
        DIST.store(d, std::sync::atomic::Ordering::Relaxed);
    }
    // Custo do próprio relógio (duas leituras), para descontar da média isolada.
    let mut ns = 0u64;
    for _ in 0..200_000 {
        let t = Instant::now();
        ns += std::hint::black_box(t.elapsed().as_nanos() as u64);
    }
    println!("relógio vazio: {:.1} ns", ns as f64 / 200_000.0);
    if std::env::var("RAPIDA").is_ok() {
        RAPIDA.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    if std::env::var("FALSO").is_ok() {
        FALSO.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let rodadas: usize = std::env::var("RODADAS").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    let mut melhores = vec![Medida { media: f64::MAX, p50: u64::MAX, p99: u64::MAX, lote: f64::MAX, lote_sem_copia: f64::MAX, lote_esteira: f64::MAX }; variantes.len()];
    for _ in 0..rodadas {
        for (k, (_, v, _)) in variantes.iter().enumerate() {
            let r = medir(v.as_ref(), &consultas);
            let b = &mut melhores[k];
            b.media = b.media.min(r.media);
            b.p50 = b.p50.min(r.p50);
            b.p99 = b.p99.min(r.p99);
            b.lote = b.lote.min(r.lote);
            b.lote_sem_copia = b.lote_sem_copia.min(r.lote_sem_copia);
            b.lote_esteira = b.lote_esteira.min(r.lote_esteira);
        }
    }
    // Só os CEPs que não são linha (gerais, respondidos pela faixa): o caminho raro.
    let linhas: std::collections::HashSet<u32> = m.exportar().unwrap().ceps.into_iter().collect();
    let gerais: Vec<u32> = consultas.iter().copied().filter(|c| !linhas.contains(c)).collect();
    println!("consultas a gerais: {} de {}", gerais.len(), consultas.len());
    for (nome, v, _) in &variantes {
        let mut s = Saida::default();
        let mut ns = Vec::new();
        for _ in 0..3 {
            for &c in &gerais {
                // Embaralha o cache entre uma e outra, como no uso real (as gerais são raras).
                for &x in &consultas[(c as usize) % 1000..(c as usize) % 1000 + 100] {
                    std::hint::black_box(v.buscar_em(x, &mut s));
                }
                let t = Instant::now();
                std::hint::black_box(v.buscar_em(std::hint::black_box(c), &mut s));
                ns.push(t.elapsed().as_nanos() as u64);
            }
        }
        ns.sort_unstable();
        println!("  {nome:<18} gerais: média {:.0} p50 {} p90 {}", ns.iter().sum::<u64>() as f64 / ns.len() as f64, ns[ns.len() / 2], ns[ns.len() * 9 / 10]);
    }
    println!("{:<18} {:>7} {:>5} {:>5} {:>7} {:>9} {:>8} {:>11} {:>7}", "variante", "média", "p50", "p99", "lote", "sem cópia", "esteira", "RAM", "carga");
    for (k, (nome, v, carga)) in variantes.iter().enumerate() {
        let b = melhores[k];
        println!(
            "{nome:<18} {:>7.1} {:>5} {:>5} {:>7.1} {:>9.1} {:>8.1} {:>11} {:>5}ms",
            b.media, b.p50, b.p99, b.lote, b.lote_sem_copia, b.lote_esteira, v.memoria(), carga
        );
    }
}
