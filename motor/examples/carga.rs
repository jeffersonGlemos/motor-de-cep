// Investigação: quanto da carga do modo em memória é decodificar o arquivo e quanto é montar.
use std::time::Instant;
fn main() {
    let f = std::fs::File::open(std::env::args().nth(1).unwrap()).unwrap();
    let mm = unsafe { memmap2::Mmap::map(&f).unwrap() };
    let m = cep_motor::Motor::abrir(&mm).unwrap();
    for _ in 0..3 {
        let t = Instant::now();
        let x = m.exportar().unwrap();
        let a = t.elapsed();
        let t = Instant::now();
        let q = cep_motor::Quente::novo(x);
        println!("exportar {:.0} ms, montar {:.0} ms", a.as_secs_f64() * 1e3, t.elapsed().as_secs_f64() * 1e3);
        std::hint::black_box(q);
    }
}
