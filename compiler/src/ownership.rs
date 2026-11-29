use std::collections::BTreeMap;

use crate::ast::{ExpressionKind, Program, StatementKind};
use crate::diagnostic::{Diagnostic, DiagnosticKind};
use crate::semantic::{SemanticModel, SemanticType};

/// Comprueba transferencias de propiedad para el subconjunto lineal v0.1.
///
/// En esta versión, texto es propietario y se mueve al inicializar otra
/// variable. Enteros y decimales son valores Copy. Mostrar solo lee el valor.
pub fn check_ownership(
    program: &Program,
    model: &SemanticModel,
) -> Result<(), Vec<Diagnostic>> {
    let types: BTreeMap<&str, SemanticType> = model
        .symbols
        .iter()
        .map(|symbol| (symbol.name.as_str(), symbol.ty))
        .collect();
    let mut moved = BTreeMap::<String, crate::diagnostic::Span>::new();
    let mut diagnostics = Vec::new();

    for statement in &program.statements {
        match &statement.kind {
            StatementKind::Define { value, .. } => {
                if let ExpressionKind::Identifier(name) = &value.kind {
                    if let Some(moved_at) = moved.get(name) {
                        diagnostics.push(use_after_move(name, value.span, *moved_at));
                    } else if types.get(name.as_str()) == Some(&SemanticType::Text) {
                        moved.insert(name.clone(), value.span);
                    }
                }
            }
            StatementKind::Show { value } => {
                if let ExpressionKind::Identifier(name) = &value.kind {
                    if let Some(moved_at) = moved.get(name) {
                        diagnostics.push(use_after_move(name, value.span, *moved_at));
                    }
                }
            }
        }
    }

    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(diagnostics)
    }
}

fn use_after_move(
    name: &str,
    span: crate::diagnostic::Span,
    moved_at: crate::diagnostic::Span,
) -> Diagnostic {
    Diagnostic {
        kind: DiagnosticKind::Ownership,
        message: format!(
            "No se puede usar '{name}': su valor de texto ya fue movido en la línea {}, columna {}.",
            moved_at.start.line, moved_at.start.column
        ),
        span,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analyze, lex, parse};

    fn check_source(source: &str) -> Result<(), Vec<Diagnostic>> {
        let tokens = lex(source).expect("fuente de prueba léxicamente válida");
        let program = parse(&tokens).expect("fuente de prueba sintácticamente válida");
        let model = analyze(&program).expect("fuente de prueba semánticamente válida");
        check_ownership(&program, &model)
    }

    #[test]
    fn allows_reading_text_before_move() {
        assert!(check_source(
            "definir original = \"hola\"\nmostrar original\ndefinir destino = original\nmostrar destino"
        ).is_ok());
    }

    #[test]
    fn rejects_read_after_text_move() {
        let errors = check_source(
            "definir original = \"hola\"\ndefinir destino = original\nmostrar original"
        ).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, DiagnosticKind::Ownership);
        assert!(errors[0].message.contains("ya fue movido"));
        assert!(errors[0].message.contains("línea 2"));
    }

    #[test]
    fn rejects_second_move() {
        let errors = check_source(
            "definir original = \"hola\"\ndefinir primero = original\ndefinir segundo = original"
        ).unwrap_err();
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn copies_scalar_values() {
        assert!(check_source(
            "definir numero = 42\ndefinir copia = numero\nmostrar numero\nmostrar copia"
        ).is_ok());
    }

    #[test]
    fn tracks_chained_moves() {
        let errors = check_source(
            "definir primero = \"hola\"\ndefinir segundo = primero\ndefinir tercero = segundo\nmostrar primero\nmostrar segundo\nmostrar tercero"
        ).unwrap_err();
        assert_eq!(errors.len(), 2);
    }
}
