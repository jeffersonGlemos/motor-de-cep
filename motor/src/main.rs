//! `cep`: constrói a base, consulta um CEP e mede tamanho e tempo.
//!
//!   cep construir --ceps ceps.tsv --municipios municipios.tsv --saida base.cep [--sem t1,t2]
//!   cep buscar base.cep 01310-100 [--rastro]
//!   cep medir --ceps ceps.tsv --municipios municipios.tsv --dir saida [--rastros 01310100,…]
//!   cep tempo a.cep [b.cep …]   (compara o p50 de arquivos, em rodadas alternadas)
//!   cep servir --arquivo base.cep [--endereco 127.0.0.1:8080] [--threads N]   (API HTTP, src/servidor.rs)
//!   cep medir-banco --csv base.csv --conexao "host=… user=…"   (feature `banco`)

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use cep_motor::arquivo::{construir, Motor, Municipio, Registro, Resultado, Tecnicas};
use cep_motor::Rastro;
use serde_json::{json, Value};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("construir") => cmd_construir(&args[1..]),
        Some("buscar") => cmd_buscar(&args[1..]),
        Some("medir") => cmd_medir(&args[1..]),
        Some("tempo") => cmd_tempo(&args[1..]),
        Some("servir") => cmd_servir(&args[1..]),
        #[cfg(feature = "banco")]
        Some("medir-banco") => cmd_medir_banco(&args[1..]),
        _ => Err("uso: cep <construir|buscar|medir|tempo|servir|medir-banco> … (veja o cabeçalho de src/main.rs)".into()),
    };
    if let Err(e) = r {
        eprintln!("erro: {e}");
        std::process::exit(1);
    }
}

type R<T> = Result<T, String>;

/// `cep servir --arquivo base.cep [--endereco 127.0.0.1:8080] [--threads N]`: API HTTP
/// (`GET /cep/01310100`) sobre o modo em memória, uma thread por núcleo (src/servidor.rs).
fn cmd_servir(args: &[String]) -> R<()> {
    let caminho = obrigatoria(args, "--arquivo")?;
    let endereco: std::net::SocketAddr = opcao(args, "--endereco")
        .unwrap_or_else(|| "127.0.0.1:8080".into())
        .parse()
        .map_err(|e| format!("--endereco: {e}"))?;
    let threads = match opcao(args, "--threads") {
        Some(t) => t.parse().map_err(|e| format!("--threads: {e}"))?,
        None => std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
    };
    let t = std::time::Instant::now();
    let f = fs::File::open(&caminho).map_err(|e| format!("{caminho}: {e}"))?;
    let mm = unsafe { memmap2::Mmap::map(&f) }.map_err(|e| format!("{caminho}: {e}"))?;
    let quente = {
        let m = cep_motor::Motor::abrir(&mm).map_err(|e| format!("{caminho}: {e}"))?;
        cep_motor::Quente::novo(m.exportar().map_err(|e| format!("{caminho}: {e}"))?)
    };
    // O modo em memória tem cópia própria de tudo: o arquivo não precisa ficar mapeado.
    drop(mm);
    eprintln!(
        "cep servir: {} MB em memória, carga {} ms, {threads} threads em http://{endereco}/cep/01310100",
        quente.memoria() / 1_000_000,
        t.elapsed().as_millis()
    );
    cep_motor::servidor::servir(std::sync::Arc::new(quente), endereco, threads).map_err(|e| format!("{endereco}: {e}"))
}

fn opcao(args: &[String], nome: &str) -> Option<String> {
    args.iter().position(|a| a == nome).and_then(|i| args.get(i + 1)).cloned()
}

fn obrigatoria(args: &[String], nome: &str) -> R<String> {
    opcao(args, nome).ok_or_else(|| format!("falta {nome}"))
}

fn campo(s: &str) -> String {
    // A exportação do DuckDB põe aspas em campos com aspas ou separador.
    match s.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        Some(x) => x.replace("\"\"", "\""),
        None => s.to_string(),
    }
}

fn ler_base(ceps: &str, municipios: &str) -> R<(Vec<Registro>, Vec<Municipio>)> {
    let texto = fs::read_to_string(ceps).map_err(|e| format!("{ceps}: {e}"))?;
    let mut regs = Vec::new();
    for (n, linha) in texto.lines().enumerate() {
        let c: Vec<&str> = linha.split('\t').collect();
        if c.len() < 5 {
            return Err(format!("{ceps}:{}: esperava 5 colunas", n + 1));
        }
        regs.push(Registro {
            cep: c[0].parse().map_err(|_| format!("{ceps}:{}: CEP inválido", n + 1))?,
            logradouro: campo(c[1]),
            // 7ª coluna opcional: o CNEFE não tem complemento; o OpenCEP tem.
            complemento: c.get(6).map(|x| campo(x)).unwrap_or_default(),
            bairro: campo(c[2]),
            municipio: c[3].parse().map_err(|_| format!("{ceps}:{}: município inválido", n + 1))?,
            geral: c[4] == "1",
        });
    }
    regs.sort_by_key(|r| r.cep);
    let texto = fs::read_to_string(municipios).map_err(|e| format!("{municipios}: {e}"))?;
    let muns = texto
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            Some(Municipio { id: c.first()?.parse().ok()?, nome: c.get(1)?.to_string(), uf: c.get(2)?.to_string() })
        })
        .collect();
    Ok((regs, muns))
}

fn abrir_mmap(caminho: &str) -> R<memmap2::Mmap> {
    let f = fs::File::open(caminho).map_err(|e| format!("{caminho}: {e}"))?;
    unsafe { memmap2::Mmap::map(&f) }.map_err(|e| format!("mmap {caminho}: {e}"))
}

fn ler_cep(s: &str) -> R<u32> {
    let d: String = s.chars().filter(char::is_ascii_digit).collect();
    if d.len() != 8 {
        return Err(format!("CEP inválido: {s}"));
    }
    Ok(d.parse().unwrap())
}

fn resultado_json(r: &Resultado) -> Value {
    match r {
        Resultado::Endereco { logradouro, complemento, bairro, cidade, uf } => json!({
            "tipo": "endereco", "logradouro": logradouro, "complemento": complemento,
            "bairro": bairro, "cidade": cidade, "uf": uf
        }),
        Resultado::Faixa { cidade, uf } => json!({"tipo": "faixa", "cidade": cidade, "uf": uf}),
        Resultado::Inexistente => json!({"tipo": "inexistente"}),
    }
}

fn tamanho_pagina() -> usize {
    std::process::Command::new("getconf")
        .arg("PAGESIZE")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(4096)
}

fn rastro_json(m: &Motor, cep: u32, pagina: usize) -> Value {
    let mut r = Rastro::ligado();
    let res = m.buscar(cep, &mut r);
    let passos: Vec<Value> = r
        .bytes_por_passo()
        .into_iter()
        .map(|(tecnica, bytes)| json!({"tecnica": tecnica, "bytes": bytes}))
        .collect();
    json!({"cep": format!("{cep:08}"), "resultado": resultado_json(&res), "passos": passos,
           "paginas": r.paginas(pagina), "tamanhoPagina": pagina})
}

fn cmd_construir(args: &[String]) -> R<()> {
    let (regs, muns) = ler_base(&obrigatoria(args, "--ceps")?, &obrigatoria(args, "--municipios")?)?;
    // --sem contexto,ocorrencia: desliga técnicas (investigação).
    let mut t = Tecnicas::todas();
    for nome in opcao(args, "--sem").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
        match nome {
            "contexto" => t.contexto = false,
            "ocorrencia" => t.ocorrencia = false,
            "lacunas" => t.lacunas = false,
            "palavras" => t.palavras = false,
            "lacunas-contexto" => t.lacunas_contexto = false,
            outro => return Err(format!("técnica desconhecida: {outro}")),
        }
    }
    let c = construir(&regs, &muns, t);
    let saida = obrigatoria(args, "--saida")?;
    fs::write(&saida, &c.bytes).map_err(|e| format!("{saida}: {e}"))?;
    eprintln!("{} CEPs, {} linhas, {} faixas, {} bytes", regs.len(), c.linhas, c.faixas, c.bytes.len());
    for (s, b) in &c.secoes {
        eprintln!("  {s:<22} {b:>10}");
    }
    for (s, b) in &c.detalhes {
        eprintln!("    {s:<32} {b:>10}");
    }
    Ok(())
}

/// Tempo de consulta de vários arquivos, em rodadas alternadas (a carga da máquina pesa igual
/// para todos): as mesmas 200 mil consultas sorteadas entre os CEPs do 1º arquivo.
fn cmd_tempo(args: &[String]) -> R<()> {
    let mmaps: Vec<memmap2::Mmap> = args.iter().map(|a| abrir_mmap(a)).collect::<R<_>>()?;
    let motores: Vec<Motor> = mmaps.iter().map(|m| Motor::abrir(m)).collect::<R<_>>()?;
    let ceps = motores[0].exportar()?.ceps;
    let mut s = Sorteio(0x2545F4914F6CDD1D);
    let consultas: Vec<u32> = (0..200_000).map(|_| ceps[(s.prox() % ceps.len() as u64) as usize]).collect();
    let mut saida = cep_motor::Saida::default();
    let mut r = Rastro::desligado();
    // CEP_PERFIL=n: só consulta, n rodadas no 1º arquivo (para um amostrador de perfil).
    if let Some(n) = std::env::var("CEP_PERFIL").ok().and_then(|v| v.parse::<usize>().ok()) {
        for _ in 0..n {
            for &cep in &consultas {
                std::hint::black_box(motores[0].buscar_em(std::hint::black_box(cep), &mut saida, &mut r));
            }
        }
        return Ok(());
    }
    let mut p50s: Vec<Vec<u64>> = vec![Vec::new(); motores.len()];
    let mut lotes: Vec<Vec<u64>> = vec![Vec::new(); motores.len()];
    for _ in 0..7 {
        for (k, m) in motores.iter().enumerate() {
            let mut tempos = Vec::with_capacity(consultas.len());
            for &cep in &consultas {
                let t0 = Instant::now();
                std::hint::black_box(m.buscar_em(std::hint::black_box(cep), &mut saida, &mut r));
                tempos.push(t0.elapsed().as_nanos() as u64);
            }
            tempos.sort_unstable();
            p50s[k].push(tempos[tempos.len() / 2]);
            let t0 = Instant::now();
            for &cep in &consultas {
                std::hint::black_box(m.buscar_em(std::hint::black_box(cep), &mut saida, &mut r));
            }
            lotes[k].push(t0.elapsed().as_nanos() as u64 / consultas.len() as u64);
        }
    }
    // Cada parte sozinha, em lote: a busca da linha e o id de cada coluna.
    let linhas: Vec<u64> = consultas.iter().map(|&c| motores[0].so_linha(c).unwrap_or(0)).collect();
    for (k, m) in motores.iter().enumerate() {
        let mut partes = Vec::new();
        for parte in 0..4 {
            let mut melhor = u64::MAX;
            for _ in 0..5 {
                let t0 = Instant::now();
                if parte == 0 {
                    for &cep in &consultas {
                        std::hint::black_box(m.so_linha(std::hint::black_box(cep)));
                    }
                } else {
                    for &l in &linhas {
                        std::hint::black_box(m.id_coluna(parte - 1, std::hint::black_box(l)));
                    }
                }
                melhor = melhor.min(t0.elapsed().as_nanos() as u64 / consultas.len() as u64);
            }
            partes.push(melhor);
        }
        println!("{}: linha {} ns, ids logradouro {} / complemento {} / bairro {} ns", args[k], partes[0], partes[1], partes[2], partes[3]);
    }
    for (k, a) in args.iter().enumerate() {
        p50s[k].sort_unstable();
        lotes[k].sort_unstable();
        println!("{a}: {} bytes, p50 mediano {} ns (mín {}), lote mediano {} ns (mín {})",
            mmaps[k].len(), p50s[k][3], p50s[k][0], lotes[k][3], lotes[k][0]);
    }
    Ok(())
}

fn cmd_buscar(args: &[String]) -> R<()> {
    let arquivo = args.first().ok_or("falta o arquivo")?;
    let cep = ler_cep(args.get(1).ok_or("falta o CEP")?)?;
    let mm = abrir_mmap(arquivo)?;
    let m = Motor::abrir(&mm)?;
    let v = if args.iter().any(|a| a == "--rastro") {
        rastro_json(&m, cep, tamanho_pagina())
    } else {
        resultado_json(&m.buscar(cep, &mut Rastro::desligado()))
    };
    println!("{}", serde_json::to_string_pretty(&v).unwrap());
    Ok(())
}

/// Gerador pseudoaleatório fixo: as mesmas consultas em toda medição.
struct Sorteio(u64);
impl Sorteio {
    fn prox(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn percentis(mut ns: Vec<u64>) -> Value {
    ns.sort_unstable();
    let p = |q: f64| ns[((ns.len() - 1) as f64 * q).round() as usize];
    json!({"consultas": ns.len(), "p50": p(0.5), "p90": p(0.9), "p99": p(0.99),
           "media": ns.iter().sum::<u64>() / ns.len() as u64})
}

fn sysctl(chave: &str) -> String {
    std::process::Command::new("sysctl")
        .args(["-n", chave])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn escrever_csv(caminho: &Path, regs: &[Registro], muns: &[Municipio]) -> R<u64> {
    let nomes: HashMap<u32, &Municipio> = muns.iter().map(|m| (m.id, m)).collect();
    let mut s = String::from("cep;logradouro;complemento;bairro;cidade;uf\n");
    for r in regs {
        let m = nomes[&r.municipio];
        let (l, co, b) =
            if r.geral { ("", "", "") } else { (r.logradouro.as_str(), r.complemento.as_str(), r.bairro.as_str()) };
        let q = |x: &str| {
            if x.contains([';', '"', '\n']) { format!("\"{}\"", x.replace('"', "\"\"")) } else { x.to_string() }
        };
        s.push_str(&format!("{:08};{};{};{};{};{}\n", r.cep, q(l), q(co), q(b), q(&m.nome), m.uf));
    }
    fs::write(caminho, &s).map_err(|e| format!("{}: {e}", caminho.display()))?;
    Ok(s.len() as u64)
}

fn cmd_medir(args: &[String]) -> R<()> {
    let (regs, muns) = ler_base(&obrigatoria(args, "--ceps")?, &obrigatoria(args, "--municipios")?)?;
    let dir = PathBuf::from(obrigatoria(args, "--dir")?);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // 1. Cascata: cada etapa liga mais uma técnica.
    let csv = dir.join("base.csv");
    let tam_csv = escrever_csv(&csv, &regs, &muns)?;
    let mut t = Tecnicas::default();
    let mut etapas = vec![json!({"id": "csv", "bytes": tam_csv})];
    let mut final_ = None;
    for id in ["dicionario", "front-coding", "huffman", "palavras", "rle-bitpack", "elias-fano", "faixas", "ocorrencia", "lacunas", "lacunas-contexto", "contexto"] {
        match id {
            "dicionario" => t.dicionario = true,
            "front-coding" => t.front_coding = true,
            "huffman" => t.huffman = true,
            "palavras" => t.palavras = true,
            "rle-bitpack" => t.colunas = true,
            "elias-fano" => t.elias_fano = true,
            "faixas" => t.faixas = true,
            "ocorrencia" => t.ocorrencia = true,
            "lacunas" => t.lacunas = true,
            "lacunas-contexto" => t.lacunas_contexto = true,
            _ => t.contexto = true,
        }
        let c = construir(&regs, &muns, t);
        eprintln!("{id:<14} {:>12} bytes", c.bytes.len());
        let secoes: Vec<Value> = c.secoes.iter().map(|(n, b)| json!({"secao": n, "bytes": b})).collect();
        etapas.push(json!({"id": id, "bytes": c.bytes.len(), "secoes": secoes}));
        final_ = Some(c);
    }
    let c = final_.unwrap();
    let arquivo = dir.join("base.cep");
    fs::write(&arquivo, &c.bytes).map_err(|e| e.to_string())?;

    // 2. Conferência: toda a base responde igual ao que entrou.
    let mm = abrir_mmap(arquivo.to_str().unwrap())?;
    let m = Motor::abrir(&mm)?;
    let nomes: HashMap<u32, &Municipio> = muns.iter().map(|x| (x.id, x)).collect();
    let mut divergencias = 0u64;
    let mut sem_rastro = Rastro::desligado();
    for r in &regs {
        let mun = nomes[&r.municipio];
        let esperado = if r.geral {
            Resultado::Faixa { cidade: mun.nome.clone(), uf: mun.uf.clone() }
        } else {
            Resultado::Endereco {
                logradouro: r.logradouro.clone(),
                complemento: r.complemento.clone(),
                bairro: r.bairro.clone(),
                cidade: mun.nome.clone(),
                uf: mun.uf.clone(),
            }
        };
        if m.buscar(r.cep, &mut sem_rastro) != esperado {
            divergencias += 1;
        }
    }
    eprintln!("conferência: {} CEPs, {divergencias} divergências", regs.len());

    // 3. Tempo: motor (mmap, no próprio processo) e CSV (varredura linha a linha).
    let mut s = Sorteio(0x2545F4914F6CDD1D);
    let consultas: Vec<u32> = (0..200_000).map(|_| regs[(s.prox() % regs.len() as u64) as usize].cep).collect();
    let mut saida = cep_motor::Saida::default();
    for &cep in &consultas {
        std::hint::black_box(m.buscar_em(cep, &mut saida, &mut sem_rastro));
    }
    let mut tempos = Vec::with_capacity(consultas.len());
    for &cep in &consultas {
        let t0 = Instant::now();
        std::hint::black_box(m.buscar_em(std::hint::black_box(cep), &mut saida, &mut sem_rastro));
        tempos.push(t0.elapsed().as_nanos() as u64);
    }
    // Em lote: o mesmo trabalho sem o custo de ler o relógio a cada consulta.
    let t0 = Instant::now();
    for &cep in &consultas {
        std::hint::black_box(m.buscar_em(std::hint::black_box(cep), &mut saida, &mut sem_rastro));
    }
    let lote_ns = t0.elapsed().as_nanos() as u64 / consultas.len() as u64;
    let mut tempo_motor = percentis(tempos);
    tempo_motor["media_lote"] = json!(lote_ns);
    eprintln!("motor: {tempo_motor}");

    // Modo em memória: o mesmo arquivo decodificado uma vez; as mesmas consultas.
    let t0 = Instant::now();
    let quente = cep_motor::Quente::novo(m.exportar()?);
    let carga_ms = t0.elapsed().as_millis() as u64;
    for &cep in &consultas {
        std::hint::black_box(quente.buscar_em(cep, &mut saida));
    }
    let mut tempos = Vec::with_capacity(consultas.len());
    for &cep in &consultas {
        let t0 = Instant::now();
        std::hint::black_box(quente.buscar_em(std::hint::black_box(cep), &mut saida));
        tempos.push(t0.elapsed().as_nanos() as u64);
    }
    let t0 = Instant::now();
    for &cep in &consultas {
        std::hint::black_box(quente.buscar_em(std::hint::black_box(cep), &mut saida));
    }
    let lote_ns = t0.elapsed().as_nanos() as u64 / consultas.len() as u64;
    // Em lote pela esteira (`buscar_lote_em`): as faltas de cache de várias consultas se sobrepõem.
    let mut soma = 0usize;
    let t0 = Instant::now();
    quente.buscar_lote_em(&consultas, &mut saida, |_, t, s| soma += t as usize + s.logradouro.len());
    let esteira_ns = t0.elapsed().as_nanos() as u64 / consultas.len() as u64;
    std::hint::black_box(soma);
    let mut tempo_quente = percentis(tempos);
    tempo_quente["media_lote"] = json!(lote_ns);
    tempo_quente["media_lote_esteira"] = json!(esteira_ns);
    tempo_quente["memoria_bytes"] = json!(quente.memoria());
    tempo_quente["carga_ms"] = json!(carga_ms);
    eprintln!("memória: {tempo_quente}");
    // Conferência do modo em memória: toda a base, comparada com o modo arquivo.
    let mut div_quente = 0u64;
    let mut sa = cep_motor::Saida::default();
    for r in &regs {
        let a = m.buscar_em(r.cep, &mut sa, &mut sem_rastro);
        let b = quente.buscar_em(r.cep, &mut saida);
        if a != b || sa.logradouro != saida.logradouro || sa.complemento != saida.complemento
            || sa.bairro != saida.bairro || sa.cidade != saida.cidade || sa.uf != saida.uf {
            div_quente += 1;
        }
    }
    // E a esteira, com toda a base de uma vez, contra o modo arquivo.
    let todos: Vec<u32> = regs.iter().map(|r| r.cep).collect();
    quente.buscar_lote_em(&todos, &mut saida, |i, b, s| {
        let a = m.buscar_em(todos[i], &mut sa, &mut sem_rastro);
        if a != b || sa.logradouro != s.logradouro || sa.complemento != s.complemento
            || sa.bairro != s.bairro || sa.cidade != s.cidade || sa.uf != s.uf {
            div_quente += 1;
        }
    });
    eprintln!("conferência em memória: {div_quente} divergências");
    drop(quente);

    let texto_csv = fs::read(&csv).map_err(|e| e.to_string())?;
    let mut tempos = Vec::new();
    for &cep in consultas.iter().take(300) {
        let alvo = format!("{cep:08};");
        let t0 = Instant::now();
        let achou = texto_csv
            .split(|&b| b == b'\n')
            .find(|l| l.starts_with(alvo.as_bytes()))
            .map(|l| l.len());
        std::hint::black_box(achou);
        tempos.push(t0.elapsed().as_nanos() as u64);
    }
    let tempo_csv = percentis(tempos);
    eprintln!("csv: {tempo_csv}");

    // 4. Rastros dos CEPs da página.
    let pagina = tamanho_pagina();
    let rastros: Vec<Value> = opcao(args, "--rastros")
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| ler_cep(s).map(|cep| rastro_json(&m, cep, pagina)))
        .collect::<R<_>>()?;

    let relatorio = json!({
        "ceps": regs.len(),
        "ceps_gerais": regs.iter().filter(|r| r.geral).count(),
        "linhas": c.linhas,
        "faixas": c.faixas,
        "tamanho_arquivo": c.bytes.len(),
        "formatos": m.formato_colunas().iter().map(|(a, b)| json!({"coluna": a, "formato": b})).collect::<Vec<_>>(),
        "etapas": etapas,
        "divergencias": divergencias + div_quente,
        "tempo": {"motor": tempo_motor, "memoria": tempo_quente, "csv": tempo_csv},
        "maquina": {
            "modelo": sysctl("hw.model"),
            "cpu": sysctl("machdep.cpu.brand_string"),
            "memoria_bytes": sysctl("hw.memsize").parse::<u64>().unwrap_or(0),
            "so": format!("{} {}", sysctl("kern.ostype"), sysctl("kern.osrelease")),
            "tamanho_pagina": pagina,
        },
        "rastros": rastros,
    });
    let saida = dir.join("relatorio.json");
    fs::write(&saida, serde_json::to_string_pretty(&relatorio).unwrap()).map_err(|e| e.to_string())?;
    eprintln!("relatório: {}", saida.display());
    if divergencias > 0 {
        return Err(format!("{divergencias} CEPs responderam diferente do que entrou"));
    }
    Ok(())
}

#[cfg(feature = "banco")]
fn cmd_medir_banco(args: &[String]) -> R<()> {
    use std::io::Write;
    let csv = obrigatoria(args, "--csv")?;
    let conexao = obrigatoria(args, "--conexao")?;
    let mut cli = postgres::Client::connect(&conexao, postgres::NoTls).map_err(|e| e.to_string())?;
    let erro = |e: postgres::Error| e.to_string();
    cli.batch_execute(
        "DROP TABLE IF EXISTS ceps;
         CREATE TABLE ceps (cep integer PRIMARY KEY, logradouro text, complemento text, bairro text, cidade text, uf char(2));",
    )
    .map_err(erro)?;
    let dados = fs::read(&csv).map_err(|e| e.to_string())?;
    let mut w = cli
        .copy_in("COPY ceps FROM STDIN (FORMAT csv, DELIMITER ';', HEADER true)")
        .map_err(erro)?;
    w.write_all(&dados).map_err(|e| e.to_string())?;
    w.finish().map_err(erro)?;
    cli.batch_execute("VACUUM ANALYZE ceps;").map_err(erro)?;
    let tam: i64 = cli.query_one("SELECT pg_total_relation_size('ceps')", &[]).map_err(erro)?.get(0);
    let versao: String = cli.query_one("SHOW server_version", &[]).map_err(erro)?.get(0);

    let ceps: Vec<i32> = String::from_utf8_lossy(&dados)
        .lines()
        .skip(1)
        .filter_map(|l| l.get(..8)?.parse().ok())
        .collect();
    let consulta = cli
        .prepare("SELECT logradouro, complemento, bairro, cidade, uf FROM ceps WHERE cep = $1")
        .map_err(erro)?;
    let mut s = Sorteio(0x2545F4914F6CDD1D);
    let sorteados: Vec<i32> = (0..22_000).map(|_| ceps[(s.prox() % ceps.len() as u64) as usize]).collect();
    let (aquece, medidas) = sorteados.split_at(2_000);
    for cep in aquece {
        cli.query_opt(&consulta, &[cep]).map_err(erro)?;
    }
    let mut tempos = Vec::new();
    for cep in medidas {
        let t0 = Instant::now();
        std::hint::black_box(cli.query_opt(&consulta, &[cep]).map_err(erro)?);
        tempos.push(t0.elapsed().as_nanos() as u64);
    }
    let v = json!({"tamanho_bytes": tam, "versao": versao, "tempo": percentis(tempos), "linhas": ceps.len()});
    println!("{}", serde_json::to_string_pretty(&v).unwrap());
    Ok(())
}
