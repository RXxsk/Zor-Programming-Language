# Frontend inicial de Zor

Este crate Rust independiente inicia el frontend del compilador y no depende de Zor Studio.

## Estado actual

Implementa:
- diagnósticos con línea y columna para errores léxicos, de indentación, sintácticos, semánticos y de propiedad;
- validación de indentación en múltiplos de cuatro espacios;
- tokenización inicial de palabras clave, identificadores Unicode, números, cadenas y operadores básicos;
- AST y parser para el subconjunto documentado de declaraciones simples y salida;
- análisis semántico limitado: nombres duplicados, referencias previas e inferencia de enteros, decimales y texto;
- comprobación limitada de propiedad: enteros/decimales se copian, texto se mueve al inicializar otra variable y se rechaza el uso posterior del nombre movido;
- CLI experimental `zorc analizar` y `zorc --version`.

El parser solo acepta `definir nombre = valor` y `mostrar valor`, donde valor es un entero, decimal, cadena o identificador. Las declaraciones son inmutables dentro de este subconjunto y las referencias deben apuntar a declaraciones anteriores. El comprobador de movimientos no implementa préstamos explícitos, ámbitos anidados, aliasing general, concurrencia ni el modelo de memoria completo de Zor.

Consulta [FRONTEND_V0_1.md](../docs/FRONTEND_V0_1.md) para conocer exactamente el alcance aceptado y las reglas pendientes.

## Desarrollo

Requiere Rust estable y no usa dependencias externas.

Ejecuta estos comandos desde la raíz del repositorio:

```sh
cargo test --manifest-path compiler/Cargo.toml
cargo run --manifest-path compiler/Cargo.toml -- --version
cargo run --manifest-path compiler/Cargo.toml -- analizar ejemplos/hola_mundo.zor
```
