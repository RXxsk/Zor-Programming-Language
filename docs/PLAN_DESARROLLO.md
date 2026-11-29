# Plan de desarrollo de Zor

Este plan convierte la arquitectura objetivo en etapas verificables. No presupone que una etapa esté completada.

## Etapa 0 — Base del repositorio

- [x] Crear documentación fundacional.
- [ ] Añadir licencia y política de contribución.
- [ ] Definir estructura Cargo y política de versiones.
- [ ] Configurar formato, lint y CI.

## Etapa 1 — Especificación formal

- [ ] Cerrar gramática léxica y sintáctica.
- [ ] Definir comentarios, cadenas, escapes e identificadores.
- [ ] Definir mutabilidad, ámbitos y reglas de tipos.
- [ ] Definir precedencia y asociatividad de operadores.
- [ ] Definir semántica de errores y concurrencia.
- [ ] Publicar ejemplos canónicos y pruebas de conformidad.

## Etapa 2 — Frontend mínimo

- [ ] Lexer con ubicaciones de origen.
- [ ] Validador de indentación de cuatro espacios.
- [ ] Parser y AST.
- [ ] Diagnósticos léxicos y sintácticos.
- [ ] Pruebas unitarias y golden tests.

## Etapa 3 — Runtime y semántica

- [ ] Implementar `ZorVal`.
- [ ] Implementar operaciones y conversiones.
- [ ] Implementar variables y ámbitos.
- [ ] Implementar tareas, parámetros y retornos.
- [ ] Implementar control de flujo.
- [ ] Definir y probar errores del runtime.

## Etapa 4 — Backend y CLI

- [ ] Generación de Rust.
- [ ] Integración segura con rustc/Cargo.
- [ ] `zorc nuevo`.
- [ ] `zorc compilar`.
- [ ] `zorc ejecutar`.
- [ ] `zorc --version`.
- [ ] Pruebas de compilación y ejecución de programas.

## Etapa 5 — Biblioteca estándar y concurrencia

- [ ] Archivos.
- [ ] HTTP GET/POST.
- [ ] Tiempo y temporizadores.
- [ ] Colecciones y funciones incorporadas.
- [ ] Modelo de concurrencia.
- [ ] Pruebas de portabilidad y fallos.

## Etapa 6 — Zor Studio

- [ ] Ventana principal con eframe/egui.
- [ ] Editor de archivos `.zor`.
- [ ] Abrir y guardar.
- [ ] Consola de salida y errores.
- [ ] Integración con `zorc`.
- [ ] Pruebas manuales y automatizadas donde sea viable.

## Etapa 7 — Distribución

- [ ] Builds reproducibles por plataforma.
- [ ] Instalador Windows.
- [ ] Paquetes Linux y macOS.
- [ ] Verificación de dependencias y runtime.
- [ ] Documentación de instalación.
- [ ] Versionado semántico y notas de publicación.

## Criterios para cerrar una etapa

Una tarea no se marca como terminada solo por existir un archivo o una estructura vacía. Debe tener implementación, pruebas apropiadas y documentación coherente. Para soporte multiplataforma, registrar las plataformas efectivamente probadas.
