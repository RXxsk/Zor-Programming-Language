# Núcleo local de Zor Studio Android

Este crate es el adaptador Rust de la aplicación Android. Consume la biblioteca oficial `zorc` del repositorio mediante dependencia local: no replica el lexer, parser, análisis semántico, comprobación de propiedad ni runtime.

## API disponible

- `analizar`: frontend completo de Zor y diagnósticos oficiales.
- `compilar_a_rust`: backend oficial que genera Rust seguro. **No** invoca `rustc` ni produce todavía un ejecutable Android.
- `ejecutar`: runtime intérprete oficial, en el propio proceso y sin red. Las capacidades están denegadas por defecto.

La entrada interactiva `pedir` todavía devuelve un error controlado hasta conectarla con la consola Android. Tampoco se conceden automáticamente permisos de archivos, red, cámara u otros recursos del teléfono.

## Pruebas

```sh
cargo test --manifest-path ZorStudio-Android/native-engine/Cargo.toml
```

## Próxima capa

La capa JNI expone esta API a Kotlin. Gradle compila y empaqueta la biblioteca para ARM64, ARMv7 y x86_64 mediante `cargo-ndk`. La compilación a ejecutable nativo en el dispositivo es una fase separada: no debe confundirse la generación de Rust con la creación de un binario.
