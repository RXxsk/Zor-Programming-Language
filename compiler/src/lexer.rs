use crate::diagnostic::{Diagnostic, DiagnosticKind, Position, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Definir, Mostrar, Pedir, Tarea, Devolver, Si, SiNo, Por, Cada,
    Mientras, Intentar, Falla, En, Paralelo, Hilo, Es, No, Mayor, Que, Y, O,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Keyword(Keyword),
    Identifier(String),
    Integer(String),
    Decimal(String),
    StringLiteral(String),
    Equal,
    Plus,
    Minus,
    Star,
    Slash,
    Comma,
    Colon,
    LeftParen,
    RightParen,
    Newline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

fn keyword(word: &str) -> Option<Keyword> {
    Some(match word {
        "definir" => Keyword::Definir,
        "mostrar" => Keyword::Mostrar,
        "pedir" => Keyword::Pedir,
        "tarea" => Keyword::Tarea,
        "devolver" => Keyword::Devolver,
        "si" => Keyword::Si,
        "no" => Keyword::No,
        "por" => Keyword::Por,
        "cada" => Keyword::Cada,
        "mientras" => Keyword::Mientras,
        "intentar" => Keyword::Intentar,
        "falla" => Keyword::Falla,
        "en" => Keyword::En,
        "paralelo" => Keyword::Paralelo,
        "hilo" => Keyword::Hilo,
        "es" => Keyword::Es,
        "mayor" => Keyword::Mayor,
        "que" => Keyword::Que,
        "y" => Keyword::Y,
        "o" => Keyword::O,
        _ => return None,
    })
}

/// Convierte una fuente Zor en tokens con posiciones de origen.
/// La clasificación de frases compuestas y la gramática completa pertenecen al parser.
pub fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut tokens = Vec::new();
    let mut errors = Vec::new();

    for (line_idx, line) in source.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;

        while i < chars.len() {
            let ch = chars[i];
            if ch.is_whitespace() { i += 1; continue; }
            let start = i;

            let kind = if ch == '"' {
                i += 1;
                let mut value = String::new();
                let mut closed = false;
                while i < chars.len() {
                    match chars[i] {
                        '"' => { i += 1; closed = true; break; }
                        '\\' => {
                            i += 1;
                            if i >= chars.len() { break; }
                            let escaped = match chars[i] {
                                'n' => '\n', 'r' => '\r', 't' => '\t',
                                '"' => '"', '\\' => '\\',
                                other => {
                                    errors.push(error(line_idx, i, "Secuencia de escape no reconocida."));
                                    other
                                }
                            };
                            value.push(escaped);
                            i += 1;
                        }
                        c => { value.push(c); i += 1; }
                    }
                }
                if !closed {
                    errors.push(error(line_idx, start, "Cadena sin comilla de cierre."));
                    continue;
                }
                TokenKind::StringLiteral(value)
            } else if ch.is_ascii_digit() {
                i += 1;
                while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
                    TokenKind::Decimal(chars[start..i].iter().collect())
                } else {
                    TokenKind::Integer(chars[start..i].iter().collect())
                }
            } else if ch.is_alphabetic() || ch == '_' {
                i += 1;
                while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') { i += 1; }
                let word: String = chars[start..i].iter().collect();
                match keyword(&word) {
                    Some(k) => TokenKind::Keyword(k),
                    None => TokenKind::Identifier(word),
                }
            } else {
                i += 1;
                match ch {
                    '=' => TokenKind::Equal, '+' => TokenKind::Plus, '-' => TokenKind::Minus,
                    '*' => TokenKind::Star, '/' => TokenKind::Slash, ',' => TokenKind::Comma,
                    ':' => TokenKind::Colon, '(' => TokenKind::LeftParen, ')' => TokenKind::RightParen,
                    _ => { errors.push(error(line_idx, start, &format!("Carácter no reconocido: {ch}."))); continue; }
                }
            };

            tokens.push(Token {
                kind,
                span: Span {
                    start: Position { line: line_idx + 1, column: start + 1 },
                    end: Position { line: line_idx + 1, column: i + 1 },
                },
            });
        }

        tokens.push(Token {
            kind: TokenKind::Newline,
            span: Span {
                start: Position { line: line_idx + 1, column: chars.len() + 1 },
                end: Position { line: line_idx + 1, column: chars.len() + 1 },
            },
        });
    }

    if errors.is_empty() { Ok(tokens) } else { Err(errors) }
}

fn error(line_idx: usize, column_idx: usize, message: &str) -> Diagnostic {
    Diagnostic {
        kind: DiagnosticKind::Lexical,
        message: message.into(),
        span: Span {
            start: Position { line: line_idx + 1, column: column_idx + 1 },
            end: Position { line: line_idx + 1, column: column_idx + 2 },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_spanish_keywords_and_unicode_identifiers() {
        let tokens = lex("definir tamaño = 12\nmostrar tamaño").unwrap();
        assert!(matches!(tokens[0].kind, TokenKind::Keyword(Keyword::Definir)));
        assert!(matches!(&tokens[1].kind, TokenKind::Identifier(name) if name == "tamaño"));
    }

    #[test]
    fn parses_numbers_and_escaped_strings() {
        let tokens = lex("mostrar \"línea\\nuno\"\ndefinir pi = 3.14").unwrap();
        assert!(tokens.iter().any(|t| matches!(&t.kind, TokenKind::StringLiteral(s) if s == "línea\nuno")));
        assert!(tokens.iter().any(|t| matches!(&t.kind, TokenKind::Decimal(n) if n == "3.14")));
    }

    #[test]
    fn reports_unterminated_strings() {
        assert!(lex("mostrar \"sin cierre").is_err());
    }

    #[test]
    fn reports_unknown_characters() {
        assert!(lex("mostrar @").is_err());
    }

    #[test]
    fn reports_unknown_escape_sequences() {
        let errors = lex("mostrar \"texto\\q\"").unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, DiagnosticKind::Lexical);
        assert!(errors[0].message.contains("escape"));
    }

    #[test]
    fn counts_unicode_columns_by_character_not_utf8_byte() {
        let tokens = lex("mostrar ñ").unwrap();
        let identifier = tokens.iter().find(|token| {
            matches!(&token.kind, TokenKind::Identifier(name) if name == "ñ")
        }).unwrap();
        assert_eq!(identifier.span.start.column, 9);
        assert_eq!(identifier.span.end.column, 10);
    }

    #[test]
    fn handles_crlf_and_preserves_line_numbers() {
        let tokens = lex(concat!("mostrar 1", "\r\n", "mostrar 2")).unwrap();
        let integers: Vec<_> = tokens.iter().filter_map(|token| {
            if let TokenKind::Integer(value) = &token.kind {
                Some((value.as_str(), token.span.start.line))
            } else {
                None
            }
        }).collect();
        assert_eq!(integers, vec![("1", 1), ("2", 2)]);
    }

    #[test]
    fn recognizes_escaped_quote_and_backslash() {
        let tokens = lex(r#"mostrar "a\"b\\c""#).unwrap();
        assert!(tokens.iter().any(|token| {
            matches!(&token.kind, TokenKind::StringLiteral(value) if value == r#"a"b\c"#)
        }));
    }

    #[test]
    fn accepts_empty_source_and_trailing_newline() {
        assert!(lex("").unwrap().is_empty());
        let tokens = lex(concat!("mostrar 1", "\n")).unwrap();
        assert_eq!(tokens.iter().filter(|token| matches!(&token.kind, TokenKind::Newline)).count(), 1);
    }

}
