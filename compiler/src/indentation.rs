use crate::diagnostic::{Diagnostic, DiagnosticKind, Position, Span};

/// Comprueba que la indentación use espacios en múltiplos de cuatro.
/// No intenta validar todavía la estructura gramatical de los bloques.
pub fn validate_indentation(source: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    for (line_index, line) in source.lines().enumerate() {
        let mut width = 0usize;
        let mut saw_tab = false;

        for ch in line.chars() {
            match ch {
                ' ' => width += 1,
                '\t' => saw_tab = true,
                _ => break,
            }
        }

        if saw_tab {
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::Indentation,
                message: "No se permiten tabuladores; utiliza cuatro espacios por nivel.".into(),
                span: Span {
                    start: Position { line: line_index + 1, column: 1 },
                    end: Position { line: line_index + 1, column: width + 2 },
                },
            });
        } else if width & 3 != 0 {
            // Cuatro es una potencia de dos; la máscara evita depender de
            // usize::is_multiple_of, que requiere una versión más reciente de Rust.
            diagnostics.push(Diagnostic {
                kind: DiagnosticKind::Indentation,
                message: format!("La indentación tiene {width} espacios; debe ser múltiplo de cuatro."),
                span: Span {
                    start: Position { line: line_index + 1, column: 1 },
                    end: Position { line: line_index + 1, column: width + 1 },
                },
            });
        }
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_zero_and_four_space_levels() {
        assert!(validate_indentation("definir x = 1\nsi x es 1\n    mostrar x\n").is_empty());
    }

    #[test]
    fn rejects_tabs() {
        assert_eq!(validate_indentation("\tmostrar x").len(), 1);
    }

    #[test]
    fn rejects_partial_indent() {
        assert_eq!(validate_indentation("  mostrar x").len(), 1);
    }

    #[test]
    fn reports_each_invalid_line() {
        assert_eq!(validate_indentation("  a\n\tb\n").len(), 2);
    }
}
