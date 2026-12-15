// Gerador de carga leve para `cep servir`: N threads, cada uma com C conexões keep-alive,
// mandando P requisições por escrita (pipelining) e lendo as P respostas antes do próximo lote.
// Gasta pouca CPU por requisição, para a medida ser do servidor e não do gerador.
//
//   cargo run --release --example carga_http -- 127.0.0.1:18080 ceps.tsv [threads] [conexoes] [pipeline] [segundos]
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let endereco = a[0].clone();
    let tsv = std::fs::read_to_string(&a[1]).expect("ceps.tsv");
    let ceps: Arc<Vec<String>> = Arc::new(tsv.lines().map(|l| format!("{:0>8}", l.split('\t').next().unwrap())).collect());
    let threads: usize = a.get(2).map_or(4, |x| x.parse().unwrap());
    let conexoes: usize = a.get(3).map_or(1, |x| x.parse().unwrap());
    let pipeline: usize = a.get(4).map_or(16, |x| x.parse().unwrap());
    let segundos: u64 = a.get(5).map_or(10, |x| x.parse().unwrap());

    let parar = Arc::new(AtomicBool::new(false));
    let total = Arc::new(AtomicU64::new(0));
    let ok = Arc::new(AtomicU64::new(0));
    let mut alcas = Vec::new();
    for t in 0..threads {
        let (ceps, parar, total, ok, endereco) = (ceps.clone(), parar.clone(), total.clone(), ok.clone(), endereco.clone());
        alcas.push(std::thread::spawn(move || {
            let mut x = 0x9E3779B97F4A7C15u64 ^ (t as u64 + 1);
            let mut cons: Vec<TcpStream> = (0..conexoes)
                .map(|_| {
                    let s = TcpStream::connect(&endereco).expect("conectar");
                    s.set_nodelay(true).unwrap();
                    s
                })
                .collect();
            let mut req = Vec::with_capacity(pipeline * 64);
            let mut buf = vec![0u8; 1 << 16];
            let mut acum = Vec::with_capacity(1 << 16);
            while !parar.load(Ordering::Relaxed) {
                for s in cons.iter_mut() {
                    req.clear();
                    for _ in 0..pipeline {
                        x ^= x << 13;
                        x ^= x >> 7;
                        x ^= x << 17;
                        let cep = &ceps[(x % ceps.len() as u64) as usize];
                        req.extend_from_slice(b"GET /cep/");
                        req.extend_from_slice(cep.as_bytes());
                        req.extend_from_slice(b" HTTP/1.1\r\nHost: x\r\n\r\n");
                    }
                    s.write_all(&req).unwrap();
                    // Lê até ter P respostas completas (cabeçalho + Content-Length).
                    acum.clear();
                    let mut vistas = 0;
                    let mut pos = 0;
                    while vistas < pipeline {
                        let n = s.read(&mut buf).unwrap();
                        assert!(n > 0, "servidor fechou");
                        acum.extend_from_slice(&buf[..n]);
                        while vistas < pipeline {
                            let resto = &acum[pos..];
                            let Some(fim) = resto.windows(4).position(|w| w == b"\r\n\r\n") else { break };
                            let cab = std::str::from_utf8(&resto[..fim]).unwrap();
                            let tam: usize = cab
                                .lines()
                                .find_map(|l| l.strip_prefix("Content-Length: "))
                                .unwrap()
                                .parse()
                                .unwrap();
                            if resto.len() < fim + 4 + tam {
                                break;
                            }
                            if cab.starts_with("HTTP/1.1 200") {
                                ok.fetch_add(1, Ordering::Relaxed);
                            }
                            pos += fim + 4 + tam;
                            vistas += 1;
                        }
                    }
                    total.fetch_add(pipeline as u64, Ordering::Relaxed);
                }
            }
        }));
    }
    let t0 = Instant::now();
    std::thread::sleep(Duration::from_secs(segundos));
    parar.store(true, Ordering::Relaxed);
    let n = total.load(Ordering::Relaxed);
    let dt = t0.elapsed().as_secs_f64();
    for h in alcas {
        h.join().unwrap();
    }
    println!(
        "{threads} threads × {conexoes} conexões, pipeline {pipeline}: {:.0} req/s ({} respostas, {} com 200)",
        n as f64 / dt,
        n,
        ok.load(Ordering::Relaxed)
    );
}
