//! Campaña extendida de fuzzing determinista (Etapa 7).
//!
//! Uso: `cargo run --release --example fuzzing_extendido -- [semilla] [iteraciones]`
//! Sin argumentos: semilla 20261226 y 200000 iteraciones. La misma
//! semilla reproduce la misma campaña; un hallazgo imprime semilla,
//! iteración y entrada antes de abortar.

use std::time::Instant;

fn main() {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let semilla: u64 = argumentos
        .first()
        .and_then(|texto| texto.parse().ok())
        .unwrap_or(20_261_226);
    let iteraciones: usize = argumentos
        .get(1)
        .and_then(|texto| texto.parse().ok())
        .unwrap_or(200_000);
    let inicio = Instant::now();
    let informe = zorc::fuzzing::ejecutar_campana(semilla, iteraciones);
    println!("{informe:#?}");
    println!("duración: {:?}", inicio.elapsed());
}
