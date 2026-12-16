//! ABI em C do motor de CEP (ADR-0005).
//!
//! Contrato, em resumo (o detalhe está em `include/cep.h` e em `README.md`):
//!
//! - **Handle opaco** (`cep_motor *`): `cep_abrir` devolve, `cep_fechar` solta. Cada `cep_abrir`
//!   bem-sucedido pede exatamente um `cep_fechar`.
//! - **Uma instância por base e modo no processo**: abrir de novo o mesmo arquivo no mesmo modo
//!   devolve o MESMO ponteiro (um registro global guarda um `Weak` de cada instância viva). Um
//!   arquivo trocado no mesmo caminho (outro inode, tamanho ou data) abre uma instância nova:
//!   é assim que um SDK faz `recarregar()` (abrir o novo, trocar, fechar o antigo).
//! - **Buffer do chamador**: `cep_buscar` escreve os textos em UTF-8 (sem `\0`) num buffer que
//!   quem chama fornece; `cep_endereco` diz onde começa e quanto mede cada campo. A biblioteca
//!   não aloca nada que o chamador precise liberar.
//! - **Erros por código** (`CEP_*`), com a mensagem em `cep_ultimo_erro()` (por thread).
//! - **Nenhum pânico atravessa a fronteira**: toda função exportada roda em `catch_unwind` e o
//!   crate compila com `panic = "unwind"`.
//! - `cep_buscar` pode ser chamada de várias threads ao mesmo tempo com o mesmo handle.

#![allow(non_camel_case_types)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use cep_motor::{Consulta, Quente, Rastro, Saida, Tipo};
use memmap2::Mmap;

// ---------------------------------------------------------------------------------------------
// Constantes da ABI

/// Versão maior da ABI. Um SDK recusa carregar uma biblioteca com versão maior diferente.
pub const CEP_ABI_MAJOR: u32 = 1;
/// Versão menor da ABI: só cresce com funções novas (compatível para trás).
pub const CEP_ABI_MINOR: u32 = 0;

/// Deu certo (em `cep_buscar`: o CEP existe, como endereço ou como faixa).
pub const CEP_OK: i32 = 0;
/// `cep_buscar`: o CEP não existe na base (nem como faixa de município).
pub const CEP_INEXISTENTE: i32 = 1;
/// Não foi possível abrir ou mapear o arquivo (não existe, sem permissão...).
pub const CEP_ERRO_ARQUIVO: i32 = -1;
/// O arquivo não é uma base `.cep` válida, é de outra versão ou está corrompido.
pub const CEP_ERRO_FORMATO: i32 = -2;
/// Argumento inválido: ponteiro nulo, modo desconhecido, CEP fora de 0..=99999999, texto que
/// não é CEP, `tamanho` da struct menor que o desta versão.
pub const CEP_ERRO_ARGUMENTO: i32 = -3;
/// O buffer não comporta os textos; `*usado` traz o tamanho necessário. Nada foi escrito.
pub const CEP_BUFFER_PEQUENO: i32 = -4;
/// Erro interno (um pânico capturado). A mensagem está em `cep_ultimo_erro()`.
pub const CEP_ERRO_INTERNO: i32 = -99;

/// Modo arquivo: consulta direto do arquivo mapeado (mmap). Abertura instantânea; memória
/// compartilhada pelo sistema entre processos. Padrão para PHP-FPM e similares.
pub const CEP_ARQUIVO: i32 = 0;
/// Modo memória: o arquivo é decodificado uma vez (~0,3 s, ~29 MB) e a consulta fica ~20x mais
/// rápida. Exige uma instância por processo (o registro global garante).
pub const CEP_MEMORIA: i32 = 1;

/// `cep_endereco.tipo`: CEP inexistente.
pub const CEP_TIPO_INEXISTENTE: i32 = 0;
/// `cep_endereco.tipo`: endereço completo (logradouro, complemento, bairro, cidade, UF).
pub const CEP_TIPO_ENDERECO: i32 = 1;
/// `cep_endereco.tipo`: CEP geral de localidade (faixa do município): só cidade e UF.
pub const CEP_TIPO_FAIXA: i32 = 2;

/// Tamanho de buffer que basta para qualquer CEP: cada um dos 5 textos tem até 255 bytes (o modo
/// memória recusa bases com textos maiores), 1.275 no total. Com ele, `CEP_BUFFER_PEQUENO` não
/// acontece na prática.
pub const CEP_BUFFER_RECOMENDADO: usize = 2048;

// ---------------------------------------------------------------------------------------------
// Tipos da ABI

/// Um campo de texto dentro do buffer do chamador: bytes UTF-8 em `buf[inicio .. inicio+tamanho]`,
/// sem `\0`. Campo vazio: `tamanho == 0`.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct cep_campo {
    pub inicio: u32,
    pub tamanho: u32,
}

/// Resultado de `cep_buscar`.
///
/// Antes de chamar, preencha `tamanho = sizeof(cep_endereco)`: é o que deixa a struct crescer
/// em versões futuras sem quebrar quem foi compilado com a antiga.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct cep_endereco {
    /// Entrada: `sizeof(cep_endereco)` de quem chama.
    pub tamanho: u32,
    /// `CEP_TIPO_ENDERECO`, `CEP_TIPO_FAIXA` ou `CEP_TIPO_INEXISTENTE`.
    pub tipo: i32,
    /// O CEP consultado (8 dígitos como inteiro: 01310-100 é 1310100).
    pub cep: u32,
    /// Vazio no tipo faixa.
    pub logradouro: cep_campo,
    /// Ex.: "lado par", "até 999/1000". Vazio na maioria dos CEPs.
    pub complemento: cep_campo,
    /// Vazio no tipo faixa.
    pub bairro: cep_campo,
    pub cidade: cep_campo,
    /// Sigla, 2 letras.
    pub uf: cep_campo,
}

/// Metadados de um handle (`cep_informacoes`).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct cep_info {
    /// Entrada: `sizeof(cep_info)` de quem chama.
    pub tamanho: u32,
    /// `CEP_ARQUIVO` ou `CEP_MEMORIA`.
    pub modo: i32,
    /// CEPs na base, contando os CEPs gerais de localidade.
    pub ceps: u64,
    /// Modo memória: bytes das estruturas em memória. Modo arquivo: tamanho do arquivo mapeado.
    pub memoria: u64,
}

// ---------------------------------------------------------------------------------------------
// Instância e registro global

/// O que fica por trás de um `cep_motor *` (opaco em C).
pub struct Motor {
    base: Base,
    modo: i32,
    ceps: u64,
}

enum Base {
    /// A ordem dos campos importa: `motor` empresta os bytes de `_mmap` e é solto antes dele.
    Arquivo { motor: cep_motor::Motor<'static>, _mmap: Mmap },
    Memoria(Quente),
}

const _: () = {
    const fn sync_send<T: Send + Sync>() {}
    sync_send::<Motor>();
};

/// Identidade do arquivo: caminho canônico, modo e o que muda quando a base é trocada.
#[derive(Hash, PartialEq, Eq, Clone, Debug)]
struct Chave {
    caminho: PathBuf,
    modo: i32,
    dispositivo: u64,
    inode: u64,
    tamanho: u64,
    modificado_ns: i128,
}

fn registro() -> &'static Mutex<HashMap<Chave, Weak<Motor>>> {
    static R: OnceLock<Mutex<HashMap<Chave, Weak<Motor>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

fn chave(caminho: &str, modo: i32) -> Result<Chave, (i32, String)> {
    let erro = |e: std::io::Error| (CEP_ERRO_ARQUIVO, format!("{caminho}: {e}"));
    let canonico = std::fs::canonicalize(caminho).map_err(erro)?;
    let md = std::fs::metadata(&canonico).map_err(erro)?;
    if !md.is_file() {
        return Err((CEP_ERRO_ARQUIVO, format!("{caminho}: não é um arquivo")));
    }
    let modificado_ns = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i128)
        .unwrap_or(0);
    #[cfg(unix)]
    let (dispositivo, inode) = {
        use std::os::unix::fs::MetadataExt;
        (md.dev(), md.ino())
    };
    #[cfg(not(unix))]
    let (dispositivo, inode) = (0, 0);
    Ok(Chave { caminho: canonico, modo, dispositivo, inode, tamanho: md.len(), modificado_ns })
}

fn carregar(c: &Chave) -> Result<Motor, (i32, String)> {
    let nome = c.caminho.display();
    let f = std::fs::File::open(&c.caminho).map_err(|e| (CEP_ERRO_ARQUIVO, format!("{nome}: {e}")))?;
    // SAFETY: o arquivo precisa não ser alterado no lugar enquanto estiver mapeado (ver README:
    // troque a base por `rename`, que preserva quem já mapeou).
    let mmap = unsafe { Mmap::map(&f) }.map_err(|e| (CEP_ERRO_ARQUIVO, format!("{nome}: {e}")))?;
    // Um arquivo corrompido pode fazer a montagem entrar em pânico em algum índice fora do
    // lugar: isso vira CEP_ERRO_FORMATO, não um processo derrubado.
    let modo = c.modo;
    let r = capturar(move || -> Result<Motor, String> {
        // SAFETY: os bytes mapeados vivem enquanto `mmap` viver. No modo arquivo, `mmap` vai
        // para dentro da instância junto com o `motor`, que é solto antes (ordem dos campos em
        // `Base::Arquivo`); mover o `Mmap` não move os bytes. No modo memória, `motor` sai de
        // cena antes de `mmap` ser solto no fim deste bloco.
        let bytes: &'static [u8] = unsafe { std::slice::from_raw_parts(mmap.as_ptr(), mmap.len()) };
        let motor = cep_motor::Motor::abrir(bytes)?;
        let ceps = motor.ceps;
        if modo == CEP_MEMORIA {
            let q = Quente::novo(motor.exportar()?);
            drop(motor);
            Ok(Motor { base: Base::Memoria(q), modo, ceps })
        } else {
            Ok(Motor { base: Base::Arquivo { motor, _mmap: mmap }, modo, ceps })
        }
    });
    match r {
        Ok(Ok(m)) => Ok(m),
        Ok(Err(e)) => Err((CEP_ERRO_FORMATO, format!("{nome}: {e}"))),
        Err(p) => Err((CEP_ERRO_FORMATO, format!("{nome}: arquivo inválido ou corrompido ({})", texto_panico(&p)))),
    }
}

fn abrir(caminho: &str, modo: i32) -> Result<Arc<Motor>, (i32, String)> {
    let c = chave(caminho, modo)?;
    // A trava fica presa durante a carga: duas threads abrindo a mesma base ao mesmo tempo
    // montam UMA instância (a 2ª espera e recebe a mesma).
    let mut reg = registro().lock().unwrap_or_else(|e| e.into_inner());
    reg.retain(|_, w| w.strong_count() > 0);
    if let Some(m) = reg.get(&c).and_then(Weak::upgrade) {
        return Ok(m);
    }
    let m = Arc::new(carregar(&c)?);
    reg.insert(c, Arc::downgrade(&m));
    Ok(m)
}

// ---------------------------------------------------------------------------------------------
// Erros e pânicos

thread_local! {
    /// Verdadeiro enquanto esta thread roda código protegido por `catch_unwind`.
    static PROTEGIDO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ULTIMO_ERRO: RefCell<CString> = RefCell::new(CString::default());
    static SAIDA: RefCell<Saida> = RefCell::new(Saida::default());
}

fn definir_erro(msg: impl Into<String>) {
    let s = msg.into().replace('\0', " ");
    ULTIMO_ERRO.with(|e| *e.borrow_mut() = CString::new(s).unwrap_or_default());
}

fn falhar(codigo: i32, msg: impl Into<String>) -> i32 {
    definir_erro(msg);
    codigo
}

fn texto_panico(p: &Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "pânico".into())
}

/// Um pânico capturado por nós vira código de erro e mensagem em `cep_ultimo_erro`: não deve
/// sujar o stderr do processo hospedeiro. Pânicos fora das nossas funções seguem para o gancho
/// que já existia.
fn silenciar_panicos() {
    static UMA_VEZ: std::sync::Once = std::sync::Once::new();
    UMA_VEZ.call_once(|| {
        let anterior = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !PROTEGIDO.with(|p| p.get()) {
                anterior(info);
            }
        }));
    });
}

/// `catch_unwind` com o pânico silenciado (ver `silenciar_panicos`).
fn capturar<T>(f: impl FnOnce() -> T) -> std::thread::Result<T> {
    silenciar_panicos();
    let antes = PROTEGIDO.with(|p| p.replace(true));
    let r = catch_unwind(AssertUnwindSafe(f));
    PROTEGIDO.with(|p| p.set(antes));
    r
}

/// Roda `f` sem deixar um pânico atravessar a fronteira C.
fn proteger(f: impl FnOnce() -> i32) -> i32 {
    match capturar(f) {
        Ok(c) => c,
        Err(p) => falhar(CEP_ERRO_INTERNO, format!("erro interno: {}", texto_panico(&p))),
    }
}

// ---------------------------------------------------------------------------------------------
// Funções exportadas

/// Versão da ABI: `(CEP_ABI_MAJOR << 16) | CEP_ABI_MINOR`. O SDK confere a maior ao carregar.
#[unsafe(no_mangle)]
pub extern "C" fn cep_abi_versao() -> u32 {
    (CEP_ABI_MAJOR << 16) | CEP_ABI_MINOR
}

/// Abre a base em `caminho` (UTF-8, terminado em `\0`) no `modo` (`CEP_ARQUIVO` ou
/// `CEP_MEMORIA`) e escreve o handle em `*saida`.
///
/// Abrir de novo o mesmo arquivo no mesmo modo devolve o mesmo handle (mesmo ponteiro), sem
/// carregar de novo; cada abertura conta uma referência e pede o seu `cep_fechar`. Se o arquivo
/// foi trocado no caminho (outro inode, tamanho ou data), abre uma instância nova.
///
/// Erros: `CEP_ERRO_ARGUMENTO`, `CEP_ERRO_ARQUIVO`, `CEP_ERRO_FORMATO`, `CEP_ERRO_INTERNO`.
/// Em erro, `*saida` recebe NULL.
///
/// # Safety
/// `caminho` aponta para uma string terminada em `\0`; `saida` é um ponteiro válido.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cep_abrir(caminho: *const c_char, modo: i32, saida: *mut *mut Motor) -> i32 {
    proteger(|| {
        if saida.is_null() {
            return falhar(CEP_ERRO_ARGUMENTO, "saida é NULL");
        }
        unsafe { *saida = std::ptr::null_mut() };
        if caminho.is_null() {
            return falhar(CEP_ERRO_ARGUMENTO, "caminho é NULL");
        }
        if modo != CEP_ARQUIVO && modo != CEP_MEMORIA {
            return falhar(CEP_ERRO_ARGUMENTO, format!("modo desconhecido: {modo}"));
        }
        let Ok(caminho) = unsafe { CStr::from_ptr(caminho) }.to_str() else {
            return falhar(CEP_ERRO_ARGUMENTO, "caminho não é UTF-8");
        };
        match abrir(caminho, modo) {
            Ok(m) => {
                unsafe { *saida = Arc::into_raw(m) as *mut Motor };
                CEP_OK
            }
            Err((c, msg)) => falhar(c, msg),
        }
    })
}

/// Solta uma referência ao handle. A instância é liberada quando a última referência sai.
/// NULL é aceito (não faz nada). Não use o handle depois de fechá-lo.
///
/// # Safety
/// `m` é NULL ou um handle de `cep_abrir` ainda não fechado.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cep_fechar(m: *mut Motor) {
    if m.is_null() {
        return;
    }
    let _ = capturar(|| drop(unsafe { Arc::from_raw(m as *const Motor) }));
}

/// Consulta o `cep` (8 dígitos como inteiro, 0..=99999999).
///
/// - Endereço ou faixa: devolve `CEP_OK`, preenche `*r` e escreve os textos em `buf`;
///   `*usado` recebe os bytes escritos.
/// - Inexistente: devolve `CEP_INEXISTENTE`, `r->tipo = CEP_TIPO_INEXISTENTE`, `*usado = 0`.
/// - Buffer pequeno: devolve `CEP_BUFFER_PEQUENO`, `*usado` recebe o tamanho necessário e nada
///   é escrito em `buf`. `CEP_BUFFER_RECOMENDADO` bytes sempre bastam.
///
/// `buf` pode ser NULL se `cap == 0`. `usado` pode ser NULL. Segura para várias threads com o
/// mesmo handle.
///
/// # Safety
/// `m` é um handle aberto; `r` aponta para um `cep_endereco` com `tamanho` preenchido; `buf`
/// tem `cap` bytes graváveis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cep_buscar(
    m: *const Motor,
    cep: u32,
    r: *mut cep_endereco,
    buf: *mut u8,
    cap: usize,
    usado: *mut usize,
) -> i32 {
    proteger(|| {
        if !usado.is_null() {
            unsafe { *usado = 0 };
        }
        if m.is_null() || r.is_null() || (buf.is_null() && cap > 0) {
            return falhar(CEP_ERRO_ARGUMENTO, "ponteiro NULL em cep_buscar");
        }
        let r = unsafe { &mut *r };
        if (r.tamanho as usize) < std::mem::size_of::<cep_endereco>() {
            return falhar(CEP_ERRO_ARGUMENTO, "cep_endereco.tamanho menor que sizeof(cep_endereco) desta versão");
        }
        if cep > 99_999_999 {
            return falhar(CEP_ERRO_ARGUMENTO, format!("CEP fora do intervalo: {cep}"));
        }
        let tamanho = r.tamanho;
        *r = cep_endereco { tamanho, cep, ..Default::default() };
        let m = unsafe { &*m };
        let buf: &mut [u8] = if cap == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(buf, cap) } };

        let (tipo, campos): (i32, [&str; 5]) = match &m.base {
            Base::Memoria(q) => match q.buscar(cep) {
                Consulta::Endereco { logradouro, complemento, bairro, cidade, uf } => {
                    (CEP_TIPO_ENDERECO, [logradouro, complemento, bairro, cidade, uf])
                }
                Consulta::Faixa { cidade, uf } => (CEP_TIPO_FAIXA, ["", "", "", cidade, uf]),
                Consulta::Inexistente => return CEP_INEXISTENTE,
            },
            Base::Arquivo { motor, .. } => {
                return SAIDA.with(|s| {
                    let s = &mut *s.borrow_mut();
                    let tipo = match motor.buscar_em(cep, s, &mut Rastro::desligado()) {
                        Tipo::Endereco => CEP_TIPO_ENDERECO,
                        Tipo::Faixa => {
                            s.logradouro.clear();
                            s.complemento.clear();
                            s.bairro.clear();
                            CEP_TIPO_FAIXA
                        }
                        Tipo::Inexistente => return CEP_INEXISTENTE,
                    };
                    escrever(r, tipo, [&s.logradouro, &s.complemento, &s.bairro, &s.cidade, &s.uf], buf, usado)
                });
            }
        };
        escrever(r, tipo, campos, buf, usado)
    })
}

fn escrever(r: &mut cep_endereco, tipo: i32, campos: [&str; 5], buf: &mut [u8], usado: *mut usize) -> i32 {
    let total: usize = campos.iter().map(|c| c.len()).sum();
    if !usado.is_null() {
        unsafe { *usado = total };
    }
    r.tipo = tipo;
    if total > buf.len() {
        return falhar(CEP_BUFFER_PEQUENO, format!("buffer de {} bytes; são precisos {total}", buf.len()));
    }
    let mut pos = 0usize;
    let mut saida = [cep_campo::default(); 5];
    for (i, c) in campos.iter().enumerate() {
        buf[pos..pos + c.len()].copy_from_slice(c.as_bytes());
        saida[i] = cep_campo { inicio: pos as u32, tamanho: c.len() as u32 };
        pos += c.len();
    }
    [r.logradouro, r.complemento, r.bairro, r.cidade, r.uf] = saida;
    CEP_OK
}

/// Converte um CEP em texto ("01310-100", "01310100", " 01.310-100 ") para o inteiro de
/// `cep_buscar`. Aceita exatamente 8 dígitos, com `-`, `.` e espaços como separadores.
/// Erro: `CEP_ERRO_ARGUMENTO`. O texto é UTF-8 com tamanho; não precisa de `\0`.
///
/// # Safety
/// `texto` tem `tamanho` bytes legíveis (pode ser NULL se `tamanho == 0`); `cep` é válido.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cep_normalizar(texto: *const u8, tamanho: usize, cep: *mut u32) -> i32 {
    proteger(|| {
        if cep.is_null() || (texto.is_null() && tamanho > 0) {
            return falhar(CEP_ERRO_ARGUMENTO, "ponteiro NULL em cep_normalizar");
        }
        let t: &[u8] = if tamanho == 0 { &[] } else { unsafe { std::slice::from_raw_parts(texto, tamanho) } };
        match normalizar(t) {
            Some(v) => {
                unsafe { *cep = v };
                CEP_OK
            }
            None => falhar(CEP_ERRO_ARGUMENTO, format!("CEP inválido: {:?}", String::from_utf8_lossy(t))),
        }
    })
}

fn normalizar(t: &[u8]) -> Option<u32> {
    let mut v = 0u32;
    let mut n = 0;
    for &b in t {
        match b {
            b'0'..=b'9' => {
                n += 1;
                if n > 8 {
                    return None;
                }
                v = v * 10 + (b - b'0') as u32;
            }
            b'-' | b'.' | b' ' | b'\t' => {}
            _ => return None,
        }
    }
    (n == 8).then_some(v)
}

/// Metadados do handle. Preencha `i->tamanho = sizeof(cep_info)` antes.
///
/// # Safety
/// `m` é um handle aberto; `i` é válido.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cep_informacoes(m: *const Motor, i: *mut cep_info) -> i32 {
    proteger(|| {
        if m.is_null() || i.is_null() {
            return falhar(CEP_ERRO_ARGUMENTO, "ponteiro NULL em cep_info");
        }
        let i = unsafe { &mut *i };
        if (i.tamanho as usize) < std::mem::size_of::<cep_info>() {
            return falhar(CEP_ERRO_ARGUMENTO, "cep_info.tamanho menor que sizeof(cep_info) desta versão");
        }
        let m = unsafe { &*m };
        let memoria = match &m.base {
            Base::Memoria(q) => q.memoria() as u64,
            Base::Arquivo { _mmap, .. } => _mmap.len() as u64,
        };
        *i = cep_info { tamanho: i.tamanho, modo: m.modo, ceps: m.ceps, memoria };
        CEP_OK
    })
}

/// Mensagem do último erro nesta thread (UTF-8, terminada em `\0`; "" se não houve erro).
/// O ponteiro vale até a próxima chamada à biblioteca na mesma thread: copie se for guardar.
/// Só tem sentido logo depois de uma função devolver código de erro.
#[unsafe(no_mangle)]
pub extern "C" fn cep_ultimo_erro() -> *const c_char {
    ULTIMO_ERRO.with(|e| e.borrow().as_ptr())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn normaliza_textos_de_cep() {
        assert_eq!(normalizar(b"01310-100"), Some(1310100));
        assert_eq!(normalizar(b" 01.310-100 "), Some(1310100));
        assert_eq!(normalizar(b"99999999"), Some(99_999_999));
        assert_eq!(normalizar(b"1310100"), None);
        assert_eq!(normalizar(b"013101000"), None);
        assert_eq!(normalizar(b"01310a100"), None);
        assert_eq!(normalizar(b""), None);
    }
}
