# Reconciliación de la rama con Main y Zor Studio

Fecha: 2026-12-26. Autorizada por Jefe («Reconcilia la rama con
Main y tu Zor Studio»).

Alcance exacto: se incorporaron los avances de Main **dentro** de
la rama `feature/plan-desarrollo-zor` y se resolvieron los
conflictos. **Main no se tocó**: sigue en
`e791b6107f60bb63293c01647a9304a38d141246` («Zor Studio Android
3.0»), verificado en vivo antes y después. Fusionar la rama en
Main requerirá otra autorización.

## Inventario en vivo (antes de reconciliar)

- Main (`e791b610`): 41 archivos. Rama (`a5596766`, Etapa 9):
  102 archivos. Base común de la rama: `79c7b69b` (10 archivos).
- Main respecto a la base: 31 archivos añadidos y 1 modificado
  (`README.md`). Nada eliminado.
- Solo en Main (31): 4 workflows en `.github/workflows/`
  (`debug-android.yml`, `debug-linux.yml`, `debug-windows.yml`,
  `upload-release.yml`), 26 archivos de Zor Studio
  (`ZorStudio-Android/` 20, `ZorStudio-Linux/` 3,
  `ZorStudio-Windows/` 3) y `docs/ZOR_STUDIO_CI.md`.
- Solo en la rama: 92 archivos (todo el plan Etapas 0-9:
  `src/`, `tests/`, `ejemplos/`, `editores/`, docs de etapas,
  etc.).
- En ambos con contenido distinto (5): `README.md`,
  `docs/ESPECIFICACION.md`, `docs/PLAN_DESARROLLO.md`,
  `docs/SEGURIDAD.md` y `docs/ZOR_SHIELD.md`. De estos, solo
  `README.md` cambió también en Main respecto a la base; los
  otros cuatro en Main son idénticos a la base y en la rama
  evolucionaron con el plan.

## Conflictos y resolución

1. **`README.md` (único conflicto real):** se combinó la
   presentación de Main (incluida su sección «Zor Studio» con
   enlaces por plataforma y a `docs/ZOR_STUDIO_CI.md`) con el
   estado real de la rama (Etapas 0-9, comandos implementados,
   parciales honestos). La frase de Main «todavía no ejecuta ni
   compila… esa integración depende de que el compilador esté
   implementado» se actualizó: el compilador ya existe en la
   rama y la integración de las apps gráficas con `zorc` es el
   paso siguiente (abajo). No se perdió contenido de ninguno.
2. **Docs que difieren sin conflicto:** `ESPECIFICACION.md`,
   `PLAN_DESARROLLO.md`, `SEGURIDAD.md` y `ZOR_SHIELD.md` se
   quedan como están en la rama, porque en Main son la versión
   base y la rama los dejó al día con el plan. Los documentos
   base que solo existen en remoto (`ARQUITECTURA.md`,
   `COMPILADOR.md`, `MODELO_MEMORIA.md`, `RUNTIME.md`) quedaron
   intactos en la rama, sin tocar.
3. **Zor Studio incorporado tal cual:** los 26 archivos de
   `ZorStudio-Android/`, `ZorStudio-Linux/` y
   `ZorStudio-Windows/` y `docs/ZOR_STUDIO_CI.md` se copiaron
   sin reescribir, verificados por hash de blob git idéntico al
   de Main (27/27 con `docs/ZOR_STUDIO_CI.md`) en el momento de
   incorporarlos; después, a petición de Jefe el mismo día, se
   aplicó sobre ellos el rediseño AMOLED y la corrección de
   compilación descritos abajo, por lo que esos archivos ya
   difieren de Main de forma documentada. Sin otros ajustes:
   `cargo metadata` en `ZorStudio-Linux/` funciona dentro del
   árbol reconciliado y `cargo fmt --all -- --check` del raíz
   sigue en verde, así que no hizo falta tocar sus `Cargo.toml`.

## Integración Studio ↔ zorc

Estado honesto: las aplicaciones gráficas de Studio todavía no
ejecutan ni compilan programas Zor por sí mismas; su revisión es
de indentación básica (y en Android, un analizador/preview
propio). Lo que la rama ya ofrece para conectarlas, sin cambiar
su código en esta reconciliación:

- `zorc studio --lsp`: servidor LSP por stdio con diagnósticos
  estructurados, hover, completado, ir a definición de tareas y
  formateo (Etapa 8). Es la vía recomendada para que Studio
  muestre diagnósticos reales del frontend.
- `zorc formatear [--verificar]`: formateador oficial idempotente.
- `zorc ejecutar` / `zorc ejecutar --aislado` / `zorc compilar`:
  consola de ejecución con capacidades declaradas en
  `manifiesto.zor` y concedidas solo con `--conceder`; el informe
  de permisos de `zorc studio` muestra qué se declararía.
- Gramática TextMate en `editores/zor.tmLanguage.json` para
  resaltado coherente con la especificación.

Verificado aquí: hashes de los archivos incorporados, metadata
de Cargo de `ZorStudio-Linux` y la suite completa de `zorc`.
**No verificado:** las apps Android/Windows/Linux no se
compilaron en este entorno (eframe/Gradle/Android SDK fuera de
alcance); no se afirma que compilen en el árbol reconciliado.
Eso lo confirman los workflows Debug de Main cuando corran.

## CI: diseño reconciliado y límite del 403

Diseño único resultante:

- `ci.yml` (de la rama, Etapa 0): formato, clippy y pruebas de
  `zorc` en Ubuntu/Windows/macOS, en push a `main`/`feature/**`
  y PR a `main`.
- `debug-android.yml`, `debug-linux.yml`, `debug-windows.yml`
  (de Main): pruebas y build de cada app Studio; Android corre
  también en PR a `main`, Linux/Windows son manuales
  (`workflow_dispatch`).
- `upload-release.yml` (de Main): publicación manual de la
  Release de Studio a partir de los tres runs Debug aprobados
  en `main`, como describe `docs/ZOR_STUDIO_CI.md`.

Límite: la App de Muse no tiene permiso Workflows y cualquier
push que incluya `.github/workflows/*.yml` devuelve 403. Por
eso **ningún workflow viajó en el snapshot de esta
reconciliación**: los cuatro de Main ya existen en Main (no se
rompen ni duplican) y el `ci.yml` de la rama sigue listo en
local, junto a copias locales de los cuatro de Main para el
árbol completo. La rama en GitHub **no** tiene workflows
todavía: su CI no corre. Para activarlo, Jefe puede subir
`.github/workflows/ci.yml` por la web de GitHub, o conceder el
permiso Workflows a la App; al fusionar la rama en Main habrá
que decidir si `ci.yml` entra junto a los workflows de Studio
(no se pisan: nombres distintos).

## Pendientes tras la reconciliación

- Fusión de la rama en Main: requiere autorización expresa.
- CI en GitHub: subida de `ci.yml` por web o permiso Workflows.
- Compilar/probar las apps Studio en el árbol reconciliado
  (workflows Debug) y conectar Studio con `zorc` (LSP/CLI).
- Auditoría externa (paquete en `docs/AUDITORIA.md`),
  publicación real y sandbox Windows/macOS, como ya constaba.

## Ampliación del 2026-12-26: workflows y diseño AMOLED

A petición de Jefe («termina los workflow para la compilación
del Zor Studio de Android APK y el de Windows. Con un diseño en
la interfaz blanco y negro AMOLED monocromático UI moderno
profesional»):

**Workflows completados (en local, bloqueados por el 403):**

- `debug-android.yml`: ya era un pipeline completo (Java 17,
  Gradle 8.9 con caché, Android SDK 35, pruebas Rust de
  validación, unit tests, lint, `assembleDebug`, validación de
  APK con aapt/zipalign/apksigner, diagnósticos y artefacto).
  Se le añadieron triggers de push a `main` y
  `feature/plan-desarrollo-zor` con filtro de rutas y el mismo
  filtro en PR.
- `debug-windows.yml`: triggers de push/PR con rutas además de
  manual, caché de Cargo, timeout de 30 minutos y checksum
  SHA-256 junto al ejecutable en el artefacto.
- `debug-linux.yml`: mismos triggers, caché y timeout, por
  coherencia.
- `upload-release.yml`: corregidas tres inconsistencias que
  hacían imposible publicar (nombre del workflow Android,
  nombre del artefacto y nombre del APK; ver
  `docs/ZOR_STUDIO_CI.md`).
- Sintaxis YAML de los cinco workflows validada en local. Como
  el push de `.github/workflows/*.yml` devuelve 403 sin permiso
  Workflows, quedan terminados en local y entregados a Jefe
  para subida por la web; **no se afirma que el CI corra**. Los
  workflows de Main no se rompieron: en Main siguen los
  originales hasta que Jefe suba los completados.

**Diseño AMOLED monocromático aplicado:**

- Android (Compose): `ZorTheme.kt` reescrito con fondo negro
  puro `#000000`, superficies `#0A0A0A`/`#161616`, bordes
  `#2E2E2E`, texto blanco, grises neutros y ningún acento de
  color; tipografía y formas Material 3 coherentes; paneles
  planos sin degradados; modo claro inverso blanco/negro.
  Resaltado de sintaxis en grises puros, error en blanco, y
  recursos `res/values/colors.xml`/`themes.xml` con ventana,
  barra de estado y navegación en negro AMOLED. Oscuro por
  defecto, como ya estaba.
- Windows y Linux (egui, `main.rs` idénticos): paneles y editor
  en negro puro, superficies y widgets en grises neutros,
  selección gris, texto blanco, botón Guardar blanco con texto
  negro y sin acentos azules/verdes. Linux comparte el mismo
  código, así que queda coherente sin trabajo extra.
- Corrección de compilación necesaria: el código de escritorio
  no compilaba contra eframe 0.29.1 (5 errores `Margin` entero
  vs `f32`); corregido en Windows y Linux. Con eso,
  `ZorStudio-Linux` compiló y sus 3 pruebas pasaron en este
  entorno. El binario Windows y el APK **no** se compilaron
  aquí: su prueba real será el CI cuando los workflows estén
  en GitHub.

## Fusión a Main (2026-12-26)

Jefe autorizó fusionar `feature/plan-desarrollo-zor` en Main y
subió por la web los cinco workflows completados
(`ci.yml`, `debug-android.yml`, `debug-linux.yml`,
`debug-windows.yml`, `upload-release.yml`), que quedaron en
Main con hashes idénticos a los archivos locales preparados.
La fusión se hizo vía PR #4, resolviendo los conflictos
README/Zor Studio con el contenido ya reconciliado de la
rama y conservando intactos los workflows de Main. La rama
no se borra.

## Corrección CI macOS/artefactos (2026-12-26, rama fix/ci-macos-artefactos)

Primera corrida real del CI sobre Main `11923ecc`: macOS falló
con E0432/E0433 porque `src/shield/platform/mod.rs` declaraba
`pub mod linux;` incondicional mientras `landlock`,
`seccompiler` y `libc` son dependencias solo-Linux; Ubuntu y
Windows se cancelaron por el fail-fast de la matriz; Windows,
Linux y Android compilaron bien pero la subida de artefactos
falló por cuota de almacenamiento, y en Android la carga del
APK se omitió al depender de `success()` tras fallar la carga
de diagnóstico.

Correcciones: módulo Linux condicionado con
`#[cfg(target_os = "linux")]` (referencias `linux::` ya estaban
protegidas; enlace de documentación ajustado), `fail-fast:
false` en la matriz de `ci.yml`, carga del APK desacoplada del
diagnóstico (ids `build_apk`/`validate_apk`, diagnóstico con
`continue-on-error`) y retenciones reducidas (diagnóstico
90→7 días, artefactos 30→14). Los cambios de workflow no
pueden subirse con la App de Muse (403 sin permiso
Workflows): quedan en local para subida por web. Verificación
local en Linux: fmt, clippy y 199 pruebas en verde; macOS y
Android solo se darán por corregidos con workflows reales en
runners. Borrar artefactos viejos y esperar la actualización
de cuota (6-12 h) queda en manos de Jefe.
