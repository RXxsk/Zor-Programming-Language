# Etapa 5 — Zor Shield

Estado: implementada en la rama `feature/plan-desarrollo-zor`
(`zorc` 0.5.0, especificación 3.0.0), probada en Linux. **No
auditada.** Precisión ante todo: lo que hay es separación de
proceso con broker de capacidades y límites del supervisor; **no**
hay aislamiento fuerte del sistema operativo en ninguna plataforma
todavía.

## Qué se implementó

- **Manifiesto y política efectiva** (`src/shield/broker.rs`): el
  supervisor carga y valida `manifiesto.zor` (Etapas 1/2) y calcula
  la política efectiva como **declarado ∩ concedido**. Declarar no
  concede; conceder sin declarar tampoco habilita. Las
  restricciones declaradas (`en "raíz"`, `a "destino"`) se conservan
  en la política y los límites `tiempo`/`memoria` del manifiesto se
  extraen (el menor entre módulos) para aplicarlos.
- **Broker de mínimo privilegio**: el programa corre en un proceso
  hijo separado (el mismo binario en modo trabajador interno, sin
  capacidades concedidas localmente) y cada operación con capacidad
  viaja por IPC al broker del supervisor, que la atiende o la
  deniega una a una. Hoy la única API con capacidad es
  `tiempo_actual` (`tiempo.consultar`). El broker es genérico para
  las ocho capacidades conocidas y **deniega por defecto cualquier
  otra operación** —archivos, red, cámara, micrófono, pantalla,
  `proceso.crear` y capacidades desconocidas— aunque estén
  declaradas y concedidas, porque su API llega en la Etapa 6. No se
  inventó ninguna API de lenguaje nueva. Denegar no tiene efectos:
  no se abre ningún archivo, conexión ni dispositivo, y la
  denegación es un error tipado capturable con `intentar`.
- **IPC tipado, validado y limitado** (`src/shield/ipc.rs`): formato
  propio sin dependencias. Marco = longitud de 4 bytes big-endian +
  payload UTF-8 con campos separados por tabuladores y escapes
  estrictos. Mensajes tipados supervisor→trabajador (`iniciar`,
  `entrada`, `capacidad_resultado`) y trabajador→supervisor
  (`listo`, `salida`, `pedir`, `capacidad`, `terminado`, `error`).
  Validación estricta de cada marco: longitud dentro del límite
  (4 MiB por defecto, rechazada por la cabecera sin leer el
  payload), UTF-8, tipo conocido, número exacto de campos, escapes
  y números válidos. No existe mensaje para ejecutar comandos ni
  pasar handles; los préstamos nunca cruzan la frontera, solo
  valores serializables. Límites de tamaño por mensaje, número
  total de mensajes (100 000) y ritmo (20 000/s), con cola acotada
  para que una inundación bloquee al trabajador, no al supervisor.
- **Supervisor** (`src/shield/mod.rs`): análisis completo antes de
  crear el hijo (un programa inválido no crea proceso); entorno del
  hijo limpio salvo el nonce de sesión; directorio de trabajo
  controlado, vacío y temporal, borrado al terminar; tiempo máximo
  de ejecución (60 s por defecto, acortable por `--limite-tiempo-ms`
  y por `limite tiempo` del manifiesto) con terminación del hijo;
  tope de salida de consola (1 MiB) y de stderr capturado (64 KiB);
  límite de memoria del manifiesto observado vía `VmRSS` en Linux;
  ids de petición estrictamente secuenciales; limpieza del hijo en
  todos los caminos (éxito, error, timeout, IPC inválido,
  inundación). El trabajador sin nonce de sesión o con un inicio
  inválido se niega a ejecutar nada (código 2) y no acepta órdenes
  arbitrarias desde la CLI pública.
- **CLI**: `zorc ejecutar --aislado <archivo.zor> [--manifiesto
  <ruta>] [--conceder <capacidad>]... [--exigir-aislamiento-fuerte]
  [--limite-tiempo-ms <ms>]`. El comportamiento por defecto de
  `ejecutar` y `compilar` no cambia; `compilar --aislado` es error
  de uso (un ejecutable generado no lleva Zor Shield). Códigos de
  salida: 0 éxito; 1 análisis/ejecución/límite/fallo cerrado; 2 uso.

## Qué aislamiento hay de verdad, por plataforma

| Control | Linux (probado) | Windows | macOS |
|---|---|---|---|
| Proceso hijo separado | Sí | Por construcción (std), no probado | Por construcción (std), no probado |
| Entorno limpio + directorio controlado | Sí | Por construcción, no probado | Por construcción, no probado |
| Broker + IPC validado y limitado | Sí | Por construcción, no probado | Por construcción, no probado |
| Límites tiempo/salida/mensajes | Sí | Por construcción, no probado | Por construcción, no probado |
| Límite de memoria del manifiesto | Sí, vía `/proc` (`VmRSS`) | No aplicado | No aplicado |
| Sandbox del SO | **Aplicado desde 0.9.0** si el kernel ofrece Landlock: Landlock + seccomp, con pruebas de contención | **No implementado** (AppContainer/ACL/Job Objects) | **No implementado** (sandbox/entitlements) |

Actualización 0.9.0 (dependencias revisadas autorizadas): en Linux
el trabajador se aplica Landlock (ABI v1, solo su directorio
controlado) y un filtro seccomp de lista blanca mínima (sin
`openat`, `socket` ni `execve`) antes de ejecutar código Zor, y
reporta lo aplicado al supervisor, que lo valida. Solo entonces
`aislamiento_fuerte` es true. Sin Landlock utilizable, o en
Windows/macOS, sigue siendo false y exigirlo falla cerrado.
Detalle y dependencias: [DEPENDENCIAS.md](DEPENDENCIAS.md).

## Degradación segura (fallo cerrado)

- `--exigir-aislamiento-fuerte` solo ejecuta si el trabajador
  confirma sandbox aplicado (Linux con Landlock, 0.9.0); en caso
  contrario rechaza sin ejecutar código Zor. Nunca se degrada en
  silencio a ejecutar sin él.
- Si la política efectiva incluye capacidades que la especificación
  §12.2 reserva a proceso aislado con controles del SO
  (`camara.capturar`, `microfono.capturar`, `red.conectar`,
  `proceso.crear`), el supervisor también falla de forma cerrada
  antes de ejecutar nada. Declaradas pero no concedidas no bloquean:
  la operación seguiría denegada por el broker y su API no existe.

## Amenazas no cubiertas

- Un fallo del intérprete que diera ejecución de código nativo
  dentro del trabajador **no** queda contenido por el SO: el
  trabajador corre como el mismo usuario y podría leer el sistema
  de archivos. La separación de proceso protege al supervisor y
  aplica la política de capacidades del lenguaje, no es una frontera
  frente a código nativo comprometido.
- Los ejecutables de `zorc compilar` corren con los permisos del
  usuario, sin Zor Shield.
- El nonce de sesión es una comprobación de protocolo, no una
  frontera de privilegios frente al mismo usuario local.
- Mientras `pedir` espera una línea de entrada real, el supervisor
  no puede interrumpir esa espera; el tiempo cuenta dentro del
  límite y se comprueba al volver.
- Sin auditoría externa, sin fuzzing y sin pruebas en Windows/macOS:
  eso es trabajo de etapas posteriores (7 y la matriz de plataformas
  de `docs/SEGURIDAD.md`).

## Pruebas

119 pruebas en total (91 de la Etapa 4 + 28 nuevas), en verde con
`cargo fmt --check`, `cargo clippy --all-targets --all-features --
-D warnings` y `cargo test --all-targets` en Linux:

- Denegación: `tiempo_actual` sin declarar, declarado sin conceder
  y concedido sin declarar → error de capacidad sin salida;
  declarado+concedido → funciona vía broker (reloj fijo inyectado);
  la denegación es capturable con `intentar`.
- Contención: el broker deniega archivos/red/cámara/micrófono/
  pantalla/proceso/desconocidas aunque estén declaradas y
  concedidas; capacidad efectiva que exige aislamiento fuerte →
  fallo cerrado sin ejecutar ni el primer `mostrar`.
- Escape/abuso IPC con trabajadores falsos: marco malformado (no
  UTF-8), cabecera sobredimensionada, tipo desconocido e inundación
  de mensajes → el supervisor sobrevive, termina al hijo y reporta
  error IPC sin panic.
- Supervisor: bucle infinito terminado por timeout (también por el
  `limite tiempo` del manifiesto), salida enorme cortada en el
  límite exacto, `limite memoria 1 MB` termina al trabajador en
  Linux, error del programa propagado con categoría y posición,
  `pedir` a través del supervisor.
- Degradación: `--exigir-aislamiento-fuerte` y la opción de
  biblioteca equivalente rechazan antes de ejecutar; el trabajador
  invocado sin sesión no ejecuta nada (código 2); `compilar
  --aislado` es error de uso (código 2).
- Regresión: los 9 ejemplos y los 14 casos negativos siguen como en
  la Etapa 4; `hola_mundo` y `tiempo_actual` concedido funcionan en
  modo aislado por CLI y por biblioteca.

## Decisiones

- Sin endpoint de archivos en esta etapa: no existe API de archivos
  en el lenguaje (Etapa 6) y crear una vía lateral sin especificar
  habría sido inventar superficie de ataque. El broker deniega.
- El modo trabajador es interno y no aparece en la ayuda; la CLI
  pública no puede inyectar ejecutables trabajadores alternativos
  (esa opción existe solo en la biblioteca, para pruebas de
  contención del supervisor).
- `zorc` sube a 0.5.0; la especificación sigue en 3.0.0 (sin cambios
  de semántica). Sin dependencias nuevas; `unsafe` sigue prohibido.
- En el plan, el punto «Adaptadores Linux, Windows y macOS» queda
  sin marcar: los adaptadores existen con detección y degradación
  segura y Linux aplica los controles de proceso, pero los
  controles fuertes de cada SO no están implementados ni probados
  en Windows/macOS.
