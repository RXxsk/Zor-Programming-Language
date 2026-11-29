# Arquitectura general de Zor

## 1. Visión

La arquitectura objetivo de Zor separa el lenguaje fuente, el frontend del compilador, la generación de código, el runtime y las herramientas de desarrollo.

```text
Archivo .zor
    |
    v
Lexer e indentación
    |
    v
Parser
    |
    v
AST
    |
    v
Validación semántica
    |
    v
Generador de Rust
    |
    v
rustc / LLVM
    |
    v
Ejecutable nativo
```

El diagrama representa el flujo previsto. Las fases todavía no verificadas deben considerarse diseño, no implementación confirmada.

## 2. Componentes

### 2.1 Frontend

- **Lexer:** reconoce palabras clave, identificadores, literales y operadores.
- **Analizador de indentación:** convierte niveles de cuatro espacios en límites estructurales.
- **Parser:** valida la secuencia de tokens y construye el árbol sintáctico abstracto (AST).
- **Validación semántica:** comprueba nombres, ámbitos, tipos, retornos y restricciones del lenguaje.

### 2.2 Generador de código

El backend previsto genera código Rust a partir del AST. La salida se compila mediante la cadena de herramientas Rust, que utiliza LLVM para generar código máquina en las plataformas compatibles.

La generación de Rust es una estrategia de implementación: Zor conserva su propia sintaxis, reglas y semántica. No es simplemente un alias o una capa de macros de Rust.

### 2.3 Runtime

El runtime proporciona la representación de valores dinámicos y las operaciones que no se resuelven directamente durante la generación. Su diseño incluye el tipo `ZorVal` y los tipos de datos documentados en [RUNTIME.md](RUNTIME.md).

### 2.4 CLI

El ejecutable `zorc` será el punto de entrada para crear proyectos, compilar archivos, ejecutar programas y consultar la versión.

### 2.5 Zor Studio

La aplicación gráfica prevista utiliza Rust con `eframe`/`egui`. Sus funciones objetivo son editor de archivos `.zor`, abrir/guardar, consola de salida y acceso a las operaciones de compilación.

## 3. Organización de código objetivo

La estructura propuesta para el código Rust es:

```text
Cargo.toml
src/
    main.rs
    ast.rs
    lexer.rs
    parser.rs
    semantic.rs
    codegen.rs
    runtime/
        mod.rs
        value.rs
        builtins.rs
    studio.rs
tests/
    lexer/
    parser/
    codegen/
    integration/
docs/
ejemplos/
```

Esta estructura es una propuesta de organización inicial y puede ajustarse al estado real del código cuando se incorpore.

## 4. Decisiones arquitectónicas

| Área | Decisión objetivo |
|---|---|
| Lenguaje de implementación | Rust |
| Compilación | Generación de Rust y compilación con rustc/Cargo |
| Backend de máquina | LLVM a través de rustc |
| Gestión de memoria | Propiedad y préstamos de Rust; sin GC trazador propio como objetivo |
| Sintaxis fuente | Español latino |
| Bloques | Indentación exacta de cuatro espacios |
| Runtime | Valores dinámicos mediante `ZorVal` |
| IDE | Rust, eframe y egui |

**Zero-GC:** en esta documentación significa que no se diseña un recolector de basura tradicional para el runtime. No significa ausencia de asignaciones, ni garantiza por sí solo que toda la semántica dinámica pueda resolverse sin estructuras de apoyo.

## 5. Plataformas

Windows 10/11 x86_64, Linux y macOS son objetivos declarados. ARM64 también se contempla como arquitectura objetivo. Cada combinación de sistema operativo y arquitectura requiere compilación y pruebas específicas; no se debe anunciar soporte verificado hasta disponer de CI o pruebas reproducibles.

## 6. Criterios de calidad

- Errores léxicos, sintácticos y semánticos con ubicación de origen.
- Salida de compilación reproducible.
- Separación entre frontend, runtime y herramientas.
- Pruebas unitarias por fase y pruebas de integración de extremo a extremo.
- Documentación alineada con el comportamiento observado.
