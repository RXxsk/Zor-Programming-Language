# Zor Studio para Android

Aplicación Android ARM64 basada en eframe y Android NativeActivity. Esta modalidad permite empaquetar el APK sin dependencias Java externas; el teclado virtual puede tener limitaciones frente a una integración GameActivity/IME completa. La primera versión ofrece edición de archivos `.zor` y guarda el documento en el almacenamiento privado de la aplicación.

## Compilar APK
Requisitos: Android SDK/NDK, Rust stable con `aarch64-linux-android` y `cargo-apk`.

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk
cargo apk build --release --target aarch64-linux-android
```

La firma de producción requiere un keystore persistente y configuración segura de secretos. No se incluye ninguna clave privada en el repositorio. La ejecución/compilación de programas Zor se integrará cuando exista el compilador funcional.
