# Dependencias revisadas de zorc

Desde 0.9.0 `zorc` introduce dependencias externas revisadas para TLS,
criptografía, firmas y sandbox Linux, con autorización expresa del
autor (2026-12-26). Nada de TLS ni criptografía se implementa a mano.
El código propio de `zorc` sigue con `unsafe_code = "forbid"`; **las
dependencias sí contienen `unsafe` interno** (p. ej. `ring`,
`curve25519-dalek`, `libc`, `landlock`, `seccompiler`), como es normal
en estas bibliotecas. Esa es la superficie que se acepta a cambio de
no escribir criptografía casera.

## Directas (versión fijada en Cargo.lock)

| Dependencia | Versión | Licencia | Motivo | Features |
|---|---|---|---|---|
| rustls | 0.23.49 | Apache-2.0 OR ISC OR MIT | TLS de cliente con verificación (rustls/webpki) | sin defaults; `std`, `tls12`, `ring` |
| webpki-roots | 1.0.12 | CDLA-Permissive-2.0 | Raíces públicas de Mozilla | — |
| rustls-pki-types | 1.16.0 | MIT OR Apache-2.0 | Tipos de certificados/nombres para rustls | — |
| ed25519-dalek | 3.0.0 | BSD-3-Clause | Firmas Ed25519 de `zor.lock` | sin defaults |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | SHA-256 (resúmenes e integridad de paquetes) | sin defaults |
| hmac | 0.13.0 | MIT OR Apache-2.0 | HMAC-SHA-256 | sin defaults |
| chacha20poly1305 | 0.11.0 | Apache-2.0 OR MIT | Cifrado autenticado XChaCha20-Poly1305 | sin defaults, `alloc` |
| rand_core | 0.6.4 | MIT OR Apache-2.0 | Aleatorio seguro del SO (`getrandom`) | `getrandom` |
| zeroize | 1.9.2 | Apache-2.0 OR MIT | Borrado de semillas privadas en memoria | — |
| landlock | 0.4.8 | MIT OR Apache-2.0 | Sandbox de archivos Linux (solo Linux) | — |
| seccompiler | 0.4.0 | Apache-2.0 OR BSD-3-Clause | Filtro seccomp Linux (solo Linux) | — |
| libc | 0.2.192 | MIT OR Apache-2.0 | Solo constantes `SYS_*` para seccomp (solo Linux); zorc no llama a libc | — |
| rcgen | 0.13.2 | MIT OR Apache-2.0 | Solo desarrollo: certificados TLS locales de prueba | dev-dependency |

Todas las licencias son permisivas y compatibles con MIT. El árbol
completo son **74 paquetes** (directas y transitivas, todas las
plataformas y dev); cada uno con versión exacta, licencia y checksum
de `Cargo.lock` va en el SBOM CycloneDX de `zorc sbom` (inventario
generado en `src/dependencias.rs`, con prueba de coincidencia contra
`Cargo.lock`).

Limitación aceptada: el proveedor criptográfico de rustls es `ring`,
que no incluye algoritmos postcuánticos; rustls lo marca obsoleto por
eso. La verificación de certificados y host es completa; cambiar de
proveedor queda para cuando el ecosistema lo estabilice.

## Auditoría de advisories

- Fecha: 2026-12-26. `cargo-audit` no está instalado en el entorno;
  revisión manual equivalente contra la base OSV (que incluye
  RustSec) por API batch, paquete y versión exactos del `Cargo.lock`
  final: **74/74 paquetes consultados, 0 vulnerabilidades conocidas**.
- En la revisión previa del mismo día apareció `RUSTSEC-2026-0620` en
  `curve25519-dalek 4.1.4` (bug aritmético en backend AVX-512,
  corregido en 5.1.0); se resolvió subiendo a `ed25519-dalek 3.0.0`
  con `curve25519-dalek 5.1.1`, fuera del rango afectado. Por eso el
  resultado final es 0.
- Esto es revisión de advisories conocidos, no una auditoría externa
  de código, que sigue pendiente (Etapa 7).

## Actualizar

1. Cambiar `Cargo.toml`, regenerar `Cargo.lock` y revisar el diff.
2. Regenerar `src/dependencias.rs` desde `Cargo.lock` +
   `cargo metadata` (la prueba de SBOM falla si no coincide).
3. Repetir la revisión OSV/RustSec y anotar fecha y resultado aquí.
4. `cargo fmt --check`, clippy y pruebas completas antes de subir.
