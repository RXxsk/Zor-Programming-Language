use std::{env, fs, process::ExitCode};
use zor_compiler::{lex, validate_indentation};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        eprintln!("Uso: zorc analizar <archivo.zor> | zorc --version");
        return ExitCode::from(2);
    };

    if command == "--version" || command == "-V" {
        println!("zorc {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    if command != "analizar" {
        eprintln!("Comando aún no implementado: {command}");
        return ExitCode::from(2);
    }

    let Some(path) = args.next() else {
        eprintln!("Falta la ruta del archivo .zor.");
        return ExitCode::from(2);
    };
    if args.next().is_some() {
        eprintln!("Se recibió más de una ruta; utiliza una sola ruta .zor.");
        return ExitCode::from(2);
    }
    if !path.ends_with(".zor") {
        eprintln!("El archivo debe tener extensión .zor.");
        return ExitCode::from(2);
    }

    let source = match fs::read_to_string(&path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("No se pudo leer {path}: {error}");
            return ExitCode::FAILURE;
        }
    };

    let mut diagnostics = validate_indentation(&source);
    if let Err(mut lexical) = lex(&source) {
        diagnostics.append(&mut lexical);
    }

    if diagnostics.is_empty() {
        println!("Análisis léxico e indentación correctos. Esto no implica que el programa sea sintáctica o semánticamente válido.");
        ExitCode::SUCCESS
    } else {
        for diagnostic in diagnostics { eprintln!("{path}: {diagnostic}"); }
        ExitCode::FAILURE
    }
}
