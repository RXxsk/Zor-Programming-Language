# Etapa 4 — Backend y CLI

Resumen de la etapa, siguiendo el principio de precisión del
proyecto: **Diseñado ≠ Implementado ≠ Probado ≠ Auditado**. Esta
etapa implementa y prueba el backend y la CLI; no es Zor Shield
(Etapa 5) ni biblioteca/paquetes (Etapa 6), y nada de esto está
auditado. Un ejecutable generado corre con los permisos del
usuario: no es un sandbox.

## Implementado

- **Generación de Rust seguro** (`src/codegen.rs`,
  `zorc::codegen::generar` / `generar_desde_fuente`): transpila el
  AST ya analizado por el frontend de la Etapa 2 — tareas a
  funciones Rust, bloques a cierres con flujo explícito
  (`Normal`/`Salir`/`Continuar`/`Devolver`), errores tipados con
  `?`, `intentar` / `si falla` capturando solo errores capturables,
  `en paralelo` / `hilo` con hilos reales y unión implícita — a
  Rust autocontenido que solo usa `std`. Si el análisis falla, no
  se genera nada. No se incrusta un intérprete ni un AST
  serializado: es transpilación genuina, con una plantilla de
  runtime mínima (valores, celdas, operaciones comprobadas) común a
  todo programa generado.
- **`unsafe` bloqueado**: el código generado lleva
  `#![forbid(unsafe_code)]` y no contiene `unsafe` en ningún otro
  sitio (hay prueba que lo verifica sobre la salida de los
  ejemplos); `zorc` mismo sigue con `unsafe` prohibido.
- **Integración con rustc**: `zorc compilar` escribe el Rust
  generado en un directorio temporal, invoca `rustc` con
  argumentos separados (nunca concatenación de shell:
  `--edition=2021`, `-C opt-level=2`, `-C debuginfo=0`,
  `--remap-path-prefix` para no filtrar rutas temporales en el
  binario ni en diagnósticos, `-o <salida>`) y limpia el temporal.
  Si `rustc` no está, el error lo dice y sugiere instalar Rust o
  definir `ZORC_RUSTC`. Si `rustc` rechazara el código generado, se
  reporta como fallo de `zorc`, no del programa del usuario. No se
  usa Cargo para compilar programas Zor: el Rust generado es un
  único archivo sin dependencias.
- **CLI completa** (`src/main.rs`):
  - `zorc nuevo <nombre>`: crea `<nombre>/principal.zor` (Hola,
    mundo) y `<nombre>/manifiesto.zor` sin capacidades; valida el
    nombre (letra o `_`, luego alfanuméricos, `_`, `-`) y se niega
    a sobrescribir un directorio existente.
  - `zorc compilar <archivo.zor> [-o <salida>] [--emitir-rust
    <ruta>]`: analiza, genera y produce el ejecutable; sin `-o`, la
    salida es el nombre del archivo sin extensión en el directorio
    actual (`.exe` en Windows). `--emitir-rust` conserva el `.rs`
    generado para depurar, también si `rustc` fallara.
  - `zorc ejecutar <archivo.zor>`: **interpreta** con el runtime de
    la Etapa 3, sin compilar a ejecutable (decisión de esta etapa:
    arranque inmediato y sin depender de `rustc`; la salida y los
    errores coinciden con la especificación en ambos caminos). La
    especificación no contempla argumentos para el programa, así que
    no se pasan.
  - `zorc --version` y `zorc --help` coherentes, con opciones y
    códigos de salida documentados.
- **Capacidades en la CLI**: si junto al archivo hay un
  `manifiesto.zor` se usa para declarar capacidades (o el indicado
  con `--manifiesto <ruta>`). Declarar no concede: ninguna capacidad
  se concede por defecto y `--conceder <capacidad>` (repetible) la
  concede de forma explícita, tanto al interpretar como al compilar
  (en el ejecutable queda fijada en tiempo de compilación). Hoy la
  única API con capacidad es `tiempo_actual`
  (`tiempo.consultar`); conceder las demás no tiene efecto todavía
  y una capacidad desconocida es error de uso.
- **Códigos de salida**: 0 éxito; 1 error de análisis, compilación
  o ejecución (diagnósticos en español con `archivo:línea:columna:
  [categoría] mensaje`); 2 error de uso.
- **Versión**: `zorc` sube a 0.4.0; la especificación sigue en
  3.0.0 (sin incompatibilidades).

## Semántica del código generado

Coincide con el runtime de la Etapa 3 para lo especificado:
política Move/Clone con préstamos compartidos/exclusivos en tiempo
de ejecución, aritmética `Entero` comprobada (desbordamiento y
división/resto entre cero como errores tipados capturables, nunca
wrap ni panic del anfitrión como comportamiento normal), `Decimal`
IEEE 754 con única conversión implícita Entero→Decimal, formato de
`mostrar` idéntico, `pedir`/`mostrar`, `intentar` / `si falla` con
`error.categoria` / `error.mensaje`, capacidades denegadas por
defecto, concurrencia con unión y propagación del primer error en
orden de declaración, y límites de pasos (10 000 000), profundidad
de llamadas (256) y tamaño de `Texto` (1 000 000 de bytes) como
errores tipados no capturables.

## Probado

91 pruebas en total (`cargo test --all-targets`), con
`cargo fmt --all -- --check` y
`cargo clippy --all-targets --all-features -- -D warnings` en verde.

- **End-to-end completo**: los 9 ejemplos se compilan con
  `zorc compilar` en directorios temporales y los ejecutables se
  corren comprobando la misma salida verificada en la Etapa 3
  (`entrada_salida` con stdin simulado; `concurrencia` con orden
  entre hilos no garantizado y `Fin` tras la unión). Ningún ejemplo
  quedó solo a nivel de generación.
- Los 14 casos negativos fallan en análisis con código 1 y **sin
  generar ejecutable**.
- CLI: `nuevo` crea, ejecuta el proyecto creado y no sobrescribe;
  nombre inválido es error de uso; `ejecutar` interpreta y reporta
  errores con categoría; `tiempo_actual` exige manifiesto y
  concesión explícita interpretando y compilado; archivo
  inexistente, uso incorrecto y capacidad desconocida con sus
  códigos; `--emitir-rust` conserva el `.rs` con la prohibición de
  `unsafe` como única aparición de la palabra.

## Decisiones y limitaciones conocidas

- `ejecutar` interpreta; solo `compilar` produce ejecutable. Un
  programa compilado y uno interpretado deben comportarse igual
  según la especificación, pero son dos implementaciones: una
  divergencia sería un fallo a corregir, no una diferencia
  aceptada.
- La concesión de capacidades al compilar queda fijada en el
  ejecutable; no hay broker ni concesión por módulo (Etapa 5). Las
  capacidades sin API todavía no hacen nada al concederse.
- El Rust generado usa celdas con conteo de referencias y mutex
  para reproducir la semántica de valores y préstamos del runtime;
  prima la corrección sobre el rendimiento. No hay optimizaciones
  propias de Zor más allá de `opt-level=2` de `rustc`.
- Compilar exige `rustc` instalado (o `ZORC_RUSTC`); `ejecutar` y
  `nuevo` no. No se firma ni se empaqueta el ejecutable (Etapa 9).
- Sin biblioteca estándar más allá de las funciones de la
  especificación §13, sin módulos múltiples ni paquetes (Etapa 6),
  y con las limitaciones ya documentadas del frontend y el runtime
  (Etapas 2 y 3).
- El CI de la rama (`.github/workflows/ci.yml`) sigue fuera de
  GitHub por falta de permiso Workflows de la App; las pruebas se
  corrieron en local.
