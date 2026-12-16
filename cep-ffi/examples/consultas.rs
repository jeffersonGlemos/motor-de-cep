//! Gera a carga comum dos benchmarks dos SDKs: 200 mil CEPs sorteados entre os CEPs da base,
//! com a mesma semente e o mesmo sorteio (xorshift) do `cep tempo` do motor. Assim o Rust, o C
//! e cada SDK medem exatamente as mesmas consultas, na mesma ordem.
//!
//!   cargo run --release --example consultas -- <base.cep> <saida.txt> [n]
//!
//! A saída tem um CEP por linha, 8 dígitos. Ela NÃO vai para o repositório (são CEPs da base,
//! ver docs/dados-e-direitos.md): cada bench gera a sua em target/ ou numa pasta temporária.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (base, saida) = (a.first().expect("uso: consultas <base.cep> <saida.txt> [n]"), a.get(1).expect("saída"));
    let n: usize = a.get(2).map(|x| x.parse().expect("n")).unwrap_or(200_000);
    let bytes = std::fs::read(base).expect("ler a base");
    let m = cep_motor::Motor::abrir(&bytes).expect("abrir a base");
    let ceps = m.exportar().expect("exportar").ceps;
    let mut s = 0x2545F4914F6CDD1Du64;
    let mut prox = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    let mut txt = String::with_capacity(n * 9);
    for _ in 0..n {
        txt.push_str(&format!("{:08}\n", ceps[(prox() % ceps.len() as u64) as usize]));
    }
    std::fs::write(saida, txt).expect("gravar");
    eprintln!("{saida}: {n} CEPs sorteados entre {} da base", ceps.len());
}
