//! Modo em memória ("quente"): o arquivo compacto é decodificado uma vez na abertura e a
//! consulta passa a ser só aritmética e 3 ou 4 leituras de memória, sem decodificar nada.
//!
//! Arranjo pensado para o cache do processador: são só 3 leituras dependentes por consulta.
//! 1. Índice em baldes de 256 CEPs: `inicio[cep >> 8]` e o vizinho dizem onde estão as linhas do
//!    balde (em média 3).
//! 2. Cada linha é um registro de 16 bytes (4 por linha de cache de 64 bytes, alinhado): o byte de
//!    baixo do CEP, o município e onde está cada texto. As poucas linhas de um balde são contíguas.
//! 3. Os textos, descompactados, cada um precedido do tamanho: o registro aponta direto para o
//!    texto, sem tabela de deslocamentos no meio. As 3 leituras de texto saem em paralelo.

use cep_motor::arquivo::{Exportado, Saida, Tipo, UNIVERSO};

const BALDE: u32 = 8;

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct Linha {
    baixo: u8,
    _folga: u8,
    municipio: u16,
    logradouro: u32,
    complemento: u32,
    bairro: u32,
}

/// Textos descompactados, cada um como [tamanho: 1 byte][bytes]; o texto é achado pela posição
/// do seu tamanho.
struct Textos {
    bytes: Vec<u8>,
}

impl Textos {
    /// Devolve os textos e a posição de cada um.
    fn novo(textos: &[String]) -> (Self, Vec<u32>) {
        let mut bytes = Vec::with_capacity(textos.iter().map(|t| t.len() + 1).sum());
        let mut pos = Vec::with_capacity(textos.len());
        for t in textos {
            pos.push(u32::try_from(bytes.len()).expect("textos passam de 4 GB"));
            bytes.push(u8::try_from(t.len()).unwrap_or_else(|_| panic!("texto com mais de 255 bytes: {t}")));
            bytes.extend_from_slice(t.as_bytes());
        }
        bytes.extend_from_slice(&[0; 64]); // folga para a cópia rápida do harness
        (Self { bytes }, pos)
    }

    #[inline(always)]
    fn get(&self, p: u32) -> &str {
        let p = p as usize;
        let n = self.bytes[p] as usize;
        // Os bytes vieram de `String`s inteiras e cada fatia vai de uma fronteira a outra.
        unsafe { std::str::from_utf8_unchecked(&self.bytes[p + 1..p + 1 + n]) }
    }
}

/// Resposta sem cópia: fatias dos textos em memória.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consulta<'a> {
    Endereco { logradouro: &'a str, complemento: &'a str, bairro: &'a str, cidade: &'a str, uf: &'a str },
    Faixa { cidade: &'a str, uf: &'a str },
    Inexistente,
}

pub struct Quente {
    inicio: Vec<u32>,
    linhas: Vec<Linha>,
    logradouro: Textos,
    complemento: Textos,
    bairro: Textos,
    /// Por município: (posição da cidade, posição da UF) em `municipios`.
    cidade_uf: Vec<(u32, u32)>,
    municipios: Textos,
    faixas: Vec<(u32, u32, u16)>,
}

impl Quente {
    pub fn novo(x: Exportado) -> Self {
        let n = x.ceps.len();
        let baldes = (UNIVERSO >> BALDE) as usize + 1;
        let mut inicio = Vec::with_capacity(baldes + 1);
        let mut i = 0usize;
        for b in 0..=baldes as u64 {
            while i < n && ((x.ceps[i] as u64) >> BALDE) < b {
                i += 1;
            }
            inicio.push(i as u32);
        }
        let u16_ = |v: u32, campo: &str| u16::try_from(v).unwrap_or_else(|_| panic!("{campo}: id {v} não cabe em 16 bits"));
        let (logradouro, p_logr) = Textos::novo(&x.logradouro.1);
        let (complemento, p_comp) = Textos::novo(&x.complemento.1);
        let (bairro, p_bairro) = Textos::novo(&x.bairro.1);
        let linhas = (0..n)
            .map(|i| Linha {
                baixo: x.ceps[i] as u8,
                _folga: 0,
                municipio: u16_(x.municipio[i], "município"),
                logradouro: p_logr[x.logradouro.0[i] as usize],
                complemento: p_comp[x.complemento.0[i] as usize],
                bairro: p_bairro[x.bairro.0[i] as usize],
            })
            .collect();
        let partes: Vec<String> = x
            .municipios
            .iter()
            .flat_map(|m| {
                let (c, u) = m.rsplit_once('/').unwrap_or((m.as_str(), ""));
                [c.to_string(), u.to_string()]
            })
            .collect();
        let (municipios, p_mun) = Textos::novo(&partes);
        Self {
            inicio,
            linhas,
            logradouro,
            complemento,
            bairro,
            cidade_uf: p_mun.chunks(2).map(|c| (c[0], c[1])).collect(),
            municipios,
            faixas: x.faixas.iter().map(|&(a, b, m)| (a, b, u16_(m, "município"))).collect(),
        }
    }

    /// Memória ocupada pelas estruturas (bytes).
    pub fn memoria(&self) -> usize {
        self.inicio.len() * 4
            + self.linhas.len() * std::mem::size_of::<Linha>()
            + [&self.logradouro, &self.complemento, &self.bairro, &self.municipios].iter().map(|t| t.bytes.len()).sum::<usize>()
            + self.cidade_uf.len() * 8
            + self.faixas.len() * std::mem::size_of::<(u32, u32, u16)>()
    }

    #[inline(always)]
    fn linha(&self, cep: u32) -> Option<usize> {
        if cep as u64 >= UNIVERSO {
            return None;
        }
        let b = (cep >> BALDE) as usize;
        let (a, z) = (self.inicio[b] as usize, self.inicio[b + 1] as usize);
        let alvo = cep as u8;
        self.linhas[a..z].iter().position(|l| l.baixo == alvo).map(|p| a + p)
    }

    #[inline(always)]
    fn cidade_uf(&self, m: usize) -> (&str, &str) {
        let (c, u) = self.cidade_uf[m];
        (self.municipios.get(c), self.municipios.get(u))
    }

    fn faixa(&self, cep: u32) -> Option<u16> {
        let i = self.faixas.partition_point(|f| f.0 <= cep);
        (i > 0 && self.faixas[i - 1].1 >= cep).then(|| self.faixas[i - 1].2)
    }

    #[inline]
    pub fn buscar(&self, cep: u32) -> Consulta<'_> {
        match self.linha(cep) {
            Some(i) => {
                let l = self.linhas[i];
                let logradouro = self.logradouro.get(l.logradouro);
                let (cidade, uf) = self.cidade_uf(l.municipio as usize);
                if logradouro.is_empty() {
                    return Consulta::Faixa { cidade, uf };
                }
                Consulta::Endereco {
                    logradouro,
                    complemento: self.complemento.get(l.complemento),
                    bairro: self.bairro.get(l.bairro),
                    cidade,
                    uf,
                }
            }
            None => match self.faixa(cep) {
                Some(m) => {
                    let (cidade, uf) = self.cidade_uf(m as usize);
                    Consulta::Faixa { cidade, uf }
                }
                None => Consulta::Inexistente,
            },
        }
    }

    /// Como `Motor::buscar_em`: copia os textos para `s` (comparação justa com o modo arquivo).
    pub fn buscar_em(&self, cep: u32, s: &mut Saida) -> Tipo {
        let copiar = |d: &mut String, o: &str| {
            d.clear();
            d.push_str(o);
        };
        match self.buscar(cep) {
            Consulta::Endereco { logradouro, complemento, bairro, cidade, uf } => {
                copiar(&mut s.logradouro, logradouro);
                copiar(&mut s.complemento, complemento);
                copiar(&mut s.bairro, bairro);
                copiar(&mut s.cidade, cidade);
                copiar(&mut s.uf, uf);
                Tipo::Endereco
            }
            Consulta::Faixa { cidade, uf } => {
                copiar(&mut s.cidade, cidade);
                copiar(&mut s.uf, uf);
                Tipo::Faixa
            }
            Consulta::Inexistente => Tipo::Inexistente,
        }
    }
}

