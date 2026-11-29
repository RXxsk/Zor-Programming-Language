# Zor Studio para Android

**La aplicación Android distribuida se construye desde \`compose/\` con Jetpack Compose y Material 3.**

## Funciones

- Editor adaptable, crear y abrir documentos.
- Storage Access Framework: acceso limitado a los archivos elegidos por el usuario.
- Analizador integrado del subconjunto Zor v0.1 con diagnósticos léxicos, de indentación, sintácticos, semánticos y de propiedad.
- Inferencia básica de tipos y comprobación Copy/Move limitada a enteros, decimales y texto.
- La ejecución Preview sigue siendo un simulador experimental independiente.

Consulta [compose/README.md](compose/README.md) para el alcance, requisitos, pruebas y compilación.

## Límites importantes

El analizador Android no es todavía el compilador nativo Rust \`zorc\`: no genera código nativo, no ejecuta programas y no implementa préstamos explícitos ni lifetimes. Solo acepta las construcciones definidas en el subconjunto documentado Zor v0.1.

## Permisos

La aplicación usa Storage Access Framework y solo trabaja con los documentos que selecciona el usuario. No solicita permisos generales de almacenamiento ni acceso a todos los archivos.

El proyecto Cargo/NativeActivity anterior se conserva sin cambios y no forma parte de la aplicación Compose distribuida.
