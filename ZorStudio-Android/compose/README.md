# Zor Studio para Android

La interfaz Android nueva utiliza **Jetpack Compose y Material 3**. El proyecto Gradle está en `compose/` y genera una aplicación Android estándar (no NativeActivity).

## Funciones disponibles

- Editor de texto Zor adaptable a pantallas pequeñas.
- Crear documento, abrir, guardar, revisar indentación y ayuda.
- Apertura y guardado mediante Storage Access Framework (selector del sistema).
- Acceso limitado a los documentos que el usuario selecciona; no solicita permisos generales de almacenamiento.
- Barra de estado con líneas, caracteres y estado de guardado.

La revisión de indentación comprueba reglas básicas de cuatro espacios y no sustituye al compilador. La ejecución y compilación real de Zor todavía no están implementadas.

## Compilación local

Requisitos: JDK 17, Android SDK 35 y Gradle 8.9 o compatible con Android Gradle Plugin 8.7.3.

```bash
cd compose
gradle :app:assembleDebug
```

APK: `app/build/outputs/apk/debug/app-debug.apk`.

## Permisos y privacidad

La aplicación usa `ACTION_OPEN_DOCUMENT` y `ACTION_CREATE_DOCUMENT` mediante los contratos de Android. El usuario elige cada archivo; la aplicación no pide `READ_EXTERNAL_STORAGE`, `WRITE_EXTERNAL_STORAGE` ni acceso amplio a todos los archivos.
