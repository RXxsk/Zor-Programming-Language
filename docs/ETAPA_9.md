# Etapa 9 — Distribución

Estado: implementada en la rama `feature/plan-desarrollo-zor`
(`zorc` 0.11.0, especificación 3.0.0), probada en Linux. Es la
última etapa del plan. **No se publicó nada**: ni GitHub Releases,
ni crates.io, ni registro de paquetes, ni subidas a terceros. La
distribución queda como herramienta y proceso en la rama, lista
para que el autor decida publicar. Guía completa en
[DISTRIBUCION.md](DISTRIBUCION.md).

## Checklist del plan

- [ ] Builds reproducibles. (Parcial, sin marcar: compilación en
  release con `--locked`, sin incremental, `SOURCE_DATE_EPOCH` y
  rutas remapeadas, y empaquetado tar determinista probado byte a
  byte con las mismas entradas. No se demuestra reproducibilidad
  bit a bit del binario entre máquinas o toolchains distintas, así
  que no se marca.)
- [ ] Instaladores y paquetes por plataforma. (Parcial, sin
  marcar: paquete `.tar` por plataforma e instalación local
  verificada sin tocar el sistema, probados en Linux. Sin
  instaladores `.msi`/`.pkg`/`.deb`/`.rpm` y sin probar en
  Windows/macOS.)
- [x] Firma de artefactos y actualizaciones. Firma Ed25519 del
  manifiesto de release y los checksums SHA-256 del paquete
  (reutilizando las claves de la Etapa 6), verificación con fallo
  cerrado y manifiesto de actualización firmado que rechaza
  alteraciones, otra clave y degradaciones de versión. Proceso
  local, sin canal de publicación activo. Con esto también se
  cierra «Firmas de paquetes/actualizaciones y SBOM» de la
  Etapa 6.
- [x] Documentación y versionado. [DISTRIBUCION.md](DISTRIBUCION.md)
  (release, instalación, actualización, versionado y límites),
  README con instalación desde paquete local y `zorc` 0.11.0.

## Qué se implementó

`src/distribucion.rs` (sin dependencias nuevas, `unsafe`
prohibido) y `zorc distribuir` en la CLI:

- `empaquetar`: compila en release (o `--binario`), y genera
  `zor-<versión>-<plataforma>.tar` determinista con `bin/zorc`,
  LICENSE, README, CHANGELOG, SECURITY, ejemplos, gramática de
  editores, guía de distribución, SBOM CycloneDX,
  `MANIFIESTO.txt` (versión, especificación, plataforma, commit,
  fecha), `SHA256SUMS` y `FIRMA.txt` Ed25519 si se da `--clave`.
  No sobrescribe un paquete existente.
- `verificar`: estructura tar estricta (checksum de cabeceras,
  solo archivos/directorios, rutas seguras sin `..`, sin
  duplicados, límites), raíz única coherente con el manifiesto,
  checksums de todos los archivos y firma. Con
  `--clave-publica` la firma es obligatoria y debe ser de esa
  clave; sin ella, una firma válida prueba integridad, no origen,
  y la CLI lo avisa.
- `instalar`: verifica antes de extraer, destino nuevo sin
  sobrescribir, binario ejecutable, marcador de instalación; si
  algo falla retira lo creado. `desinstalar` exige el marcador.
  Nada toca el sistema ni el `PATH`.
- `manifiesto-actualizacion` / `verificar-actualizacion`:
  manifiesto firmado con versión, paquete, SHA-256 y plataforma;
  la verificación exige firma válida y versión estrictamente
  mayor que la instalada.

El lector tar es propio y acotado (512 MiB, 10 000 entradas);
la criptografía sigue siendo solo de bibliotecas revisadas
(Ed25519 de `ed25519-dalek`, SHA-256 de `sha2`).

## Versión resultante y criterio

`zorc` **0.11.0**, no 1.0.0. El plan queda recorrido entero, pero
un 1.0 honesto exige cerrar antes lo que sigue parcial: auditoría
externa sin realizar, sandbox del SO solo en Linux, instaladores
por plataforma sin probar, CI fuera de GitHub y la IDE gráfica de
Main sin reconciliar. La especificación sigue en 3.0.0.

## Pruebas

`tests/distribucion_etapa9.rs`: empaquetado determinista byte a
byte y verificación firmada, paquete alterado y sin firmar con
fallo cerrado (no instala nada), instalar en temporal y ejecutar
`hola_mundo.zor` con el `zorc` instalado, desinstalar con
marcador (y sin marcador no retira nada), actualización válida,
alterada, de otra clave, misma versión y degradada, y la CLI
`distribuir` extremo a extremo. Más unitarias de versiones y
rutas, y la regresión completa de las Etapas 1–8.

## Qué queda fuera de «completo» según el plan

Decisiones y trabajo que no son de esta etapa ni de esta rama:

- Auditoría externa (Etapa 7, paquete listo en AUDITORIA.md).
- CI en GitHub: el workflow sigue fuera por el permiso
  Workflows; subirlo por la web es del autor.
- Sandbox del SO en Windows/macOS (Etapa 5, parcial).
- IDE gráfica de Main sin reconciliar (Etapa 8) y fusión de la
  rama a Main: autorización del autor.
- Publicación real (releases, registro, canal de actualización):
  la herramienta está lista; publicar es decisión del autor.
- Builds reproducibles bit a bit e instaladores por plataforma:
  parciales documentados arriba.
