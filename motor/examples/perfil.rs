// Investigação: tempo por etapa da consulta, medido em lote (sem o custo do relógio por chamada).
use cep_motor::{Motor, Rastro};
use std::time::Instant;

fn main() {
    let caminho = std::env::args().nth(1).expect("arquivo");
    let f = std::fs::File::open(&caminho).unwrap();
    let mm = unsafe { memmap2::Mmap::map(&f).unwrap() };
    let m = Motor::abrir(&mm).unwrap();
    // CEPs existentes: lidos do TSV para sortear.
    let tsv = std::fs::read_to_string(std::env::args().nth(2).expect("ceps.tsv")).unwrap();
    let ceps: Vec<u32> = tsv.lines().map(|l| l.split('\t').next().unwrap().parse().unwrap()).collect();
    let mut x = 0x2545F4914F6CDD1Du64;
    let q: Vec<u32> = (0..1_000_000)
        .map(|_| {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            ceps[(x % ceps.len() as u64) as usize]
        })
        .collect();
    let mut r = Rastro::desligado();
    for &c in &q[..100_000] { std::hint::black_box(m.buscar(c, &mut r)); }
    let t = Instant::now();
    for &c in &q { std::hint::black_box(m.buscar(c, &mut r)); }
    println!("consulta completa (lote): {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);
    let mut s = cep_motor::Saida::default();
    let t = Instant::now();
    for &c in &q { std::hint::black_box(m.buscar_em(c, &mut s, &mut r)); }
    println!("buscar_em (sem alocar):   {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);
    let t = Instant::now();
    for &c in &q { std::hint::black_box(m.so_linha(c)); }
    println!("só Elias-Fano (lote):     {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);
    let t = Instant::now();
    for &c in &q { std::hint::black_box(m.ate_ids(c)); }
    println!("EF + colunas + faixa:     {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);

    let t = Instant::now();
    let quente = cep_motor::Quente::novo(m.exportar().unwrap());
    println!("carga em memória:         {:.0} ms, {:.1} MB", t.elapsed().as_secs_f64() * 1e3, quente.memoria() as f64 / 1e6);
    for &c in &q[..100_000] { std::hint::black_box(quente.buscar(c)); }
    let t = Instant::now();
    for &c in &q { std::hint::black_box(quente.buscar(c)); }
    println!("quente, sem cópia:        {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);
    let t = Instant::now();
    for &c in &q { std::hint::black_box(quente.buscar_em(c, &mut s)); }
    println!("quente, buscar_em:        {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);
    let mut soma = 0usize;
    let t = Instant::now();
    quente.buscar_lote_em(&q, &mut s, |_, tp, s| soma += tp as usize + s.logradouro.len());
    std::hint::black_box(soma);
    println!("quente, lote em esteira:  {:.0} ns", t.elapsed().as_nanos() as f64 / q.len() as f64);
}
