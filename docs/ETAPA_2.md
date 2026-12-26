# Etapa 2 — Frontend seguro

**Estado:** frontend implementado y probado en la rama
`feature/plan-desarrollo-zor`, como biblioteca Rust (`zorc::analizar` y
`zorc::analizar_con_manifiesto`). Analizar un programa **no** lo compila
ni lo ejecuta: no hay runtime (Etapa 3), backend ni CLI de compilación
(Etapa 4) ni Zor Shield (Etapa 5). Siguiendo los principios de
precisión del proyecto, esto es **Implementado** y **Probado** en el
alcance descrito abajo; no es **Auditado**.

## Qué quedó implementado

Siguiendo el checklist de la Etapa 2 del
[plan de desarrollo](PLAN_DESARROLLO.md) y la especificación formal de
la Etapa 1 (`docs/ESPECIFICACION.md`):

- **Lexer** (`src/lexer.rs`): comentarios con `#`, cadenas sin
  multilínea con escapes cerrados (`\"`, `\\`, `\n`, `\t`, `\r`, `\0`,
  `\u{...}`), identificadores Unicode, palabras clave incluidos los
  compuestos (`si no si`, `por cada`, `en paralelo`,
  `mayor o igual que`…), números con `_` separador y decimales con
  dígitos a ambos lados del punto, tabuladores prohibidos e
  indentación en múltiplos exactos de cuatro espacios con tokens
  implícitos de bloque.
- **Parser y AST** (`src/parser.rs`, `src/ast.rs`): descenso recursivo
  sobre la EBNF de la especificación §4, precedencia de siete niveles
  con comparaciones no asociativas, y las reglas que la EBNF no expresa
  (tareas solo en el nivel superior, `devolver` solo en tareas,
  `salir`/`continuar` solo en bucles, `hilo` solo dentro de
  `en paralelo`, `si falla` pegado a su `intentar`, asignación que no
  es expresión, sin coma final). Cada nodo conserva línea y columna.
- **Diagnósticos**: categoría (`lexico`, `indentacion`, `sintaxis`,
  `semantica`, `tipos`, `propiedad`, `capacidades`), mensaje en español
  y ubicación, coherentes con el catálogo de conformidad.
- **Análisis semántico y de tipos** (`src/semantic.rs`): ámbitos por
  bloque con ocultación interior y redeclaración prohibida en el mismo
  ámbito, inmutable por defecto y `definir mutable`, tipos
  `Entero`/`Decimal`/`Texto`/`Booleano`/`Lista`/`Mapa`/`Nulo` con
  listas y mapas homogéneos, anotaciones como contrato comprobado
  cuando el tipo es demostrable, operadores según §5.2 sin valores
  verdaderos implícitos, firmas de tareas y de las incorporadas
  (`longitud`, `rango`, `tiempo_actual`, `pedir`), y el valor de error
  de `si falla` con campos `categoria`/`mensaje` de solo lectura.
- **Propiedad y préstamos** (`src/ownership.rs`): categorías copia y
  movimiento, `clonar` explícito, `prestar` de lectura compartido y
  `prestar mutable` exclusivo, uso después de mover, propietario
  bloqueado mientras vive su préstamo mutable, préstamos que no se
  almacenan en colecciones ni escapan (retorno solo derivado de un
  parámetro prestado), ningún préstamo cruzando un `intentar` y captura
  regulada en `en paralelo`/`hilo` sin memoria compartida mutable.
- **Capacidades** (`src/capabilities.rs`): análisis y validación de
  `manifiesto.zor` con su gramática, las ocho capacidades conocidas,
  restricciones obligatorias `en`/`a`, capacidad desconocida como
  error, proceso aislado obligatorio para cámara, micrófono, red y
  `proceso.crear`, y denegación por defecto: `tiempo_actual` sin
  declarar `tiempo.consultar` es error de capacidades. Declarar no es
  conceder; la concesión es del entorno y de Zor Shield (Etapa 5).
- **Pruebas positivas y negativas**: los 9 ejemplos de `ejemplos/`
  pasan el frontend completo sin errores y los 14 casos negativos de
  `tests/conformidad/negativos/` fallan con la categoría esperada,
  comprobado en `tests/conformidad.rs`, además de pruebas unitarias por
  módulo.

Sin dependencias externas nuevas y con `unsafe` prohibido, como en las
etapas anteriores. La CLI no cambia de alcance: `--version` y `--help`
funcionan; `nuevo`, `compilar` y `ejecutar` siguen devolviendo «no
implementado» hasta la Etapa 4.

## Versión

`zorc` sube de 0.1.0 a **0.2.0**: el frontend es la primera parte del
compilador que implementa la gramática especificada, y la versión debe
reflejar ese avance sin afirmar que Zor ya compila o ejecuta. La
especificación sigue en **3.0.0**: no hubo cambios incompatibles, solo
la aclaración de gramática descrita abajo.

## Decisiones y limitaciones conocidas

- **Acceso a campo en la gramática:** la especificación §9.1 ya usaba
  `error.categoria` y `error.mensaje`, pero la EBNF de §4 no incluía el
  acceso con punto. Se añadió `"." IDENTIFICADOR` a la expresión
  postfija de la gramática y el frontend lo acepta solo sobre el valor
  de error. Es una corrección de coherencia, no un cambio de lenguaje.
- **Duración de préstamos por ámbito:** un préstamo guardado con
  `definir` vive hasta salir de su bloque, aproximación conservadora de
  «hasta su último uso» (§8.3). Puede rechazar algún programa válido
  para una inferencia más fina; nunca acepta un escape.
- **Flujo entre ramas conservador:** un movimiento dentro de una rama
  de `si` o de un bucle se considera efectivo al salir. No hay análisis
  de caminos ni de segundas iteraciones.
- **Lecturas que no mueven:** `mostrar`, los operadores, las
  condiciones y el índice leen sin mover; mueven la definición, la
  asignación, el argumento por valor, el retorno y el elemento de
  colección, que es lo que enumera §8.1.
- **`pedir` voraz:** la gramática define `pedir expresion` y el parser
  la sigue tal cual; `pedir "a" + "b"` pide con el mensaje ya
  concatenado.
- **Capacidades por manifiesto, no por módulo del programa:** el
  lenguaje aún no declara a qué módulo pertenece el programa principal,
  así que una capacidad cuenta como declarada si algún módulo del
  manifiesto la declara. La asignación por módulo llega con Zor Shield
  (Etapa 5).
- **Retorno garantizado no comprobado:** una tarea con `-> Tipo` que
  puede terminar sin `devolver` no se rechaza todavía; el valor de
  retorno ausente será error tipado en ejecución (Etapa 3) hasta que el
  análisis de caminos lo cubra.
- Lo no demostrable estáticamente (índice fuera de rango,
  desbordamiento, división entre cero, anotaciones sobre valores de
  tipo desconocido) sigue siendo error tipado de ejecución según §6.2 y
  §9, no error de compilación.

## Qué NO está hecho

- No hay runtime, `ZorVal` ni biblioteca estándar ejecutable (Etapas 3
  y 6); `longitud`, `rango`, `pedir` y `tiempo_actual` solo están
  comprobados en tipos y capacidades, no implementados.
- No hay backend, generación de Rust ni CLI de compilación (Etapa 4),
  ni Zor Shield, broker, IPC o sandbox (Etapa 5). El manifiesto se
  valida y se comprueba, pero nadie lo aplica todavía.
- El CI (`.github/workflows/ci.yml`) sigue sin estar en esta rama: la
  aplicación de GitHub usada para subir archivos no tiene permiso
  Workflows. En Main ya hay un directorio `.github` creado por el
  autor; reconciliar ambos CI queda pendiente al fusionar.
- La rama sigue sin incorporar los avances de Main posteriores a la
  Etapa 0 (Zor Studio y su CI). Fusionar y reconciliar requiere
  autorización y revisión; esta etapa no tocó Main.

## Verificación de esta etapa

- `cargo fmt --all -- --check`, `cargo clippy --all-targets
  --all-features -- -D warnings` (pedantic incluido) y
  `cargo test --all-targets` en local: 47 pruebas en total (35 de
  biblioteca, 4 de CLI, 7 de conformidad y 1 del ejemplo canónico).
- Oráculo de conformidad: 9 ejemplos válidos aceptados por el frontend
  completo y 14 casos negativos rechazados con su categoría esperada.
