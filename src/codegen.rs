//! Generación de Rust seguro a partir del AST.
//!
//! Diseño en `docs/COMPILADOR.md`: emitir Rust seguro por defecto, sin
//! `unsafe` para código Zor ordinario, y no degradar silenciosamente a
//! modo inseguro si falla el análisis.
//! Implementación: Etapa 4 (Backend y CLI).
