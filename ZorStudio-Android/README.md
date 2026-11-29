# Zor Studio para Android

Aplicación Android ARM64 basada en eframe y Android NativeActivity. Esta modalidad permite empaquetar el APK sin dependencias Java externas; el teclado virtual puede tener limitaciones frente a una integración GameActivity/IME completa. La primera versión ofrece edición de archivos `.zor` y guarda el documento en el almacenamiento privado de la aplicación.

## Requisitos de instalación

- Dispositivo Android ARM64 (arm64-v8a).
- Android 8.0 (API 26) o posterior.
- Para instalar manualmente, habilita temporalmente la instalación desde la fuente desde la que abriste el APK.

## Instalar el APK de CI

El artefacto de GitHub Actions se descarga como un archivo ZIP. Primero extrae el ZIP y después instala el archivo `Zor-Studio-Android-arm64-debug.apk` que contiene; no intentes instalar el ZIP directamente.

También puedes instalarlo por ADB:

```bash
adb install -r Zor-Studio-Android-arm64-debug.apk
```

El APK de CI es una compilación **Debug** firmada con una clave de depuración generada durante ese workflow. Si Android rechaza una actualización por conflicto de firma con una compilación anterior, desinstala la versión anterior y vuelve a instalar el APK. Esto elimina los datos privados de esa instalación.

## Compilar localmente

Requisitos: Android SDK/NDK, Rust stable con `aarch64-linux-android` y `cargo-apk`.

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --target aarch64-linux-android
```

Para una compilación **Release** destinada a distribución se necesita un keystore persistente y una firma de producción configurada de forma segura. No se incluye ninguna clave privada en el repositorio.

La ejecución y compilación de programas Zor se integrarán cuando exista el compilador funcional.
