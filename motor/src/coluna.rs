//! Coluna de números (ids de dicionário), uma linha por CEP. Formatos:
//! - u32 por linha (ingênuo) ou bitpack (só os bits do maior valor).
//! - RLE: corridas de valores iguais; o valor de cada corrida e um vetor de bits com as linhas
//!   onde elas começam (o rank desse vetor dá a corrida da linha, sem busca binária).
//! - Corridas: como o RLE, mas o início de cada corrida vai num Elias-Fano (≈ 5 bits por corrida
//!   em vez de ~1 bit por linha) e o valor de cada corrida é ele mesmo uma coluna (bitpack ou
//!   ocorrência). Achar a corrida da linha é contar os inícios ≤ linha.
//! - Esparso: quando quase toda linha tem o mesmo valor (o complemento vazio, por exemplo), guarda
//!   esse valor uma vez, as linhas que fogem dele num Elias-Fano e só os valores dessas linhas
//!   (por extenso ou, no "esparso com coluna", numa coluna interna).
//! - Ocorrência: quando os ids nascem na ordem das linhas (o dicionário em ordem de 1ª aparição),
//!   a linha que traz um texto novo não precisa guardar o id: ele é a quantidade de textos novos
//!   antes dela. Um bit por linha diz "novo" (com contagens para o rank) e só as linhas que
//!   repetem um texto já visto guardam o id.
//!
//! Os ids repetidos apontam quase sempre para longe (o mesmo nome de rua em outra cidade) e se
//! concentram em poucos nomes populares ("Rua São José", "Rua Sete de Setembro"): os mais
//! citados vão numa tabela pequena e a linha guarda só a posição nela (ver `Populares`). Na
//! "ocorrência variável", cada id repetido vai em tamanho variável: o id ou a distância até o
//! próximo id novo, o que for mais curto (ver `velhos`).
//!
//! A escolha do formato soma ao tamanho um custo de tempo estimado (ver `custo_ns`).
//! Há também a coluna de textos sem dicionário, usada para medir o ganho do dicionário.

use crate::bits::{Escritor, Regiao};
use crate::elias_fano::{self, EliasFano};
use crate::inteiros::{self, abrir_bytes, escrever_bytes, Inteiros};
use crate::rastro::Rastro;
use crate::velhos::{self, Velhos};

/// Palavras de 64 bits por contagem nos vetores de bits com rank (512 bits).
const PALAVRAS_RANK: usize = 8;
/// Em vetores curtos (os valores das corridas, por exemplo), uma contagem a cada 2 palavras:
/// custa pouco e o rank soma no máximo 1 palavra.
const PALAVRAS_RANK_CURTO: usize = 2;
const CURTO: usize = 1 << 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    U32,
    Bitpack,
    Rle,
    Esparso,
    Ocorrencia,
    /// Ocorrência com os ids repetidos em tamanho variável (`velhos`).
    OcorrenciaVar,
    /// Inícios das corridas em Elias-Fano; valores das corridas no formato interno.
    Corridas(Plano),
    /// Esparso com os valores fora do padrão no formato interno.
    EsparsoCol(Plano),
    /// RLE (inícios num vetor de bits com rank) com os valores das corridas no formato interno.
    RleCol(Plano),
}

/// Formato da coluna interna (valores das corridas ou do esparso).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plano {
    Bitpack,
    Ocorrencia,
    OcorrenciaVar,
}

impl Plano {
    fn formato(self) -> Formato {
        match self {
            Plano::Bitpack => Formato::Bitpack,
            Plano::Ocorrencia => Formato::Ocorrencia,
            Plano::OcorrenciaVar => Formato::OcorrenciaVar,
        }
    }
}

impl Formato {
    pub fn nome(self) -> &'static str {
        match self {
            Formato::U32 => "u32",
            Formato::Bitpack => "bitpack",
            Formato::Rle => "RLE",
            Formato::Esparso => "esparso",
            Formato::Ocorrencia => "ocorrência",
            Formato::OcorrenciaVar => "ocorrência+variável",
            Formato::Corridas(Plano::Bitpack) => "corridas",
            Formato::Corridas(Plano::Ocorrencia) => "corridas+ocorrência",
            Formato::Corridas(Plano::OcorrenciaVar) => "corridas+ocorrência+variável",
            Formato::EsparsoCol(Plano::Bitpack) => "esparso+coluna",
            Formato::EsparsoCol(Plano::Ocorrencia) => "esparso+ocorrência",
            Formato::EsparsoCol(Plano::OcorrenciaVar) => "esparso+ocorrência+variável",
            Formato::RleCol(Plano::Bitpack) => "RLE+coluna",
            Formato::RleCol(Plano::Ocorrencia) => "RLE+ocorrência",
            Formato::RleCol(Plano::OcorrenciaVar) => "RLE+ocorrência+variável",
        }
    }
}

/// `CEP_SEM_VARIAVEL`: não usa os ids repetidos em tamanho variável (investigação).
fn sem_variavel() -> bool {
    std::env::var("CEP_SEM_VARIAVEL").is_ok()
}

/// Planos possíveis para os valores internos (ocorrência só se os ids nascem em ordem).
fn planos(valores: &[u64]) -> Vec<Plano> {
    let mut v = vec![Plano::Bitpack];
    if em_ordem_de_ocorrencia(valores) {
        v.push(Plano::Ocorrencia);
        if !sem_variavel() {
            v.push(Plano::OcorrenciaVar);
        }
    }
    v
}

/// Linha de início de cada corrida de valores iguais e o valor dela.
fn corridas(valores: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let (mut inicios, mut vals) = (Vec::new(), Vec::new());
    for (i, &v) in valores.iter().enumerate() {
        if vals.last() != Some(&v) || i == 0 {
            inicios.push(i as u64);
            vals.push(v);
        }
    }
    (inicios, vals)
}

/// Os valores fora do padrão nunca são o padrão: tirá-lo da numeração (quem está acima desce 1)
/// deixa os ids contíguos, e em ordem de ocorrência quando o padrão é o id 0.
fn sem_padrao(outros: &[u64], padrao: u64) -> Vec<u64> {
    outros.iter().map(|&v| v - (v > padrao) as u64).collect()
}

/// Valor padrão (o mais frequente) e as linhas que fogem dele, com os seus valores.
fn excecoes(valores: &[u64]) -> (u64, Vec<u64>, Vec<u64>) {
    let mut contagem = std::collections::HashMap::new();
    for &v in valores {
        *contagem.entry(v).or_insert(0u64) += 1;
    }
    let padrao = contagem.iter().max_by_key(|(v, n)| (**n, std::cmp::Reverse(**v))).map(|(v, _)| *v).unwrap_or(0);
    let linhas: Vec<u64> = (0..valores.len() as u64).filter(|&i| valores[i as usize] != padrao).collect();
    let outros: Vec<u64> = linhas.iter().map(|&i| valores[i as usize]).collect();
    (padrao, linhas, outros)
}

/// Os ids nascem em ordem: cada id novo é o maior já visto + 1.
pub fn em_ordem_de_ocorrencia(valores: &[u64]) -> bool {
    let mut prox = 0u64;
    for &v in valores {
        if v == prox {
            prox += 1;
        } else if v > prox {
            return false;
        }
    }
    true
}

fn escrever_formato(e: &mut Escritor, valores: &[u64], f: Formato) {
    match f {
        Formato::U32 | Formato::Bitpack => {
            e.u64(0);
            inteiros::escrever(e, valores, f == Formato::Bitpack);
        }
        Formato::Rle => {
            // Valor de cada corrida e um bit ligado na linha onde cada corrida começa: a corrida
            // da linha é o rank do bit (quantas começaram até ela), sem busca binária.
            let (inicios, vals) = corridas(valores);
            let mut palavras = vec![0u64; valores.len().div_ceil(64) + 1];
            for &i in &inicios {
                palavras[i as usize / 64] |= 1u64 << (i % 64);
            }
            e.u64(1);
            escrever_populares(e, &vals);
            escrever_bits_rank(e, &palavras);
        }
        Formato::Esparso => {
            let (padrao, linhas, outros) = excecoes(valores);
            e.u64(2);
            e.u64(padrao);
            elias_fano::escrever(e, &linhas, valores.len() as u64 + 1);
            escrever_populares(e, &outros);
        }
        Formato::Ocorrencia | Formato::OcorrenciaVar => {
            let mut palavras = vec![0u64; valores.len().div_ceil(64) + 1];
            // (id, próximo id novo) de cada linha que repete um texto.
            let mut velhos = Vec::new();
            let mut prox = 0u64;
            for (i, &v) in valores.iter().enumerate() {
                if v == prox {
                    palavras[i / 64] |= 1u64 << (i % 64);
                    prox += 1;
                } else {
                    velhos.push((v, prox));
                }
            }
            let var = f == Formato::OcorrenciaVar;
            e.u64(if var { 6 } else { 3 });
            escrever_bits_rank(e, &palavras);
            if var {
                velhos::escrever(e, &velhos);
            } else {
                escrever_populares(e, &velhos.iter().map(|x| x.0).collect::<Vec<_>>());
            }
        }
        Formato::Corridas(p) => {
            let (inicios, vals) = corridas(valores);
            e.u64(4);
            elias_fano::escrever_com(e, &inicios, valores.len() as u64 + 1, elias_fano::AMOSTRA_COLUNA);
            escrever_formato(e, &vals, p.formato());
        }
        Formato::RleCol(p) => {
            let (inicios, vals) = corridas(valores);
            let mut palavras = vec![0u64; valores.len().div_ceil(64) + 1];
            for &i in &inicios {
                palavras[i as usize / 64] |= 1u64 << (i % 64);
            }
            e.u64(7);
            escrever_bits_rank(e, &palavras);
            escrever_formato(e, &vals, p.formato());
        }
        Formato::EsparsoCol(p) => {
            let (padrao, linhas, outros) = excecoes(valores);
            let outros = sem_padrao(&outros, padrao);
            e.u64(5);
            e.u64(padrao);
            elias_fano::escrever_com(e, &linhas, valores.len() as u64 + 1, elias_fano::AMOSTRA_COLUNA);
            escrever_formato(e, &outros, p.formato());
        }
    }
}

/// Vetor de bits com uma contagem a cada `passo` palavras para o rank (o passo vai no
/// cabeçalho, nos bits altos da quantidade de palavras).
fn escrever_bits_rank(e: &mut Escritor, palavras: &[u64]) {
    let passo = if palavras.len() <= CURTO { PALAVRAS_RANK_CURTO } else { PALAVRAS_RANK };
    let mut contagens = Vec::new();
    let mut uns = 0u64;
    for (w, p) in palavras.iter().enumerate() {
        if w % passo == 0 {
            contagens.push(uns);
        }
        uns += p.count_ones() as u64;
    }
    e.u64(palavras.len() as u64 | (passo as u64) << 48);
    for p in palavras {
        e.u64(*p);
    }
    inteiros::escrever(e, &contagens, true);
}

#[derive(Clone, Copy)]
pub struct BitsRank<'a> {
    reg: Regiao<'a>,
    inicio: usize,
    passo: usize,
    contagens: Inteiros<'a>,
}

impl<'a> BitsRank<'a> {
    fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let cab = reg.u64_cab(pos);
        let palavras = (cab & ((1 << 48) - 1)) as usize;
        let passo = (cab >> 48) as usize;
        let inicio = pos + 8;
        let (contagens, fim) = Inteiros::abrir(reg, inicio + palavras * 8);
        (Self { reg, inicio, passo, contagens }, fim)
    }

    /// (bit `i`, quantos bits ligados antes de `i`).
    #[inline]
    fn bit_rank(&self, i: u64, r: &mut Rastro) -> (bool, u64) {
        let w = (i / 64) as usize;
        let grupo = w / self.passo;
        let mut uns = self.contagens.get(grupo as u64, r);
        for k in grupo * self.passo..w {
            uns += self.reg.u64_em(self.inicio + k * 8, r).count_ones() as u64;
        }
        let p = self.reg.u64_em(self.inicio + w * 8, r);
        let bit = i % 64;
        uns += (p & ((1u64 << bit) - 1)).count_ones() as u64;
        ((p >> bit) & 1 == 1, uns)
    }
}

/// Array de valores em duas camadas: os `k` valores mais frequentes numa tabela (a linha guarda
/// a posição na tabela, log2 k bits) e os demais por extenso; um vetor de bits com rank diz em
/// qual camada está cada posição. `k` = 0: array simples. Escolhe o `k` que deixa tudo menor.
fn escrever_populares(e: &mut Escritor, valores: &[u64]) {
    let mut melhor = Escritor::default();
    melhor.u64(0);
    inteiros::escrever(&mut melhor, valores, true);
    let mut freq: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
    for &v in valores {
        *freq.entry(v).or_insert(0) += 1;
    }
    let mut por_freq: Vec<(u64, u64)> = freq.into_iter().collect();
    por_freq.sort_unstable_by_key(|&(v, f)| (std::cmp::Reverse(f), v));
    for bits in 4..=16u32 {
        let k = 1usize << bits;
        if k >= por_freq.len() {
            break;
        }
        let tabela: Vec<u64> = por_freq[..k].iter().map(|x| x.0).collect();
        let pos: std::collections::HashMap<u64, u64> = tabela.iter().enumerate().map(|(i, &v)| (v, i as u64)).collect();
        let mut palavras = vec![0u64; valores.len().div_ceil(64) + 1];
        let (mut idx, mut resto) = (Vec::new(), Vec::new());
        for (i, v) in valores.iter().enumerate() {
            match pos.get(v) {
                Some(&p) => {
                    palavras[i / 64] |= 1u64 << (i % 64);
                    idx.push(p);
                }
                None => resto.push(*v),
            }
        }
        let mut a = Escritor::default();
        a.u64(k as u64);
        escrever_bits_rank(&mut a, &palavras);
        inteiros::escrever(&mut a, &tabela, true);
        // Posições na tabela com largura fixa de `bits`, mesmo se as usadas couberem em menos.
        let mut p = crate::bits::Empacotador::new();
        for &x in &idx {
            p.push(x, bits);
        }
        a.u64(idx.len() as u64);
        a.u64(bits as u64);
        a.u64(p.palavras.len() as u64);
        for w in p.palavras {
            a.u64(w);
        }
        a.u64(0);
        inteiros::escrever(&mut a, &resto, true);
        if a.len() < melhor.len() {
            melhor = a;
        }
    }
    e.bytes(&melhor.buf);
}

/// Leitura de `escrever_populares`.
pub enum Populares<'a> {
    Simples(Inteiros<'a>),
    Camadas { bits: BitsRank<'a>, tabela: Inteiros<'a>, idx: Inteiros<'a>, resto: Inteiros<'a> },
}

impl<'a> Populares<'a> {
    fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        if reg.u64_cab(pos) == 0 {
            let (a, fim) = Inteiros::abrir(reg, pos + 8);
            return (Populares::Simples(a), fim);
        }
        let (bits, p) = BitsRank::abrir(reg, pos + 8);
        let (tabela, p) = Inteiros::abrir(reg, p);
        let (idx, p) = Inteiros::abrir(reg, p);
        let (resto, fim) = Inteiros::abrir(reg, p);
        (Populares::Camadas { bits, tabela, idx, resto }, fim)
    }

    #[inline]
    fn get(&self, i: u64, r: &mut Rastro) -> u64 {
        match self {
            Populares::Simples(a) => a.get(i, r),
            Populares::Camadas { bits, tabela, idx, resto } => {
                let (popular, antes) = bits.bit_rank(i, r);
                if popular { tabela.get(idx.get(antes, r), r) } else { resto.get(i - antes, r) }
            }
        }
    }
}

/// Quantos bytes a menos, por linha da coluna, valem 1 ns a mais por consulta na escolha do
/// formato. Os formatos mais compactos (ids variáveis, corridas) custam tempo. Na integração o
/// peso é 0 (fica o menor): os ganhos de velocidade pagam o custo e a consulta inteira continua
/// mais rápida que a da base (medido em rodadas alternadas). `CEP_PESO` muda (investigação;
/// 0,0025 ≈ 3 KB por ns na base inteira, o valor da branch C).
fn bytes_por_ns_por_linha() -> f64 {
    std::env::var("CEP_PESO").ok().and_then(|v| v.parse().ok()).unwrap_or(BYTES_POR_NS_POR_LINHA)
}
const BYTES_POR_NS_POR_LINHA: f64 = 0.0;

/// Tempo estimado de ler o id de uma linha em cada formato, em ns (base OpenCEP, Apple M4,
/// dentro da consulta inteira, onde cada formato custa cerca do dobro do medido sozinho).
/// `fora`: fração das linhas fora do padrão (esparso).
fn custo_ns(f: Formato, fora: f64) -> f64 {
    let interno = |p: Plano| match p {
        Plano::Bitpack => 5.0,
        Plano::Ocorrencia => 12.0,
        Plano::OcorrenciaVar => 28.0,
    };
    2.0 * match f {
        Formato::U32 | Formato::Bitpack => 5.0,
        Formato::Rle => 15.0,
        Formato::Esparso => 30.0,
        Formato::Ocorrencia => 20.0,
        Formato::OcorrenciaVar => 35.0,
        Formato::Corridas(p) => 25.0 + interno(p),
        Formato::RleCol(p) => 12.0 + interno(p),
        Formato::EsparsoCol(p) => 30.0 + fora * interno(p),
    }
}

/// Escreve a coluna; devolve o formato usado.
/// `campo`: nome da coluna; `CEP_FORMATO_<CAMPO>` (ex.: CEP_FORMATO_BAIRRO=RLE+ocorrência)
/// força um formato pelo nome (investigação).
pub fn escrever(e: &mut Escritor, valores: &[u64], escolher: bool, campo: &str) -> Formato {
    let forcado = std::env::var(format!("CEP_FORMATO_{}", campo.to_uppercase())).ok();
    let f = if !escolher {
        Formato::U32
    } else {
        let mut fs = vec![Formato::Bitpack, Formato::Rle, Formato::Esparso];
        if !valores.is_empty() {
            let (padrao, _, outros) = excecoes(valores);
            let pl = planos(&corridas(valores).1);
            fs.extend(pl.iter().map(|&p| Formato::Corridas(p)));
            fs.extend(pl.iter().filter(|&&p| p != Plano::Bitpack).map(|&p| Formato::RleCol(p)));
            fs.extend(planos(&sem_padrao(&outros, padrao)).into_iter().map(Formato::EsparsoCol));
        }
        if em_ordem_de_ocorrencia(valores) {
            fs.push(Formato::Ocorrencia);
            if !sem_variavel() {
                fs.push(Formato::OcorrenciaVar);
            }
        }
        let opcoes: Vec<(usize, Formato)> = fs
            .into_iter()
            .map(|f| {
                let mut d = Escritor::default();
                escrever_formato(&mut d, valores, f);
                (d.len(), f)
            })
            .collect();
        // Fração de linhas fora do padrão: só elas pagam a coluna interna do esparso.
        let fora = if valores.is_empty() { 0.0 } else { excecoes(valores).1.len() as f64 / valores.len() as f64 };
        let peso = bytes_por_ns_por_linha() * valores.len() as f64;
        let nota = |(bytes, f): &(usize, Formato)| *bytes as f64 + peso * custo_ns(*f, fora);
        if std::env::var("CEP_DEPURAR").is_ok() {
            let v: Vec<_> = opcoes.iter().map(|o| (o.0, o.1.nome(), nota(o) as u64)).collect();
            eprintln!("coluna de {} linhas: {v:?}", valores.len());
        }
        // O forçado só vale onde existe (a ocorrência exige ids em ordem de 1ª aparição).
        match forcado.as_deref().and_then(|nome| opcoes.iter().find(|o| o.1.nome() == nome)) {
            Some(o) => o.1,
            None => opcoes.into_iter().min_by(|a, b| nota(a).total_cmp(&nota(b))).unwrap().1,
        }
    };
    escrever_formato(e, valores, f);
    f
}

/// Ids das linhas que repetem um texto, na coluna em ordem de ocorrência.
pub enum Repetidos<'a> {
    Populares(Populares<'a>),
    Var(Velhos<'a>),
}

pub enum Coluna<'a> {
    Direta(Inteiros<'a>),
    Rle { vals: Populares<'a>, inicios: BitsRank<'a> },
    Esparso { padrao: u64, linhas: EliasFano<'a>, outros: Populares<'a> },
    Ocorrencia { novos: BitsRank<'a>, velhos: Repetidos<'a> },
    Corridas { inicios: EliasFano<'a>, vals: Box<Coluna<'a>> },
    RleCol { inicios: BitsRank<'a>, vals: Box<Coluna<'a>> },
    EsparsoCol { padrao: u64, linhas: EliasFano<'a>, outros: Box<Coluna<'a>> },
}

impl<'a> Coluna<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        match reg.u64_cab(pos) {
            0 => {
                let (a, fim) = Inteiros::abrir(reg, pos + 8);
                (Coluna::Direta(a), fim)
            }
            1 => {
                let (vals, p) = Populares::abrir(reg, pos + 8);
                let (inicios, fim) = BitsRank::abrir(reg, p);
                (Coluna::Rle { vals, inicios }, fim)
            }
            2 => {
                let padrao = reg.u64_cab(pos + 8);
                let (linhas, p) = EliasFano::abrir(reg, pos + 16);
                let (outros, fim) = Populares::abrir(reg, p);
                (Coluna::Esparso { padrao, linhas, outros }, fim)
            }
            3 | 6 => {
                let (novos, p) = BitsRank::abrir(reg, pos + 8);
                let (velhos, fim) = if reg.u64_cab(pos) == 6 {
                    let (v, fim) = Velhos::abrir(reg, p);
                    (Repetidos::Var(v), fim)
                } else {
                    let (v, fim) = Populares::abrir(reg, p);
                    (Repetidos::Populares(v), fim)
                };
                (Coluna::Ocorrencia { novos, velhos }, fim)
            }
            4 => {
                let (inicios, p) = EliasFano::abrir(reg, pos + 8);
                let (vals, fim) = Coluna::abrir(reg, p);
                (Coluna::Corridas { inicios, vals: Box::new(vals) }, fim)
            }
            5 => {
                let padrao = reg.u64_cab(pos + 8);
                let (linhas, p) = EliasFano::abrir(reg, pos + 16);
                let (outros, fim) = Coluna::abrir(reg, p);
                (Coluna::EsparsoCol { padrao, linhas, outros: Box::new(outros) }, fim)
            }
            7 => {
                let (inicios, p) = BitsRank::abrir(reg, pos + 8);
                let (vals, fim) = Coluna::abrir(reg, p);
                (Coluna::RleCol { inicios, vals: Box::new(vals) }, fim)
            }
            f => panic!("formato de coluna {f} desconhecido"),
        }
    }

    pub fn formato(&self) -> Formato {
        let plano = |c: &Coluna| match c {
            Coluna::Ocorrencia { velhos: Repetidos::Var(_), .. } => Plano::OcorrenciaVar,
            Coluna::Ocorrencia { .. } => Plano::Ocorrencia,
            _ => Plano::Bitpack,
        };
        match self {
            Coluna::Direta(a) if a.largura == 32 => Formato::U32,
            Coluna::Direta(_) => Formato::Bitpack,
            Coluna::Rle { .. } => Formato::Rle,
            Coluna::Esparso { .. } => Formato::Esparso,
            Coluna::Ocorrencia { velhos: Repetidos::Var(_), .. } => Formato::OcorrenciaVar,
            Coluna::Ocorrencia { .. } => Formato::Ocorrencia,
            Coluna::Corridas { vals, .. } => Formato::Corridas(plano(vals)),
            Coluna::RleCol { vals, .. } => Formato::RleCol(plano(vals)),
            Coluna::EsparsoCol { outros, .. } => Formato::EsparsoCol(plano(outros)),
        }
    }

    pub fn nome_formato(&self) -> &'static str {
        self.formato().nome()
    }

    #[inline]
    pub fn get(&self, linha: u64, r: &mut Rastro) -> u64 {
        match self {
            Coluna::Direta(a) => a.get(linha, r),
            Coluna::Rle { vals, inicios } => {
                let (comeca, antes) = inicios.bit_rank(linha, r);
                vals.get(antes + comeca as u64 - 1, r)
            }
            Coluna::Esparso { padrao, linhas, outros } => match linhas.posicao(linha, r) {
                Some(i) => outros.get(i, r),
                None => *padrao,
            },
            Coluna::Ocorrencia { novos, velhos } => {
                let (novo, uns) = novos.bit_rank(linha, r);
                if novo {
                    uns
                } else {
                    match velhos {
                        Repetidos::Populares(v) => v.get(linha - uns, r),
                        Repetidos::Var(v) => v.get(linha - uns, uns, r),
                    }
                }
            }
            Coluna::Corridas { inicios, vals } => vals.get(inicios.contar_ate(linha, r) - 1, r),
            Coluna::RleCol { inicios, vals } => {
                let (comeca, antes) = inicios.bit_rank(linha, r);
                vals.get(antes + comeca as u64 - 1, r)
            }
            Coluna::EsparsoCol { padrao, linhas, outros } => match linhas.posicao(linha, r) {
                Some(i) => {
                    let v = outros.get(i, r);
                    v + (v >= *padrao) as u64
                }
                None => *padrao,
            },
        }
    }
}

/// Coluna de textos sem dicionário: cada linha guarda o próprio texto.
pub fn escrever_textos(e: &mut Escritor, textos: &[&str]) {
    let mut bytes = Vec::new();
    let mut offs = vec![0u64];
    for t in textos {
        bytes.extend_from_slice(t.as_bytes());
        offs.push(bytes.len() as u64);
    }
    inteiros::escrever(e, &offs, false);
    escrever_bytes(e, &bytes);
}

pub struct ColunaTextos<'a> {
    offs: Inteiros<'a>,
    bytes: Regiao<'a>,
}

impl<'a> ColunaTextos<'a> {
    pub fn abrir(reg: Regiao<'a>, pos: usize) -> (Self, usize) {
        let (offs, p) = Inteiros::abrir(reg, pos);
        let (bytes, fim) = abrir_bytes(reg, p);
        (Self { offs, bytes }, fim)
    }

    pub fn texto(&self, linha: u64, r: &mut Rastro) -> String {
        let a = self.offs.get(linha, r) as usize;
        let b = self.offs.get(linha + 1, r) as usize;
        String::from_utf8_lossy(self.bytes.bytes(a, b - a, r)).into_owned()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn corridas_ganham_em_corridas_e_bitpack_em_valores_soltos() {
        let corridas: Vec<u64> = (0..10_000).map(|i| i / 500).collect();
        let soltos: Vec<u64> = (0..10_000).map(|i| (i * 7919) % 3000).collect();
        // Quase todo valor é novo (o próximo id); um em cada 5 repete um id antigo.
        let ocorr: Vec<u64> = {
            let mut v = Vec::new();
            let mut prox = 0u64;
            for i in 0..10_000u64 {
                if i % 5 == 4 { v.push((i * 7919) % prox) } else { v.push(prox); prox += 1 }
            }
            v
        };
        let corr = |f: Formato| matches!(f, Formato::Rle | Formato::Corridas(_));
        let solto = |f: Formato| f == Formato::Bitpack;
        let ocor = |f: Formato| matches!(f, Formato::Ocorrencia | Formato::OcorrenciaVar);
        for (vals, esperado) in [(&corridas, &corr as &dyn Fn(Formato) -> bool), (&soltos, &solto), (&ocorr, &ocor)] {
            let mut e = Escritor::default();
            let f = escrever(&mut e, vals, true, "teste");
            assert!(esperado(f), "formato {f:?}");
            let (c, fim) = Coluna::abrir(Regiao::new(&e.buf, 0), 0);
            assert_eq!(fim, e.buf.len());
            let mut r = Rastro::desligado();
            for (i, &v) in vals.iter().enumerate() {
                assert_eq!(c.get(i as u64, &mut r), v);
            }
        }
    }

    #[test]
    fn populares_em_duas_camadas() {
        // Poucos valores muito repetidos e muitos raros: compensa a tabela de populares.
        let vals: Vec<u64> = (0..20_000u64).map(|i| if i % 3 == 0 { 900_000 + i } else { (i * 31) % 50 * 1000 }).collect();
        let mut e = Escritor::default();
        escrever_populares(&mut e, &vals);
        let (p, fim) = Populares::abrir(Regiao::new(&e.buf, 0), 0);
        assert_eq!(fim, e.buf.len());
        assert!(matches!(p, Populares::Camadas { .. }));
        let mut r = Rastro::desligado();
        for (i, &v) in vals.iter().enumerate() {
            assert_eq!(p.get(i as u64, &mut r), v);
        }
    }

    #[test]
    fn corridas_e_esparso_com_coluna_interna() {
        // Corridas longas cujos valores nascem em ordem (com retornos a valores antigos).
        let mut corr = Vec::new();
        let mut prox = 0u64;
        for k in 0..3_000u64 {
            let v = if k % 3 == 2 { (k * 7919) % prox } else { prox += 1; prox - 1 };
            corr.extend(std::iter::repeat_n(v, 1 + (k as usize * 13) % 40));
        }
        // Quase tudo 0; os outros valores em ordem de ocorrência (1, 2, 3...), às vezes repetidos.
        let mut esp = vec![0u64; 50_000];
        let mut prox = 1u64;
        for i in (0..50_000).step_by(7) {
            esp[i] = if i % 5 == 0 && prox > 1 { 1 + (i as u64 % (prox - 1)) } else { prox += 1; prox - 1 };
        }
        for vals in [&corr, &esp] {
            for f in [
                Formato::Rle,
                Formato::Esparso,
                Formato::Corridas(Plano::Bitpack),
                Formato::Corridas(Plano::Ocorrencia),
                Formato::Corridas(Plano::OcorrenciaVar),
                Formato::RleCol(Plano::Ocorrencia),
                Formato::RleCol(Plano::OcorrenciaVar),
                Formato::EsparsoCol(Plano::Bitpack),
            ] {
                let mut e = Escritor::default();
                escrever_formato(&mut e, vals, f);
                let (c, fim) = Coluna::abrir(Regiao::new(&e.buf, 0), 0);
                assert_eq!(fim, e.buf.len());
                assert_eq!(c.formato(), f);
                let mut r = Rastro::desligado();
                for (i, &v) in vals.iter().enumerate() {
                    assert_eq!(c.get(i as u64, &mut r), v, "{f:?} linha {i}");
                }
            }
        }
        let mut e = Escritor::default();
        escrever_formato(&mut e, &esp, Formato::EsparsoCol(Plano::Ocorrencia));
        let (c, _) = Coluna::abrir(Regiao::new(&e.buf, 0), 0);
        let mut r = Rastro::desligado();
        for (i, &v) in esp.iter().enumerate() {
            assert_eq!(c.get(i as u64, &mut r), v, "linha {i}");
        }
    }
}
