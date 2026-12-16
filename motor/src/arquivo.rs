//! O arquivo da base: construção (com cada técnica ligável, para medir o ganho de cada uma)
//! e leitura direto dos bytes (mmap), sem carregar nada na memória.
//!
//! Layout: cabeçalho (assinatura, versão, técnicas, contagens) e as seções em sequência,
//! cada uma alinhada a 8 bytes: chaves, logradouro, complemento, bairro, município (só sem faixas),
//! nomes dos municípios e faixas (só com faixas).

use std::collections::HashMap;

use crate::bits::{Escritor, Regiao};
use crate::coluna::{self, Coluna, ColunaTextos};
use crate::complemento;
use crate::dicionario::{self, Dicionario};
use crate::elias_fano::{self, EliasFano};
use crate::lacunas::{self, Lacunas};
use crate::inteiros::{self, Inteiros};
use crate::rastro::Rastro;

const ASSINATURA: &[u8; 8] = b"CEPMOTOR";
/// 6: a integração das otimizações (dicionário e colunas da branch E, corridas, complemento
/// por contexto e ids variáveis da branch C). Os formatos 4 e 5 das branches não abrem mais.
const VERSAO: u64 = 6;
/// Todo CEP tem 8 dígitos: o universo das chaves é 10⁸.
pub const UNIVERSO: u64 = 100_000_000;

#[derive(Debug, Clone)]
pub struct Registro {
    pub cep: u32,
    pub logradouro: String,
    /// Complemento do logradouro ("lado ímpar", "até 999"...); vazio na maioria dos CEPs.
    pub complemento: String,
    pub bairro: String,
    pub municipio: u32,
    /// CEP geral de localidade: sem logradouro próprio; fica só na faixa do município.
    pub geral: bool,
}

#[derive(Debug, Clone)]
pub struct Municipio {
    pub id: u32,
    pub nome: String,
    pub uf: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tecnicas {
    pub dicionario: bool,
    pub front_coding: bool,
    pub huffman: bool,
    /// Huffman por palavra nos dicionários em que ele ganha do Huffman por caractere.
    pub palavras: bool,
    pub colunas: bool,
    pub elias_fano: bool,
    pub faixas: bool,
    /// Dicionário na ordem em que os textos aparecem nos CEPs, quando isso deixa coluna e
    /// dicionário menores (a linha com texto novo não guarda id).
    pub ocorrencia: bool,
    /// Chaves pelas diferenças entre CEPs vizinhos, com Huffman, no lugar do Elias-Fano.
    pub lacunas: bool,
    /// Previsão pelo contexto: o que se deduz do vizinho não é guardado (o "/B" = A + 1 dos
    /// complementos).
    pub contexto: bool,
    /// Lacunas com 8 tabelas de Huffman escolhidas pela lacuna anterior e índice dos blocos em
    /// Elias-Fano: −224 KB nas chaves por ~20 ns a mais na busca da linha (pagos pelos ganhos de
    /// velocidade da integração; ver o commit).
    pub lacunas_contexto: bool,
}

impl Tecnicas {
    pub fn todas() -> Self {
        Self {
            dicionario: true,
            front_coding: true,
            huffman: true,
            palavras: true,
            colunas: true,
            elias_fano: true,
            faixas: true,
            ocorrencia: true,
            lacunas: true,
            contexto: true,
            lacunas_contexto: true,
        }
    }
    fn bits(&self) -> u64 {
        [
            self.dicionario,
            self.front_coding,
            self.colunas,
            self.elias_fano,
            self.faixas,
            self.huffman,
            self.palavras,
            self.ocorrencia,
            self.lacunas,
            self.contexto,
            self.lacunas_contexto,
        ]
            .iter()
            .enumerate()
            .map(|(i, &b)| (b as u64) << i)
            .sum()
    }
    fn de_bits(b: u64) -> Self {
        let l = |i: u32| (b >> i) & 1 == 1;
        Self {
            dicionario: l(0),
            front_coding: l(1),
            colunas: l(2),
            elias_fano: l(3),
            faixas: l(4),
            huffman: l(5),
            palavras: l(6),
            ocorrencia: l(7),
            lacunas: l(8),
            contexto: l(9),
            lacunas_contexto: l(10),
        }
    }
}

/// Faixas: corridas máximas de CEPs consecutivos (na ordem) do mesmo município.
pub fn calcular_faixas(registros: &[Registro]) -> Vec<(u32, u32, u32)> {
    let mut f: Vec<(u32, u32, u32)> = Vec::new();
    for r in registros {
        match f.last_mut() {
            Some(u) if u.2 == r.municipio => u.1 = r.cep,
            _ => f.push((r.cep, r.cep, r.municipio)),
        }
    }
    f
}

#[derive(Debug, Default)]
pub struct Construcao {
    pub bytes: Vec<u8>,
    pub secoes: Vec<(&'static str, usize)>,
    pub formatos: Vec<(&'static str, &'static str)>,
    /// Bytes de cada parte de uma seção (coluna de ids e dicionário), para medir.
    pub detalhes: Vec<(String, usize)>,
    pub linhas: usize,
    pub faixas: usize,
}

/// Monta o arquivo. `registros` precisa estar em ordem de CEP, sem repetição.
pub fn construir(registros: &[Registro], municipios: &[Municipio], t: Tecnicas) -> Construcao {
    assert!(registros.windows(2).all(|w| w[0].cep < w[1].cep), "registros fora de ordem ou repetidos");
    let mut c = Construcao::default();
    let mut e = Escritor::default();

    // Municípios: "Nome/UF", só os que aparecem na base.
    let usados: std::collections::HashSet<u32> = registros.iter().map(|r| r.municipio).collect();
    let por_id: HashMap<u32, &Municipio> = municipios.iter().map(|m| (m.id, m)).collect();
    let nome_mun = |id: u32| -> String {
        let m = por_id.get(&id).unwrap_or_else(|| panic!("município {id} sem nome"));
        format!("{}/{}", m.nome, m.uf)
    };
    let nomes_mun = dicionario::ordenar(usados.iter().map(|&id| nome_mun(id)));
    let id_mun: HashMap<u32, u64> = usados
        .iter()
        .map(|&id| (id, nomes_mun.binary_search(&nome_mun(id)).unwrap() as u64))
        .collect();

    let linhas: Vec<&Registro> = registros.iter().filter(|r| !(t.faixas && r.geral)).collect();
    c.linhas = linhas.len();
    let logrs: Vec<&str> = linhas.iter().map(|r| if r.geral { "" } else { r.logradouro.as_str() }).collect();
    let bairros: Vec<&str> = linhas.iter().map(|r| if r.geral { "" } else { r.bairro.as_str() }).collect();
    let comps_compactados: Vec<String> = if t.contexto && t.dicionario && std::env::var("CEP_SEM_COMPL").is_err() {
        linhas.iter().map(|r| if r.geral { String::new() } else { complemento::compactar(&r.complemento) }).collect()
    } else {
        Vec::new()
    };
    let comps: Vec<&str> = if comps_compactados.is_empty() {
        linhas.iter().map(|r| if r.geral { "" } else { r.complemento.as_str() }).collect()
    } else {
        comps_compactados.iter().map(|s| s.as_str()).collect()
    };

    e.bytes(ASSINATURA);
    e.u64(VERSAO);
    e.u64(t.bits());
    e.u64(linhas.len() as u64);
    e.u64(registros.len() as u64);
    c.secoes.push(("cabeçalho", e.len()));

    // Chaves.
    let antes = e.len();
    let ceps: Vec<u64> = linhas.iter().map(|r| r.cep as u64).collect();
    if t.lacunas {
        lacunas::escrever(&mut e, &ceps, UNIVERSO, lacunas::bloco(), t.lacunas_contexto);
    } else if t.elias_fano {
        elias_fano::escrever(&mut e, &ceps, UNIVERSO);
    } else {
        inteiros::escrever(&mut e, &ceps, t.colunas);
    }
    c.secoes.push(("chaves", e.len() - antes));

    // Logradouro, complemento e bairro.
    for (nome, valores) in [("logradouro", &logrs), ("complemento", &comps), ("bairro", &bairros)] {
        let antes = e.len();
        if t.dicionario {
            let (fmt, col) = escrever_textos_dic(&mut e, valores, t, nome);
            c.formatos.push((nome, nome_formato(fmt)));
            c.detalhes.push((format!("{nome}: coluna ({})", nome_formato(fmt)), col));
            c.detalhes.push((format!("{nome}: dicionário"), e.len() - antes - col));
        } else {
            coluna::escrever_textos(&mut e, valores);
        }
        c.secoes.push((nome, e.len() - antes));
    }

    // Município por linha (sem faixas).
    if !t.faixas {
        let antes = e.len();
        let ids: Vec<u64> = linhas.iter().map(|r| id_mun[&r.municipio]).collect();
        let fmt = coluna::escrever(&mut e, &ids, t.colunas, "município");
        c.formatos.push(("município", nome_formato(fmt)));
        c.secoes.push(("município", e.len() - antes));
    }

    let antes = e.len();
    escrever_dicionario(&mut e, &nomes_mun, t, "município");
    c.secoes.push(("nomes dos municípios", e.len() - antes));

    if t.faixas {
        let antes = e.len();
        let f = calcular_faixas(registros);
        c.faixas = f.len();
        inteiros::escrever(&mut e, &f.iter().map(|x| x.0 as u64).collect::<Vec<_>>(), t.colunas);
        inteiros::escrever(&mut e, &f.iter().map(|x| x.1 as u64).collect::<Vec<_>>(), t.colunas);
        inteiros::escrever(&mut e, &f.iter().map(|x| id_mun[&x.2]).collect::<Vec<_>>(), t.colunas);
        c.secoes.push(("faixas", e.len() - antes));
    }

    c.bytes = e.buf;
    c
}

/// Coluna de ids e dicionário de um campo de texto. Com `ocorrencia`, monta também a versão
/// com o dicionário na ordem de 1ª aparição e fica com a menor.
fn escrever_textos_dic(e: &mut Escritor, valores: &[&str], t: Tecnicas, nome: &str) -> (coluna::Formato, usize) {
    let montar = |dic: Vec<String>| -> (Escritor, (coluna::Formato, usize)) {
        let pos: HashMap<&str, u64> = dic.iter().enumerate().map(|(i, s)| (s.as_str(), i as u64)).collect();
        let ids: Vec<u64> = valores.iter().map(|s| pos[s]).collect();
        let mut a = Escritor::default();
        let fmt = coluna::escrever(&mut a, &ids, t.colunas, nome);
        let col = a.len();
        escrever_dicionario(&mut a, &dic, t, nome);
        (a, (fmt, col))
    };
    let (mut melhor, mut fmt) = montar(dicionario::ordenar(valores.iter().map(|s| s.to_string())));
    if t.ocorrencia {
        // Ordem de 1ª aparição; e a variante com o texto mais comum na frente (o padrão do
        // esparso, que não entra na coluna interna: os outros ficam em ordem de ocorrência).
        let mut contagem: HashMap<&str, usize> = HashMap::new();
        for s in valores {
            *contagem.entry(s).or_insert(0) += 1;
        }
        let mais_comum = contagem.iter().max_by_key(|(s, n)| (**n, std::cmp::Reverse(**s))).map(|(s, _)| *s);
        for primeiro in [None, mais_comum] {
            let mut vistos = std::collections::HashSet::new();
            let ordem: Vec<String> =
                primeiro.into_iter().chain(valores.iter().copied()).filter(|s| vistos.insert(*s)).map(|s| s.to_string()).collect();
            let (b, f) = montar(ordem);
            if b.len() < melhor.len() {
                (melhor, fmt) = (b, f);
            }
        }
    }
    assert_eq!(e.len() % 8, 0, "coluna começa desalinhada");
    e.bytes(&melhor.buf);
    fmt
}

/// Dicionário com as técnicas ligadas; com `palavras`, fica o menor entre Huffman por
/// caractere e por palavra.
fn escrever_dicionario(e: &mut Escritor, dic: &[String], t: Tecnicas, nome: &str) {
    let bloco = bloco_huffman(nome);
    if !(t.huffman && t.palavras) {
        return dicionario::escrever(e, dic, t.front_coding, t.huffman, t.colunas, bloco);
    }
    let mut car = Escritor::default();
    dicionario::escrever_com(&mut car, dic, true, true, false, t.colunas, bloco);
    let mut pal = Escritor::default();
    dicionario::escrever_com(&mut pal, dic, true, true, true, t.colunas, bloco);
    if std::env::var("CEP_DEPURAR").is_ok() {
        eprintln!("dicionário {nome}: {} textos, caractere {} bytes, palavra {} bytes", dic.len(), car.len(), pal.len());
    }
    let melhor = if pal.len() < car.len() { pal } else { car };
    // Copiar mantém o alinhamento interno só se o destino também estiver alinhado em 8.
    assert_eq!(e.len() % 8, 0, "dicionário começa desalinhado");
    e.bytes(&melhor.buf);
}

/// Textos por bloco no dicionário com Huffman. O de ruas é o grande (5 MB): bloco maior
/// economiza espaço. Os de bairro e município são pequenos: bloco curto deixa a leitura rápida
/// quase sem custo de espaço. `CEP_BLOCO_RUAS` muda o das ruas (investigação).
fn bloco_huffman(dic: &str) -> usize {
    let (var, padrao) = match dic {
        "logradouro" => ("CEP_BLOCO_RUAS", BLOCO_RUAS),
        "complemento" => ("CEP_BLOCO_COMP", 4),
        "bairro" => ("CEP_BLOCO_BAIRRO", 4),
        // Municípios: 1 texto por bloco. O dicionário cresce 13 KB e o nome sai ~17 ns mais
        // rápido, o tempo que paga as lacunas com contexto (−224 KB).
        _ => ("CEP_BLOCO_MUN", 1),
    };
    std::env::var(var).ok().and_then(|v| v.parse().ok()).unwrap_or(padrao)
}

pub const BLOCO_RUAS: usize = 16;

fn nome_formato(f: coluna::Formato) -> &'static str {
    f.nome()
}

enum Chaves<'a> {
    Lacunas(Lacunas<'a>),
    Ef(EliasFano<'a>),
    Lista(Inteiros<'a>),
}

enum Textos<'a> {
    Dic { col: Coluna<'a>, dic: Dicionario<'a> },
    Cru(ColunaTextos<'a>),
}

struct Faixas<'a> {
    inicios: Inteiros<'a>,
    fins: Inteiros<'a>,
    mun: Inteiros<'a>,
}

pub struct Motor<'a> {
    pub tecnicas: Tecnicas,
    pub linhas: u64,
    pub ceps: u64,
    chaves: Chaves<'a>,
    logradouro: Textos<'a>,
    complemento: Textos<'a>,
    bairro: Textos<'a>,
    municipio: Option<Coluna<'a>>,
    nomes_mun: Dicionario<'a>,
    faixas: Option<Faixas<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultado {
    Endereco { logradouro: String, complemento: String, bairro: String, cidade: String, uf: String },
    Faixa { cidade: String, uf: String },
    Inexistente,
}

pub const PASSO_CHAVES: &str = "Lacunas com Huffman";
pub const PASSO_COLUNAS: &str = "RLE ou bitpack";
pub const PASSO_FAIXAS: &str = "Faixas de município";
pub const PASSO_TEXTOS: &str = "Front-coding e Huffman";

impl<'a> Motor<'a> {
    pub fn abrir(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.len() < 40 || &bytes[..8] != ASSINATURA {
            return Err("não é um arquivo do motor de CEP".into());
        }
        let reg = Regiao::new(bytes, 0);
        if reg.u64_cab(8) != VERSAO {
            return Err(format!("versão {} não suportada", reg.u64_cab(8)));
        }
        let t = Tecnicas::de_bits(reg.u64_cab(16));
        let linhas = reg.u64_cab(24);
        let ceps = reg.u64_cab(32);
        let mut pos = 40;

        let chaves = if t.lacunas {
            let (lc, p) = Lacunas::abrir(reg, pos);
            pos = p;
            Chaves::Lacunas(lc)
        } else if t.elias_fano {
            let (ef, p) = EliasFano::abrir(reg, pos);
            pos = p;
            Chaves::Ef(ef)
        } else {
            let (a, p) = Inteiros::abrir(reg, pos);
            pos = p;
            Chaves::Lista(a)
        };
        let abrir_textos = |pos: &mut usize| -> Textos<'a> {
            if t.dicionario {
                let (col, p) = Coluna::abrir(reg, *pos);
                let (dic, p) = Dicionario::abrir(reg, p);
                *pos = p;
                Textos::Dic { col, dic }
            } else {
                let (c, p) = ColunaTextos::abrir(reg, *pos);
                *pos = p;
                Textos::Cru(c)
            }
        };
        let logradouro = abrir_textos(&mut pos);
        let complemento = abrir_textos(&mut pos);
        let bairro = abrir_textos(&mut pos);
        let municipio = if t.faixas {
            None
        } else {
            let (c, p) = Coluna::abrir(reg, pos);
            pos = p;
            Some(c)
        };
        let (nomes_mun, p) = Dicionario::abrir(reg, pos);
        pos = p;
        let faixas = if t.faixas {
            let (inicios, p) = Inteiros::abrir(reg, pos);
            let (fins, p) = Inteiros::abrir(reg, p);
            let (mun, p) = Inteiros::abrir(reg, p);
            pos = p;
            Some(Faixas { inicios, fins, mun })
        } else {
            None
        };
        if pos != bytes.len() {
            return Err(format!("arquivo com {} bytes sobrando", bytes.len() as i64 - pos as i64));
        }
        Ok(Self { tecnicas: t, linhas, ceps, chaves, logradouro, complemento, bairro, municipio, nomes_mun, faixas })
    }

    pub fn formato_colunas(&self) -> Vec<(&'static str, &'static str)> {
        let mut v = Vec::new();
        if let Textos::Dic { col, .. } = &self.logradouro {
            v.push(("logradouro", col.nome_formato()));
        }
        if let Textos::Dic { col, .. } = &self.complemento {
            v.push(("complemento", col.nome_formato()));
        }
        if let Textos::Dic { col, .. } = &self.bairro {
            v.push(("bairro", col.nome_formato()));
        }
        v
    }

    fn linha(&self, cep: u64, r: &mut Rastro) -> Option<u64> {
        match &self.chaves {
            Chaves::Lacunas(lc) => lc.posicao(cep, r),
            Chaves::Ef(ef) => ef.posicao(cep, r),
            Chaves::Lista(a) => {
                let i = a.primeiro_maior(cep, r);
                (i > 0 && a.get(i - 1, r) == cep).then(|| i - 1)
            }
        }
    }

    fn faixa(&self, cep: u64, r: &mut Rastro) -> Option<u64> {
        let f = self.faixas.as_ref()?;
        let i = f.inicios.primeiro_maior(cep, r);
        if i == 0 || f.fins.get(i - 1, r) < cep {
            return None;
        }
        Some(f.mun.get(i - 1, r))
    }

    fn cidade_uf(&self, mun: u64, s: &mut Saida, r: &mut Rastro) {
        self.nomes_mun.texto_em(mun, &mut s.cidade, r);
        self.separar_uf(s);
    }

    /// "Nome/UF" em `s.cidade` vira cidade e UF.
    fn separar_uf(&self, s: &mut Saida) {
        s.uf.clear();
        if let Some(i) = s.cidade.rfind('/') {
            s.uf.push_str(&s.cidade[i + 1..]);
            s.cidade.truncate(i);
        }
    }

    /// Tudo decodificado, para o modo em memória (`quente`): CEP, ids e município de cada linha,
    /// os textos de cada dicionário e as faixas. Exige dicionário e faixas: um arquivo sem eles
    /// (ou com uma linha fora de toda faixa) devolve erro em vez de entrar em pânico, porque esta
    /// função roda dentro de outros processos pela FFI (ADR-0005).
    pub fn exportar(&self) -> Result<Exportado, String> {
        let r = &mut Rastro::desligado();
        let ceps: Vec<u64> = match &self.chaves {
            Chaves::Lacunas(lc) => lc.valores(),
            Chaves::Ef(ef) => ef.valores(),
            Chaves::Lista(a) => (0..a.n).map(|i| a.get(i, r)).collect(),
        };
        let campo = |t: &Textos| -> Result<(Vec<u32>, Vec<String>), String> {
            let Textos::Dic { col, dic } = t else { return Err("o modo em memória exige um arquivo com dicionário".to_string()) };
            let ids = (0..self.linhas).map(|i| col.get(i, &mut Rastro::desligado()) as u32).collect();
            let textos = (0..dic.len()).map(|i| dic.texto(i, &mut Rastro::desligado())).collect();
            Ok((ids, textos))
        };
        let mut complemento = campo(&self.complemento)?;
        if self.tecnicas.contexto {
            complemento.1.iter_mut().for_each(complemento::expandir);
        }
        let f = self.faixas.as_ref().ok_or("o modo em memória exige um arquivo com faixas")?;
        let faixas: Vec<(u32, u32, u32)> =
            (0..f.inicios.n).map(|i| (f.inicios.get(i, r) as u32, f.fins.get(i, r) as u32, f.mun.get(i, r) as u32)).collect();
        let municipio = ceps
            .iter()
            .map(|&c| self.faixa(c, r).map(|m| m as u32).ok_or_else(|| format!("CEP {c:08} fora de toda faixa")))
            .collect::<Result<_, _>>()?;
        let municipios = (0..self.nomes_mun.len()).map(|i| self.nomes_mun.texto(i, r)).collect();
        Ok(Exportado {
            ceps: ceps.into_iter().map(|c| c as u32).collect(),
            logradouro: campo(&self.logradouro)?,
            complemento,
            bairro: campo(&self.bairro)?,
            municipio,
            municipios,
            faixas,
        })
    }

    /// Investigação de desempenho: o id da coluna `campo` (0 logradouro, 1 complemento, 2 bairro)
    /// numa linha.
    pub fn id_coluna(&self, campo: usize, linha: u64) -> u64 {
        let t = [&self.logradouro, &self.complemento, &self.bairro][campo];
        match t {
            Textos::Dic { col, .. } => col.get(linha, &mut Rastro::desligado()),
            Textos::Cru(_) => 0,
        }
    }

    /// Investigação de desempenho: só a busca da linha.
    pub fn so_linha(&self, cep: u32) -> Option<u64> {
        self.linha(cep as u64, &mut Rastro::desligado())
    }

    /// Investigação de desempenho: linha, ids das colunas e município, sem decodificar textos.
    pub fn ate_ids(&self, cep: u32) -> Option<(u64, u64, u64)> {
        let r = &mut Rastro::desligado();
        let linha = self.linha(cep as u64, r)?;
        let id = |t: &Textos, r: &mut Rastro| match t {
            Textos::Dic { col, .. } => col.get(linha, r),
            Textos::Cru(_) => 0,
        };
        let a = id(&self.logradouro, r);
        let _ = id(&self.complemento, r);
        let b = id(&self.bairro, r);
        let m = match &self.municipio {
            Some(c) => c.get(linha, r),
            None => self.faixa(cep as u64, r).unwrap_or(0),
        };
        Some((a, b, m))
    }

    /// Investigação de desempenho: tempo médio (ns) de cada etapa da consulta, cada uma medida
    /// em lote sobre as mesmas consultas (as entradas de cada etapa são calculadas antes).
    pub fn perfil_etapas(&self, ceps: &[u32]) -> Vec<(&'static str, f64)> {
        use std::hint::black_box;
        use std::time::Instant;
        let r = &mut Rastro::desligado();
        let linhas: Vec<u64> = ceps.iter().map(|&c| self.linha(c as u64, r).unwrap_or(0)).collect();
        let ids = |t: &Textos| -> Vec<u64> {
            match t {
                Textos::Dic { col, .. } => linhas.iter().map(|&l| col.get(l, &mut Rastro::desligado())).collect(),
                Textos::Cru(_) => vec![0; linhas.len()],
            }
        };
        let (il, ic, ib) = (ids(&self.logradouro), ids(&self.complemento), ids(&self.bairro));
        let muns: Vec<u64> = ceps.iter().map(|&c| self.faixa(c as u64, r).unwrap_or(0)).collect();
        let n = ceps.len() as f64;
        let mut v = Vec::new();
        let mut medir = |nome: &'static str, f: &mut dyn FnMut(usize)| {
            let t = Instant::now();
            for i in 0..ceps.len() {
                f(i);
            }
            v.push((nome, t.elapsed().as_nanos() as f64 / n));
        };
        medir("chaves (lacunas)", &mut |i| { black_box(self.linha(black_box(ceps[i]) as u64, &mut Rastro::desligado())); });
        if let Textos::Dic { col: c, .. } = &self.logradouro {
            medir("coluna logradouro", &mut |i| { black_box(c.get(black_box(linhas[i]), &mut Rastro::desligado())); });
        }
        if let Textos::Dic { col: c, .. } = &self.complemento {
            medir("coluna complemento", &mut |i| { black_box(c.get(black_box(linhas[i]), &mut Rastro::desligado())); });
        }
        if let Textos::Dic { col: c, .. } = &self.bairro {
            medir("coluna bairro", &mut |i| { black_box(c.get(black_box(linhas[i]), &mut Rastro::desligado())); });
        }
        medir("faixa", &mut |i| { black_box(self.faixa(black_box(ceps[i]) as u64, &mut Rastro::desligado())); });
        for t in [&self.logradouro, &self.complemento, &self.bairro] {
            if let Textos::Dic { dic, .. } = t { eprintln!("dicionário: {:?}, {} textos", dic.formato(), dic.len()); }
        }
        eprintln!("municípios: {:?}", self.nomes_mun.formato());
        let mut s = String::new();
        for (nome, t, ids) in [("texto logradouro", &self.logradouro, &il), ("texto complemento", &self.complemento, &ic), ("texto bairro", &self.bairro, &ib)] {
            if let Textos::Dic { dic: d, .. } = t {
                medir(nome, &mut |i| { d.texto_em(black_box(ids[i]), &mut s, &mut Rastro::desligado()); black_box(&s); });
            }
        }
        medir("texto município", &mut |i| { self.nomes_mun.texto_em(black_box(muns[i]), &mut s, &mut Rastro::desligado()); black_box(&s); });
        let mut saida = Saida::default();
        medir("consulta inteira", &mut |i| { black_box(self.buscar_em(black_box(ceps[i]), &mut saida, &mut Rastro::desligado())); });
        v
    }

    pub fn buscar(&self, cep: u32, r: &mut Rastro) -> Resultado {
        let mut s = Saida::default();
        match self.buscar_em(cep, &mut s, r) {
            Tipo::Endereco => Resultado::Endereco {
                logradouro: s.logradouro,
                complemento: s.complemento,
                bairro: s.bairro,
                cidade: s.cidade,
                uf: s.uf,
            },
            Tipo::Faixa => Resultado::Faixa { cidade: s.cidade, uf: s.uf },
            Tipo::Inexistente => Resultado::Inexistente,
        }
    }

    /// Consulta escrevendo em `s` (reaproveita a memória entre consultas).
    ///
    /// A ordem é pensada para o processador esperar a memória várias vezes ao mesmo tempo, e
    /// não uma depois da outra: a faixa (que só depende do CEP) sai antes das chaves; depois os
    /// ids das colunas; depois `preparar` acha o bloco de cada um dos quatro dicionários e já pede
    /// as linhas de cache deles; só então os textos são decodificados.
    pub fn buscar_em(&self, cep: u32, s: &mut Saida, r: &mut Rastro) -> Tipo {
        let cep = cep as u64;
        let faixa = if r.esta_ligado() || self.municipio.is_some() { None } else { Some(self.faixa(cep, r)) };
        r.passo(PASSO_CHAVES);
        let Some(linha) = self.linha(cep, r) else {
            r.passo(PASSO_FAIXAS);
            return match faixa.unwrap_or_else(|| self.faixa(cep, r)) {
                Some(m) => {
                    r.passo(PASSO_TEXTOS);
                    self.cidade_uf(m, s, r);
                    Tipo::Faixa
                }
                None => Tipo::Inexistente,
            };
        };

        r.passo(PASSO_COLUNAS);
        let id = |t: &Textos, r: &mut Rastro| match t {
            Textos::Dic { col, .. } => col.get(linha, r),
            Textos::Cru(_) => 0,
        };
        let id_logr = id(&self.logradouro, r);
        let id_comp = id(&self.complemento, r);
        let id_bairro = id(&self.bairro, r);
        let mun = match &self.municipio {
            Some(c) => c.get(linha, r),
            None => {
                r.passo(PASSO_FAIXAS);
                faixa.unwrap_or_else(|| self.faixa(cep, r)).expect("toda linha está dentro de uma faixa")
            }
        };

        r.passo(PASSO_TEXTOS);
        let preparar = |t: &Textos, id: u64, r: &mut Rastro| match t {
            Textos::Dic { dic, .. } => dic.preparar(id, r),
            Textos::Cru(_) => 0,
        };
        let p_logr = preparar(&self.logradouro, id_logr, r);
        let p_comp = preparar(&self.complemento, id_comp, r);
        let p_bairro = preparar(&self.bairro, id_bairro, r);
        let p_mun = self.nomes_mun.preparar(mun, r);
        let texto = |t: &Textos, id: u64, p: u64, saida: &mut String, r: &mut Rastro| match t {
            Textos::Dic { dic, .. } => dic.texto_preparado(id, p, saida, r),
            Textos::Cru(c) => *saida = c.texto(linha, r),
        };
        texto(&self.logradouro, id_logr, p_logr, &mut s.logradouro, r);
        texto(&self.complemento, id_comp, p_comp, &mut s.complemento, r);
        if self.tecnicas.contexto && self.tecnicas.dicionario {
            complemento::expandir(&mut s.complemento);
        }
        texto(&self.bairro, id_bairro, p_bairro, &mut s.bairro, r);
        self.nomes_mun.texto_preparado(mun, p_mun, &mut s.cidade, r);
        self.separar_uf(s);
        if s.logradouro.is_empty() { Tipo::Faixa } else { Tipo::Endereco }
    }
}

/// O conteúdo do arquivo decodificado (ver `Motor::exportar`).
pub struct Exportado {
    pub ceps: Vec<u32>,
    /// (id de cada linha, textos do dicionário).
    pub logradouro: (Vec<u32>, Vec<String>),
    pub complemento: (Vec<u32>, Vec<String>),
    pub bairro: (Vec<u32>, Vec<String>),
    pub municipio: Vec<u32>,
    /// "Nome/UF".
    pub municipios: Vec<String>,
    /// (1º CEP, último CEP, município).
    pub faixas: Vec<(u32, u32, u32)>,
}

/// Campos de uma consulta, reaproveitados entre consultas.
#[derive(Default, Debug)]
pub struct Saida {
    pub logradouro: String,
    pub complemento: String,
    pub bairro: String,
    pub cidade: String,
    pub uf: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Endereco,
    Faixa,
    Inexistente,
}

#[cfg(test)]
mod testes {
    use super::*;

    fn base() -> (Vec<Registro>, Vec<Municipio>) {
        let m = vec![
            Municipio { id: 3550308, nome: "São Paulo".into(), uf: "SP".into() },
            Municipio { id: 3128709, nome: "Guaxupé".into(), uf: "MG".into() },
            Municipio { id: 3304557, nome: "Rio de Janeiro".into(), uf: "RJ".into() },
        ];
        let reg = |cep, l: &str, b: &str, mun, geral| Registro {
            cep,
            logradouro: l.into(),
            complemento: if cep == 1310200 { "lado par".into() } else { String::new() },
            bairro: b.into(),
            municipio: mun,
            geral,
        };
        let mut r = vec![
            reg(1310100, "AVENIDA PAULISTA", "BELA VISTA", 3550308, false),
            reg(1310200, "AVENIDA PAULISTA", "BELA VISTA", 3550308, false),
            reg(4538133, "AVENIDA BRIGADEIRO FARIA LIMA", "ITAIM BIBI", 3550308, false),
            reg(22021001, "AVENIDA ATLANTICA", "COPACABANA", 3304557, false),
            reg(37800000, "RUA QUALQUER", "CENTRO", 3128709, true),
            reg(37800010, "RUA DOUTOR ARNALDO", "CENTRO", 3128709, false),
            reg(37809000, "RUA DOUTOR ALBERTO", "VILA", 3128709, false),
        ];
        r.sort_by_key(|x| x.cep);
        (r, m)
    }

    #[test]
    fn todas_as_combinacoes_de_tecnicas_respondem_igual() {
        let (regs, muns) = base();
        let mut referencia: Option<Vec<Resultado>> = None;
        for bits in 0..2048u64 {
            let t = Tecnicas::de_bits(bits);
            if (!t.dicionario && (t.front_coding || t.ocorrencia)) || (t.huffman && !t.front_coding) || (t.palavras && !t.huffman) {
                continue;
            }
            let c = construir(&regs, &muns, t);
            let m = Motor::abrir(&c.bytes).unwrap();
            assert_eq!(m.tecnicas, t);
            let mut r = Rastro::desligado();
            let res: Vec<Resultado> = regs.iter().map(|x| m.buscar(x.cep, &mut r)).collect();
            match &referencia {
                None => referencia = Some(res),
                Some(refe) => assert_eq!(&res, refe, "técnicas {t:?}"),
            }
        }
        let refe = referencia.unwrap();
        assert_eq!(
            refe[0],
            Resultado::Endereco {
                logradouro: "AVENIDA PAULISTA".into(),
                complemento: String::new(),
                bairro: "BELA VISTA".into(),
                cidade: "São Paulo".into(),
                uf: "SP".into()
            }
        );
        assert!(matches!(&refe[1], Resultado::Endereco { complemento, .. } if complemento == "lado par"));
        assert!(matches!(&refe[4], Resultado::Faixa { cidade, .. } if cidade == "Guaxupé"));
    }

    #[test]
    fn cep_ausente_dentro_e_fora_de_faixa() {
        let (regs, muns) = base();
        let c = construir(&regs, &muns, Tecnicas::todas());
        let m = Motor::abrir(&c.bytes).unwrap();
        let mut r = Rastro::desligado();
        assert!(matches!(m.buscar(37805555, &mut r), Resultado::Faixa { .. }));
        assert_eq!(m.buscar(99999999, &mut r), Resultado::Inexistente);
        assert_eq!(m.buscar(0, &mut r), Resultado::Inexistente);
        assert_eq!(c.faixas, 3); // São Paulo (01310100 a 04538133), Rio de Janeiro e Guaxupé
    }

    #[test]
    fn rastro_registra_os_passos() {
        let (regs, muns) = base();
        let c = construir(&regs, &muns, Tecnicas::todas());
        let m = Motor::abrir(&c.bytes).unwrap();
        let mut r = Rastro::ligado();
        m.buscar(1310100, &mut r);
        let passos: Vec<String> = r.bytes_por_passo().into_iter().map(|(n, _)| n).collect();
        assert_eq!(passos, [PASSO_CHAVES, PASSO_COLUNAS, PASSO_FAIXAS, PASSO_TEXTOS]);
        assert!(r.bytes_por_passo().iter().all(|(_, b)| *b > 0));
    }
}
