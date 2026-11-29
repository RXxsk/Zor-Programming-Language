use std::{env, fs, process::ExitCode};
use zor_compiler::{analyze, check_ownership, lex, parse, validate_indentation};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        eprintln!("Uso: zorc analizar <archivo.zor> | zorc --version");
        return ExitCode::from(2);
    };

    if command == "--version" || command == "-V" {
        if args.next().is_some() {
            eprintln!("La opción de versión no acepta argumentos adicionales.");
            return ExitCode::from(2);
        }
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
    match lex(&source) {
        Ok(tokens) => match parse(&tokens) {
            Ok(program) => match analyze(&program) {
                Ok(model) => {
                    if let Err(mut ownership) = check_ownership(&program, &model) {
                        diagnostics.append(&mut ownership);
                    }
                }
                Err(mut semantic) => diagnostics.append(&mut semantic),
            },
            Err(mut syntax) => diagnostics.append(&mut syntax),
        },
        Err(mut lexical) => diagnostics.append(&mut lexical),
    }

    if diagnostics.is_empty() {
        println!(
            "Análisis léxico, sintáctico, semántico, de movimientos e indentación correctos para Zor v0.1. No valida préstamos explícitos, capacidades ni ejecución."
        );
        ExitCode::SUCCESS
    } else {
        for diagnostic in diagnostics {
            eprintln!("{path}: {diagnostic}");
        }
        ExitCode::FAILURE
    }
}
