# Etapa 3 — Runtime

**Estado:** runtime intérprete implementado y probado en la rama
`feature/plan-desarrollo-zor`, como biblioteca Rust
(`zorc::runtime::ejecutar` y variantes con manifiesto y opciones).
Ejecutar es interpretar el AST ya analizado por el frontend de la
Etapa 2, en proceso y con entrada/salida inyectable. No hay backend
ni CLI de compilación (Etapa 4) ni Zor Shield, broker, IPC o sandbox
del sistema operativo (Etapa 5): esto es **Implementado** y
**Probado** en el alcance descrito abajo; no es **Auditado** ni
aislamiento fuerte.

## Qué quedó implementado

Siguiendo el checklist de la Etapa 3 del
[plan de desarrollo](PLAN_DESARROLLO.md) y la especificación formal
de la Etapa 1 (`docs/ESPECIFICACION.md`):

- **`ZorVal` y política Move/Clone** (`src/runtime/value.rs`):
  `Entero`, `Decimal`, `Booleano` y `Nulo` son tipos copia; `Texto`,
  `Lista` y `Mapa` son tipos movimiento. Mover transfiere la
  propiedad y el origen queda inutilizable (también detectado en
  ejecución cuando el frontend no puede verlo, p. ej. en la segunda
  iteración de un bucle); `clonar` es copia profunda e independiente.
  Cada valor es propietario único de su contenido: no hay estado
  compartido dentro de un valor, ni ciclos. Los préstamos comparten
  la celda del propietario durante su ámbito, de modo que asignar a
  través de un préstamo mutable se ve al volver (§8.2), y nunca se
  almacenan en colecciones.
- **Operaciones y conversiones con límites**: aritmética `Entero`
  i64 comprobada (desbordamiento, división y resto entre cero son
  errores tipados capturables, nunca *wrap* ni valor silencioso;
  `i64::MIN % -1` es 0), `Decimal` IEEE 754 con la única conversión
  implícita `Entero` → `Decimal`, división decimal entre cero según
  IEEE 754, comparaciones por valor con `NaN` como manda §5.3,
  `y`/`o` con cortocircuito, concatenación de `Texto` con límite de
  tamaño, listas y mapas homogéneos con índice/clave comprobados
  (fuera de rango y clave ausente son errores tipados), asignación
  por índice que crea claves nuevas en mapas conservando el orden de
  inserción, y las incorporadas `longitud` (caracteres Unicode en
  `Texto`) y `rango` (semiabierto, con límite de elementos).
- **Variables, ámbitos, tareas y control de flujo**: `definir` /
  `definir mutable` y asignación con anotaciones comprobadas como
  contrato también en ejecución (§6.2), ámbitos por bloque con
  ocultación interior, `si` / `si no si` / `si no`, `mientras`,
  `por cada` sobre una instantánea de la lista, `salir` / `continuar`,
  llamadas a tareas con parámetros por valor y por préstamo,
  `devolver` con contrato de retorno (terminar sin devolver lo
  declarado es error tipado), y recursión con límite de llamadas y
  de pasos de ejecución que falla con error tipado **no capturable**
  en vez de agotar la pila del proceso (§7). La ejecución corre en
  un hilo con pila amplia para que el límite de Zor salte antes que
  el del anfitrión.
- **APIs con capacidades explícitas** (`src/runtime/permissions.rs`,
  `src/runtime/builtins.rs`): `mostrar` y `pedir` de la consola del
  módulo principal sin capacidad (§11.1), con entrada/salida
  inyectable (`EntradaSalida`, `Consola`, `EntradaSalidaMemoria` con
  reloj fijable para pruebas). Todo lo demás denegado por defecto:
  declarar en el manifiesto no concede; `tiempo_actual` exige
  `tiempo.consultar` declarada (frontend) **y** concedida por el
  entorno en las opciones de ejecución, o falla con error tipado de
  categoría `capacidad`. No hay APIs de archivos, red, cámara ni
  procesos en esta etapa.
- **Errores tipados y concurrencia**: `intentar` / `si falla` en
  ejecución con valor de error (`error.categoria`, `error.mensaje`),
  propagación al `intentar` envolvente y terminación con diagnóstico
  (categoría, mensaje y ubicación) si nadie captura. `en paralelo` /
  `hilo` con hilos reales, unión implícita, captura regulada ya
  validada por el frontend (copia, lectura compartida inmutable o
  movimiento a un único hilo), salida serializada por línea y error
  de un hilo propagado en la unión, el primero en orden de
  declaración si varios fallan (§10).

Sin dependencias externas nuevas y con `unsafe` prohibido, como en
las etapas anteriores. La CLI no cambia de alcance: `--version` y
`--help` funcionan; `nuevo`, `compilar` y `ejecutar` siguen
devolviendo «no implementado» hasta la Etapa 4, aunque la biblioteca
ya ejecuta programas.

## Versión

`zorc` sube de 0.2.0 a **0.3.0**: el runtime es la primera parte que
ejecuta programas Zor, y la versión debe reflejar ese avance sin
afirmar que Zor ya compila a ejecutables. La especificación sigue en
**3.0.0**: no hubo cambios incompatibles, solo se actualizó su
párrafo de estado y la nota de conformidad para reflejar que los
ejemplos ya también se ejecutan.

## Decisiones y limitaciones conocidas

- **Formato de `mostrar`:** la especificación no fijaba cómo se
  muestra cada tipo. Se decidió: `Texto` tal cual, `Booleano` y
  `Nulo` con su literal de Zor, `Decimal` entero con `.0` (para no
  confundirlo con `Entero`), infinitos como `infinito` /
  `-infinito`, y listas/mapas como `[1, "a"]` /
  `{"nombre": "Ana"}` con textos entre comillas dentro de
  colecciones. Cada `mostrar` termina en salto de línea; el mensaje
  de `pedir` se muestra sin salto y la respuesta se lee sin el salto
  final.
- **Límites de recursos de la implementación:** profundidad de
  llamadas 256, pasos de ejecución 10 000 000 sumando hilos,
  `rango` hasta 1 000 000 de elementos y `Texto` hasta 1 000 000 de
  bytes; todos configurables o documentados, con error tipado de
  categoría `limite`. Los de recursión y pasos son no capturables
  (§7); el de `rango` y el de tamaño sí se pueden capturar con
  `intentar`. Los límites del manifiesto (`limite memoria/tiempo`)
  se validan en el frontend pero todavía nadie los aplica: eso es
  del supervisor de Zor Shield (Etapa 5).
- **Lecturas que no mueven:** coherente con el frontend de la
  Etapa 2, `mostrar`, operadores, condiciones, índice y `longitud`
  leen sin mover; mueven la definición, la asignación, el argumento
  por valor, el retorno y el elemento de una colección literal. El
  elemento leído por índice se entrega como valor independiente.
- **`por cada` sobre instantánea:** mutar la lista original dentro
  del bucle no altera el recorrido empezado. Cada iteración crea un
  valor nuevo para la variable, como pide §7.
- **Clave repetida en un mapa literal:** reemplaza el valor
  conservando la posición de inserción inicial, igual que asignar a
  una clave existente (§6.4).
- **Asignar un préstamo a una variable existente** es error de
  tipos en ejecución: los préstamos se guardan con `definir` o se
  pasan a tareas (§8.2), no se reasignan.
- **Capacidades concedidas, no aplicadas por módulo:** como en la
  Etapa 2, una capacidad cuenta como declarada si algún módulo del
  manifiesto la declara; la asignación por módulo y la concesión por
  broker llegan con Zor Shield (Etapa 5). Aquí la concesión es el
  conjunto explícito que pasa el entorno en las opciones.
- **Sin biblioteca estándar ejecutable** más allá de §13
  (`mostrar`, `pedir`, `longitud`, `rango`, `tiempo_actual`):
  archivos, HTTP, temporizadores y criptografía son de la Etapa 6.
- El intérprete clona valores al leerlos en operaciones; es una
  decisión de corrección sobre rendimiento. La optimización y la
  generación de Rust son de la Etapa 4.

## Qué NO está hecho

- No hay backend, generación de Rust, integración con rustc/Cargo ni
  CLI `nuevo` / `compilar` / `ejecutar` (Etapa 4). Ejecutar desde la
  biblioteca no produce ejecutables.
- No hay Zor Shield, broker de capacidades, IPC, supervisor ni
  sandbox (Etapa 5). La comprobación de capacidades es en proceso y
  no contiene código hostil: no es aislamiento fuerte.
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
  `cargo test --all-targets` en local: 81 pruebas en total (59 de
  biblioteca, 4 de CLI, 7 de conformidad, 1 del ejemplo canónico y
  10 de integración del runtime).
- Oráculo de conformidad en ejecución (`tests/runtime.rs`): los 9
  ejemplos producen la salida esperada con E/S inyectada
  (`entrada_salida` con entrada simulada y `concurrencia` con
  aserciones insensibles al orden entre hilos, salvo `Fin` tras la
  unión) y los 14 casos negativos siguen fallando en el frontend
  sin producir salida.
- Pruebas de memoria, recursos y concurrencia: desbordamiento,
  división entre cero, índice/clave fuera de rango, movimiento y
  `clonar`, préstamo mutable con escritura visible al volver, uso
  tras mover en segunda iteración, recursión y bucle infinito
  detenidos por límite no capturable, capacidad denegada y concedida,
  error no capturado, error dentro de `si falla` propagado y error
  de hilo propagado en la unión.
