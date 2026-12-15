//! Registro das leituras feitas por uma consulta: quais bytes do arquivo cada passo tocou.

use std::collections::BTreeSet;

/// Anota leituras (deslocamento absoluto no arquivo, tamanho) por passo.
/// Desligado, não custa nada além de um teste de booleano.
#[derive(Default)]
pub struct Rastro {
    ligado: bool,
    passos: Vec<(String, Vec<(usize, usize)>)>,
}

impl Rastro {
    pub fn desligado() -> Self {
        Self::default()
    }

    pub fn ligado() -> Self {
        Self { ligado: true, passos: Vec::new() }
    }

    #[inline]
    pub fn esta_ligado(&self) -> bool {
        self.ligado
    }

    pub fn passo(&mut self, nome: &str) {
        if self.ligado {
            self.passos.push((nome.to_string(), Vec::new()));
        }
    }

    #[inline]
    pub fn leu(&mut self, inicio: usize, tamanho: usize) {
        if self.ligado {
            if let Some((_, l)) = self.passos.last_mut() {
                l.push((inicio, tamanho));
            }
        }
    }

    /// Bytes distintos lidos em cada passo, na ordem.
    pub fn bytes_por_passo(&self) -> Vec<(String, usize)> {
        self.passos.iter().map(|(n, l)| (n.clone(), bytes_distintos(l))).collect()
    }

    /// Páginas de memória distintas tocadas pela consulta inteira.
    pub fn paginas(&self, tamanho_pagina: usize) -> usize {
        let mut p = BTreeSet::new();
        for (_, l) in &self.passos {
            for &(i, t) in l {
                for pg in i / tamanho_pagina..=(i + t.max(1) - 1) / tamanho_pagina {
                    p.insert(pg);
                }
            }
        }
        p.len()
    }
}

fn bytes_distintos(l: &[(usize, usize)]) -> usize {
    let mut v: Vec<(usize, usize)> = l.iter().map(|&(i, t)| (i, i + t)).collect();
    v.sort_unstable();
    let mut total = 0;
    let mut fim_atual = 0;
    for (a, b) in v {
        let a = a.max(fim_atual);
        if b > a {
            total += b - a;
        }
        fim_atual = fim_atual.max(b);
    }
    total
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn junta_leituras_sobrepostas() {
        let mut r = Rastro::ligado();
        r.passo("a");
        r.leu(0, 8);
        r.leu(4, 8);
        r.leu(100, 1);
        assert_eq!(r.bytes_por_passo(), vec![("a".to_string(), 13)]);
        assert_eq!(r.paginas(16), 2);
    }
}
