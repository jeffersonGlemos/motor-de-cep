// Investigação: tamanho do dicionário em ordem alfabética contra ordem de 1ª ocorrência por CEP.
use cep_motor::bits::Escritor;
use cep_motor::dicionario;

fn main() {
    let tsv = std::fs::read_to_string(std::env::args().nth(1).expect("ceps.tsv")).unwrap();
    let mut rows: Vec<(u32, String, String, String)> = tsv
        .lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            (p[4] != "1").then(|| (p[0].parse().unwrap(), p[1].to_string(), p[2].to_string(), p.get(6).unwrap_or(&"").to_string()))
        })
        .collect();
    rows.sort_by_key(|r| r.0);
    for (nome, col) in [("rua", 1), ("bairro", 2), ("comp", 3)] {
        let txt = |r: &(u32, String, String, String)| match col { 1 => r.1.clone(), 2 => r.2.clone(), _ => r.3.clone() };
        let alfa = dicionario::ordenar(rows.iter().map(txt));
        let mut vistos = std::collections::HashSet::new();
        let ocorr: Vec<String> = rows.iter().map(txt).filter(|s| vistos.insert(s.clone())).collect();
        for bloco in [4usize, 16] {
            for (o, v) in [("alfabética", &alfa), ("ocorrência", &ocorr)] {
                let mut a = Escritor::default();
                dicionario::escrever_com(&mut a, v, true, true, false, true, bloco);
                let mut b = Escritor::default();
                dicionario::escrever_com(&mut b, v, true, true, true, true, bloco);
                println!("{nome:7} bloco {bloco:2} {o:11} letra {:>9} palavra {:>9}", a.len(), b.len());
            }
        }
    }
}
