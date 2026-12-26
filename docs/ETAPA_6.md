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
colecciones junto a `longitud`/`rango`. La concurrencia sigue siendo
`en paralelo`/`hilo` con unión implícita; los **canales** con
transferencia de propiedad quedan sin implementar (punto parcial).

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
- Limitación honesta: las tareas de un paquete **todavía no son
  importables** desde el programa. El gestor declara, bloquea,
  verifica e inventaría; enlazar código de paquetes es trabajo
  futuro.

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
4. **Canales de concurrencia:** no implementados.
5. **Importación de tareas de paquetes:** no implementada.
6. Siguen pendientes de etapas anteriores: adaptadores sandbox del
   SO de Zor Shield (Etapa 5) y el CI en GitHub (permiso Workflows).

Versiones: `zorc` sube a 0.6.0; la especificación sigue en 3.0.0
(§11.3, §12.2 y §13 se amplían sin cambios incompatibles).
