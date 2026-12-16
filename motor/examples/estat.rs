// Investigação: números da base exportada que decidem o layout em memória.
use cep_motor::Motor;
fn main() {
    let f = std::fs::File::open(std::env::args().nth(1).unwrap()).unwrap();
    let mm = unsafe { memmap2::Mmap::map(&f).unwrap() };
    let x = Motor::abrir(&mm).unwrap().exportar().unwrap();
    let n = x.ceps.len();
    println!("linhas {n}, municípios {}, faixas {}", x.municipios.len(), x.faixas.len());
    for (nome, c) in [("logradouro", &x.logradouro), ("complemento", &x.complemento), ("bairro", &x.bairro)] {
        let bytes: usize = c.1.iter().map(|t| t.len() + 1).sum();
        let vazios = c.0.iter().filter(|&&i| c.1[i as usize].is_empty()).count();
        let mut uso = vec![0u32; c.1.len()];
        for &i in &c.0 { uso[i as usize] += 1; }
        let unicos = uso.iter().filter(|&&u| u == 1).count();
        let maxlen = c.1.iter().map(|t| t.len()).max().unwrap();
        let media_linha: f64 = c.0.iter().map(|&i| c.1[i as usize].len() as f64).sum::<f64>() / n as f64;
        println!("{nome:12} distintos {:>8} arena {:>9} B, linhas vazias {vazios:>8}, usados 1x {unicos:>8}, maior {maxlen}, média por linha {media_linha:.1}", c.1.len(), bytes);
    }
    let mut pares = std::collections::HashSet::new();
    for i in 0..n { pares.insert((x.bairro.0[i], x.municipio[i])); }
    println!("pares bairro×município {}", pares.len());
    let mut tri = std::collections::HashSet::new();
    for i in 0..n { tri.insert((x.logradouro.0[i], x.bairro.0[i], x.municipio[i])); }
    println!("trios logr×bairro×mun {}", tri.len());
    let mut t4 = std::collections::HashSet::new();
    for i in 0..n { t4.insert((x.logradouro.0[i], x.complemento.0[i], x.bairro.0[i], x.municipio[i])); }
    let mut cbm = std::collections::HashSet::new();
    for i in 0..n { cbm.insert((x.complemento.0[i], x.bairro.0[i], x.municipio[i])); }
    println!("trios comp×bairro×mun {}", cbm.len());
    let lb: usize = { let mut u = vec![0u32; x.logradouro.1.len()]; for &i in &x.logradouro.0 { u[i as usize]+=1; } x.logradouro.1.iter().zip(&u).filter(|&(_, &k)| k > 1).map(|(t, _)| t.len()+1).sum() };
    println!("arena dos logradouros usados 2+ vezes: {lb} B");
    println!("quádruplas (payload distintos) {}", t4.len());
    let mut hist = std::collections::BTreeMap::new();
    let mut b = 0; let mut cnt = 0u32;
    let mut baldes_ocupados = 0;
    for &c in &x.ceps { if c >> 8 != b { if cnt > 0 { *hist.entry(cnt).or_insert(0) += 1; baldes_ocupados += 1; } b = c >> 8; cnt = 0; } cnt += 1; }
    *hist.entry(cnt).or_insert(0) += 1;
    let mx = *hist.keys().last().unwrap();
    println!("baldes ocupados {baldes_ocupados}, maior balde {mx}");
    let mut acum = 0u64; let tot: u64 = hist.iter().map(|(k, v)| *k as u64 * *v as u64).sum();
    for (k, v) in &hist { acum += *k as u64 * *v as u64; if [1,2,4,8,16,32,64,128].contains(k) { println!("  linhas em baldes <= {k}: {:.1}%", acum as f64 * 100.0 / tot as f64); } }
    // Baldes de 16 bits (cep>>16): para índice de 2 níveis.
    let mut b16 = std::collections::HashSet::new();
    for &c in &x.ceps { b16.insert(c >> 16); }
    println!("blocos de 65536 ocupados {}", b16.len());
}
