//! Punto de entrada de la CLI `zorc`.
//!
//! Etapa 0: solo `--version` y `--help` funcionan. Los demás comandos
//! existen como interfaz objetivo y devuelven un error claro, sin fingir
//! que compilan o ejecutan. Su implementación corresponde a la Etapa 4.

#![forbid(unsafe_code)]

use std::env;
use std::process::ExitCode;
use zorc::{ayuda, no_implementado, version};

fn main() -> ExitCode {
    let argumentos: Vec<String> = env::args().collect();
    match argumentos.get(1).map(String::as_str) {
        None => {
            eprintln!("{}", ayuda());
            ExitCode::from(2)
        }
        Some("--version" | "-V") => {
            println!("{}", version());
            ExitCode::SUCCESS
        }
        Some("--help" | "-h" | "ayuda") => {
            println!("{}", ayuda());
            ExitCode::SUCCESS
        }
        Some("nuevo") => {
            eprintln!("{}", no_implementado("zorc nuevo", 4));
            ExitCode::from(2)
        }
        Some("compilar") => {
            eprintln!("{}", no_implementado("zorc compilar", 4));
            ExitCode::from(2)
        }
        Some("ejecutar") => {
            eprintln!("{}", no_implementado("zorc ejecutar", 4));
            ExitCode::from(2)
        }
        Some(otro) => {
            eprintln!("comando desconocido: {otro}\n\n{}", ayuda());
            ExitCode::from(2)
        }
    }
}
