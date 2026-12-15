//! Código de Huffman canônico: símbolos frequentes ganham códigos curtos. Os nomes de rua usam
//! só 37 caracteres e alguns (A, E, espaço) aparecem muito mais que outros (K, W), então cada
//! caractere cabe em pouco mais de 4 bits, em vez de 8.
//!
//! No arquivo vão só os comprimentos dos códigos (um byte por símbolo); a tabela de leitura,
//! de 2^12 entradas, é montada na abertura a partir deles.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const MAX_BITS: u32 = 12;

/// Comprimento do código de cada um dos 256 símbolos (0 = símbolo ausente), limitado a MAX_BITS.
pub fn comprimentos(freq: &[u64; 256]) -> [u8; 256] {
    comprimentos_ate(freq, MAX_BITS)
}

/// Como `comprimentos`, com o limite de bits escolhido (≤ MAX_BITS).
pub fn comprimentos_ate(freq: &[u64; 256], max: u32) -> [u8; 256] {
    let mut len = [0u8; 256];
    let usados: Vec<usize> = (0..256).filter(|&s| freq[s] > 0).collect();
    match usados.len() {
        0 => return len,
        1 => {
            len[usados[0]] = 1;
            return len;
        }
        _ => {}
    }
    // Árvore de Huffman: nós internos guardam os filhos; folhas são os símbolos.
    let mut filhos: Vec<(usize, usize)> = Vec::new();
    let mut heap: BinaryHeap<Reverse<(u64, usize)>> = usados.iter().map(|&s| Reverse((freq[s], s))).collect();
    while heap.len() > 1 {
        let Reverse((fa, a)) = heap.pop().unwrap();
        let Reverse((fb, b)) = heap.pop().unwrap();
        filhos.push((a, b));
        heap.push(Reverse((fa + fb, 256 + filhos.len() - 1)));
    }
    let raiz = heap.pop().unwrap().0 .1;
    let mut pilha = vec![(raiz, 0u32)];
    while let Some((no, prof)) = pilha.pop() {
        if no < 256 {
            len[no] = prof.max(1) as u8;
        } else {
            let (a, b) = filhos[no - 256];
            pilha.push((a, prof + 1));
            pilha.push((b, prof + 1));
        }
    }
    limitar(&mut len, freq, max);
    len
}

/// Corta códigos longos em MAX_BITS e alonga outros até a desigualdade de Kraft fechar.
fn limitar(len: &mut [u8; 256], freq: &[u64; 256], max: u32) {
    if len.iter().all(|&l| l as u32 <= max) {
        return;
    }
    for l in len.iter_mut() {
        if *l as u32 > max {
            *l = max as u8;
        }
    }
    let kraft = |len: &[u8; 256]| -> u64 {
        len.iter().filter(|&&l| l > 0).map(|&l| 1u64 << (max - l as u32)).sum()
    };
    while kraft(len) > 1u64 << max {
        // Alonga o símbolo menos frequente entre os que ainda podem crescer.
        let s = (0..256)
            .filter(|&s| len[s] > 0 && (len[s] as u32) < max)
            .min_by_key(|&s| freq[s])
            .unwrap();
        len[s] += 1;
    }
}

/// Códigos canônicos (bits na ordem de escrita: o primeiro bit do código no bit 0).
pub fn codigos(len: &[u8; 256]) -> [(u32, u8); 256] {
    let mut cod = [(0u32, 0u8); 256];
    let mut simbolos: Vec<usize> = (0..256).filter(|&s| len[s] > 0).collect();
    simbolos.sort_by_key(|&s| (len[s], s));
    let mut codigo = 0u32;
    let mut ultimo = 0u8;
    for (i, &s) in simbolos.iter().enumerate() {
        if i > 0 {
            codigo = (codigo + 1) << (len[s] - ultimo);
        }
        ultimo = len[s];
        // Inverte para poder ler do bit menos significativo para o mais.
        let invertido = codigo.reverse_bits() >> (32 - len[s] as u32);
        cod[s] = (invertido, len[s]);
    }
    cod
}

/// Tabela de leitura: os próximos `bits` bits indexam (símbolo, comprimento), onde `bits` é o
/// maior comprimento de código (até MAX_BITS). Tabelas de alfabetos pequenos (quantas palavras
/// em comum, tamanho do texto) ficam com poucas entradas e não ocupam o cache à toa.
pub struct Tabela {
    entradas: Vec<(u8, u8)>,
    mascara: u64,
}

impl Tabela {
    pub fn nova(len: &[u8; 256]) -> Self {
        let cod = codigos(len);
        let bits = len.iter().copied().max().unwrap_or(0).max(1) as u32;
        let mut entradas = vec![(0u8, 0u8); 1 << bits];
        for s in 0..256 {
            let (c, l) = cod[s];
            if l == 0 {
                continue;
            }
            let passo = 1usize << l;
            let mut i = c as usize;
            while i < entradas.len() {
                entradas[i] = (s as u8, l);
                i += passo;
            }
        }
        Self { entradas, mascara: (1u64 << bits) - 1 }
    }

    /// Decodifica um símbolo a partir dos próximos bits (pelo menos MAX_BITS válidos).
    #[inline(always)]
    pub fn ler(&self, bits: u64) -> (u8, u8) {
        // SEGURANÇA: a tabela tem mascara + 1 entradas; o índice passa pela máscara.
        unsafe { *self.entradas.get_unchecked((bits & self.mascara) as usize) }
    }
}

/// Tabela de vários símbolos por consulta, montada na abertura a partir da `Tabela` (não ocupa
/// nada no arquivo): os próximos MAX_BITS bits dão até 2 símbolos cujos códigos cabem inteiros
/// neles. Cada entrada (u32): os símbolos nos bytes 0..2, o total de bits depois do 1º e do 2º
/// símbolo em 2 nibbles (bits 16..24) e a quantidade nos bits 24..26. Em u32 a tabela tem 16 KB;
/// com 4 símbolos em u64 (32 KB por dicionário) disputava o L1 e não ganhava.
pub struct Multi {
    entradas: Box<[u32]>,
}

impl Multi {
    pub fn nova(t: &Tabela) -> Self {
        let entradas = (0..1u64 << MAX_BITS)
            .map(|i| {
                let (mut e, mut qtd, mut usados) = (0u32, 0u32, 0u32);
                while qtd < 2 {
                    let (s, l) = t.ler(i >> usados);
                    if l == 0 || usados + l as u32 > MAX_BITS {
                        break;
                    }
                    usados += l as u32;
                    e |= (s as u32) << (8 * qtd) | usados << (16 + 4 * qtd);
                    qtd += 1;
                }
                e | qtd << 24
            })
            .collect();
        Self { entradas }
    }

    #[inline(always)]
    fn ler(&self, bits: u64) -> u32 {
        // Índice de MAX_BITS bits numa tabela de 2^MAX_BITS entradas: nunca sai dos limites.
        unsafe { *self.entradas.get_unchecked((bits & ((1 << MAX_BITS) - 1)) as usize) }
    }
}

/// Escreve bits do menos para o mais significativo.
#[derive(Default)]
pub struct Bits {
    pub bytes: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    pub fn push(&mut self, v: u32, largura: u8) {
        self.acc |= (v as u64) << self.n;
        self.n += largura as u32;
        while self.n >= 8 {
            self.bytes.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    pub fn posicao(&self) -> u64 {
        self.bytes.len() as u64 * 8 + self.n as u64
    }
    pub fn terminar(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.bytes.push(self.acc as u8);
        }
        self.bytes.extend_from_slice(&[0; 16]); // folga para a leitura de 64 bits
        self.bytes
    }
}

/// Comprimentos para um alfabeto grande (as palavras dos nomes de rua), limitados a `max` bits.
/// Se a árvore passar do limite, as frequências são achatadas (metade, no mínimo 1) e a árvore
/// é refeita: perde-se um pouco de compressão só nos símbolos raros.
pub fn comprimentos_grandes(freq: &[u64], max: u32) -> Vec<u8> {
    let mut f: Vec<u64> = freq.to_vec();
    loop {
        let len = arvore(&f);
        if len.iter().all(|&l| l as u32 <= max) {
            return len;
        }
        for x in f.iter_mut() {
            *x = (*x / 2).max(1);
        }
    }
}

fn arvore(freq: &[u64]) -> Vec<u8> {
    let n = freq.len();
    let mut len = vec![0u8; n];
    if n <= 1 {
        len.iter_mut().for_each(|l| *l = 1);
        return len;
    }
    let mut pai = vec![0usize; 2 * n - 1];
    let mut heap: BinaryHeap<Reverse<(u64, usize)>> = (0..n).map(|s| Reverse((freq[s], s))).collect();
    let mut prox = n;
    while heap.len() > 1 {
        let Reverse((fa, a)) = heap.pop().unwrap();
        let Reverse((fb, b)) = heap.pop().unwrap();
        pai[a] = prox;
        pai[b] = prox;
        heap.push(Reverse((fa + fb, prox)));
        prox += 1;
    }
    // Profundidade: os nós internos nascem em ordem, então a do pai já está pronta ao
    // percorrer de trás para frente.
    let raiz = prox - 1;
    let mut prof = vec![0u32; 2 * n - 1];
    for no in (0..raiz).rev() {
        prof[no] = prof[pai[no]] + 1;
    }
    for s in 0..n {
        len[s] = prof[s] as u8;
    }
    len
}

/// Código canônico de alfabeto grande cujos símbolos já estão em ordem de comprimento: o símbolo
/// `i` é o i-ésimo código. Assim o arquivo guarda só quantos códigos há de cada comprimento, e
/// decodificar devolve direto o id.
pub struct Canonico {
    /// Por comprimento l: limite[l] = (1º código + quantidade) alinhado à esquerda em LONGO bits;
    /// base[l] = id do 1º código menos o 1º código. O código de l bits é o menor l com
    /// janela < limite[l].
    limite: Vec<u32>,
    base: Vec<i64>,
    /// Atalho: os próximos RAPIDA bits dão símbolo << 4 | comprimento; comprimento 0 = código
    /// longo. Cabe em u16 porque há no máximo 2^12 códigos de até 12 bits (ids < 4.096): a
    /// tabela tem 8 KB e fica no cache L1.
    rapida: Vec<u16>,
}

pub const RAPIDA: u32 = 12;
const LONGO: u32 = 24;

impl Canonico {
    pub fn nova(cont: Vec<u32>) -> Self {
        assert!(cont.len() as u32 <= LONGO + 1, "código mais longo que {LONGO} bits");
        let (mut limite, mut base) = (vec![0u32; cont.len()], vec![0i64; cont.len()]);
        let (mut primeiro, mut indice) = (0i64, 0i64);
        for l in 1..cont.len() {
            base[l] = indice - primeiro;
            limite[l] = ((primeiro + cont[l] as i64) << (LONGO - l as u32)) as u32;
            indice += cont[l] as i64;
            primeiro = (primeiro + cont[l] as i64) << 1;
        }
        let mut rapida = vec![0u16; 1 << RAPIDA];
        let (mut codigo, mut simbolo) = (0u32, 0u32);
        for l in 1..cont.len() {
            for _ in 0..cont[l] {
                let inv = codigo.reverse_bits() >> (32 - l as u32);
                if (l as u32) <= RAPIDA {
                    let mut i = inv as usize;
                    while i < rapida.len() {
                        rapida[i] = (simbolo << 4 | l as u32) as u16;
                        i += 1 << l;
                    }
                } else {
                    // Código longo: a entrada do prefixo guarda (comprimento 0) o menor
                    // comprimento dos códigos com esse prefixo, onde a busca nos limites começa.
                    let e = &mut rapida[(inv & ((1 << RAPIDA) - 1)) as usize];
                    if *e == 0 {
                        *e = (l as u16) << 4;
                    }
                }
                codigo += 1;
                simbolo += 1;
            }
            codigo <<= 1;
        }
        Self { limite, base, rapida }
    }

    /// Códigos (bits invertidos para a escrita) dos símbolos 0..n, a partir dos comprimentos
    /// em ordem não decrescente.
    pub fn codigos(len: &[u8]) -> Vec<(u32, u8)> {
        let mut cod = Vec::with_capacity(len.len());
        let mut codigo = 0u32;
        let mut ultimo = len.first().copied().unwrap_or(0);
        for (i, &l) in len.iter().enumerate() {
            assert!(i == 0 || l >= len[i - 1], "símbolos fora da ordem de comprimento");
            if i > 0 {
                codigo = (codigo + 1) << (l - ultimo);
            }
            ultimo = l;
            cod.push((codigo.reverse_bits() >> (32 - l as u32), l));
        }
        cod
    }

    #[inline(always)]
    pub fn ler(&self, b: &mut LeitorBits) -> u32 {
        b.garantir(32);
        let e = self.rapida[(b.acc & ((1 << RAPIDA) - 1)) as usize] as u32;
        let (s, l) = (e >> 4, e & 15);
        if l > 0 {
            b.pular(l as u32);
            return s;
        }
        // Código longo: os próximos LONGO bits na ordem do código, comparados com os limites.
        let janela = (b.acc as u32).reverse_bits() >> (32 - LONGO);
        for l in (s as usize).max(RAPIDA as usize + 1)..self.limite.len() {
            if janela < self.limite[l] {
                b.pular(l as u32);
                return (self.base[l] + (janela >> (LONGO - l as u32)) as i64) as u32;
            }
        }
        panic!("código de Huffman inválido");
    }
}

/// Modelo de ordem 1 para caracteres: o código de cada caractere depende do caractere anterior
/// (0 no início do texto). Depois de "Ç" quase sempre vem "A" ou "Õ"; depois de "Q", "U". Cada
/// caractere anterior frequente ganha a sua tabela; os raros dividem uma tabela comum (a 0).
pub struct ModeloO1 {
    /// Tabela usada depois de cada caractere.
    pub mapa: [u8; 256],
    pub lens: Vec<[u8; 256]>,
}

impl ModeloO1 {
    /// `freq[a][b]`: quantas vezes `b` veio depois de `a`. Caracteres anteriores com menos de
    /// `minimo` ocorrências usam a tabela comum.
    pub fn novo(freq: &[[u64; 256]; 256], minimo: u64) -> Self {
        let mut mapa = [0u8; 256];
        let mut comum = [0u64; 256];
        let mut proprias: Vec<[u64; 256]> = Vec::new();
        for a in 0..256 {
            let total: u64 = freq[a].iter().sum();
            if total >= minimo && proprias.len() < 255 {
                proprias.push(freq[a]);
                mapa[a] = proprias.len() as u8;
            } else {
                for b in 0..256 {
                    comum[b] += freq[a][b];
                }
            }
        }
        let lens = std::iter::once(comum).chain(proprias).map(|f| comprimentos_ate(&f, BITS_O1)).collect();
        Self { mapa, lens }
    }

    pub fn codigos(&self) -> Vec<[(u32, u8); 256]> {
        self.lens.iter().map(codigos).collect()
    }

    /// Mapa (256 bytes), quantidade de tabelas, alfabeto (256 bits) e, por tabela, o comprimento
    /// de cada símbolo do alfabeto em 4 bits (os códigos têm no máximo 12).
    pub fn escrever(&self, e: &mut crate::bits::Escritor) {
        e.bytes(&self.mapa);
        e.u64(self.lens.len() as u64);
        let alfabeto: Vec<usize> = (0..256).filter(|&s| self.lens.iter().any(|l| l[s] > 0)).collect();
        let mut mascara = [0u8; 32];
        for &s in &alfabeto {
            mascara[s / 8] |= 1 << (s % 8);
        }
        e.bytes(&mascara);
        let mut nib = Vec::new();
        for l in &self.lens {
            for &s in &alfabeto {
                nib.push(l[s]);
            }
        }
        let bytes: Vec<u8> = nib.chunks(2).map(|c| c[0] | (c.get(1).copied().unwrap_or(0) << 4)).collect();
        e.bytes(&bytes);
        e.alinhar();
    }

    /// Lê o modelo em `pos`; devolve as tabelas de leitura e a posição seguinte.
    pub fn abrir(dados: &[u8], pos: usize) -> (TabelasO1, usize) {
        let mapa: [u8; 256] = dados[pos..pos + 256].try_into().unwrap();
        let k = u64::from_le_bytes(dados[pos + 256..pos + 264].try_into().unwrap()) as usize;
        let mascara = &dados[pos + 264..pos + 296];
        let alfabeto: Vec<usize> = (0..256).filter(|&s| mascara[s / 8] >> (s % 8) & 1 == 1).collect();
        let ini = pos + 296;
        let n = k * alfabeto.len();
        let nib = |i: usize| (dados[ini + i / 2] >> (4 * (i % 2))) & 15;
        // Todas as tabelas num bloco só: a tabela t ocupa as entradas t·2^BITS_O1 em diante.
        let mut entradas = vec![(0u8, 0u8); k << BITS_O1];
        for t in 0..k {
            let mut len = [0u8; 256];
            for (j, &s) in alfabeto.iter().enumerate() {
                len[s] = nib(t * alfabeto.len() + j);
            }
            let cod = codigos(&len);
            for s in 0..256 {
                let (c, l) = cod[s];
                if l == 0 {
                    continue;
                }
                let mut i = c as usize;
                while i < 1 << BITS_O1 {
                    entradas[(t << BITS_O1) + i] = (s as u8, l);
                    i += 1 << l;
                }
            }
        }
        let base = mapa.map(|t| (t as u32) << BITS_O1);
        (TabelasO1 { base, entradas }, (ini + n.div_ceil(2)).div_ceil(8) * 8)
    }
}

/// Códigos do modelo de ordem 1 limitados a 10 bits: tabelas de leitura de 2 KB (cabem mais
/// delas no cache), com perda pequena (só os símbolos raros de cada contexto alongam).
pub const BITS_O1: u32 = 10;

/// Leitura do modelo de ordem 1.
pub struct TabelasO1 {
    /// Início da tabela de cada caractere anterior.
    base: [u32; 256],
    entradas: Vec<(u8, u8)>,
}

impl TabelasO1 {
    /// Próximo caractere, sabendo o anterior (0 no início).
    #[inline(always)]
    pub fn simbolo(&self, b: &mut LeitorBits, ant: u8) -> u8 {
        b.garantir(BITS_O1);
        let i = self.base[ant as usize] as usize + (b.acc & ((1 << BITS_O1) - 1)) as usize;
        // `base` < k·2^BITS_O1 e o índice local < 2^BITS_O1: dentro de `entradas`.
        let (s, l) = unsafe { *self.entradas.get_unchecked(i) };
        b.pular(l as u32);
        s
    }
}

/// Lê bits do menos para o mais significativo, direto dos bytes do arquivo, com um
/// acumulador de 64 bits recarregado só quando faltam bits.
pub struct LeitorBits<'a> {
    dados: &'a [u8],
    /// Próximo byte a carregar no acumulador.
    byte: usize,
    pub acc: u64,
    n: u32,
}

impl<'a> LeitorBits<'a> {
    /// `dados` precisa ter pelo menos 8 bytes de folga depois do último bit útil.
    pub fn novo(dados: &'a [u8], bit: u64) -> Self {
        let mut l = Self { dados, byte: (bit / 8) as usize, acc: 0, n: 0 };
        l.recarregar();
        let pular = (bit % 8) as u32;
        l.acc >>= pular;
        l.n -= pular;
        l
    }

    #[inline(always)]
    fn recarregar(&mut self) {
        let w = u64::from_le_bytes(self.dados[self.byte..self.byte + 8].try_into().unwrap());
        let cabem = (63 - self.n) / 8;
        self.acc |= w << self.n;
        self.byte += cabem as usize;
        self.n += cabem * 8;
    }

    /// Garante pelo menos `k` (≤ 56) bits no acumulador.
    #[inline(always)]
    pub fn garantir(&mut self, k: u32) {
        if self.n < k {
            self.recarregar();
        }
    }

    #[inline(always)]
    pub fn pular(&mut self, k: u32) {
        self.acc >>= k;
        self.n -= k;
    }

    #[inline(always)]
    pub fn simbolo(&mut self, t: &Tabela) -> u8 {
        self.garantir(MAX_BITS);
        let (s, l) = t.ler(self.acc);
        self.pular(l as u32);
        s
    }

    /// Decodifica `tam` símbolos (bytes) com a tabela múltipla e os acrescenta a `buf`: vários
    /// por consulta, escrevendo 2 bytes de uma vez (só os válidos contam no tamanho).
    #[inline(always)]
    pub fn bytes_multi(&mut self, m: &Multi, t: &Tabela, tam: usize, buf: &mut Vec<u8>) {
        buf.reserve(tam + 2);
        let mut len = buf.len();
        let fim = len + tam;
        let p = buf.as_mut_ptr();
        while len < fim {
            self.garantir(MAX_BITS);
            let e = m.ler(self.acc);
            let qtd = ((e >> 24) & 3) as usize;
            if qtd == 0 {
                // Código inválido (dados corrompidos): segue símbolo a símbolo como antes.
                let s = self.simbolo(t);
                unsafe { p.add(len).write(s) };
                len += 1;
                continue;
            }
            let k = qtd.min(fim - len);
            // SEGURANÇA: reservamos tam + 2 bytes além do tamanho inicial e len < fim, então
            // len + 2 ≤ fim + 1 < capacidade.
            unsafe { (p.add(len) as *mut u16).write_unaligned(e as u16) };
            len += k;
            self.pular((e >> (16 + 4 * (k - 1))) & 15);
        }
        // SEGURANÇA: os bytes até `fim` foram escritos acima.
        unsafe { buf.set_len(fim) };
    }

    /// Bit seguinte ao último consumido.
    pub fn posicao(&self) -> u64 {
        self.byte as u64 * 8 - self.n as u64
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn ida_e_volta(texto: &[u8]) {
        let mut freq = [0u64; 256];
        for &b in texto {
            freq[b as usize] += 1;
        }
        let len = comprimentos(&freq);
        let cod = codigos(&len);
        let mut w = Bits::default();
        for &b in texto {
            let (c, l) = cod[b as usize];
            w.push(c, l);
        }
        let bytes = w.terminar();
        let t = Tabela::nova(&len);
        let mut pos = 0u64;
        for &b in texto {
            let i = (pos / 8) as usize;
            let janela = u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap()) >> (pos % 8);
            let (s, l) = t.ler(janela);
            assert_eq!(s, b);
            pos += l as u64;
        }
    }

    #[test]
    fn decodifica_o_que_codificou() {
        ida_e_volta(b"RUA DOUTOR ARNALDO RUA DOUTOR ALBERTO AVENIDA PAULISTA");
        ida_e_volta(b"aaaaaaaaaaaaaaaaaaaaaaaaab");
        ida_e_volta(b"x");
    }

    #[test]
    fn canonico_de_alfabeto_grande() {
        // 5000 símbolos com frequências bem desiguais: códigos curtos e longos (caminho lento).
        let freq: Vec<u64> = (0..5000u64).map(|i| 1 + 1_000_000 / (i + 1).pow(2)).collect();
        let len = comprimentos_grandes(&freq, 24);
        assert!(len.iter().all(|&l| l <= 24));
        assert!(len.iter().any(|&l| l as u32 > RAPIDA));
        // Ids na ordem (comprimento, símbolo), como no dicionário de palavras.
        let mut ordem: Vec<usize> = (0..freq.len()).collect();
        ordem.sort_by_key(|&s| (len[s], s));
        let len_ord: Vec<u8> = ordem.iter().map(|&s| len[s]).collect();
        let cod = Canonico::codigos(&len_ord);
        let mut cont = vec![0u32; 25];
        for &l in &len_ord {
            cont[l as usize] += 1;
        }
        let c = Canonico::nova(cont);
        let ids: Vec<u32> = (0..len_ord.len() as u32).rev().chain(0..len_ord.len() as u32).collect();
        let mut w = Bits::default();
        for &i in &ids {
            let (cd, l) = cod[i as usize];
            w.push(cd, l);
        }
        let bytes = w.terminar();
        let mut b = LeitorBits::novo(&bytes, 0);
        for &i in &ids {
            assert_eq!(c.ler(&mut b), i);
        }
    }

    #[test]
    fn limita_codigos_longos() {
        // Frequências de Fibonacci geram a árvore mais desequilibrada possível.
        let mut freq = [0u64; 256];
        let (mut a, mut b) = (1u64, 1u64);
        for s in 0..40 {
            freq[s] = a;
            (a, b) = (b, a + b);
        }
        let len = comprimentos(&freq);
        assert!(len.iter().all(|&l| (l as u32) <= MAX_BITS));
        let kraft: u64 = len.iter().filter(|&&l| l > 0).map(|&l| 1u64 << (MAX_BITS - l as u32)).sum();
        assert!(kraft <= 1 << MAX_BITS);
        let texto: Vec<u8> = (0..40u8).flat_map(|s| std::iter::repeat_n(s, (s as usize % 5) + 1)).collect();
        ida_e_volta(&texto);
    }
}
