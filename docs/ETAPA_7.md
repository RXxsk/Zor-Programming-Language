# Etapa 7 — Calidad y auditoría

Estado: implementada en la rama `feature/plan-desarrollo-zor`
(`zorc` 0.7.0, especificación 3.0.0), probada en Linux. Auditoría
**interna** y fuzzing determinista propios: **no** es una auditoría
externa, que sigue pendiente y sin marcar en el plan antes de
recomendar Zor para sistemas sensibles. Paquete para un tercero en
[AUDITORIA.md](AUDITORIA.md); política de reporte en
[../SECURITY.md](../SECURITY.md).

## Fuzzing

Arnés propio sin dependencias (`src/fuzzing.rs`, `zorc::fuzzing`):
mutación determinista por semilla (xorshift64*) sobre un corpus
semilla de programas, manifiesto, `zor.lock` y marcos IPC, repartida
entre cinco superficies que reciben entrada no confiable:

1. Frontend completo (lexer, parser, semántica, propiedad,
   capacidades): todo rechazo lleva diagnósticos con categoría,
   mensaje y posición válida.
2. Manifiesto de capacidades: mismo invariante.
3. IPC de Zor Shield en ambos sentidos: un marco aceptado se
   re-codifica y se vuelve a aceptar idéntico; el resto es error de
   protocolo, nunca interpretación a medias.
4. Deserialización de `zor.lock`: hashes aceptados siempre de 64
   dígitos.
5. Runtime y codegen: los programas aceptados se ejecutan con
   límites acotados (20 000 pasos, 64 llamadas, salida acotada, sin
   conceder ninguna capacidad: denegación por defecto también bajo
   fuzzing) y se genera su Rust comprobando `#![forbid(unsafe_code)]`
   sin ningún otro `unsafe`.

La suite corre una campaña acotada de 5 000 iteraciones con semilla
fija (`tests/calidad_etapa7.rs`) más una de determinismo. Corridas
extendidas ejecutadas en esta etapa, en Linux, release:

```sh
cargo run --release --example fuzzing_extendido -- 20261226 200000
# 200 000 iteraciones en 0,69 s, sin hallazgos
# (frontend 1 782 aceptados / 38 218 rechazados; manifiesto
#  1 215 / 38 785; IPC 2 244 / 37 756; zor.lock 1 310 / 38 690;
#  runtime 1 755 ejecutados, 135 con error tipado; codegen 1 755)

./target/release/examples/fuzzing_extendido 777 1000000
# 1 000 000 iteraciones en 3,37 s, sin hallazgos
```

Limitación honesta: es fuzzing de mutación determinista, **no**
fuzzing guiado por cobertura (libFuzzer/AFL; `cargo-fuzz` no está
instalado y no se instaló desde red). No se afirma cobertura de
código: `cargo-llvm-cov` tampoco está disponible en el entorno y no
se instaló sin justificar; la cobertura queda sin medir.

## Hallazgos de la auditoría interna y correcciones

Revisión sistemática de superficies (frontend, runtime,
codegen+rustc, broker/IPC, biblioteca archivos/HTTP,
paquetes/lockfile/SBOM). Cada hallazgo corregido tiene caso de
regresión en `tests/calidad_etapa7.rs`:

| # | Severidad | Hallazgo | Corrección |
|---|---|---|---|
| 1 | Alta (DoS) | 50 000 paréntesis, unarios, listas o bloques anidados desbordaban la pila del proceso (abort, exit 134) en el descenso recursivo del parser. | Límite de anidamiento de 200 niveles en `src/parser.rs` (`LIMITE_PROFUNDIDAD`): diagnóstico `sintaxis`, nunca aborto. |
| 2 | Alta (DoS) | Cadena de 50 000 operadores (`1 + 1 + ...`) construía un AST tan profundo que recorrerlo/soltarlo desbordaba la pila. | Tope de 200 operadores encadenados por nivel, con diagnóstico que sugiere dividir con `definir`. |
| 3 | Alta (DoS) | `x = [x]` en bucle construía valores colección sin tope de profundidad (tiempo/memoria, pila al clonar/formatear/soltar). | `LIMITE_PROFUNDIDAD_VALOR` = 200 en runtime y en el ejecutable generado: error tipado `limite`, capturable con `intentar`, también vía `agregar` y asignación por índice. |
| 4 | Media (panic) | Respuesta HTTP `chunked` cuyo tamaño de fragmento partía un carácter UTF-8 multibyte hacía panic al cortar el texto (biblioteca y plantilla codegen). | Corte validado con `is_char_boundary`: respuesta malformada = error `red`. De paso, extensiones de fragmento (`3;ext=1`) aceptadas según HTTP. |
| 5 | Media | Inyección CRLF: solo se revisaba la autoridad de la URL; un `\r\n` en la ruta podía partir la petición HTTP e inyectar cabeceras. Host sin validar caracteres. | Ningún carácter de control ni espacio en toda la URL; host limitado a alfanuméricos ASCII, `-`, `.`, `_`, `:` (IPv6 entre corchetes). Paridad biblioteca/codegen. |
| 6 | Baja (DoS) | La CLI leía fuente, manifiesto y `zor.lock` enteros sin tope de tamaño. | Lectura acotada: fuente 4 MiB, manifiesto y `zor.lock` 1 MiB, con error claro sin cargar el archivo entero. |
| 7 | Baja | `expect`/`unreachable!` en rutas de producción (ámbito raíz, tuberías del hijo, celda comprobada, operadores). | Refactorizados a diagnósticos/errores tipados o valores seguros; lints nuevos que lo impiden a futuro (abajo). |

Residuales conocidos, no cerrados en esta etapa (parciales de
Etapas 5–6): sin sandbox del sistema operativo, sin TLS, sin
criptografía de alto nivel, sin firmas, sin canales, sin
importación de tareas de paquetes. Otros residuales honestos:
carrera TOCTOU al resolver rutas delimitadas (se canonicaliza antes
de abrir; un atacante local que intercambie un symlink entre la
comprobación y la apertura no queda contenido sin sandbox del SO),
resolución DNS del destino declarado sin fijar la IP (el destino
declarado es la autorización; un DNS hostil puede apuntar a otra
dirección), y directorio temporal de compilación predecible por PID
(creación atómica con `create_dir`: un enlace preplantado se salta,
no se sigue).

## Análisis estático y revisión de dependencias

- `cargo fmt --all -- --check` y
  `cargo clippy --all-targets --all-features -- -D warnings` en
  verde, con clippy `all` + `pedantic` y lints nuevos de la Etapa 7
  en `Cargo.toml`: `unwrap_used`, `expect_used`, `panic`, `todo`,
  `unimplemented`, `dbg_macro` y `unreachable` (con `-D warnings`
  son errores en la práctica; en pruebas se permiten vía
  `clippy.toml`, y el arnés de fuzzing los permite localmente porque
  abortar con semilla e iteración es su mecanismo de reporte).
- `unsafe_code = "forbid"` en `zorc` y en el Rust generado, como
  desde la Etapa 0/4.
- Dependencias: **cero** externas (`cargo tree` muestra solo
  `zorc`), licencia MIT, `Cargo.lock` versionado y SBOM CycloneDX
  (`zorc sbom`). `cargo-audit` no está instalado en el entorno; con
  cero dependencias no hay avisos que consultar, y no se instaló
  desde red sin justificar.
- CI: el archivo `.github/workflows/ci.yml` sigue fuera de GitHub
  (la app no tiene permiso Workflows); fmt/clippy/test se ejecutan
  en local. Subirlo por la web queda en manos del autor.

## Pruebas

`tests/calidad_etapa7.rs` (10 pruebas): campaña acotada de 5 000
iteraciones con aceptados y rechazados en cada superficie,
determinismo por semilla, regresiones de los hallazgos 1–6 y bordes
de Unicode/indentación/escapes. Regresión completa de Etapas 1–6:
9 ejemplos, 14 negativos, runtime, CLI, Shield y biblioteca.

## Alcance, resultados y limitaciones publicados

Este documento, [AUDITORIA.md](AUDITORIA.md) (alcance, modelo de
amenazas, superficies y reproducción para un auditor externo),
[SEGURIDAD.md](SEGURIDAD.md) y [../SECURITY.md](../SECURITY.md)
(política de reporte y respuesta) publican alcance, resultados y
limitaciones. Lo que **no** se afirma: auditoría externa, cobertura
medida, fuzzing con cobertura, aislamiento fuerte, TLS, cripto ni
firmas.

Versiones: `zorc` sube a 0.7.0; la especificación sigue en 3.0.0
(los límites nuevos son de implementación y se documentan como
tales, sin cambios incompatibles de gramática ni semántica).
