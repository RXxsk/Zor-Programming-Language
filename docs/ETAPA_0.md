# Etapa 0 — Base del repositorio (completada en la rama)

## Qué se hizo

- Licencia MIT (`LICENSE`) y política de contribución (`CONTRIBUTING.md`).
- Estructura Cargo: paquete `zorc` 0.1.0, edición 2021, Rust 1.75+.
- Esqueleto de módulos según `docs/ARQUITECTURA.md`, sin implementación:
  `ast`, `lexer`, `parser`, `semantic`, `ownership`, `capabilities`,
  `codegen`, `runtime/` (`value`, `builtins`, `permissions`), `shield/`
  (`broker`, `ipc`, `platform/linux`, `platform/windows`, `platform/macos`)
  y `studio`.
- CLI mínima: `zorc --version` y `zorc --help` funcionan; `nuevo`,
  `compilar` y `ejecutar` devuelven "no implementado aún" hasta la Etapa 4.
- Formato (`rustfmt.toml`), lint (`clippy.toml`, `unsafe_code = "forbid"`)
  y CI en GitHub Actions (formato, clippy y pruebas en Linux, Windows
  y macOS).
- Pruebas de integración de la CLI y de conformidad del ejemplo
  `ejemplos/hola_mundo.zor`.
- Historial de cambios (`CHANGELOG.md`).

## Versiones

- Implementación (`zorc`): **0.1.0**.
- Diseño del lenguaje (especificación): **3.0.0**.
- No confundir ambas: la 3.0.0 es la línea base documental.

## Cómo compilar y probar

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo run -- --version
```

Requisitos: Rust 1.75 o superior, Cargo y la cadena de herramientas
nativa del sistema operativo.

## Decisiones de esta etapa

- Licencia MIT, por ser la más común en el ecosistema Rust y compatible
  con la contribución abierta. Se puede cambiar en una rama antes de
  fusionar a `main` si el autor prefiere otra.
- Sin dependencias externas en la Etapa 0, para mantener mínima la cadena
  de suministro hasta la Etapa 6.
- `Cargo.lock` no se versiona en esta etapa porque el paquete es un
  binario sin dependencias; se revisará en la Etapa 6 junto al gestor
  de paquetes.

## Qué NO está hecho

Ninguna característica de las etapas 1 a 9 está implementada. En
particular, no hay lexer, parser, runtime, generación de código ni
Zor Shield. No anunciarlas como implementadas, probadas o auditadas.
