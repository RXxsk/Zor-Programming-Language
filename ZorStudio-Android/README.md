# Zor Studio para Android

**La aplicación Android distribuida se construye desde `compose/` con Jetpack Compose y Material 3.** Es la interfaz principal para teléfonos y tabletas.

Consulta [compose/README.md](compose/README.md) para los requisitos, compilación y detalles de permisos.

## Diseño y permisos

- Editor adaptable a pantallas pequeñas, barra de acciones y estado.
- Crear, abrir, guardar y revisar indentación.
- Storage Access Framework para abrir/crear documentos con el selector de Android.
- No solicita permisos generales de almacenamiento ni acceso a todos los archivos.
- Solo trabaja con los documentos que selecciona el usuario.

## Código Rust conservado

El proyecto Cargo y el código NativeActivity existentes se conservan como implementación anterior y para mantener las pruebas de validación Rust. El workflow de distribución actual compila el APK Compose; no empaqueta la interfaz NativeActivity anterior.

La revisión de indentación es básica y no sustituye al compilador. Zor todavía no ejecuta ni compila programas reales.
