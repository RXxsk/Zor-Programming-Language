# Zor Studio para Linux

Aplicación de escritorio nativa para editar archivos `.zor`.

## Funciones incluidas
- Editor de texto monoespaciado.
- Crear, abrir y guardar archivos mediante rutas locales.
- Revisión básica de indentación (cuatro espacios, sin tabuladores).
- Panel de proyecto, estado y ayuda integrada.

## Dependencias
En Ubuntu/Debian instala las bibliotecas de desarrollo de GTK/Wayland/X11 requeridas por eframe si no están presentes.

## Compilar
Instala Rust estable y ejecuta:

```bash
cargo test
cargo build --release
```

El ejecutable se genera en `target/release/zor-studio`. La ejecución/compilación de programas Zor se integrará cuando exista el compilador funcional.
