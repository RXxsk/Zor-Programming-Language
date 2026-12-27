# Zor Studio para Android

La interfaz Android nueva utiliza **Jetpack Compose y Material 3**. El proyecto Gradle está en `compose/` y genera una aplicación Android estándar (no NativeActivity).

## Funciones disponibles

- Editor de texto Zor adaptable a pantallas pequeñas.
- Crear documento, abrir, guardar, revisar indentación y ayuda.
- Apertura y guardado mediante Storage Access Framework (selector del sistema).
- Acceso limitado a los documentos que el usuario selecciona; no solicita permisos generales de almacenamiento.
- Barra de estado con líneas, caracteres y estado de guardado.

El editor se conecta al motor Rust oficial de Zor mediante JNI. El análisis usa el frontend completo (lexer, parser, semántica, tipos, propiedad y capacidades), la ejecución usa el runtime intérprete oficial dentro del teléfono y el comando `zorc compilar` genera Rust seguro con el backend oficial. La generación de Rust no equivale todavía a producir un ejecutable nativo Android.

## Compilación local

Requisitos: JDK 17, Android SDK 35, NDK 26.3.11579264, Rust stable con los targets `aarch64-linux-android`, `armv7-linux-androideabi` y `x86_64-linux-android`, `cargo-ndk` y Gradle 8.9 o compatible con Android Gradle Plugin 8.7.3.

```bash
cd compose
cargo install cargo-ndk --locked\ngradle :app:assembleDebug
```

APK: `app/build/outputs/apk/debug/app-debug.apk`.

## Permisos y privacidad

La aplicación usa `ACTION_OPEN_DOCUMENT` y `ACTION_CREATE_DOCUMENT` mediante los contratos de Android. El usuario elige cada archivo; la aplicación no pide `READ_EXTERNAL_STORAGE`, `WRITE_EXTERNAL_STORAGE` ni acceso amplio a todos los archivos.


## Motor local y alcance actual

El motor Rust se encuentra en `../native-engine/` y se compila automáticamente como parte de `preBuild`. El APK incluye bibliotecas nativas para ARM64, ARMv7 y x86_64. No se necesita conexión de red para analizar ni ejecutar programas.

- `Analizar`: frontend oficial de `zorc`.
- `Ejecutar Zor`: runtime oficial en el dispositivo. Las capacidades de archivos, red y otros recursos permanecen denegadas por defecto.
- Terminal `zorc compilar`: genera el código Rust seguro intermedio; todavía no crea un binario ejecutable Android.
- La entrada interactiva `pedir` y la concesión mediada de capacidades Android todavía no están conectadas.

La integración debe probarse en dispositivos/emuladores reales además del CI. Un APK compilado no demuestra por sí solo la compatibilidad de todas las ABI ni el funcionamiento de cada dispositivo.
