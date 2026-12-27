# Etapa 1 — Especificación formal

**Estado:** especificación escrita y catalogada en la rama
`feature/plan-desarrollo-zor`. Es trabajo de diseño: no hay lexer,
parser, runtime ni Zor Shield implementados, y nada de esta etapa debe
leerse como «implementado», «probado» o «auditado» en el sentido de los
principios de precisión del proyecto.

## Qué se especificó

`docs/ESPECIFICACION.md` pasó de especificación inicial viva a
especificación formal de la línea base 3.0.0, cubriendo el checklist
de la Etapa 1 del [plan de desarrollo](PLAN_DESARROLLO.md):

- **Gramática léxica y sintáctica** en EBNF, con las reglas que la EBNF
  no expresa (tareas solo en el nivel superior, `devolver` solo en
  tareas, `hilo` solo dentro de `en paralelo`, etc.).
- **Comentarios** con `#`, **cadenas** sin multilínea y con escapes
  cerrados (`\"`, `\\`, `\n`, `\t`, `\r`, `\0`, `\u{...}`),
  **identificadores** Unicode y palabras clave reservadas, incluidos
  los operadores textuales compuestos.
- **Mutabilidad** explícita (`definir mutable`), **ámbitos** por bloque
  con ocultación controlada y sin variables globales mutables, y
  **tipos** (`Entero` i64 con desbordamiento como error, `Decimal`
  IEEE 754, `Texto` UTF-8, `Booleano`, `Lista` y `Mapa` homogéneos,
  `Nulo`), con anotaciones como contrato y tipado dinámico en la
  superficie.
- **Propiedad, movimientos, préstamos y duración:** categorías copia y
  movimiento, `clonar` explícito, `prestar` de lectura compartido y
  `prestar mutable` exclusivo, duración inferida sin anotaciones y sin
  préstamos almacenables ni que escapen.
- **Precedencia y asociatividad:** tabla completa; comparaciones no
  asociativas; `y`/`o` con cortocircuito; sin valores verdaderos
  implícitos.
- **Errores:** valores tipados con categorías, `intentar`/`si falla`,
  propagación y terminación con diagnóstico si nadie captura. Sin
  excepciones invisibles ni valores centinela.
- **Concurrencia sin data races:** `en paralelo`/`hilo` con unión
  implícita, captura regulada (copia, lectura compartida inmutable o
  movimiento a un único hilo) y propagación de errores en la unión.
- **Manifiesto de capacidades** `manifiesto.zor` con gramática propia,
  capacidades conocidas, restricciones obligatorias para archivos y
  red, y **denegación por defecto**: declarar no es conceder.
- **Límites de confianza y módulos aislados:** aislamiento lógico
  frente a aislamiento fuerte, condiciones que exigen proceso aislado,
  mensajes tipados serializables entre módulos y fallo cerrado si la
  plataforma no puede aislar.
- **Ejemplos y conformidad:** ocho ejemplos nuevos en `ejemplos/` y
  catorce casos negativos catalogados en `tests/conformidad/`, con una
  prueba Rust honesta que verifica el catálogo y los invariantes
  comprobables sin parser.

## Decisiones tomadas

La hoja de decisiones preparada para esta etapa quedó sin responder.
Se adoptaron los valores por defecto coherentes con la documentación
fundacional, listados en la sección 14 de la especificación y
**reversibles antes de la Etapa 2**, señalados para revisión del autor:

1. Precio primero: seguridad (errores al compilar).
2. Memoria: propiedad y préstamos, sin GC trazador obligatorio.
3. Errores: valores tipados con `intentar`/`si falla`.
4. Concurrencia: unión implícita y captura regulada, sin memoria
   compartida mutable.
5. Fuera de la primera versión: clases/herencia, macros, punteros, FFI
   directa, reflexión, anotaciones de duración, interpolación,
   cadenas multilínea y cancelación externa de hilos.
6. Sintaxis fijada: comentarios `#`, `definir mutable`, asignación con
   `=`, `pedir` como expresión, parámetros anotados con préstamo
   explícito, retorno `-> Tipo`, `salir`/`continuar`, manifiesto
   `manifiesto.zor`.

## Versiones

Sin cambio, a propósito: la especificación sigue en **3.0.0** porque
esta etapa formaliza esa línea base sin cambios incompatibles con lo
documentado, y la implementación `zorc` sigue en **0.1.0** porque
todavía no implementa nada de esta gramática. Subir cualquiera de las
dos ahora afirmaría un avance que no existe.

## Qué NO está hecho

- No hay lexer, parser, AST, análisis semántico ni comprobadores
  (Etapa 2). Los ejemplos y casos de conformidad aún no se ejecutan
  contra ningún frontend.
- No hay runtime, `ZorVal` ni biblioteca estándar (Etapas 3 y 6); las
  firmas de `longitud`, `rango`, `pedir` y `tiempo_actual` son
  especificación, no código.
- No hay backend, CLI funcional más allá de `--version`/`--help`
  (Etapa 4), ni Zor Shield, broker o sandbox (Etapa 5). El manifiesto
  está especificado, no aplicado por ninguna herramienta.
- El CI (`.github/workflows/ci.yml`) sigue sin estar en esta rama: la
  aplicación de GitHub usada para subir archivos no tiene permiso
  Workflows. El archivo existe en local y en Main ya hay un directorio
  `.github` creado por el autor; integrarlo en la rama queda pendiente
  de revisión al fusionar.
- La rama parte del estado de la Etapa 0 y no incorpora todavía los
  avances que Main recibió después (Zor Studio y su CI). Fusionar y
  reconciliar es trabajo posterior, con autorización.

## Verificación de esta etapa

- `cargo fmt --all -- --check`, `cargo clippy --all-targets
  --all-features -- -D warnings` y `cargo test --all-targets` en local,
  con las pruebas de conformidad nuevas incluidas en el conteo.
- Revisión de coherencia de la especificación contra README,
  ARQUITECTURA, MODELO_MEMORIA, RUNTIME, SEGURIDAD, ZOR_SHIELD y
  COMPILADOR, y de cada ejemplo contra la gramática escrita.
