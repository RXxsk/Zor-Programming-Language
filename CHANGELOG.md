# Historial de cambios

Todos los cambios notables de Zor se documentan aquí. El formato sigue
[Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [Sin publicar] — 0.1.0 (Etapa 0)

### Añadido

- Estructura base Cargo: paquete `zorc` 0.1.0, edición 2021, Rust 1.75+.
- Esqueleto de módulos según `docs/ARQUITECTURA.md`: `ast`, `lexer`,
  `parser`, `semantic`, `ownership`, `capabilities`, `codegen`,
  `runtime/` (`value`, `builtins`, `permissions`), `shield/` (`broker`,
  `ipc`, `platform/linux`, `platform/windows`, `platform/macos`) y
  `studio`. Todos son esqueletos documentados, no implementación.
- CLI mínima `zorc`: `--version` y `--help` funcionan; `nuevo`,
  `compilar` y `ejecutar` devuelven un error claro de "no implementado"
  hasta la Etapa 4.
- Licencia MIT (`LICENSE`) y política de contribución (`CONTRIBUTING.md`).
- Formato (`rustfmt.toml`), lint (`clippy.toml`, lints en `Cargo.toml`,
  `unsafe_code = "forbid"`) y CI en GitHub Actions (formato, clippy y
  pruebas en Linux, Windows y macOS).
- Pruebas de integración de la CLI y de conformidad del ejemplo
  `ejemplos/hola_mundo.zor`.
- Este historial de cambios.

### Notas

- La versión 3.0.0 es la versión de referencia del diseño del lenguaje;
  la implementación empieza en 0.1.0. No confundir ambas.
- Ninguna característica de las etapas 1 a 9 está implementada en esta
  versión.
