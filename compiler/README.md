# Frontend inicial de Zor

Este crate Rust independiente inicia el frontend del compilador y no depende de Zor Studio.

## Estado actual

Implementa:
- diagnósticos con línea y columna para errores léxicos, de indentación y sintácticos;
- validación de indentación en múltiplos de cuatro espacios;
- tokenización inicial de palabras clave, identificadores Unicode, números, cadenas y operadores básicos;
- AST y parser para el subconjunto documentado de declaraciones simples y salida;
- CLI experimental `zorc analizar` y `zorc --version`.

El parser solo acepta `definir nombre = valor` y `mostrar valor`, donde valor es un entero, decimal, cadena o identificador. No implementa expresiones, bloques, análisis semántico, tipos, propiedad/préstamos, capacidades, runtime, generación de Rust ni compilación nativa.

Consulta [FRONTEND_V0_1.md](../docs/FRONTEND_V0_1.md) para conocer exactamente el alcance aceptado y las reglas pendientes.

## Desarrollo

Requiere Rust estable y no usa dependencias externas.

Ejecuta estos comandos desde la raíz del repositorio:

```sh
cargo test --manifest-path compiler/Cargo.toml
cargo run --manifest-path compiler/Cargo.toml -- --version
cargo run --manifest-path compiler/Cargo.toml -- analizar ejemplos/hola_mundo.zor
```
