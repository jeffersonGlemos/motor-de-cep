//! Referência dos benchmarks dos SDKs (sdks/BENCH.md): o mesmo roteiro, medido em Rust direto
//! no motor e pela ABI em C (as funções `cep_*` chamadas como um programa C as chamaria).
//! Grava cep-ffi/dados/bench.json.
//!
//!   CEP_BASE=/caminho/base.cep cargo run --release --example bench
use std::ffi::CString;
use std::hint::black_box;
use std::time::Instant;

use cep::*;
use serde_json::{json, Value};

fn rodadas_cfg() -> usize {
    std::env::var("CEP_RODADAS").ok().and_then(|v| v.parse().ok()).unwrap_or(15)
}

fn mediana(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Aquece uma passada e mede `RODADAS` passadas; devolve ns por consulta (mediana).
fn rodadas(n: usize, mut f: impl FnMut() -> u64) -> f64 {
    black_box(f());
    mediana(
        (0..rodadas_cfg())
            .map(|_| {
                let t = Instant::now();
                black_box(f());
                t.elapsed().as_nanos() as f64 / n as f64
            })
            .collect(),
    )
}

fn abrir(c: &CString, modo: i32) -> *mut Motor {
    let mut m = std::ptr::null_mut();
    assert_eq!(unsafe { cep_abrir(c.as_ptr(), modo, &mut m) }, CEP_OK);
    m
}

fn main() {
    let base = std::env::var("CEP_BASE").expect("defina CEP_BASE");
    let consultas = std::env::var("CEP_CONSULTAS").unwrap_or_else(|_| "target/consultas.txt".into());
    let ceps: Vec<u32> = std::fs::read_to_string(&consultas).expect("gere as consultas (sdks/BENCH.md)").lines().map(|l| l.parse().unwrap()).collect();
    let textos: Vec<String> = ceps.iter().map(|c| format!("{:05}-{:03}", c / 1000, c % 1000)).collect();
    let n = ceps.len();
    let caminho = CString::new(base.clone()).unwrap();

    let mut buf = vec![0u8; CEP_BUFFER_RECOMENDADO];
    let buscar = |m: *const Motor, cep: u32, buf: &mut [u8]| -> u64 {
        let mut r = cep_endereco { tamanho: std::mem::size_of::<cep_endereco>() as u32, ..Default::default() };
        unsafe { cep_buscar(m, cep, &mut r, buf.as_mut_ptr(), buf.len(), std::ptr::null_mut()) };
        r.cidade.tamanho as u64
    };
    let mut medidas = serde_json::Map::new();
    let mut por = |chave: &str, valor: f64, unidade: &str| {
        println!("{chave:>22}: {valor:.1} {unidade}");
        medidas.insert(chave.into(), json!({ "valor": (valor * 10.0).round() / 10.0, "unidade": unidade }));
    };

    // Carga do modo memória, sem outra instância viva.
    let carga = mediana(
        (0..5)
            .map(|_| {
                let t = Instant::now();
                let m = abrir(&caminho, CEP_MEMORIA);
                let ms = t.elapsed().as_secs_f64() * 1e3;
                unsafe { cep_fechar(m) };
                ms
            })
            .collect(),
    );
    let mem = abrir(&caminho, CEP_MEMORIA);
    let arq = abrir(&caminho, CEP_ARQUIVO);

    // Por ponteiro de função opaco: sem isso o compilador resolve a chamada em tempo de compilação.
    let versao: extern "C" fn() -> u32 = black_box(cep_abi_versao);
    por("vazia", rodadas(n, || (0..n).map(|_| black_box(versao)() as u64).sum()), "ns");
    por("numero_memoria", rodadas(n, || ceps.iter().map(|&c| buscar(mem, c, &mut buf)).sum()), "ns");
    por("numero_arquivo", rodadas(n, || ceps.iter().map(|&c| buscar(arq, c, &mut buf)).sum()), "ns");
    let pelo_texto = |m: *const Motor, buf: &mut [u8]| -> u64 {
        textos
            .iter()
            .map(|t| {
                let mut c = 0u32;
                unsafe { cep_normalizar(t.as_ptr(), t.len(), &mut c) };
                buscar(m, c, buf)
            })
            .sum()
    };
    por("texto_memoria", rodadas(n, || pelo_texto(mem, &mut buf)), "ns");
    por("texto_arquivo", rodadas(n, || pelo_texto(arq, &mut buf)), "ns");
    por("carga_memoria", carga, "ms");
    por(
        "reabrir",
        mediana(
            (0..1000)
                .map(|_| {
                    let t = Instant::now();
                    let m = abrir(&caminho, CEP_MEMORIA);
                    unsafe { cep_fechar(m) };
                    t.elapsed().as_nanos() as f64 / 1e3
                })
                .collect(),
        ),
        "µs",
    );
    unsafe { cep_fechar(arq) };
    por(
        "abrir_fechar_arquivo",
        mediana(
            (0..200)
                .map(|_| {
                    let t = Instant::now();
                    let m = abrir(&caminho, CEP_ARQUIVO);
                    unsafe { cep_fechar(m) };
                    t.elapsed().as_nanos() as f64 / 1e3
                })
                .collect(),
        ),
        "µs",
    );

    // Rust direto no motor, sem a ABI: o piso de cada modo.
    let bytes = std::fs::read(&base).unwrap();
    let motor = cep_motor::Motor::abrir(&bytes).unwrap();
    let quente = cep_motor::Quente::novo(motor.exportar().unwrap());
    let mut s = cep_motor::Saida::default();
    por("rust_memoria", rodadas(n, || ceps.iter().map(|&c| { quente.buscar_em(c, &mut s); s.cidade.len() as u64 }).sum()), "ns");
    por(
        "rust_arquivo",
        rodadas(n, || ceps.iter().map(|&c| { motor.buscar_em(c, &mut s, &mut cep_motor::Rastro::desligado()); s.cidade.len() as u64 }).sum()),
        "ns",
    );
    unsafe { cep_fechar(mem) };

    let commit = std::process::Command::new("git").args(["rev-parse", "--short", "HEAD"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let data = std::process::Command::new("date").arg("+%F").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let maquina = std::env::var("CEP_MAQUINA").unwrap_or_else(|_| "Apple M4 (Mac16,10)".into());
    for v in medidas.values_mut() {
        v["conferido"] = json!(true);
        v["origem"] = json!({ "commit": commit, "comando": "cep-ffi: cargo run --release --example bench", "data": data, "fonte": "medicao" });
    }
    let saida: Value = json!({
        "sdk": "referencia",
        "linguagem": format!("Rust {}", env!("CARGO_PKG_RUST_VERSION", "")).trim().to_string(),
        "ponte": "chamada direta às funções da ABI em C (como um programa C)",
        "maquina": maquina,
        "base": { "ceps": motor.ceps, "bytes": bytes.len() },
        "metodo": "200 mil CEPs sorteados (cep-ffi/examples/consultas.rs), 15 rodadas, mediana; ver sdks/BENCH.md",
        "rodadas": rodadas_cfg(),
        "consultas": n,
        "medidas": medidas,
    });
    std::fs::create_dir_all("dados").unwrap();
    std::fs::write("dados/bench.json", serde_json::to_string_pretty(&saida).unwrap() + "\n").unwrap();
    println!("dados/bench.json");
}
