//! Gera a base de exemplo dos testes e dos SDKs (7 CEPs, 3 municípios), sem dados dos Correios:
//!
//!   cargo run --release --example amostra -- testes/amostra.cep
//!   cargo run --release --example amostra -- testes/amostra-v2.cep v2
//!
//! A variante `v2` muda o logradouro de 01310-100: serve para testar `recarregar()`.
use cep_motor::{construir, Municipio, Registro, Tecnicas};

fn main() {
    let mut args = std::env::args().skip(1);
    let saida = args.next().expect("uso: amostra <saida.cep> [v2]");
    let v2 = args.next().as_deref() == Some("v2");
    let muns = vec![
        Municipio { id: 3550308, nome: "São Paulo".into(), uf: "SP".into() },
        Municipio { id: 3128709, nome: "Guaxupé".into(), uf: "MG".into() },
        Municipio { id: 3304557, nome: "Rio de Janeiro".into(), uf: "RJ".into() },
    ];
    let reg = |cep, l: &str, c: &str, b: &str, municipio, geral| Registro {
        cep,
        logradouro: l.into(),
        complemento: c.into(),
        bairro: b.into(),
        municipio,
        geral,
    };
    let paulista = if v2 { "AVENIDA PAULISTA (V2)" } else { "AVENIDA PAULISTA" };
    let regs = vec![
        reg(1310100, paulista, "", "BELA VISTA", 3550308, false),
        reg(1310200, "AVENIDA PAULISTA", "lado par", "BELA VISTA", 3550308, false),
        reg(4538133, "AVENIDA BRIGADEIRO FARIA LIMA", "", "ITAIM BIBI", 3550308, false),
        reg(22021001, "AVENIDA ATLÂNTICA", "", "COPACABANA", 3304557, false),
        reg(37800000, "", "", "", 3128709, true),
        reg(37800010, "RUA DOUTOR ARNALDO", "", "CENTRO", 3128709, false),
        reg(37809000, "RUA DOUTOR ALBERTO", "", "VILA", 3128709, false),
    ];
    let c = construir(&regs, &muns, Tecnicas::todas());
    std::fs::write(&saida, &c.bytes).expect("gravar");
    eprintln!("{saida}: {} bytes, {} linhas, {} faixas", c.bytes.len(), c.linhas, c.faixas);
}
