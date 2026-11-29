# Zor Studio: compilación, pruebas y publicaciones

**Estado:** infraestructura CI/CD inicial; pendiente de incorporar el código fuente de Zor Studio y validar ejecuciones reales.

## Objetivo

Distribuir una única versión de Zor Studio en tres artefactos:

- Windows x64: `Zor-Studio-Windows-x64.exe`
- Android ARM64: `Zor-Studio-Android-arm64-debug.apk`
- Linux x86_64: `Zor-Studio-Linux-x86_64.tar.gz`

## Workflows

| Workflow | Responsabilidad |
|---|---|
| `debug-windows.yml` | Pruebas Rust y compilación Windows x64; guarda artefacto temporal. |
| `debug-android.yml` | Pruebas Rust y generación APK Android ARM64; guarda artefacto temporal. |
| `debug-linux.yml` | Pruebas Rust y compilación Linux x86_64; guarda artefacto temporal. |
| `upload-release.yml` | Publicación manual de una sola Release con los tres artefactos aprobados. |

Los tres workflows Debug se ejecutan en push, pull request y manualmente. No publican Releases. Los artefactos Debug expiran en 30 días.

## Flujo de publicación

1. Integrar el código de Zor Studio en `main`.
2. Ejecutar los tres workflows Debug sobre el mismo commit de `main`.
3. Confirmar que los tres terminaron con resultado `success`.
4. En Actions, ejecutar manualmente **Zor Studio - Upload Release**.
5. Proporcionar versión semántica y los tres IDs de ejecución Debug.
6. El workflow comprueba nombre, rama, estado y SHA idéntico de los tres runs.
7. Descarga los tres artefactos y crea un único tag y una única GitHub Release con los tres archivos.

Se recomienda configurar el environment `zor-studio-release` con required reviewers para exigir aprobación humana antes de publicar.

## Estado de compilabilidad actual

El repositorio todavía no contiene `Cargo.toml`, el binario `zor-studio`, ni `AndroidManifest.xml`. Por tanto, los workflows están preparados como infraestructura, pero las compilaciones no podrán pasar hasta que se añada el proyecto fuente y su configuración Android. Los pasos de verificación fallan explícitamente en vez de generar artefactos falsos.

## Firma y claves

No se guardarán claves privadas, keystores, certificados ni contraseñas en Git. Tampoco se generará una clave nueva en cada compilación: las claves de firma de una aplicación deben ser persistentes para conservar su identidad y permitir actualizaciones.

- Android: keystore de publicación persistente, protegido mediante GitHub Actions Secrets (por ejemplo `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEY_ALIAS`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_PASSWORD`).
- Windows: certificado de firma de código emitido por una autoridad certificadora, protegido como secreto (PFX y contraseña). Un certificado autofirmado no proporciona confianza pública de Windows.
- Linux: firma verificable de los artefactos mediante una clave OpenPGP persistente o un mecanismo de firma de releases.

La generación y custodia de estas claves requiere una operación segura fuera del repositorio y la configuración explícita de los secretos. No se debe subir ningún material privado al control de versiones. Hasta completar esta configuración, los artefactos no deben presentarse como firmados.

## Plataforma y alcance inicial

La primera matriz produce Windows x64, Android ARM64 y Linux x86_64. ARM64 Linux, otras arquitecturas Android y paquetes nativos específicos de cada distribución Linux podrán añadirse después.
