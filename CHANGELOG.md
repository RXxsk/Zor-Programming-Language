# Historial de cambios

Todos los cambios notables de Zor se documentan aquí. El formato sigue
[Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).

## [Sin publicar] — Reconciliación con Main y Zor Studio

### Añadido

- Reconciliación con Main (2026-12-26, autorizada por Jefe):
  Zor Studio gráfico de Main (`ZorStudio-Android/`,
  `ZorStudio-Linux/`, `ZorStudio-Windows/`, 26 archivos) y
  `docs/ZOR_STUDIO_CI.md` incorporados a la rama tal cual,
  verificados por hash contra Main `e791b610`; README combinado
  sin perder contenido de ninguno; `docs/RECONCILIACION.md` con
  inventario, conflictos, integración Studio↔`zorc` y diseño de
  CI. Main no se tocó y la fusión de la rama en Main sigue
  pendiente de autorización. Los workflows no viajaron en el
  snapshot (403 sin permiso Workflows): la rama en GitHub aún no
  tiene CI; `ci.yml` sigue listo en local para subida por web.
- Ampliación el mismo día: workflows de compilación de Zor
  Studio Android (APK) y Windows completados en local (triggers
  con rutas, caché, timeouts, checksum) y corregidas las
  inconsistencias de `upload-release.yml`; diseño de interfaz
  AMOLED monocromático blanco y negro en Android, Windows y
  Linux (fondo negro puro, grises neutros, sin acentos de
  color); corrección de 5 errores de compilación `Margin`
  contra eframe 0.29.1 en el código de escritorio.

## [Sin publicar] — 0.11.0 (Etapa 9: distribución local)

### Añadido

- `zorc distribuir` (Etapa 9, última del plan): `empaquetar`
  compila en release con medidas de reproducibilidad (`--locked`,
  sin incremental, `SOURCE_DATE_EPOCH`, rutas remapeadas) y genera
  un `.tar` determinista con zorc, licencia, README, ejemplos,
  SBOM CycloneDX, manifiesto de release, checksums SHA-256 y
  firma Ed25519 opcional; `verificar` comprueba estructura,
  checksums y firma con fallo cerrado; `instalar`/`desinstalar`
  instalan en un directorio nuevo sin tocar el sistema;
  `manifiesto-actualizacion`/`verificar-actualizacion` firman y
  comprueban actualizaciones locales rechazando alteraciones y
  degradaciones de versión. Nada se publica: sin releases,
  registro ni descargas.
- `docs/DISTRIBUCION.md` (guía de release, instalación,
  actualización y versionado) y `docs/ETAPA_9.md`.
- El plan marca firma de artefactos/actualizaciones y
  documentación/versionado de la Etapa 9, y cierra «Firmas de
  paquetes/actualizaciones y SBOM» de la Etapa 6. Builds
  reproducibles e instaladores por plataforma quedan parciales
  sin marcar (empaquetado determinista probado en Linux; sin
  instaladores .msi/.pkg/.deb/.rpm ni prueba en Windows/macOS).
- `zorc` sube a 0.11.0, sin saltar a 1.0.0 mientras queden la
  auditoría externa, el sandbox Windows/macOS y demás parciales;
  la especificación sigue en 3.0.0.

## [Sin publicar] — 0.10.0 (Etapa 8: Zor Studio en la rama)

### Añadido

- Núcleo de Studio (`src/studio.rs`): diagnósticos estructurados
  del frontend, informe de permisos y seguridad desde el
  manifiesto, catálogo de palabras clave e incorporadas y tareas
  del documento.
- Editor de terminal `zorc studio <archivo.zor>` (abrir, editar
  por líneas, guardar, consola integrada sin capacidades
  concedidas, diagnósticos y permisos) y servidor LSP por stdio
  `zorc studio --lsp` (diagnósticos, hover, completado, definición
  y formateo; JSON propio acotado, robusto ante mensajes
  malformados).
- Formateador oficial `zorc formatear [--verificar]`, idempotente,
  y gramática TextMate en `editores/zor.tmLanguage.json`.
- `zorc` sube a 0.10.0; la especificación sigue en 3.0.0. Las
  aplicaciones Zor Studio de Main no se incorporan ni se
  reconcilian en esta etapa. Detalle en docs/ETAPA_8.md.

## [Sin publicar] — 0.9.0 (dependencias revisadas: TLS, criptografía, firmas, sandbox Linux)

### Añadido

- Dependencias externas revisadas y auditadas (74 paquetes en el
  árbol, `Cargo.lock` fijado, SBOM completo; revisión OSV/RustSec
  2026-12-26 sin vulnerabilidades tras subir `curve25519-dalek` a
  5.1.1 por RUSTSEC-2026-0620). Detalle en docs/DEPENDENCIAS.md.
  El código propio sigue con `unsafe` prohibido; las dependencias
  contienen `unsafe` interno, declarado honestamente.
- TLS: `http_obtener` acepta `https://` con verificación de
  certificado y host (rustls + raíces de Mozilla) en runtime y
  broker, con los mismos destino declarado, timeout y límites. El
  ejecutable generado lo rechaza de forma cerrada.
- Criptografía de alto nivel sin capacidad: `resumen_sha256`,
  `autenticar_hmac`, `verificar_hmac`, `cifrar`/`descifrar`
  (XChaCha20-Poly1305), `generar_clave` y `aleatorio_seguro`, en
  runtime y modo aislado; en el ejecutable generado, error `cripto`
  de forma cerrada.
- Firmas Ed25519 de `zor.lock`: `zorc claves generar` (0600) y
  `zorc paquetes firmar --clave`; verificación integrada en
  verificar/ejecutar/compilar y `clave_firma` en el manifiesto para
  hacerla obligatoria. SBOM con dependencias y checksums.
- Sandbox Linux en modo aislado: Landlock + seccomp en el trabajador
  antes de ejecutar código Zor, con contención probada y fallo
  cerrado si se exige aislamiento fuerte y no se puede aplicar.
  Windows/macOS siguen sin sandbox.
- `zorc` sube a 0.9.0; la especificación sigue en 3.0.0.

## [Sin publicar] — 0.8.0 (cierre de parciales de la Etapa 6)

### Añadido

- Canales de concurrencia acotados y homogéneos sin capacidad:
  `crear_canal` (1–1024 mensajes), `enviar` (mueve el valor, espera
  si está lleno), `recibir` (espera si está vacío y abierto) y
  `cerrar_canal` (idempotente, drena y despierta bloqueados; errores
  tipados `canal`/`tipos`/`limite`). Nuevo tipo anotable `Canal`
  (manejador copia); un préstamo nunca cruza un canal. Paridad en
  runtime, modo aislado y ejecutable generado.
- Importación de tareas de paquetes locales con `usar <paquete>`:
  punto de entrada `principal.zor` (solo tareas y `usar`
  transitivos), resolución determinista con detección de ciclos y
  límites, tras verificar el `zor.lock` íntegro. Un paquete nunca
  amplía capacidades: sus tareas se analizan contra el manifiesto
  principal y las concesiones del usuario.
- Ejemplos `ejemplos/canales.zor` y
  `ejemplos/proyecto_importacion/`; pruebas en
  `tests/canales_importacion.rs`.
- El plan marca «Tiempo, colecciones y concurrencia» de la Etapa 6.
  Siguen sin marcar TLS, criptografía, firmas y el sandbox del SO.
- `zorc` sube a 0.8.0; la especificación sigue en 3.0.0 (`usar` pasa
  a ser palabra clave reservada).

## [Sin publicar] — 0.7.0 (Etapa 7, calidad y auditoría)

### Añadido

- Fuzzing determinista sin dependencias (`zorc::fuzzing`): mutación
  por semilla sobre frontend, manifiesto, IPC de Zor Shield en ambos
  sentidos, deserialización de `zor.lock`, runtime acotado sin
  conceder capacidades y codegen. Campaña acotada en la suite
  (5 000 iteraciones) y ejemplo de corrida extendida
  (`examples/fuzzing_extendido.rs`); 1 200 000 iteraciones ejecutadas
  sin hallazgos de campaña. No es fuzzing con cobertura.
- `docs/ETAPA_7.md` (alcance, resultados y limitaciones),
  `docs/AUDITORIA.md` (paquete para auditoría externa, todavía no
  realizada) y `SECURITY.md` (política de reporte y respuesta a
  vulnerabilidades).
- Lints de clippy `unwrap_used`, `expect_used`, `panic`, `todo`,
  `unimplemented`, `dbg_macro` y `unreachable` en producción.

### Corregido

- Anidamiento o cadenas de operadores extremos desbordaban la pila
  (abort): límite de implementación de 200 niveles/operadores con
  diagnóstico `sintaxis`.
- Valores colección anidados sin tope (`x = [x]` en bucle): límite
  de 200 niveles con error tipado `limite`, en runtime y en el
  ejecutable generado.
- Respuesta HTTP `chunked` que partía un carácter UTF-8 hacía
  panic: ahora es error `red`; extensiones de fragmento aceptadas.
- Inyección CRLF por la ruta de la URL de `http_obtener` y host sin
  validar: rechazados en biblioteca y codegen.
- La CLI lee fuente (4 MiB), manifiesto y `zor.lock` (1 MiB) con
  tope de tamaño.
- `zorc` sube a 0.7.0; la especificación sigue en 3.0.0.

## [Sin publicar] — 0.6.0 (Etapa 6, biblioteca y cadena de suministro)

### Añadido

- Biblioteca (especificación §13): `leer_archivo`/`escribir_archivo`
  delimitados por la raíz declarada (`archivos.leer/escribir en
  "..."`) y concedida —`../`, rutas absolutas y symlinks que salen
  se deniegan; límite de 1 000 000 de bytes— con paridad en runtime,
  broker de Zor Shield (el hijo nunca toca el FS) y ejecutable
  generado. `http_obtener` solo `http://` a destinos declarados
  (`red.conectar a "..."`) y concedidos, con timeout de 5 s, límite
  de respuesta y redirecciones rechazadas; `https://` se rechaza de
  forma cerrada porque no hay TLS de biblioteca revisada (cero
  dependencias externas en esta etapa). `esperar`
  (`tiempo.consultar`), `agregar` y `contiene` sin capacidad.
- Gestor de paquetes local: dependencias por ruta en el manifiesto
  (`dependencia nombre en "ruta" version "x.y.z"`), `zorc paquetes
  bloquear|verificar|sbom` y `zorc sbom`; `zor.lock` determinista
  con procedencia, versión y hash de contenido (SHA-256 propio solo
  como integridad local, con vectores oficiales; no es firma).
  Ejecutar y compilar exigen `zor.lock` íntegro si hay dependencias.
  SBOM CycloneDX 1.5 de `zorc` (sin dependencias externas, MIT) y
  del proyecto. `Cargo.lock` versionado desde esta etapa.
- `docs/ETAPA_6.md` con parciales explícitos: sin TLS, sin
  criptografía de alto nivel, sin firmas, sin canales y sin
  importación de tareas de paquetes todavía.

### Cambiado

- En modo aislado, `red.conectar` efectiva ya no bloquea la
  ejecución: la media el broker y el hijo nunca abre sockets
  (aclaración §12.2). Cámara, micrófono y `proceso.crear` siguen
  fallando de forma cerrada.
- `zorc` sube a 0.6.0; la especificación sigue en 3.0.0.

## [Sin publicar] — 0.5.0 (Etapa 5, Zor Shield)

### Añadido

- Zor Shield (`zorc::shield`): supervisor que carga el manifiesto,
  calcula la política efectiva (declarado ∩ concedido) y ejecuta el
  programa en un proceso hijo separado (modo trabajador interno) con
  entorno limpio, directorio de trabajo controlado y ninguna
  capacidad concedida localmente. Cada operación con capacidad pasa
  por el broker del supervisor: hoy solo se atiende `tiempo_actual`
  (`tiempo.consultar`) si es efectiva; archivos, red, cámara,
  micrófono, pantalla, `proceso.crear` y capacidades desconocidas se
  deniegan por defecto aunque se declaren y concedan, hasta que su
  API llegue en la Etapa 6.
- IPC tipado, validado y limitado (formato propio, sin
  dependencias): marcos con longitud acotada, validación estricta de
  cada mensaje, límites de tamaño, número y ritmo, ids secuenciales
  y cola acotada. Sin canal de comandos ni de handles; los
  préstamos nunca cruzan la frontera.
- Límites del supervisor: tiempo máximo con terminación del hijo
  (acortable por el manifiesto), tope de salida y de stderr, límite
  de memoria del manifiesto observado vía `/proc` en Linux y
  limpieza del hijo en todos los caminos.
- Adaptadores Linux/Windows/macOS con detección y degradación
  segura: ningún adaptador aplica sandbox del SO en esta etapa
  (namespaces/seccomp/Landlock, AppContainer/ACL/Job Objects y
  sandbox/entitlements quedan pendientes y sin probar en
  Windows/macOS). Exigir aislamiento fuerte, o una política
  efectiva con capacidades que lo exigen (§12.2), falla de forma
  cerrada sin ejecutar nada.
- CLI `zorc ejecutar --aislado [--exigir-aislamiento-fuerte]
  [--limite-tiempo-ms <ms>]`, sin cambiar el comportamiento por
  defecto de `ejecutar`/`compilar`; `compilar --aislado` es error de
  uso. `docs/ETAPA_5.md`, `docs/ZOR_SHIELD.md` y `docs/SEGURIDAD.md`
  con la matriz por plataforma y las amenazas no cubiertas.
- Pruebas de denegación, contención, abuso de IPC (malformado,
  sobredimensionado, tipo desconocido, inundación), timeout, salida
  y memoria limitadas y degradación segura (119 pruebas en total).

### Cambiado

- `zorc` sube a 0.5.0; la especificación sigue en 3.0.0.

## [Sin publicar] — 0.4.0 (Etapa 4, backend y CLI)

### Añadido

- Generación de Rust seguro desde el AST ya analizado
  (`zorc::codegen`): transpila tareas, bloques, control de flujo,
  `intentar` / `si falla` y `en paralelo` / `hilo` a Rust
  autocontenido (solo `std`) con la misma semántica del runtime de
  la Etapa 3 (Move/Clone, operaciones comprobadas, formato de
  `mostrar`, límites de pasos y llamadas). El código generado lleva
  `#![forbid(unsafe_code)]` y no contiene `unsafe`; si el frontend
  rechaza el programa no se genera nada.
- CLI completa: `zorc nuevo <nombre>` (crea `principal.zor` y
  `manifiesto.zor` sin sobrescribir), `zorc compilar <archivo.zor>
  [-o <salida>] [--emitir-rust <ruta>]` (invoca `rustc` con
  argumentos separados, sin shell), `zorc ejecutar <archivo.zor>`
  (interpreta con el runtime) y `zorc --version` / `--help`.
  Capacidades: manifiesto junto al archivo o `--manifiesto`, y
  concesión explícita con `--conceder <capacidad>`; ninguna se
  concede por defecto. Códigos de salida: 0 éxito, 1 error de
  análisis/compilación/ejecución, 2 error de uso.
- Pruebas end-to-end: los 9 ejemplos se compilan con
  `zorc compilar` y los ejecutables producen la salida verificada
  en la Etapa 3; los 14 casos negativos no generan ejecutable;
  `nuevo`, `ejecutar`, capacidades y errores de uso cubiertos
  (91 pruebas en total).
- `docs/ETAPA_4.md` con el resumen de la etapa, decisiones y
  limitaciones conocidas del backend y la CLI.
- Checkboxes de la Etapa 4 marcados en `docs/PLAN_DESARROLLO.md`.

### Cambiado

- `zorc` sube a 0.4.0; la especificación sigue en 3.0.0.

## [Sin publicar] — 0.3.0 (Etapa 3, runtime)

### Añadido

- Runtime intérprete como biblioteca (`zorc::runtime::ejecutar` y
  variantes con manifiesto y opciones): `ZorVal` con política
  Move/Clone, operaciones con límites (desbordamiento y división
  entre cero como errores tipados, índice/clave comprobados),
  variables, ámbitos, tareas y control de flujo, `intentar` /
  `si falla` en ejecución, `en paralelo` / `hilo` con unión
  implícita y propagación de errores, y APIs con capacidades
  explícitas (`mostrar` / `pedir` de consola con E/S inyectable,
  `longitud`, `rango` y `tiempo_actual` solo con `tiempo.consultar`
  declarada y concedida). Límites de llamadas y de pasos con error
  tipado no capturable.
- Pruebas de conformidad en ejecución: los 9 ejemplos producen la
  salida esperada con E/S inyectada y los 14 casos negativos siguen
  fallando en el frontend, además de pruebas unitarias e integración
  del runtime (81 en total).
- `docs/ETAPA_3.md` con el resumen de la etapa, decisiones y
  limitaciones conocidas del runtime.
- Checkboxes de la Etapa 3 marcados en `docs/PLAN_DESARROLLO.md`.

### Cambiado

- La implementación `zorc` sube de 0.2.0 a 0.3.0 por el runtime
  implementado. La especificación sigue en 3.0.0, sin cambios
  incompatibles.

### Notas

- Ejecutar desde la biblioteca es interpretar en proceso: no hay
  backend, CLI de compilación ni Zor Shield (Etapas 4 y 5), ni
  aislamiento fuerte. `nuevo`, `compilar` y `ejecutar` siguen sin
  implementar hasta la Etapa 4.

## [Sin publicar] — 0.2.0 (Etapa 2, frontend seguro)

### Añadido

- Frontend completo como biblioteca: lexer con indentación de cuatro
  espacios y palabras clave compuestas, parser y AST con posiciones,
  diagnósticos por categoría con línea y columna, análisis semántico y
  de tipos, comprobador de propiedad/préstamos y comprobador de
  capacidades con manifiesto `manifiesto.zor` y denegación por defecto.
  API pública: `zorc::analizar` y `zorc::analizar_con_manifiesto`.
- Pruebas de conformidad ejecutadas contra el frontend: los 9 ejemplos
  pasan sin errores y los 14 casos negativos fallan con la categoría
  esperada, además de pruebas unitarias por módulo (47 en total).
- `docs/ETAPA_2.md` con el resumen de la etapa, decisiones y
  limitaciones conocidas del frontend.
- Checkboxes de la Etapa 2 marcados en `docs/PLAN_DESARROLLO.md`.

### Cambiado

- La implementación `zorc` sube de 0.1.0 a 0.2.0 por el frontend
  implementado. La especificación sigue en 3.0.0, con una aclaración de
  gramática: el acceso a campo `error.categoria`/`error.mensaje` que la
  sección 9.1 ya usaba entra en la EBNF de la sección 4.

### Notas

- Analizar no es compilar ni ejecutar: no hay runtime, backend, CLI de
  compilación ni Zor Shield (Etapas 3 a 5). `nuevo`, `compilar` y
  `ejecutar` siguen sin implementar hasta la Etapa 4.

## [Sin publicar] — Etapa 1 (especificación formal)

### Añadido

- Especificación formal completa en `docs/ESPECIFICACION.md` (línea
  base 3.0.0): gramática léxica y sintáctica en EBNF, comentarios,
  cadenas y escapes, identificadores, mutabilidad, ámbitos, tipos,
  propiedad, movimientos, préstamos y duración, precedencia y
  asociatividad, errores tipados, concurrencia sin data races,
  manifiesto de capacidades con denegación por defecto y límites de
  confianza con módulos aislados.
- Ocho ejemplos nuevos en `ejemplos/` (variables y tipos, control de
  flujo, tareas, colecciones, errores, préstamos, concurrencia y
  entrada/salida) y catorce casos negativos de conformidad en
  `tests/conformidad/`, catalogados en su `README.md`, con prueba Rust
  del catálogo y de los invariantes comprobables sin parser.
- `docs/ETAPA_1.md` con el resumen de la etapa, las decisiones de
  diseño adoptadas y lo que no está implementado.
- Checkboxes de la Etapa 1 marcados en `docs/PLAN_DESARROLLO.md`.

### Notas

- Es especificación, no implementación: no hay lexer, parser, runtime
  ni Zor Shield. La implementación `zorc` sigue en 0.1.0 y la
  especificación en 3.0.0, sin cambio de versión en esta etapa.
- Las decisiones de diseño adoptadas por defecto están listadas en la
  sección 14 de la especificación, reversibles antes de la Etapa 2.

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
