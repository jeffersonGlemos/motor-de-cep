// Bancada A/B: abre um arquivo do motor e mede a consulta direto do arquivo (mmap).
// uso: bancada base.cep ceps.tsv [rodadas]  ->  linhas "p50 p99 lote" por rodada
use cep_motor::{Motor, Rastro, Saida};
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = std::fs::File::open(&a[1]).unwrap();
    let mm = unsafe { memmap2::Mmap::map(&f).unwrap() };
    let m = Motor::abrir(&mm).unwrap();
    let tsv = std::fs::read_to_string(&a[2]).unwrap();
    let mut ceps: Vec<u32> = tsv.lines().map(|l| l.split('\t').next().unwrap().parse().unwrap()).collect();
    ceps.sort_unstable();
    let mut x = 0x2545F4914F6CDD1Du64;
    let q: Vec<u32> = (0..200_000).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; ceps[(x % ceps.len() as u64) as usize] }).collect();
    let rodadas: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let mut s = Saida::default();
    let mut r = Rastro::desligado();
    for &c in &q { std::hint::black_box(m.buscar_em(c, &mut s, &mut r)); }
    for _ in 0..rodadas {
        let mut t = Vec::with_capacity(q.len());
        for &c in &q {
            let t0 = Instant::now();
            std::hint::black_box(m.buscar_em(std::hint::black_box(c), &mut s, &mut r));
            t.push(t0.elapsed().as_nanos() as u64);
        }
        t.sort_unstable();
        let t0 = Instant::now();
        for &c in &q { std::hint::black_box(m.buscar_em(std::hint::black_box(c), &mut s, &mut r)); }
        let lote = t0.elapsed().as_nanos() as f64 / q.len() as f64;
        println!("{} {} {:.1}", t[t.len() / 2], t[t.len() * 99 / 100], lote);
    }
}
