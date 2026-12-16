//! Modo em memória ("quente"): o arquivo compacto é decodificado uma vez na abertura e a
//! consulta passa a ser só aritmética e poucas leituras de memória, sem decodificar nada.
//!
//! O arranjo foi medido contra a hierarquia de memória do Apple M4 (linha de cache de 128 B,
//! L2 de 16 MB por grupo de núcleos, páginas de 16 KB; ver `examples/memoria`). A consulta é uma
//! cadeia de leituras dependentes; cada degrau foi feito pequeno para morar no L2 e sem desvios
//! que dependam do dado lido (um desvio errado joga fora o trabalho que o processador adiantava):
//!
//! 1. **Índice com mapa de bits.** `idx[cep >> 8]` (u16, 781 KB) aponta para o bloco do balde de
//!    256 CEPs: base (nº da 1ª linha do balde), contagens acumuladas por palavra e 256 bits, um
//!    por CEP existente. A linha é `base + acum[w] + popcount(bits[w] abaixo do CEP)`: tempo
//!    constante, sem laço e sem comparar CEP a CEP (antes a busca andava linha a linha no balde:
//!    3/4 das linhas estão em baldes de 32 a 256, então eram dezenas de comparações e um desvio
//!    errado no fim).
//! 2. **Linha de 6 bytes** (7,2 MB, antes 16 B = 19 MB): posição do logradouro na arena e o nº do
//!    trio (complemento, bairro, município). São só 168 mil trios distintos: a tabela de trios
//!    (1,3 MB, 8 B cada) fica no L2 e traz as três coisas de uma vez.
//! 3. **Textos por frequência de uso.** Cada arena guarda os textos mais usados primeiro. Como as
//!    consultas caem sobre CEPs, 55% delas pedem um logradouro usado por 2 ou mais CEPs: são
//!    105 mil textos em 2,3 MB, que ficam quentes no cache em vez de espalhados por 15 MB.
//! 4. **Cópia sem desvio.** Copiar o texto para a `Saida` com `push_str` faz o `memcpy` escolher o
//!    caminho pelo tamanho, que acabou de chegar da memória: o processador para e espera. Aqui
//!    copia sempre 64 bytes (as arenas têm folga no fim) e só o raro texto maior tem um 2º passo.
//!    Sozinha, essa mudança tira ~40% do tempo da consulta.
//! 5. **Lote em esteira** (`buscar_lote`): cinco estágios, cada um alguns CEPs atrás do outro,
//!    com pré-busca (prefetch) do degrau seguinte; as faltas de cache de várias consultas correm
//!    juntas em vez de uma de cada vez.
//! 6. **Atalho nas faixas** (CEPs gerais e inexistentes): tabela direta por trecho de 16 mil CEPs
//!    em vez de busca binária fria (ver `Faixas`).
//!
//! Medido e descartado (`examples/memoria`): logradouros usados uma só vez dentro do registro da
//! linha (uma falta de cache em vez de duas, em tese; na prática a região de registros fica
//! grande demais para o L2 e piorou); blocos do índice alinhados a 64 B (sem ganho); vetor de
//! bytes baixos com contagem NEON no lugar do mapa de bits (um pouco mais lento); páginas
//! grandes (o macOS em ARM não oferece superpáginas ao usuário: `mmap` recusa).

use crate::arquivo::{Exportado, Saida, Tipo, UNIVERSO};

/// Bytes de folga no fim de cada arena: a cópia lê sempre este tanto.
const FOLGA: usize = 64;

/// Bloco de um balde de 256 CEPs ocupado (40 bytes).
#[derive(Clone, Copy, Default)]
#[repr(C, align(8))]
struct Bloco {
    /// Nº da 1ª linha do balde.
    base: u32,
    /// Linhas nas palavras anteriores do mesmo bloco.
    acum: [u8; 4],
    /// Um bit por CEP existente (bit `cep & 255`).
    bits: [u64; 4],
}

/// `cep >> 8` → nº do bloco (0 é o bloco vazio). Com até 65.535 baldes ocupados cabe em 16 bits.
enum Idx {
    Curto(Vec<u16>),
    Longo(Vec<u32>),
}

impl Idx {
    #[inline(always)]
    fn get(&self, b: usize) -> usize {
        match self {
            Idx::Curto(v) => v[b] as usize,
            Idx::Longo(v) => v[b] as usize,
        }
    }
    /// SAFETY: `b < (UNIVERSO >> 8) + 1`, o tamanho do índice.
    #[inline(always)]
    unsafe fn get_unchecked(&self, b: usize) -> usize {
        unsafe {
            match self {
                Idx::Curto(v) => *v.get_unchecked(b) as usize,
                Idx::Longo(v) => *v.get_unchecked(b) as usize,
            }
        }
    }
    #[inline(always)]
    fn pre(&self, b: usize) {
        match self {
            Idx::Curto(v) => prefetch(v.as_ptr().wrapping_add(b)),
            Idx::Longo(v) => prefetch(v.as_ptr().wrapping_add(b)),
        }
    }
    fn bytes(&self) -> usize {
        match self {
            Idx::Curto(v) => v.len() * 2,
            Idx::Longo(v) => v.len() * 4,
        }
    }
}

/// Pré-busca uma linha de cache (não falha nem com endereço inválido).
#[inline(always)]
fn prefetch<T>(p: *const T) {
    #[cfg(target_arch = "aarch64")]
    unsafe {
        std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p, options(nostack, readonly, preserves_flags));
    }
    #[cfg(not(target_arch = "aarch64"))]
    let _ = p;
}

fn bits(n: usize) -> u32 {
    usize::BITS - n.leading_zeros()
}

/// Textos descompactados, cada um como [tamanho: 1 byte][bytes]; o texto é achado pela posição
/// do seu tamanho. Termina com `FOLGA` bytes zerados.
///
/// Toda posição `p` passada aos métodos veio de `novo` (o início de um texto): o texto inteiro e
/// mais `FOLGA` bytes depois de `p + 1` estão dentro da arena. Por isso o acesso é sem conferência.
struct Textos {
    bytes: Vec<u8>,
}

impl Textos {
    /// Os textos entram na arena na ordem `ordem`; devolve a posição de cada um (pelo nº original).
    fn novo(textos: &[String], ordem: &[usize]) -> (Self, Vec<u32>) {
        let mut bytes = Vec::with_capacity(textos.iter().map(|t| t.len() + 1).sum::<usize>() + FOLGA);
        let mut pos = vec![0u32; textos.len()];
        for &i in ordem {
            let t = &textos[i];
            pos[i] = u32::try_from(bytes.len()).expect("textos passam de 4 GB");
            bytes.push(u8::try_from(t.len()).unwrap_or_else(|_| panic!("texto com mais de 255 bytes: {t}")));
            bytes.extend_from_slice(t.as_bytes());
        }
        bytes.extend_from_slice(&[0; FOLGA]);
        (Self { bytes }, pos)
    }

    /// Mais usados primeiro (empate: ordem original).
    fn por_uso(textos: &[String], ids: &[u32]) -> (Self, Vec<u32>) {
        let mut uso = vec![0u32; textos.len()];
        for &i in ids {
            uso[i as usize] += 1;
        }
        let mut ordem: Vec<usize> = (0..textos.len()).collect();
        ordem.sort_by_key(|&i| std::cmp::Reverse(uso[i]));
        Self::novo(textos, &ordem)
    }

    #[inline(always)]
    fn get(&self, p: u32) -> &str {
        let p = p as usize;
        debug_assert!(p < self.bytes.len());
        // SAFETY: ver o tipo. Os bytes vieram de `String`s inteiras e cada fatia vai de uma
        // fronteira a outra.
        unsafe {
            let n = *self.bytes.get_unchecked(p) as usize;
            std::str::from_utf8_unchecked(self.bytes.get_unchecked(p + 1..p + 1 + n))
        }
    }

    #[inline(always)]
    fn vazio(&self, p: u32) -> bool {
        debug_assert!((p as usize) < self.bytes.len());
        // SAFETY: ver o tipo.
        unsafe { *self.bytes.get_unchecked(p as usize) == 0 }
    }

    /// Copia o texto da posição `p` para `d` sem desvio que dependa do tamanho (ver o topo).
    #[inline(always)]
    fn copiar(&self, p: u32, d: &mut String) {
        let p = p as usize;
        debug_assert!(p < self.bytes.len());
        // SAFETY: ver o tipo (os bytes lidos estão dentro da arena); a capacidade de `d` cobre os
        // max(64, n) bytes escritos; os `n` bytes que ficam são um texto UTF-8 inteiro.
        unsafe {
            let n = *self.bytes.get_unchecked(p) as usize;
            debug_assert!(p + 1 + FOLGA.max(n) <= self.bytes.len());
            let v = d.as_mut_vec();
            v.clear();
            if v.capacity() < 256 {
                v.reserve(256);
            }
            let (src, dst) = (self.bytes.as_ptr().add(p + 1), v.as_mut_ptr());
            std::ptr::copy_nonoverlapping(src, dst, FOLGA);
            if n > FOLGA {
                std::ptr::copy_nonoverlapping(src.add(FOLGA), dst.add(FOLGA), n - FOLGA);
            }
            v.set_len(n);
        }
    }

    #[inline(always)]
    fn pre(&self, p: u32) {
        prefetch(self.bytes.as_ptr().wrapping_add(p as usize));
    }
}

/// Resposta sem cópia: fatias dos textos em memória.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consulta<'a> {
    Endereco { logradouro: &'a str, complemento: &'a str, bairro: &'a str, cidade: &'a str, uf: &'a str },
    Faixa { cidade: &'a str, uf: &'a str },
    Inexistente,
}

/// Posições de uma linha: (logradouro, complemento, bairro, município).
type Pos = (u32, u32, u32, u32);

/// O que a busca achou, antes de virar resposta.
enum Achado {
    Linha(Pos),
    Faixa(u32),
    Nada,
}

pub struct Quente {
    idx: Idx,
    blocos: Vec<Bloco>,
    /// Uma linha a cada `rb` bytes (6, ou 8 se não couber): posição do logradouro | nº do trio.
    linhas: Vec<u8>,
    rb: usize,
    mascara: u64,
    wl: u32,
    /// Por trio: posição do complemento | posição do bairro << wc | município << (wc + wb).
    trios: Vec<u64>,
    wc: u32,
    wb: u32,
    logradouro: Textos,
    complemento: Textos,
    bairro: Textos,
    /// Por município: (posição da cidade, posição da UF) em `municipios`.
    cidade_uf: Vec<(u32, u32)>,
    municipios: Textos,
    faixas: Faixas,
}

/// Faixas de CEP por município, com um atalho: `atalho[cep >> 14]` diz quantas faixas começam
/// antes daquele trecho de 16.384 CEPs, e daí se anda as poucas faixas que começam dentro dele.
/// Antes era uma busca binária de 13 passos numa tabela que, por ser pouco usada (só CEPs gerais
/// e inexistentes), estava sempre fora do cache: ~120 ns, o que puxava o p99 para cima.
struct Faixas {
    inicios: Vec<u32>,
    fins: Vec<u32>,
    mun: Vec<u16>,
    atalho: Vec<u32>,
}

const TRECHO: u32 = 14;

impl Faixas {
    fn novo(f: &[(u32, u32, u32)]) -> Self {
        assert!(f.windows(2).all(|w| w[0].0 <= w[1].0), "faixas fora de ordem");
        let inicios: Vec<u32> = f.iter().map(|x| x.0).collect();
        let atalho = (0..=(UNIVERSO >> TRECHO) as u32).map(|q| inicios.partition_point(|&i| i < q << TRECHO) as u32).collect();
        let u16_ = |v: u32| u16::try_from(v).unwrap_or_else(|_| panic!("município: id {v} não cabe em 16 bits"));
        Self { inicios, fins: f.iter().map(|x| x.1).collect(), mun: f.iter().map(|x| u16_(x.2)).collect(), atalho }
    }

    /// A última faixa que começa até `cep`, se ela chega até `cep` (como `Motor::faixa`).
    #[inline(never)]
    fn achar(&self, cep: u32) -> Option<u16> {
        let q = ((cep >> TRECHO) as usize).min(self.atalho.len() - 1);
        let mut i = self.atalho[q] as usize;
        while i < self.inicios.len() && self.inicios[i] <= cep {
            i += 1;
        }
        (i > 0 && self.fins[i - 1] >= cep).then(|| self.mun[i - 1])
    }

    fn bytes(&self) -> usize {
        (self.inicios.len() + self.fins.len() + self.atalho.len()) * 4 + self.mun.len() * 2
    }
}

impl Quente {
    pub fn novo(x: Exportado) -> Self {
        let n = x.ceps.len();
        let (logradouro, p_logr) = Textos::por_uso(&x.logradouro.1, &x.logradouro.0);
        let (complemento, p_comp) = Textos::por_uso(&x.complemento.1, &x.complemento.0);
        let (bairro, p_bairro) = Textos::por_uso(&x.bairro.1, &x.bairro.0);

        // Trios (complemento, bairro, município), numerados na ordem em que aparecem.
        let (wc, wb, wm) = (bits(complemento.bytes.len()), bits(bairro.bytes.len()), bits(x.municipios.len()));
        assert!(wc + wb + wm <= 64, "trio não cabe em 64 bits ({wc} + {wb} + {wm})");
        let mut num = std::collections::HashMap::new();
        let mut trios = Vec::new();
        let ids: Vec<u64> = (0..n)
            .map(|i| {
                let t = p_comp[x.complemento.0[i] as usize] as u64
                    | (p_bairro[x.bairro.0[i] as usize] as u64) << wc
                    | (x.municipio[i] as u64) << (wc + wb);
                *num.entry(t).or_insert_with(|| {
                    trios.push(t);
                    trios.len() as u64 - 1
                })
            })
            .collect();
        let wl = bits(logradouro.bytes.len());
        let largura = wl + bits(trios.len());
        let rb = match largura {
            0..=48 => 6,
            49..=64 => 8,
            _ => panic!("linha não cabe em 64 bits ({largura})"),
        };
        let mut linhas = Vec::with_capacity(n * rb + 8);
        for i in 0..n {
            let v = p_logr[x.logradouro.0[i] as usize] as u64 | ids[i] << wl;
            linhas.extend_from_slice(&v.to_le_bytes()[..rb]);
        }
        linhas.extend_from_slice(&[0; 8]); // a leitura é sempre de 8 bytes

        // Índice: um bloco por balde ocupado, mais o bloco 0, vazio.
        let baldes = (UNIVERSO >> 8) as usize + 1;
        let mut nb = vec![0u32; baldes];
        let mut blocos = vec![Bloco::default()];
        for (i, &c) in x.ceps.iter().enumerate() {
            let b = (c >> 8) as usize;
            if nb[b] == 0 {
                nb[b] = blocos.len() as u32;
                blocos.push(Bloco { base: i as u32, ..Default::default() });
            }
            let k = &mut blocos[nb[b] as usize];
            k.bits[((c >> 6) & 3) as usize] |= 1 << (c & 63);
        }
        for k in &mut blocos {
            let mut s = 0;
            for w in 0..4 {
                k.acum[w] = s as u8;
                s += k.bits[w].count_ones();
            }
        }
        let idx = if blocos.len() <= u16::MAX as usize + 1 {
            Idx::Curto(nb.iter().map(|&b| b as u16).collect())
        } else {
            Idx::Longo(nb)
        };

        let partes: Vec<String> = x
            .municipios
            .iter()
            .flat_map(|m| {
                let (c, u) = m.rsplit_once('/').unwrap_or((m.as_str(), ""));
                [c.to_string(), u.to_string()]
            })
            .collect();
        let (municipios, p_mun) = Textos::novo(&partes, &(0..partes.len()).collect::<Vec<_>>());
        Self {
            idx,
            blocos,
            linhas,
            rb,
            mascara: if rb == 8 { u64::MAX } else { (1 << (8 * rb)) - 1 },
            wl,
            trios,
            wc,
            wb,
            logradouro,
            complemento,
            bairro,
            cidade_uf: p_mun.chunks(2).map(|c| (c[0], c[1])).collect(),
            municipios,
            faixas: Faixas::novo(&x.faixas),
        }
    }

    /// Memória ocupada pelas estruturas (bytes).
    pub fn memoria(&self) -> usize {
        self.idx.bytes()
            + self.blocos.len() * std::mem::size_of::<Bloco>()
            + self.linhas.len()
            + self.trios.len() * 8
            + [&self.logradouro, &self.complemento, &self.bairro, &self.municipios].iter().map(|t| t.bytes.len()).sum::<usize>()
            + self.cidade_uf.len() * 8
            + self.faixas.bytes()
    }

    /// Nº da linha do CEP, se existir: duas leituras e um popcount.
    #[inline(always)]
    fn linha(&self, cep: u32) -> Option<usize> {
        if cep as u64 >= UNIVERSO {
            return None;
        }
        // SAFETY: cep < UNIVERSO, então o balde está no índice; todo nº de bloco no índice existe.
        let k = unsafe { self.blocos.get_unchecked(self.idx.get_unchecked((cep >> 8) as usize)) };
        let w = ((cep >> 6) & 3) as usize;
        let bit = cep & 63;
        let palavra = k.bits[w];
        ((palavra >> bit) & 1 == 1)
            .then(|| k.base as usize + k.acum[w] as usize + (palavra & ((1u64 << bit) - 1)).count_ones() as usize)
    }

    #[inline(always)]
    fn posicoes(&self, i: usize) -> Pos {
        let o = i * self.rb;
        debug_assert!(o + 8 <= self.linhas.len());
        // SAFETY: `i` veio de `linha` (< nº de linhas) e há 8 bytes de folga no fim; todo nº de
        // trio gravado numa linha existe em `trios`.
        let (v, t) = unsafe {
            let v = u64::from_le((self.linhas.as_ptr().add(o) as *const u64).read_unaligned()) & self.mascara;
            (v, *self.trios.get_unchecked((v >> self.wl) as usize))
        };
        let m = |x: u64, w: u32| (x & ((1u64 << w) - 1)) as u32;
        (m(v, self.wl), m(t, self.wc), m(t >> self.wc, self.wb), (t >> (self.wc + self.wb)) as u32)
    }

    #[inline(always)]
    fn completar(&self, p: Option<Pos>, cep: u32) -> Achado {
        match p {
            Some(p) => Achado::Linha(p),
            None => match self.faixas.achar(cep) {
                Some(m) => Achado::Faixa(m as u32),
                None => Achado::Nada,
            },
        }
    }

    #[inline(always)]
    fn achar(&self, cep: u32) -> Achado {
        self.completar(self.linha(cep).map(|i| self.posicoes(i)), cep)
    }

    #[inline(always)]
    fn cidade_uf(&self, m: u32) -> (u32, u32) {
        debug_assert!((m as usize) < self.cidade_uf.len());
        // SAFETY: todo município gravado num trio ou numa faixa veio de `Exportado` (< nº de municípios).
        unsafe { *self.cidade_uf.get_unchecked(m as usize) }
    }

    #[inline(always)]
    fn consulta(&self, a: Achado) -> Consulta<'_> {
        let faixa = |m| {
            let (c, u) = self.cidade_uf(m);
            Consulta::Faixa { cidade: self.municipios.get(c), uf: self.municipios.get(u) }
        };
        match a {
            Achado::Linha((l, _, _, m)) if self.logradouro.vazio(l) => faixa(m),
            Achado::Linha((l, c, b, m)) => {
                let (ci, u) = self.cidade_uf(m);
                Consulta::Endereco {
                    logradouro: self.logradouro.get(l),
                    complemento: self.complemento.get(c),
                    bairro: self.bairro.get(b),
                    cidade: self.municipios.get(ci),
                    uf: self.municipios.get(u),
                }
            }
            Achado::Faixa(m) => faixa(m),
            Achado::Nada => Consulta::Inexistente,
        }
    }

    #[inline(always)]
    fn copiar(&self, a: Achado, s: &mut Saida) -> Tipo {
        let faixa = |m, s: &mut Saida| {
            let (c, u) = self.cidade_uf(m);
            self.municipios.copiar(c, &mut s.cidade);
            self.municipios.copiar(u, &mut s.uf);
            Tipo::Faixa
        };
        match a {
            Achado::Linha((l, _, _, m)) if self.logradouro.vazio(l) => faixa(m, s),
            Achado::Linha((l, c, b, m)) => {
                self.logradouro.copiar(l, &mut s.logradouro);
                self.complemento.copiar(c, &mut s.complemento);
                self.bairro.copiar(b, &mut s.bairro);
                faixa(m, s);
                Tipo::Endereco
            }
            Achado::Faixa(m) => faixa(m, s),
            Achado::Nada => Tipo::Inexistente,
        }
    }

    #[inline]
    pub fn buscar(&self, cep: u32) -> Consulta<'_> {
        self.consulta(self.achar(cep))
    }

    /// Como `Motor::buscar_em`: copia os textos para `s` (comparação justa com o modo arquivo).
    #[inline]
    pub fn buscar_em(&self, cep: u32, s: &mut Saida) -> Tipo {
        self.copiar(self.achar(cep), s)
    }

    /// Esteira de consultas: na volta k, o estágio e trata o CEP k − e·D. 0: pré-busca `idx`;
    /// 1: lê `idx` e pré-busca o bloco; 2: acha a linha e pré-busca a linha; 3: lê a linha e o
    /// trio e pré-busca os três textos; 4: entrega. Cada leitura acha o dado já a caminho.
    #[inline(always)]
    fn esteira(&self, ceps: &[u32], mut f: impl FnMut(usize, Achado)) {
        const D: usize = 6;
        const R: usize = 16; // anel ≥ D + 1, potência de 2
        let n = ceps.len();
        let balde = |c: u32| (c.min(UNIVERSO as u32 - 1) >> 8) as usize;
        let mut linhas = [None::<usize>; R];
        let mut pos = [None::<Pos>; R];
        for k in 0..n + 4 * D {
            if k < n {
                self.idx.pre(balde(ceps[k]));
            }
            if let Some(&c) = k.checked_sub(D).and_then(|j| ceps.get(j)) {
                prefetch(self.blocos.as_ptr().wrapping_add(self.idx.get(balde(c))));
            }
            if let Some(j) = k.checked_sub(2 * D).filter(|&j| j < n) {
                let l = self.linha(ceps[j]);
                if let Some(i) = l {
                    prefetch(self.linhas.as_ptr().wrapping_add(i * self.rb));
                }
                linhas[j % R] = l;
            }
            if let Some(j) = k.checked_sub(3 * D).filter(|&j| j < n) {
                let p = linhas[j % R].map(|i| self.posicoes(i));
                if let Some((l, c, b, _)) = p {
                    self.logradouro.pre(l);
                    self.complemento.pre(c);
                    self.bairro.pre(b);
                }
                pos[j % R] = p;
            }
            if let Some(j) = k.checked_sub(4 * D) {
                f(j, self.completar(pos[j % R], ceps[j]));
            }
        }
    }

    /// Muitas consultas de uma vez, sem cópia: `f(i, resposta de ceps[i])`, na ordem.
    /// Mesmo resultado de `buscar`, com as faltas de cache de várias consultas sobrepostas.
    pub fn buscar_lote<'a>(&'a self, ceps: &[u32], mut f: impl FnMut(usize, Consulta<'a>)) {
        self.esteira(ceps, |i, a| f(i, self.consulta(a)));
    }

    /// Como `buscar_lote`, copiando cada resposta para `s` (como `buscar_em`): `f(i, tipo, s)`.
    pub fn buscar_lote_em(&self, ceps: &[u32], s: &mut Saida, mut f: impl FnMut(usize, Tipo, &Saida)) {
        self.esteira(ceps, |i, a| {
            let t = self.copiar(a, s);
            f(i, t, s)
        });
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::arquivo::{construir, Motor, Municipio, Registro, Resultado, Tecnicas};
    use crate::Rastro;

    fn base() -> Vec<u8> {
        let muns = vec![
            Municipio { id: 1, nome: "São Paulo".into(), uf: "SP".into() },
            Municipio { id: 2, nome: "Guaxupé".into(), uf: "MG".into() },
        ];
        let mut regs = Vec::new();
        for i in 0..3000u32 {
            regs.push(Registro {
                cep: 1_000_000 + i * 7,
                // Alguns textos passam de 64 bytes, para exercitar o 2º passo da cópia.
                logradouro: if i % 97 == 0 { format!("RUA {} {}", i % 700, "X".repeat(90)) } else { format!("RUA {}", i % 700) },
                complemento: if i % 9 == 0 { "lado par".into() } else { String::new() },
                bairro: format!("BAIRRO {}", i % 40),
                municipio: 1 + (i >= 2000) as u32,
                geral: i % 500 == 0,
            });
        }
        // Um balde cheio (256 CEPs seguidos) e CEPs nas pontas do balde.
        for i in 0..256u32 {
            regs.push(Registro {
                cep: 5_000_000 + i,
                logradouro: format!("AVENIDA {i}"),
                complemento: String::new(),
                bairro: "CENTRO".into(),
                municipio: 2,
                geral: false,
            });
        }
        for cep in [0u32, 255, 256, 99_999_999] {
            regs.push(Registro { cep, logradouro: "PONTA".into(), complemento: String::new(), bairro: "B".into(), municipio: 1, geral: false });
        }
        regs.sort_by_key(|r| r.cep);
        construir(&regs, &muns, Tecnicas::todas()).bytes
    }

    fn resultado(c: Consulta<'_>) -> Resultado {
        match c {
            Consulta::Endereco { logradouro, complemento, bairro, cidade, uf } => Resultado::Endereco {
                logradouro: logradouro.into(),
                complemento: complemento.into(),
                bairro: bairro.into(),
                cidade: cidade.into(),
                uf: uf.into(),
            },
            Consulta::Faixa { cidade, uf } => Resultado::Faixa { cidade: cidade.into(), uf: uf.into() },
            Consulta::Inexistente => Resultado::Inexistente,
        }
    }

    fn ceps_teste() -> Vec<u32> {
        (0..1_030_000u32).chain(4_999_000..5_001_000).chain([99_999_998, 99_999_999, 100_000_000, u32::MAX]).collect()
    }

    #[test]
    fn responde_igual_ao_arquivo() {
        let bytes = base();
        let m = Motor::abrir(&bytes).unwrap();
        let q = Quente::novo(m.exportar().unwrap());
        let mut r = Rastro::desligado();
        let (mut sa, mut sb) = (Saida::default(), Saida::default());
        for cep in ceps_teste() {
            let a = m.buscar(cep, &mut r);
            assert_eq!(a, resultado(q.buscar(cep)), "cep {cep}");
            // A cópia rápida tem que dar o mesmo que o modo arquivo.
            let ta = m.buscar_em(cep, &mut sa, &mut r);
            let tb = q.buscar_em(cep, &mut sb);
            assert_eq!(ta, tb, "cep {cep}");
            if ta != Tipo::Inexistente {
                assert_eq!((&sa.cidade, &sa.uf), (&sb.cidade, &sb.uf), "cep {cep}");
            }
            if ta == Tipo::Endereco {
                assert_eq!((&sa.logradouro, &sa.complemento, &sa.bairro), (&sb.logradouro, &sb.complemento, &sb.bairro), "cep {cep}");
            }
        }
    }

    #[test]
    fn lote_igual_a_uma_por_vez() {
        let bytes = base();
        let m = Motor::abrir(&bytes).unwrap();
        let q = Quente::novo(m.exportar().unwrap());
        // Ordem embaralhada e tamanhos menores que a esteira.
        let mut ceps = ceps_teste();
        let mut x = 0x9E3779B97F4A7C15u64;
        for i in (1..ceps.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            ceps.swap(i, (x % (i as u64 + 1)) as usize);
        }
        for n in [0, 1, 5, 23, 200_000] {
            let mut k = 0;
            q.buscar_lote(&ceps[..n], |i, c| {
                assert_eq!(i, k);
                assert_eq!(c, q.buscar(ceps[i]), "cep {}", ceps[i]);
                k += 1;
            });
            assert_eq!(k, n);
            let mut s1 = Saida::default();
            let mut k = 0;
            q.buscar_lote_em(&ceps[..n], &mut Saida::default(), |i, t, s| {
                assert_eq!(i, k);
                assert_eq!(t, q.buscar_em(ceps[i], &mut s1));
                if t != Tipo::Inexistente {
                    assert_eq!((&s.cidade, &s.uf), (&s1.cidade, &s1.uf));
                }
                if t == Tipo::Endereco {
                    assert_eq!((&s.logradouro, &s.complemento, &s.bairro), (&s1.logradouro, &s1.complemento, &s1.bairro));
                }
                k += 1;
            });
            assert_eq!(k, n);
        }
    }
}
