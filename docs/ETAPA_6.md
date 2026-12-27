# Etapa 6 — Biblioteca y cadena de suministro

Estado: implementada en la rama `feature/plan-desarrollo-zor`
(`zorc` 0.6.0, especificación 3.0.0), probada en Linux. **No
auditada.** Tres puntos del plan quedan parciales y sin marcar a
propósito: TLS, criptografía de alto nivel y firmas.

## Decisión central: cero dependencias externas

El proyecto mantiene **cero dependencias externas** en esta etapa.
Sin una biblioteca revisada no hay TLS, criptografía de alto nivel
ni firmas reales, y está prohibido implementarlos a mano
presentándolos como seguros. Por tanto:

- `https://` se **rechaza de forma cerrada** con error tipado `red`
  que explica que no hay TLS en esta etapa.
- No hay API de criptografía en la biblioteca.
- No hay firmas de paquetes ni de actualizaciones. El SBOM sí se
  genera; un hash de integridad **no** se presenta como firma.

Introducir dependencias (p. ej. un cliente TLS revisado) exige
justificación y auditoría de su árbol completo; queda para una
etapa posterior con autorización expresa.

La única pieza criptográfica-adjacent es un SHA-256 propio usado
**solo para integridad local** de paquetes (detectar que el
contenido cambió respecto a `zor.lock`), probado con los vectores
oficiales FIPS 180-4 (vacío, `abc`, 56 bytes, 1 000 000 de `a`) y
etiquetado como integridad, no como criptografía de seguridad ni
firma: quien puede modificar el paquete puede regenerar el bloqueo.

## Biblioteca (especificación §13)

Nuevas incorporadas, documentadas en §13 con su capacidad:

| Pieza | Capacidad | Notas |
|---|---|---|
| `leer_archivo(Texto) -> Texto` | `archivos.leer en "<raíz>"` | Solo dentro de la raíz declarada y concedida |
| `escribir_archivo(Texto, Texto) -> Nulo` | `archivos.escribir en "<raíz>"` | No crea directorios |
| `http_obtener(Texto) -> Texto` | `red.conectar a "<destino>"` | Solo `http://`, timeout 5 s, límites, sin redirecciones |
| `esperar(Entero) -> Nulo` | `tiempo.consultar` | 0–60000 ms |
| `agregar(Lista, valor) -> Lista` | — | Devuelve lista nueva, no muta |
| `contiene(Lista/Texto, valor) -> Booleano` | — | Igualdad de valor o subcadena |

**Archivos delimitados.** La ruta del programa es relativa a la raíz
declarada (relativa al directorio del proyecto; en un ejecutable
generado, a su directorio de trabajo). Se deniega con error
`archivo`: rutas con `..`, rutas absolutas y destinos cuyo camino
real —resueltos enlaces simbólicos— salga de la raíz. Límite de
1 000 000 de bytes al leer y al escribir (error `limite`); lectura
solo de texto UTF-8. La misma delimitación aplican el runtime
(Etapa 3), el broker de Zor Shield (Etapa 5: el hijo pide por IPC y
nunca toca el sistema de archivos) y el ejecutable generado
(Etapa 4: política declarada ∩ concedida embebida al compilar).

**HTTP.** GET solo a destinos declarados (`a "host"` o
`a "host:puerto"`), timeout de conexión/lectura/escritura de 5 s,
cuerpo de hasta 1 000 000 de bytes, respuesta fragmentada
(`chunked`) soportada y redirecciones **rechazadas** (nunca se sigue
a un destino no declarado). Sin TLS: véase arriba. En modo aislado
la petición la hace el broker en el supervisor; el hijo nunca abre
sockets, y por eso `red.conectar` efectiva ya no bloquea la
ejecución aislada (aclaración en §12.2). Cámara, micrófono y
`proceso.crear` siguen fallando de forma cerrada.

**Tiempo, colecciones y concurrencia.** `esperar` completa el área
de tiempo junto a `tiempo_actual`; `agregar`/`contiene` completan
colecciones junto a `longitud`/`rango`. La concurrencia es
`en paralelo`/`hilo` con unión implícita y, desde el cierre de
parciales (0.8.0), **canales** acotados con transferencia de
propiedad (véase la sección de cierre al final).

## Gestor de paquetes local

- Declaración en `manifiesto.zor`, línea de nivel superior:
  `dependencia saludo en "paquetes/saludo" version "0.1.0"`.
  Solo paquetes locales por ruta relativa dentro del proyecto; sin
  registro remoto ni descargas en esta etapa.
- `zorc paquetes bloquear [directorio]` genera `zor.lock`
  determinista: entradas ordenadas por nombre con procedencia
  (ruta), versión y hash de contenido (recorrido recursivo ordenado,
  excluyendo `zor.lock`, `target/` y `.git/`; enlaces simbólicos
  dentro del paquete se rechazan).
- `zorc paquetes verificar [directorio]` regenera y compara:
  dependencia que falta, sobra, cambia de ruta/versión o de hash es
  error que nombra la dependencia.
- **Verificación al usar:** si el manifiesto declara dependencias,
  `ejecutar` (también `--aislado`) y `compilar` exigen un `zor.lock`
  íntegro junto al manifiesto; sin bloqueo o con hash distinto no se
  ejecuta ni se compila nada.
- Las tareas de un paquete son importables con `usar <paquete>`
  desde el cierre de parciales (0.8.0, véase el final).

## SBOM y auditoría de dependencias

- `zorc sbom` emite el SBOM CycloneDX 1.5 de `zorc`: componente
  `zorc` 0.6.0, licencia MIT, `"components": []` y nota explícita de
  cero dependencias externas.
- `zorc paquetes sbom [directorio]` emite el SBOM CycloneDX del
  proyecto con sus paquetes locales, versiones, hashes SHA-256 y
  procedencia (`zor:ruta`, `zor:procedencia=local`), desde el
  bloqueo verificado si existe.
- Inventario de dependencias de `zorc`: **ninguna** externa, ni de
  compilación ni de desarrollo (`[dependencies]` y
  `[dev-dependencies]` vacíos en `Cargo.toml`). Licencia del propio
  código: MIT. Verificación: `cargo tree` debe mostrar solo `zorc`;
  `zorc sbom` lo refleja y las pruebas lo comprueban.
- `Cargo.lock` se **versiona desde esta etapa** como parte de la
  auditoría (contiene solo el paquete `zorc`). Es distinto del
  `zor.lock` de paquetes Zor: el primero fija el árbol Rust de
  `zorc`; el segundo, los paquetes locales de un proyecto Zor.

## Pruebas

- Unitarias en `src/biblioteca.rs`: dentro/fuera de raíz, `../`,
  ruta absoluta, symlink que escapa, límite de tamaño; HTTP local
  en `127.0.0.1` permitido, destino no declarado denegado, `https`
  rechazado con mención a TLS, timeout y respuesta sobredimensionada.
  Ninguna prueba usa red externa.
- Unitarias en `src/paquetes.rs`: vectores SHA-256 oficiales,
  bloqueo determinista, verificación que pasa, contenido alterado
  que falla, `..`/absoluta rechazadas, SBOM con escapes.
- Integración en `tests/biblioteca_etapa6.rs`: paridad
  normal/aislado/compilado en archivos (incluido compilado sin
  concesión denegado), sin declarar vs declarado sin conceder,
  HTTP local por destino, `https` cerrado, colecciones y `esperar`,
  paquetes bloquear/verificar/alterado, dependencia sin bloqueo que
  no se ejecuta y SBOM de `zorc` y del proyecto.
- Regresión completa de Etapas 1–5: 9 ejemplos, 14 negativos y
  Zor Shield (la prueba de fallo cerrado usa ahora `proceso.crear`,
  porque `red.conectar` la media el broker desde esta etapa).

## Parciales explícitos (sin marcar en el plan)

1. **HTTP con TLS:** solo HTTP en claro; `https://` rechazado.
2. **Criptografía de alto nivel:** no implementada.
3. **Firmas:** no implementadas (SBOM sí).
4. ~~Canales de concurrencia~~ e ~~importación de tareas de
   paquetes~~: cerrados en 0.8.0 (sección siguiente).
5. Siguen pendientes de etapas anteriores: adaptadores sandbox del
   SO de Zor Shield (Etapa 5) y el CI en GitHub (permiso Workflows).

Versiones: `zorc` sube a 0.6.0; la especificación sigue en 3.0.0
(§11.3, §12.2 y §13 se amplían sin cambios incompatibles).

## Cierre de parciales sin dependencias (0.8.0)

Con autorización de completar Zor en la rama, se cerraron los dos
parciales de esta etapa que no exigen dependencias externas. La
especificación sigue en 3.0.0: §3, §4, §6.1, §10, §11.3 y §13 se
amplían sin cambios incompatibles, salvo que `usar` pasa a ser
palabra clave reservada.

**Canales.** `crear_canal(capacidad) -> Canal` (1–1024 mensajes),
`enviar(canal, valor)`, `recibir(canal)` y `cerrar_canal(canal)`,
sin capacidad asociada. Cola FIFO acotada y homogénea: el primer
envío fija el tipo de elemento y otro tipo es error `tipos`; el
valor enviado se **mueve** (el origen queda inutilizable y un
préstamo nunca cruza, error de propiedad en el frontend); el
manejador `Canal` es tipo copia y puede capturarse en varios `hilo`
sin alias mutable. `enviar` espera si está lleno (contrapresión) y
`recibir` si está vacío y abierto; cerrar es idempotente, despierta
a los bloqueados, drena lo que quede y convierte enviar/recibir en
error tipado `canal` capturable. Mensaje máximo aproximado de
1 000 000 de bytes (`limite`); ni canales ni el valor de error
pueden enviarse ni guardarse en colecciones. Paridad en runtime,
modo aislado (los canales viven dentro del hijo y no dan
capacidades al broker) y ejecutable generado. Sin selección entre
canales ni timeout: esperar un mensaje que nunca llega bloquea
hasta el límite del supervisor en modo aislado. El corpus de
fuzzing no incluye programas de canal ejecutables porque un mutante
con un `recibir` sin envío bloquearía la campaña; los canales se
prueban con casos deterministas.

**Importación de tareas.** `usar <paquete>` en el nivel superior
importa las tareas de `principal.zor` en la raíz del paquete local
declarado en el manifiesto, tras verificar el `zor.lock` íntegro
(hash distinto: no se ejecuta ni se compila nada). Un paquete solo
exporta tareas y otros `usar` transitivos declarados en su propio
manifiesto y bloqueados en su `zor.lock`; resolución determinista
con detección de ciclos, máximo 64 paquetes y 16 niveles. Las
tareas se llaman sin cualificar y una colisión de nombres es error
semántico. Se analizan contra el manifiesto principal y las
concesiones del usuario: un paquete nunca amplía privilegios. En
modo aislado la importación se resuelve antes de lanzar el hijo,
que recibe la fuente fusionada y nunca lee paquetes del disco.
Ejemplo completo en `ejemplos/proyecto_importacion/` y de canales
en `ejemplos/canales.zor`; pruebas en
`tests/canales_importacion.rs`.

Siguen parciales y sin marcar: TLS, criptografía de alto nivel,
firmas y el sandbox del sistema operativo (Etapa 5), que exigen
decisión sobre dependencias revisadas o trabajo por plataforma.

## Cierre con dependencias revisadas (0.9.0)

Autorizadas por el autor el 2026-12-26. Detalle de dependencias,
licencias y auditoría OSV/RustSec en
[DEPENDENCIAS.md](DEPENDENCIAS.md); especificación 3.0.0 (§11.3,
§12.2 y §13 ampliadas sin cambios incompatibles).

**TLS.** `http_obtener` acepta `https://` con rustls: verificación de
certificado y host contra raíces de Mozilla, SNI, y los mismos
destino declarado, timeout y límites que HTTP. Paridad runtime y
broker; el ejecutable generado rechaza `https://` de forma cerrada
(no enlaza la biblioteca TLS). Pruebas con servidor TLS local y raíz
inyectada solo en pruebas, rechazo de raíz pública ante autofirmado
y de host distinto (`tests/seguridad_cierre.rs`); ningún test usa
internet.

**Criptografía.** `resumen_sha256`, `autenticar_hmac`,
`verificar_hmac`, `cifrar`/`descifrar` (XChaCha20-Poly1305, nonce
aleatorio antepuesto), `generar_clave` y `aleatorio_seguro`, sin
capacidad y con errores tipados `cripto`/`limite`. Vectores SHA-256
FIPS y Ed25519 RFC 8032 en pruebas unitarias. Runtime y modo
aislado (dentro del trabajador, también bajo sandbox); el ejecutable
generado falla de forma cerrada.

**Firmas.** `zorc claves generar <ruta>` (0600, sin sobrescribir,
nunca imprime la privada) y `zorc paquetes firmar --clave <ruta>`
firman `zor.lock` con Ed25519; la verificación se integra en
`verificar`/`ejecutar`/`compilar`: firma inválida, no se ejecuta.
`clave_firma` en el manifiesto hace la firma obligatoria y de esa
clave; sin firma ni clave fijada se mantiene el comportamiento de
integridad de la Etapa 6. SBOM con el árbol completo de
dependencias (74 paquetes) y checksums.

**Sandbox Linux (Etapa 5).** Landlock + seccomp en el trabajador
antes de ejecutar código Zor, con contención probada (sin leer fuera,
sin escribir, sin sockets directos) y fallo cerrado si se exige
aislamiento fuerte y no se puede aplicar. Windows/macOS sin sandbox.

En el plan se marcan HTTP con TLS y criptografía; firmas queda
parcial (actualizaciones, Etapa 9) y adaptadores parcial
(Windows/macOS). `zorc` sube a 0.9.0.
