use crate::ast::{Expression, ExpressionKind, Program, Statement, StatementKind};
use crate::diagnostic::{Diagnostic, DiagnosticKind, Position, Span};
use crate::lexer::{Keyword, Token, TokenKind};

/// Analiza el subconjunto inicial documentado: declaraciones simples y salida.
pub fn parse(tokens: &[Token]) -> Result<Program, Vec<Diagnostic>> {
    Parser::new(tokens).parse_program()
}

struct Parser<'a> {
    tokens: &'a [Token],
    cursor: usize,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            cursor: 0,
            diagnostics: Vec::new(),
        }
    }

    fn parse_program(mut self) -> Result<Program, Vec<Diagnostic>> {
        let mut statements = Vec::new();

        while self.cursor < self.tokens.len() {
            self.skip_newlines();
            if self.cursor >= self.tokens.len() {
                break;
            }

            match self.parse_statement() {
                Ok(statement) => statements.push(statement),
                Err(diagnostic) => {
                    self.diagnostics.push(diagnostic);
                    self.synchronize_line();
                    continue;
                }
            }

            if self.at_newline() {
                self.cursor += 1;
            } else if self.cursor < self.tokens.len() {
                self.diagnostics.push(self.unexpected(
                    "Se esperaba un salto de línea al final de la instrucción.",
                ));
                self.synchronize_line();
            }
        }

        if self.diagnostics.is_empty() {
            Ok(Program { statements })
        } else {
            Err(self.diagnostics)
        }
    }

    fn parse_statement(&mut self) -> Result<Statement, Diagnostic> {
        let first = self.current().ok_or_else(|| self.eof("Se esperaba una instrucción."))?;
        let start = first.span;

        let kind = match &first.kind {
            TokenKind::Keyword(Keyword::Definir) => {
                self.cursor += 1;
                let name = match self.current() {
                    Some(Token { kind: TokenKind::Identifier(name), .. }) => {
                        let name = name.clone();
                        self.cursor += 1;
                        name
                    }
                    _ => return Err(self.unexpected("Después de 'definir' se esperaba un identificador.")),
                };

                if !matches!(self.current().map(|token| &token.kind), Some(TokenKind::Equal)) {
                    return Err(self.unexpected("Después del nombre se esperaba '='."));
                }
                self.cursor += 1;
                let value = self.parse_atom()?;
                StatementKind::Define { name, value }
            }
            TokenKind::Keyword(Keyword::Mostrar) => {
                self.cursor += 1;
                let value = self.parse_atom()?;
                StatementKind::Show { value }
            }
            _ => return Err(self.unexpected(
                "Instrucción no incluida en el subconjunto actual; se esperaba 'definir' o 'mostrar'.",
            )),
        };

        let end = self.tokens.get(self.cursor.saturating_sub(1))
            .map(|token| token.span)
            .unwrap_or(start);

        Ok(Statement {
            kind,
            span: Span { start: start.start, end: end.end },
        })
    }

    fn parse_atom(&mut self) -> Result<Expression, Diagnostic> {
        let token = self.current().ok_or_else(|| self.eof("Se esperaba un valor."))?.clone();
        let kind = match token.kind {
            TokenKind::Integer(value) => ExpressionKind::Integer(value),
            TokenKind::Decimal(value) => ExpressionKind::Decimal(value),
            TokenKind::StringLiteral(value) => ExpressionKind::String(value),
            TokenKind::Identifier(value) => ExpressionKind::Identifier(value),
            _ => return Err(Diagnostic {
                kind: DiagnosticKind::Syntax,
                message: "Se esperaba un literal o identificador.".into(),
                span: token.span,
            }),
        };
        self.cursor += 1;
        Ok(Expression { kind, span: token.span })
    }

    fn current(&self) -> Option<&'a Token> {
        self.tokens.get(self.cursor)
    }

    fn at_newline(&self) -> bool {
        matches!(self.current().map(|token| &token.kind), Some(TokenKind::Newline))
    }

    fn skip_newlines(&mut self) {
        while self.at_newline() {
            self.cursor += 1;
        }
    }

    fn synchronize_line(&mut self) {
        while self.cursor < self.tokens.len() && !self.at_newline() {
            self.cursor += 1;
        }
        if self.at_newline() {
            self.cursor += 1;
        }
    }

    fn unexpected(&self, message: &str) -> Diagnostic {
        match self.current() {
            Some(token) => Diagnostic {
                kind: DiagnosticKind::Syntax,
                message: message.into(),
                span: token.span,
            },
            None => self.eof(message),
        }
    }

    fn eof(&self, message: &str) -> Diagnostic {
        let position = self.tokens.last().map(|token| token.span.end)
            .unwrap_or(Position { line: 1, column: 1 });
        Diagnostic {
            kind: DiagnosticKind::Syntax,
            message: message.into(),
            span: Span { start: position, end: position },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn parse_source(source: &str) -> Result<Program, Vec<Diagnostic>> {
        let tokens = lex(source).expect("el texto de prueba debe ser léxicamente válido");
        parse(&tokens)
    }

    #[test]
    fn parses_canonical_output_statement() {
        let program = parse_source("mostrar \"Hola, mundo desde Zor\"").unwrap();
        assert_eq!(program.statements.len(), 1);
        assert!(matches!(
            &program.statements[0].kind,
            StatementKind::Show { value: Expression {
                kind: ExpressionKind::String(value), ..
            }} if value == "Hola, mundo desde Zor"
        ));
    }

    #[test]
    fn parses_definition_and_identifier_output() {
        let program = parse_source("definir edad = 12\nmostrar edad").unwrap();
        assert_eq!(program.statements.len(), 2);
        assert!(matches!(&program.statements[0].kind, StatementKind::Define { name, .. } if name == "edad"));
        assert!(matches!(
            &program.statements[1].kind,
            StatementKind::Show { value: Expression {
                kind: ExpressionKind::Identifier(name), ..
            }} if name == "edad"
        ));
    }

    #[test]
    fn skips_empty_lines() {
        let program = parse_source("\nmostrar 1\n\n").unwrap();
        assert_eq!(program.statements.len(), 1);
    }

    #[test]
    fn reports_missing_assignment_operator() {
        let errors = parse_source("definir edad 12").unwrap_err();
        assert_eq!(errors[0].kind, DiagnosticKind::Syntax);
        assert!(errors[0].message.contains("='"));
    }

    #[test]
    fn recovers_and_reports_multiple_invalid_lines() {
        let errors = parse_source("mostrar\nmostrar 2\nxyz\n").unwrap_err();
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn parses_empty_program() {
        let program = parse_source("").unwrap();
        assert!(program.statements.is_empty());
    }

    #[test]
    fn accepts_crlf_and_final_line_without_newline() {
        let program = parse_source(concat!("mostrar 1", "\r\n", "mostrar 2")).unwrap();
        assert_eq!(program.statements.len(), 2);
    }

    #[test]
    fn rejects_extra_tokens_after_an_instruction() {
        let errors = parse_source(concat!("mostrar 1 2", "\n", "mostrar 3")).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, DiagnosticKind::Syntax);
        assert_eq!(errors[0].span.start.line, 1);
    }

}
