# Zor Studio: estructura, compilación y publicaciones

**Estado:** primera implementación del IDE y workflows de validación añadidos en la rama de desarrollo. Las ejecuciones de CI aún deben confirmar que cada plataforma compila correctamente.

## Estructura de aplicaciones

- `ZorStudio-Windows/`: aplicación de escritorio Windows x64.
- `ZorStudio-Android/`: aplicación Android ARM64, con manifiesto y entrada nativa Android.
- `ZorStudio-Linux/`: aplicación de escritorio Linux x86_64.

Cada carpeta contiene su propio `Cargo.toml`, código fuente y README. Las tres interfaces comparten las funciones principales del editor, adaptadas a la plataforma.

## Funciones implementadas en esta primera versión

- Editor de texto monoespaciado para archivos `.zor`.
- Crear, abrir y guardar documentos mediante rutas locales.
- Explorador y panel de estado.
- Ejemplo inicial de sintaxis Zor.
- Comprobación básica de indentación: bloques de cuatro espacios y rechazo de tabuladores.
- Ayuda integrada.

**Límite funcional importante:** todavía no ejecuta ni compila programas Zor. La comprobación disponible solo valida reglas sencillas de indentación; no es un parser ni sustituye al compilador. La integración con el compilador se añadirá cuando exista su implementación ejecutable.

## Workflows Debug

| Workflow | Proyecto | Artefacto |
|---|---|---|
| `debug-windows.yml` | `ZorStudio-Windows` | `Zor-Studio-Windows-x64.exe` |
| `debug-android.yml` | `ZorStudio-Android` | `Zor-Studio-Android-arm64-debug.apk` |
| `debug-linux.yml` | `ZorStudio-Linux` | `Zor-Studio-Linux-x86_64.tar.gz` |

Cada workflow ejecuta las pruebas y construye su proyecto de forma independiente. Los artefactos Debug expiran en 30 días.

## Flujo de publicación

1. Integrar los cambios aprobados en `main`.
2. Ejecutar los tres workflows Debug sobre el mismo commit de `main`.
3. Confirmar que los tres terminaron con resultado `success`.
4. Ejecutar manualmente **Zor Studio - Upload Release** desde GitHub Actions.
5. Proporcionar la versión semántica y los tres IDs de ejecución.
6. El workflow comprueba que los runs sean los workflows esperados, hayan pasado en `main` y correspondan al mismo SHA.
7. Descarga los tres artefactos y crea una única GitHub Release con los tres archivos.

Se recomienda configurar el environment `zor-studio-release` con required reviewers. El workflow de publicación no se dispara automáticamente.

## Firma y claves

No se guardan claves privadas, keystores, certificados ni contraseñas en Git.

- Android: keystore persistente de publicación, protegido mediante GitHub Actions Secrets.
- Windows: certificado de firma de código de una autoridad certificadora, protegido como PFX y contraseña.
- Linux: firma verificable mediante una clave OpenPGP persistente o un mecanismo de firma de releases.

Las claves aún no se han generado ni configurado. Los artefactos iniciales no deben presentarse como firmados para producción. La firma se incorporará antes de una publicación estable.
