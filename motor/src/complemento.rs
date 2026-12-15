//! Complementos ("de 691/692 a 1398/1399", "de 525 ao fim - lado ímpar") têm muito texto que
//! se deduz do resto: em "A/B" o B quase sempre é A + 1 (os dois lados da rua). Antes de ir para
//! o dicionário, o "/B" previsível vira um byte de controle; na leitura ele volta.
//!
//! Só vira marcador o B escrito sem zeros à esquerda e igual a A + 1, com A também sem zeros à
//! esquerda ("00398/399" fica como está): assim a volta é exata.

/// Marca "/(número anterior + 1)".
const SEGUINTE: u8 = 0x01;

/// Troca cada "/B" previsível pelo marcador.
pub fn compactar(s: &str) -> String {
    assert!(!s.bytes().any(|b| b == SEGUINTE), "complemento com byte de controle: {s:?}");
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'/' {
            if let (Some(a), Some((num, fim))) = (numero_antes(&out), numero_em(b, i + 1)) {
                if num == a + 1 {
                    out.push(SEGUINTE);
                    i = fim;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).expect("só troca bytes ASCII")
}

/// Desfaz `compactar` no próprio texto.
pub fn expandir(s: &mut String) {
    if !s.as_bytes().contains(&SEGUINTE) {
        return;
    }
    let mut out: Vec<u8> = Vec::with_capacity(s.len() + 8);
    for &c in s.as_bytes() {
        if c == SEGUINTE {
            let a = numero_antes(&out).expect("marcador sem número antes");
            out.push(b'/');
            out.extend_from_slice((a + 1).to_string().as_bytes());
        } else {
            out.push(c);
        }
    }
    *s = String::from_utf8(out).expect("só troca bytes ASCII");
}

/// Número canônico (sem zero à esquerda) que termina no fim de `b`, se houver.
fn numero_antes(b: &[u8]) -> Option<u64> {
    let n = b.iter().rev().take_while(|c| c.is_ascii_digit()).count();
    canonico(&b[b.len() - n..])
}

/// Número canônico que começa em `i`, até o fim dos dígitos; devolve também onde termina.
fn numero_em(b: &[u8], i: usize) -> Option<(u64, usize)> {
    let n = b[i.min(b.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    canonico(&b[i..i + n]).map(|v| (v, i + n))
}

fn canonico(d: &[u8]) -> Option<u64> {
    if d.is_empty() || d.len() > 18 || (d[0] == b'0' && d.len() > 1) {
        return None;
    }
    std::str::from_utf8(d).ok()?.parse().ok()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta() {
        for s in [
            "",
            "de 691/692 a 1398/1399",
            "de 00398/399 a 984/00985",
            "até 9/10",
            "de 0/1 ao fim",
            "1/3",
            "/5",
            "5/",
            "(Lot Jd Flores)",
            "de 99999/100000 - lado ímpar",
            "Quadra 1/2/3",
        ] {
            let c = compactar(s);
            let mut v = c.clone();
            expandir(&mut v);
            assert_eq!(v, s, "compactado: {c:?}");
        }
        assert_eq!(compactar("de 691/692 a 1398/1399"), "de 691\u{1} a 1398\u{1}");
        assert_eq!(compactar("de 00398/399"), "de 00398/399");
    }
}
