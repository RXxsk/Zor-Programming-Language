# Zor Studio para Android

**La aplicación Android distribuida se construye desde `compose/` con Jetpack Compose y Material 3.** Es la interfaz principal para teléfonos y tabletas.

El motor local Rust se integra desde `native-engine/` y consume directamente la biblioteca oficial `zorc`. Consulta [compose/README.md](compose/README.md) para requisitos, ABI, compilación y permisos.

## Funciones conectadas al motor oficial

- Editor adaptable y gestión de archivos mediante Storage Access Framework.
- Análisis completo del lenguaje con el frontend oficial de Zor.
- Ejecución local en el dispositivo con el runtime intérprete oficial.
- Generación de Rust seguro mediante el backend oficial desde la terminal.
- Puente Kotlin/JNI; no requiere servidores ni conexión de red para analizar o ejecutar programas.

## Límites actuales

- La generación de Rust es un artefacto intermedio; todavía no genera un ejecutable Android independiente.
- La entrada interactiva `pedir` no está conectada a la consola de Android.
- Las capacidades de archivos, red, cámara y otros recursos del teléfono permanecen denegadas por defecto.
- La validación de CI no sustituye las pruebas en dispositivos físicos y emuladores.

## Código anterior conservado

El proyecto Cargo/NativeActivity anterior se conserva sin cambios. La aplicación distribuida sigue usando Compose; el motor nuevo se integra como biblioteca nativa y no reemplaza la interfaz.
