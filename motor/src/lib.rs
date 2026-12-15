//! Motor de CEP: a base nacional num único arquivo compacto, consultado direto dos bytes.

pub mod arquivo;
pub mod bits;
pub mod coluna;
pub mod complemento;
pub mod dicionario;
pub mod elias_fano;
pub mod huffman;
pub mod inteiros;
pub mod lacunas;
pub mod quente;
pub mod rastro;
pub mod servidor;
pub mod velhos;

pub use arquivo::{construir, Motor, Municipio, Registro, Resultado, Saida, Tecnicas, Tipo};
pub use quente::{Consulta, Quente};
pub use rastro::Rastro;
