# Zor Studio para Windows

Aplicación de escritorio nativa para editar archivos `.zor`.

## Funciones incluidas
- Editor de texto monoespaciado.
- Crear, abrir y guardar archivos mediante rutas locales.
- Revisión básica de indentación (cuatro espacios, sin tabuladores).
- Panel de proyecto, estado y ayuda integrada.

## Compilar
Instala Rust estable y ejecuta desde esta carpeta:

```powershell
cargo test
cargo build --release
```

El ejecutable se genera en `target/release/zor-studio.exe`. La ejecución/compilación de programas Zor se integrará cuando exista el compilador funcional.
