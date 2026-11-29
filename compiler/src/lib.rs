//! Núcleo inicial del frontend de Zor.
//!
//! Este crate implementa únicamente diagnósticos, validación de indentación
//! y tokenización básica. No es todavía un parser, runtime ni compilador.

pub mod diagnostic;
pub mod indentation;
pub mod lexer;

pub use diagnostic::{Diagnostic, DiagnosticKind, Position, Span};
pub use indentation::validate_indentation;
pub use lexer::{lex, Keyword, Token, TokenKind};
