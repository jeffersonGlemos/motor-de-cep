//! API HTTP de CEP: `GET /cep/01310100` responde JSON direto do motor em memória.
//!
//! Desenho, pensado para ser leve e usar todos os núcleos sem trava:
//! - **Uma thread por núcleo, cada uma com o seu socket na mesma porta** (`SO_REUSEPORT`). O
//!   kernel reparte as conexões novas entre os sockets; não há `accept` disputado nem fila comum.
//! - **Um laço de eventos por thread** (mio: kqueue no macOS, epoll no Linux). Uma thread atende
//!   milhares de conexões abertas; nenhuma conexão muda de thread, então nada é compartilhado
//!   para escrita.
//! - **O motor é só leitura** (`Arc<Quente>`): as threads consultam ao mesmo tempo, sem trava.
//! - **Sem alocar por requisição**: a consulta devolve fatias (`Consulta`) que apontam para a
//!   memória do motor, e o JSON é escrito direto no buffer de saída da conexão, que é
//!   reaproveitado. Os únicos bytes copiados são os da resposta.
//! - **HTTP/1.1 mínimo**: só GET, keep-alive por padrão e pipelining (várias requisições num
//!   mesmo pacote são respondidas em ordem). Corpo de requisição não é aceito.

use crate::{Consulta, Quente};
use mio::net::{TcpListener, TcpStream};
use mio::{Events, Interest, Poll, Token};
use socket2::{Domain, Protocol, Socket, Type};
use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;

/// Token do socket de escuta; as conexões usam a posição na tabela + 1.
const ESCUTA: Token = Token(0);
/// Requisição maior que isto é recusada (431): a API só precisa da linha do GET.
const MAX_REQUISICAO: usize = 8 * 1024;
/// Leitura por chamada de `read`.
const LEITURA: usize = 16 * 1024;

/// Sobe `threads` laços na mesma porta e bloqueia para sempre (ou até um erro de inicialização).
pub fn servir(quente: Arc<Quente>, endereco: SocketAddr, threads: usize) -> io::Result<()> {
    let mut alcas = Vec::with_capacity(threads);
    // Os sockets abrem antes das threads: erro de porta aparece já, no chamador.
    for i in 0..threads {
        let escuta = abrir_escuta(endereco)?;
        let q = Arc::clone(&quente);
        let alca = std::thread::Builder::new()
            .name(format!("cep-http-{i}"))
            .spawn(move || {
                if let Err(e) = laco(escuta, &q) {
                    eprintln!("cep-http-{i}: {e}");
                }
            })?;
        alcas.push(alca);
    }
    for a in alcas {
        let _ = a.join();
    }
    Ok(())
}

/// Socket de escuta com `SO_REUSEPORT`, não bloqueante.
pub fn abrir_escuta(endereco: SocketAddr) -> io::Result<TcpListener> {
    let s = Socket::new(Domain::for_address(endereco), Type::STREAM, Some(Protocol::TCP))?;
    s.set_reuse_address(true)?;
    s.set_reuse_port(true)?;
    s.set_nonblocking(true)?;
    s.bind(&endereco.into())?;
    s.listen(4096)?;
    Ok(TcpListener::from_std(s.into()))
}

struct Conexao {
    fluxo: TcpStream,
    entrada: Vec<u8>,
    saida: Vec<u8>,
    /// Quanto de `saida` já foi escrito no socket.
    enviado: usize,
    /// Fechar depois de esvaziar a saída (Connection: close, HTTP/1.0 ou erro).
    fechar: bool,
    /// Interesse atual em escrita registrado no poll.
    quer_escrever: bool,
}

/// O laço de eventos de uma thread.
pub fn laco(mut escuta: TcpListener, quente: &Quente) -> io::Result<()> {
    let mut poll = Poll::new()?;
    poll.registry().register(&mut escuta, ESCUTA, Interest::READABLE)?;
    let mut eventos = Events::with_capacity(1024);
    let mut conexoes: Vec<Option<Conexao>> = Vec::new();
    let mut livres: Vec<usize> = Vec::new();
    let mut buf = vec![0u8; LEITURA];
    let mut corpo = Vec::with_capacity(512);

    loop {
        if let Err(e) = poll.poll(&mut eventos, None) {
            if e.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e);
        }
        for ev in eventos.iter() {
            if ev.token() == ESCUTA {
                // Aceita todas as conexões pendentes deste socket.
                loop {
                    match escuta.accept() {
                        Ok((mut fluxo, _)) => {
                            let _ = fluxo.set_nodelay(true);
                            let i = livres.pop().unwrap_or_else(|| {
                                conexoes.push(None);
                                conexoes.len() - 1
                            });
                            poll.registry().register(&mut fluxo, Token(i + 1), Interest::READABLE)?;
                            conexoes[i] = Some(Conexao {
                                fluxo,
                                entrada: Vec::with_capacity(1024),
                                saida: Vec::with_capacity(4096),
                                enviado: 0,
                                fechar: false,
                                quer_escrever: false,
                            });
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        // Falta de descritores etc.: tenta de novo no próximo evento.
                        Err(_) => break,
                    }
                }
                continue;
            }
            let i = ev.token().0 - 1;
            let Some(c) = conexoes.get_mut(i).and_then(Option::as_mut) else { continue };
            let vivo = atender(c, quente, &mut buf, &mut corpo, ev.is_readable() || ev.is_read_closed());
            let vivo = vivo && escrever(c);
            if !vivo {
                let mut c = conexoes[i].take().expect("conexão existe");
                let _ = poll.registry().deregister(&mut c.fluxo);
                livres.push(i);
                continue;
            }
            // Ajusta o interesse em escrita: só quando sobrou resposta para mandar.
            let falta = c.enviado < c.saida.len();
            if falta != c.quer_escrever {
                let interesse = if falta { Interest::READABLE | Interest::WRITABLE } else { Interest::READABLE };
                poll.registry().reregister(&mut c.fluxo, Token(i + 1), interesse)?;
                c.quer_escrever = falta;
            }
        }
    }
}

/// Lê o que chegou e responde cada requisição completa. Devolve falso se a conexão acabou.
fn atender(c: &mut Conexao, quente: &Quente, buf: &mut [u8], corpo: &mut Vec<u8>, ler: bool) -> bool {
    let mut cliente_fechou = false;
    if ler && !c.fechar {
        loop {
            match c.fluxo.read(buf) {
                Ok(0) => {
                    // O cliente fechou a escrita: responde o que já chegou e fecha depois.
                    cliente_fechou = true;
                    break;
                }
                Ok(n) => c.entrada.extend_from_slice(&buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
    }
    // Pipelining: responde todas as requisições completas, em ordem.
    let mut ini = 0;
    while !c.fechar {
        let resto = &c.entrada[ini..];
        let Some(fim) = achar_fim_cabecalho(resto) else {
            if resto.len() > MAX_REQUISICAO {
                responder_erro(&mut c.saida, 431, "requisição grande demais", true);
                c.fechar = true;
            }
            break;
        };
        let fechar = responder(&resto[..fim], quente, &mut c.saida, corpo);
        ini += fim + 4;
        if fechar {
            c.fechar = true;
        }
    }
    c.entrada.drain(..ini);
    if cliente_fechou {
        c.fechar = true;
    }
    true
}

/// Escreve a saída pendente. Devolve falso se a conexão acabou.
fn escrever(c: &mut Conexao) -> bool {
    while c.enviado < c.saida.len() {
        match c.fluxo.write(&c.saida[c.enviado..]) {
            Ok(0) => return false,
            Ok(n) => c.enviado += n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return true,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }
    c.saida.clear();
    c.enviado = 0;
    !c.fechar
}

fn achar_fim_cabecalho(b: &[u8]) -> Option<usize> {
    b.windows(4).position(|w| w == b"\r\n\r\n")
}

/// Responde uma requisição (cabeçalho sem o \r\n\r\n final). Devolve se a conexão deve fechar.
pub fn responder(req: &[u8], quente: &Quente, saida: &mut Vec<u8>, corpo: &mut Vec<u8>) -> bool {
    let linha_fim = req.iter().position(|&b| b == b'\r').unwrap_or(req.len());
    let linha = &req[..linha_fim];
    let mut partes = linha.split(|&b| b == b' ');
    let (Some(metodo), Some(alvo), Some(versao)) = (partes.next(), partes.next(), partes.next()) else {
        responder_erro(saida, 400, "requisição inválida", true);
        return true;
    };
    // HTTP/1.0 fecha por padrão; HTTP/1.1 mantém, salvo "Connection: close".
    let cabecalhos = &req[linha_fim..];
    let fechar = if versao == b"HTTP/1.1" {
        tem_connection(cabecalhos, b"close")
    } else if versao == b"HTTP/1.0" {
        !tem_connection(cabecalhos, b"keep-alive")
    } else {
        responder_erro(saida, 505, "só HTTP/1.x", true);
        return true;
    };
    if tem_cabecalho(cabecalhos, b"content-length") || tem_cabecalho(cabecalhos, b"transfer-encoding") {
        // Sem corpo nesta API: aceitar um corpo sem lê-lo desalinharia o pipelining.
        responder_erro(saida, 400, "requisição com corpo", true);
        return true;
    }
    if metodo != b"GET" && metodo != b"HEAD" {
        responder_erro(saida, 405, "só GET", fechar);
        return fechar;
    }
    let caminho = alvo.split(|&b| b == b'?').next().unwrap_or(alvo);
    let Some(resto) = caminho.strip_prefix(b"/cep/") else {
        responder_erro(saida, 404, "use /cep/00000000", fechar);
        return fechar;
    };
    let Some(cep) = ler_cep(resto) else {
        responder_erro(saida, 400, "CEP inválido: use 8 dígitos", fechar);
        return fechar;
    };
    corpo.clear();
    let status = match quente.buscar(cep) {
        Consulta::Endereco { logradouro, complemento, bairro, cidade, uf } => {
            corpo.extend_from_slice(b"{\"cep\":\"");
            escrever_cep(corpo, cep);
            corpo.extend_from_slice(b"\",\"logradouro\":\"");
            escapar(corpo, logradouro);
            corpo.extend_from_slice(b"\",\"complemento\":\"");
            escapar(corpo, complemento);
            corpo.extend_from_slice(b"\",\"bairro\":\"");
            escapar(corpo, bairro);
            corpo.extend_from_slice(b"\",\"cidade\":\"");
            escapar(corpo, cidade);
            corpo.extend_from_slice(b"\",\"uf\":\"");
            escapar(corpo, uf);
            corpo.extend_from_slice(b"\"}");
            200
        }
        Consulta::Faixa { cidade, uf } => {
            // CEP geral de cidade: só a cidade é conhecida.
            corpo.extend_from_slice(b"{\"cep\":\"");
            escrever_cep(corpo, cep);
            corpo.extend_from_slice(b"\",\"cidade\":\"");
            escapar(corpo, cidade);
            corpo.extend_from_slice(b"\",\"uf\":\"");
            escapar(corpo, uf);
            corpo.extend_from_slice(b"\"}");
            200
        }
        Consulta::Inexistente => {
            corpo.extend_from_slice("{\"erro\":\"CEP não encontrado\"}".as_bytes());
            404
        }
    };
    cabecalho(saida, status, corpo.len(), fechar);
    if metodo == b"GET" {
        saida.extend_from_slice(corpo);
    }
    fechar
}

/// Aceita "01310100" e "01310-100".
fn ler_cep(b: &[u8]) -> Option<u32> {
    let mut v = 0u32;
    let mut n = 0;
    for (i, &d) in b.iter().enumerate() {
        if d == b'-' && i == 5 && n == 5 {
            continue;
        }
        if !d.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (d - b'0') as u32;
        n += 1;
    }
    (n == 8).then_some(v)
}

fn escrever_cep(s: &mut Vec<u8>, cep: u32) {
    let mut d = [0u8; 8];
    let mut x = cep;
    for i in (0..8).rev() {
        d[i] = b'0' + (x % 10) as u8;
        x /= 10;
    }
    s.extend_from_slice(&d);
}

/// Escapa uma string para JSON (aspas, barra invertida e controles).
fn escapar(s: &mut Vec<u8>, t: &str) {
    let b = t.as_bytes();
    let mut ini = 0;
    for (i, &c) in b.iter().enumerate() {
        if c == b'"' || c == b'\\' || c < 0x20 {
            s.extend_from_slice(&b[ini..i]);
            match c {
                b'"' => s.extend_from_slice(b"\\\""),
                b'\\' => s.extend_from_slice(b"\\\\"),
                b'\n' => s.extend_from_slice(b"\\n"),
                b'\t' => s.extend_from_slice(b"\\t"),
                _ => {
                    const H: &[u8; 16] = b"0123456789abcdef";
                    s.extend_from_slice(&[b'\\', b'u', b'0', b'0', H[(c >> 4) as usize], H[(c & 15) as usize]]);
                }
            }
            ini = i + 1;
        }
    }
    s.extend_from_slice(&b[ini..]);
}

fn cabecalho(s: &mut Vec<u8>, status: u16, tamanho: usize, fechar: bool) {
    let razao: &[u8] = match status {
        200 => b"200 OK",
        400 => b"400 Bad Request",
        404 => b"404 Not Found",
        405 => b"405 Method Not Allowed",
        431 => b"431 Request Header Fields Too Large",
        _ => b"505 HTTP Version Not Supported",
    };
    s.extend_from_slice(b"HTTP/1.1 ");
    s.extend_from_slice(razao);
    s.extend_from_slice(b"\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: ");
    let mut num = [0u8; 20];
    let mut i = num.len();
    let mut x = tamanho;
    loop {
        i -= 1;
        num[i] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    s.extend_from_slice(&num[i..]);
    if status == 405 {
        s.extend_from_slice(b"\r\nAllow: GET, HEAD");
    }
    s.extend_from_slice(if fechar { b"\r\nConnection: close\r\n\r\n" } else { b"\r\n\r\n" });
}

fn responder_erro(s: &mut Vec<u8>, status: u16, msg: &str, fechar: bool) {
    let mut corpo = Vec::with_capacity(msg.len() + 12);
    corpo.extend_from_slice(b"{\"erro\":\"");
    escapar(&mut corpo, msg);
    corpo.extend_from_slice(b"\"}");
    cabecalho(s, status, corpo.len(), fechar);
    s.extend_from_slice(&corpo);
}

/// Procura um cabeçalho pelo nome, sem diferenciar maiúsculas.
fn valor_cabecalho<'a>(cabecalhos: &'a [u8], nome: &[u8]) -> Option<&'a [u8]> {
    for linha in cabecalhos.split(|&b| b == b'\n') {
        let linha = linha.strip_suffix(b"\r").unwrap_or(linha);
        let Some(p) = linha.iter().position(|&b| b == b':') else { continue };
        if linha[..p].eq_ignore_ascii_case(nome) {
            return Some(linha[p + 1..].trim_ascii());
        }
    }
    None
}

fn tem_cabecalho(cabecalhos: &[u8], nome: &[u8]) -> bool {
    valor_cabecalho(cabecalhos, nome).is_some()
}

fn tem_connection(cabecalhos: &[u8], token: &[u8]) -> bool {
    valor_cabecalho(cabecalhos, b"connection")
        .is_some_and(|v| v.split(|&b| b == b',').any(|t| t.trim_ascii().eq_ignore_ascii_case(token)))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_cep_com_e_sem_hifen() {
        assert_eq!(ler_cep(b"01310100"), Some(1310100));
        assert_eq!(ler_cep(b"01310-100"), Some(1310100));
        assert_eq!(ler_cep(b"0131010"), None);
        assert_eq!(ler_cep(b"013101000"), None);
        assert_eq!(ler_cep(b"0131-0100"), None);
        assert_eq!(ler_cep(b"abcdefgh"), None);
    }

    #[test]
    fn escapa_json() {
        let mut s = Vec::new();
        escapar(&mut s, "a\"b\\c\nd\u{1}é");
        assert_eq!(String::from_utf8(s).unwrap(), "a\\\"b\\\\c\\nd\\u0001é");
    }

    /// Base pequena: um endereço com aspas no nome, um CEP geral (faixa) e vizinhos.
    fn quente() -> Quente {
        use crate::{construir, Motor, Municipio, Registro, Tecnicas};
        let muns = vec![Municipio { id: 1, nome: "São Paulo".into(), uf: "SP".into() }];
        let mut regs: Vec<Registro> = (0..50u32)
            .map(|i| Registro {
                cep: 1_310_000 + i * 10,
                logradouro: format!("Rua {i}"),
                complemento: String::new(),
                bairro: "Bela Vista".into(),
                municipio: 1,
                geral: false,
            })
            .collect();
        regs.push(Registro {
            cep: 1_310_100 + 5,
            logradouro: "Avenida \"Paulista\"".into(),
            complemento: "lado par".into(),
            bairro: "Bela Vista".into(),
            municipio: 1,
            geral: false,
        });
        regs.push(Registro { cep: 1_000_000, logradouro: String::new(), complemento: String::new(), bairro: String::new(), municipio: 1, geral: true });
        regs.sort_by_key(|r| r.cep);
        let bytes = construir(&regs, &muns, Tecnicas::todas()).bytes;
        let m = Motor::abrir(&bytes).unwrap();
        Quente::novo(m.exportar().unwrap())
    }

    /// Lê uma resposta HTTP inteira (cabeçalho + Content-Length) de um leitor com buffer.
    fn ler_resposta(r: &mut impl std::io::BufRead) -> (String, Vec<String>, String) {
        let mut status = String::new();
        r.read_line(&mut status).unwrap();
        let mut cab = Vec::new();
        let mut tam = 0;
        loop {
            let mut l = String::new();
            r.read_line(&mut l).unwrap();
            if l == "\r\n" {
                break;
            }
            if let Some(v) = l.strip_prefix("Content-Length: ") {
                tam = v.trim().parse().unwrap();
            }
            cab.push(l.trim_end().to_string());
        }
        let mut corpo = vec![0; tam];
        r.read_exact(&mut corpo).unwrap();
        (status.trim_end().to_string(), cab, String::from_utf8(corpo).unwrap())
    }

    #[test]
    fn responde_pela_rede_com_pipelining() {
        let q = Arc::new(quente());
        let escuta = abrir_escuta("127.0.0.1:0".parse().unwrap()).unwrap();
        let endereco = escuta.local_addr().unwrap();
        let q2 = Arc::clone(&q);
        std::thread::spawn(move || laco(escuta, &q2));

        let mut s = std::net::TcpStream::connect(endereco).unwrap();
        // Quatro requisições num só envio; a última pede para fechar.
        s.write_all(
            b"GET /cep/01310105 HTTP/1.1\r\nHost: x\r\n\r\n\
              GET /cep/01000-000 HTTP/1.1\r\nHost: x\r\n\r\n\
              GET /cep/99999999 HTTP/1.1\r\nHost: x\r\n\r\n\
              GET /cep/12 HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
        let mut r = std::io::BufReader::new(s);

        let (st, _, corpo) = ler_resposta(&mut r);
        assert_eq!(st, "HTTP/1.1 200 OK");
        let j: serde_json::Value = serde_json::from_str(&corpo).unwrap();
        assert_eq!(j["cep"], "01310105");
        assert_eq!(j["logradouro"], "Avenida \"Paulista\"");
        assert_eq!(j["complemento"], "lado par");
        assert_eq!(j["cidade"], "São Paulo");
        assert_eq!(j["uf"], "SP");

        let (st, _, corpo) = ler_resposta(&mut r);
        assert_eq!(st, "HTTP/1.1 200 OK");
        let j: serde_json::Value = serde_json::from_str(&corpo).unwrap();
        assert_eq!((j["cep"].as_str(), j["cidade"].as_str(), j.get("logradouro")), (Some("01000000"), Some("São Paulo"), None));

        let (st, _, _) = ler_resposta(&mut r);
        assert_eq!(st, "HTTP/1.1 404 Not Found");

        let (st, cab, _) = ler_resposta(&mut r);
        assert_eq!(st, "HTTP/1.1 400 Bad Request");
        assert!(cab.iter().any(|c| c == "Connection: close"));
        // O servidor fechou depois da última resposta.
        let mut resto = Vec::new();
        assert_eq!(r.read_to_end(&mut resto).unwrap(), 0);
    }

    #[test]
    fn connection_close_e_versoes() {
        assert!(tem_connection(b"\r\nHost: x\r\nConnection: Close", b"close"));
        assert!(tem_connection(b"\r\nconnection: keep-alive, Upgrade", b"keep-alive"));
        assert!(!tem_connection(b"\r\nHost: x", b"close"));
    }
}
