# Arquitectura general de Zor

## 1. Visión

La arquitectura objetivo de Zor separa el lenguaje fuente, el frontend del compilador, el análisis de seguridad, la generación de código, el runtime y las herramientas.

```text
Archivo .zor + manifiesto
    -> Lexer / indentación
    -> Parser / AST
    -> Análisis semántico y de tipos
    -> Comprobación de propiedad y préstamos
    -> Análisis de capacidades
    -> Generador de Rust seguro
    -> rustc / LLVM
    -> Ejecutable + metadatos
    -> Runtime / Zor Shield / sandbox del SO
```

Este flujo es diseño, no implementación confirmada.

## 2. Componentes

### Frontend
- Lexer, analizador de indentación, parser y AST.
- Análisis semántico de nombres, tipos, ámbitos y retornos.
- Comprobador de propiedad, préstamos, duración de referencias y concurrencia.
- Análisis de capacidades y permisos requeridos por cada módulo.

### Generador
El backend previsto genera Rust y compila con rustc/LLVM. El generador debe emitir Rust seguro por defecto y no utilizar `unsafe` para eludir restricciones de Zor.

### Runtime
Proporciona valores dinámicos, operaciones y APIs acotadas. Las APIs sensibles reciben capacidades explícitas, no permisos globales implícitos.

### Zor Shield
Diseño de aislamiento. Los módulos con distintos niveles de confianza deben poder ejecutarse en procesos separados, con controles del SO, límites de recursos y comunicación IPC tipada. Separar funciones dentro de un proceso no es una frontera fuerte frente a código comprometido. Véase [ZOR_SHIELD.md](ZOR_SHIELD.md).

### CLI e IDE
`zorc` coordinará creación, compilación y ejecución. Zor Studio se prevé con Rust, eframe y egui.

## 3. Organización de código objetivo

```text
src/
    main.rs
    ast.rs
    lexer.rs
    parser.rs
    semantic.rs
    ownership.rs
    capabilities.rs
    codegen.rs
    runtime/
        mod.rs
        value.rs
        builtins.rs
        permissions.rs
    shield/
        mod.rs
        broker.rs
        ipc.rs
        platform/
            linux.rs
            windows.rs
            macos.rs
    studio.rs
tests/
    lexer/ parser/ semantic/ ownership/ capabilities/ shield/ codegen/ integration/
docs/
ejemplos/
```

Es una estructura propuesta y se ajustará al código real.

## 4. Decisiones arquitectónicas

| Área | Decisión objetivo |
|---|---|
| Implementación | Rust |
| Backend | Rust y LLVM mediante rustc |
| Memoria | Propiedad y préstamos definidos por Zor y verificados por el frontend |
| Recolección | Sin GC trazador obligatorio |
| Seguridad | Denegación por defecto y capacidades explícitas |
| Aislamiento fuerte | Procesos separados y controles nativos del SO |
| Comunicación | IPC tipado, validado y limitado |
| Runtime | Valores dinámicos mediante `ZorVal` |

Zero-GC no significa ausencia de asignaciones ni imposibilidad de fugas lógicas. Véase [MODELO_MEMORIA.md](MODELO_MEMORIA.md).

## 5. Plataformas

Windows, Linux y macOS son objetivos declarados, no soporte verificado. Los mecanismos de sandbox varían por plataforma; Zor Shield no debe afirmar aislamiento fuerte si el control correspondiente no está disponible.

## 6. Criterios de calidad
- Diagnósticos con ubicación de origen.
- Builds reproducibles.
- Pruebas unitarias e integración.
- Pruebas negativas de memoria, permisos y aislamiento.
- Fuzzing de parser, runtime y protocolos IPC.
- Documentación alineada con el comportamiento probado.
