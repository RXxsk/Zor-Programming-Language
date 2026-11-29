use std::collections::BTreeMap;

use crate::ast::{Expression, ExpressionKind, Program, StatementKind};
use crate::diagnostic::{Diagnostic, DiagnosticKind, Span};

/// Tipos que el frontend v0.1 puede inferir de sus literales.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticType {
    Integer,
    Decimal,
    Text,
}

/// Símbolo declarado en el ámbito global del subconjunto v0.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub ty: SemanticType,
    pub declaration: Span,
}

/// Resultado del análisis semántico; conserva el orden de declaración en el fuente.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SemanticModel {
    pub symbols: Vec<Symbol>,
}

/// Comprueba nombres y referencias en el subconjunto sin bloques de Zor v0.1.
///
/// Las declaraciones son inmutables y visibles desde el punto en que aparecen.
/// No se permite redeclarar un nombre en el ámbito global de este subconjunto.
pub fn analyze(program: &Program) -> Result<SemanticModel, Vec<Diagnostic>> {
    let mut symbol_index = BTreeMap::<String, Symbol>::new();
    let mut declared_symbols = Vec::new();
    let mut diagnostics = Vec::new();

    for statement in &program.statements {
        match &statement.kind {
            StatementKind::Define { name, value } => {
                let inferred = infer_expression(value, &symbol_index, &mut diagnostics);

                if symbol_index.contains_key(name) {
                    diagnostics.push(Diagnostic {
                        kind: DiagnosticKind::Semantic,
                        message: format!("El nombre '{name}' ya fue declarado en este ámbito."),
                        span: statement.span,
                    });
                    continue;
                }

                if let Some(ty) = inferred {
                    let symbol = Symbol {
                        name: name.clone(),
                        ty,
                        declaration: statement.span,
                    };
                    symbol_index.insert(name.clone(), symbol.clone());
                    declared_symbols.push(symbol);
                }
            }
            StatementKind::Show { value } => {
                let _ = infer_expression(value, &symbol_index, &mut diagnostics);
            }
        }
    }

    if diagnostics.is_empty() {
        Ok(SemanticModel {
            symbols: declared_symbols,
        })
    } else {
        Err(diagnostics)
    }
}

fn infer_expression(
    expression: &Expression,
    symbols: &BTreeMap<String, Symbol>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<SemanticType> {
    match &expression.kind {
        ExpressionKind::Integer(_) => Some(SemanticType::Integer),
        ExpressionKind::Decimal(_) => Some(SemanticType::Decimal),
        ExpressionKind::String(_) => Some(SemanticType::Text),
        ExpressionKind::Identifier(name) => match symbols.get(name) {
            Some(symbol) => Some(symbol.ty),
            None => {
                diagnostics.push(Diagnostic {
                    kind: DiagnosticKind::Semantic,
                    message: format!("El identificador '{name}' no está declarado antes de su uso."),
                    span: expression.span,
                });
                None
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lex, parse};

    fn analyze_source(source: &str) -> Result<SemanticModel, Vec<Diagnostic>> {
        let tokens = lex(source).expect("fuente de prueba léxicamente válida");
        let program = parse(&tokens).expect("fuente de prueba sintácticamente válida");
        analyze(&program)
    }

    #[test]
    fn infers_literal_types() {
        let model = analyze_source(
            "definir edad = 28\ndefinir precio = 3.5\ndefinir nombre = \"Ada\"",
        ).unwrap();

        assert_eq!(model.symbols.len(), 3);
        assert_eq!(model.symbols[0].ty, SemanticType::Integer);
        assert_eq!(model.symbols[1].ty, SemanticType::Decimal);
        assert_eq!(model.symbols[2].ty, SemanticType::Text);
    }

    #[test]
    fn resolves_previous_declarations() {
        let model = analyze_source("definir edad = 28\ndefinir edad_copia = edad\nmostrar edad_copia").unwrap();
        assert_eq!(model.symbols.len(), 2);
        assert_eq!(model.symbols[1].ty, SemanticType::Integer);
    }

    #[test]
    fn rejects_unknown_identifiers() {
        let errors = analyze_source("mostrar fantasma").unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, DiagnosticKind::Semantic);
        assert!(errors[0].message.contains("no está declarado"));
    }

    #[test]
    fn rejects_use_before_declaration() {
        let errors = analyze_source("mostrar futuro\ndefinir futuro = 1").unwrap_err();
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn rejects_duplicate_declarations() {
        let errors = analyze_source("definir dato = 1\ndefinir dato = 2").unwrap_err();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.contains("ya fue declarado"));
    }

    #[test]
    fn does_not_insert_symbol_with_invalid_initializer() {
        let errors = analyze_source("definir copia = ausente\nmostrar copia").unwrap_err();
        assert_eq!(errors.len(), 2);
    }
}
