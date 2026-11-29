//! Núcleo inicial del frontend de Zor.
//!
//! Implementa diagnósticos, indentación, tokenización, parser, análisis
//! semántico y comprobación limitada de movimientos para docs/FRONTEND_V0_1.md.

pub mod ast;
pub mod diagnostic;
pub mod indentation;
pub mod lexer;
pub mod ownership;
pub mod parser;
pub mod semantic;

pub use ast::{Expression, ExpressionKind, Program, Statement, StatementKind};
pub use diagnostic::{Diagnostic, DiagnosticKind, Position, Span};
pub use indentation::validate_indentation;
pub use lexer::{lex, Keyword, Token, TokenKind};
pub use ownership::check_ownership;
pub use parser::parse;
pub use semantic::{analyze, SemanticModel, SemanticType, Symbol};
