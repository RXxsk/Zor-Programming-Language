# Distribución de Zor

Guía de release e instalación local (Etapa 9). **Nada de esto
publica nada**: no hay GitHub Releases, crates.io, registro de
paquetes ni canal de actualización activo. La herramienta y el
proceso quedan en la rama, listos para que el autor decida si,
cuándo y dónde publicar.

## Qué es un paquete de release

Un archivo `zor-<versión>-<plataforma>.tar` (tar ustar sin
compresión, sin dependencias nuevas) con una única raíz
`zor-<versión>-<plataforma>/`:

```text
bin/zorc                  (zorc.exe en Windows)
LICENSE  README.md  CHANGELOG.md  SECURITY.md
ejemplos/…                (todos los ejemplos .zor)
editores/zor.tmLanguage.json
docs/DISTRIBUCION.md  docs/ETAPA_9.md
sbom.cyclonedx.json       (SBOM CycloneDX de zorc y sus dependencias)
MANIFIESTO.txt            (nombre, versión, especificación,
                           plataforma, commit, fecha-epoch)
SHA256SUMS                (SHA-256 de cada archivo salvo
                           SHA256SUMS y FIRMA.txt)
FIRMA.txt                 (firma Ed25519 sobre MANIFIESTO.txt y
                           SHA256SUMS, si se firmó)
```

El empaquetado es determinista: entradas ordenadas, uid/gid 0, sin
nombres de usuario/grupo y fecha fijada con `--fecha-epoch` o la
variable `SOURCE_DATE_EPOCH` (por defecto 0). Mismos archivos de
entrada y misma fecha producen el mismo `.tar` byte a byte
(probado). La compilación en release usa `--locked`, sin
incremental, fecha fijada y rutas remapeadas; eso es
reproducibilidad del proceso y del empaquetado, **no** una promesa
de binarios bit a bit entre máquinas o toolchains distintas.

## Crear una release local

```sh
# 1. Clave de firma (una vez; la privada nunca entra al repo)
zorc claves generar ~/claves/zor-release.txt   # imprime la pública

# 2. Empaquetar (compila en release y firma)
zorc distribuir empaquetar \
  --fuente . --salida dist \
  --clave ~/claves/zor-release.txt \
  --commit <sha-del-commit> \
  --fecha-epoch <segundos-unix>

# 3. Verificar el paquete resultante
zorc distribuir verificar dist/zor-0.11.0-linux-x86_64.tar \
  --clave-publica <clave-pública-hex>
```

Sin `--clave` el paquete queda sin firmar y la CLI lo dice en voz
alta; sin `--binario` se compila con cargo en release (con
`--binario <ruta>` se empaqueta un `zorc` ya compilado). Empaquetar
no sobrescribe un paquete existente.

## Instalar desde un paquete local

Sin red y sin tocar el sistema: la instalación es un directorio
nuevo que eliges tú.

```sh
zorc distribuir instalar dist/zor-0.11.0-linux-x86_64.tar ~/zor \
  --clave-publica <clave-pública-hex>
~/zor/bin/zorc ejecutar ~/zor/ejemplos/hola_mundo.zor
```

La instalación verifica primero checksums y firma (fallo cerrado:
un paquete alterado no instala nada), no sobrescribe un destino
existente y deja un marcador `.zor-instalacion.txt`. Para retirar:

```sh
zorc distribuir desinstalar ~/zor
```

`desinstalar` exige el marcador; sin él no retira nada. Añadir
`~/zor/bin` al `PATH` es decisión y acción del usuario: zorc no
modifica el entorno ni el sistema. No hay instaladores `.msi`,
`.pkg` ni paquetes `.deb`/`.rpm`: solo este paquete tar y su
instalación local, probados en Linux. En Windows/macOS el formato
y la verificación son los mismos por construcción, pero **no están
probados** en esas plataformas.

## Actualizaciones firmadas (proceso local)

Sin servidor: un manifiesto de actualización firmado acompaña al
paquete y se comprueba antes de aceptar nada.

```sh
zorc distribuir manifiesto-actualizacion \
  dist/zor-0.11.0-linux-x86_64.tar \
  --clave ~/claves/zor-release.txt \
  --salida dist/actualizacion.txt

zorc distribuir verificar-actualizacion dist/actualizacion.txt \
  --clave-publica <clave-pública-hex>
```

La verificación exige firma Ed25519 válida (de la clave esperada
si se indica) y versión estrictamente mayor que la instalada:
un manifiesto alterado, de otra clave, de la misma versión o de
una versión menor (degradación) se rechaza. El manifiesto declara
el SHA-256 del paquete; tras aceptarlo, el paquete se verifica e
instala con los comandos anteriores. Descargar el paquete y el
manifiesto, y decidir el canal, es del autor: zorc no descarga
nada.

## Versionado

- `zorc` sigue versionado semántico propio (`0.11.0` en la Etapa
  9). No se salta a `1.0.0` mientras queden parciales que impidan
  un 1.0 honesto: auditoría externa sin realizar, sandbox del SO
  solo en Linux, instaladores por plataforma sin probar y la IDE
  gráfica de Main sin reconciliar.
- La especificación del lenguaje va por su cuenta (`3.0.0`) y solo
  sube con cambios del lenguaje documentados.
- Cada release se anota en `CHANGELOG.md` con su etapa, sus
  parciales y sus limitaciones; el manifiesto del paquete declara
  versión, especificación, plataforma, commit y fecha.

## Límites honestos

- Solo Linux está probado (empaquetar, verificar, instalar,
  ejecutar y desinstalar). Windows/macOS: sin probar.
- Sin publicación: ningún artefacto sale del repositorio por esta
  herramienta.
- Una firma válida sin `--clave-publica` prueba integridad
  interna, no el origen. El origen lo fija la clave pública
  esperada, que debe llegar por un canal de confianza.
- Nada de esto es una auditoría externa; sigue pendiente
  (docs/AUDITORIA.md).
