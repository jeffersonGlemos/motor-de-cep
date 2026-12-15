// Investigação: tempo de cada etapa da consulta direto do arquivo (mmap), em lote.
// uso: cargo run --release --example etapas -- base.cep ceps.tsv [rodadas]
use cep_motor::Motor;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = std::fs::File::open(&a[1]).unwrap();
    let mm = unsafe { memmap2::Mmap::map(&f).unwrap() };
    let m = Motor::abrir(&mm).unwrap();
    let tsv = std::fs::read_to_string(&a[2]).unwrap();
    let ceps: Vec<u32> = tsv.lines().map(|l| l.split('\t').next().unwrap().parse().unwrap()).collect();
    let mut x = 0x2545F4914F6CDD1Du64;
    // 4º argumento: sortear só entre os N primeiros CEPs sorteados (cache quente).
    let distintos: usize = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
    let ceps: Vec<u32> = if distintos < ceps.len() {
        let mut y = 0x9E3779B97F4A7C15u64;
        (0..distintos).map(|_| { y ^= y << 13; y ^= y >> 7; y ^= y << 17; ceps[(y % ceps.len() as u64) as usize] }).collect()
    } else { ceps };
    let q: Vec<u32> = (0..500_000)
        .map(|_| {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            ceps[(x % ceps.len() as u64) as usize]
        })
        .collect();
    let rodadas: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);
    m.perfil_etapas(&q[..50_000]);
    // Fica o menor de cada etapa entre as rodadas (menos ruído da máquina).
    let mut melhor: Vec<(&str, f64)> = Vec::new();
    for _ in 0..rodadas {
        let v = m.perfil_etapas(&q);
        if melhor.is_empty() { melhor = v } else {
            for (b, x) in melhor.iter_mut().zip(v) { b.1 = b.1.min(x.1); }
        }
    }
    let soma: f64 = melhor.iter().filter(|e| e.0 != "consulta inteira").map(|e| e.1).sum();
    for (n, t) in &melhor { println!("{n:<20} {t:>7.1} ns"); }
    println!("{:<20} {soma:>7.1} ns", "soma das etapas");
}
