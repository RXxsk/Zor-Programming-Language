# Frontend inicial de Zor

Este crate Rust independiente inicia el frontend del compilador y no depende de Zor Studio.

## Estado actual

Implementa:
- diagnóstico con línea y columna;
- validación de indentación en múltiplos de cuatro espacios;
- tokenización inicial de palabras clave, identificadores Unicode, números, cadenas y operadores básicos;
- CLI experimental `zorc analizar` y `zorc --version`.

Todavía no implementa parser, AST, análisis semántico, propiedad/préstamos, capacidades, runtime, generación de Rust ni compilación de programas Zor.

## Desarrollo

Requiere Rust estable y no usa dependencias externas.

```sh
cargo test --manifest-path compiler/Cargo.toml
cargo run --manifest-path compiler/Cargo.toml -- --version
cargo run --manifest-path compiler/Cargo.toml -- analizar ../ejemplos/hola_mundo.zor
```

La tokenización actual no fija todavía la sintaxis de comentarios, operadores compuestos ni reglas completas de cadenas. Esas decisiones se cerrarán en la especificación antes del parser.
