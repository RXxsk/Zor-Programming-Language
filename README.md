# Zor

**Zor** es un lenguaje de programación de alto nivel con sintaxis en español latino. Su objetivo es ofrecer una forma clara, minimalista y estructurada de expresar programas, con una arquitectura orientada a compilación nativa y seguridad por defecto.

- **Nombre:** Zor
- **Extensión:** `.zor`
- **Versión de referencia del diseño:** 3.0.0
- **Autor del lenguaje:** A. Vambella Dev
- **Backend previsto:** Rust y LLVM, mediante generación de código Rust y herramientas del ecosistema Rust

> **Estado del proyecto:** existe un frontend experimental de `zorc` con lexer, validación de indentación, AST, parser, análisis semántico básico y un comprobador limitado de movimientos de texto para el subconjunto v0.1. No es un compilador completo ni implementa el sistema general de tipos, préstamos explícitos, runtime, Zor Shield o generación de ejecutables nativos. Los diseños documentados no equivalen a características implementadas, probadas o auditadas.

## Objetivos

1. Sintaxis legible en español latino.
2. Bloques delimitados por indentación exacta de cuatro espacios.
3. Tipado dinámico en el nivel del lenguaje, con representación interna explícita.
4. Programación imperativa, estructurada, procedimental y concurrente.
5. Herramientas integradas: compilador `zorc`, runtime y entorno visual Zor Studio.
6. Posibilidad de generar ejecutables nativos para plataformas soportadas.
7. Seguridad de memoria por reglas verificadas por el compilador.
8. Permisos explícitos y mínimo privilegio.
9. Aislamiento de módulos mediante procesos y controles del sistema operativo cuando se requiera una frontera fuerte.

## Documentación

- [Especificación del lenguaje](docs/ESPECIFICACION.md)
- [Subconjunto ejecutable del frontend v0.1](docs/FRONTEND_V0_1.md)
- [Arquitectura general](docs/ARQUITECTURA.md)
- [Diseño del compilador](docs/COMPILADOR.md)
- [Diseño del runtime](docs/RUNTIME.md)
- [Seguridad de Zor](docs/SEGURIDAD.md)
- [Modelo de memoria segura](docs/MODELO_MEMORIA.md)
- [Propuesta de préstamos y ámbitos v0.2 (borrador)](docs/PROPUESTA_PRESTAMOS_V0_2.md)
- [Zor Shield: aislamiento y capacidades](docs/ZOR_SHIELD.md)
- [Plan de desarrollo](docs/PLAN_DESARROLLO.md)
- [Ejemplo: Hola, mundo](ejemplos/hola_mundo.zor)

## Zor Studio

La primera versión del entorno gráfico está organizada por plataforma:

- [Zor Studio para Windows](ZorStudio-Windows/README.md)
- [Zor Studio para Android](ZorStudio-Android/README.md)
- [Zor Studio para Linux](ZorStudio-Linux/README.md)
- [Compilación, pruebas y Releases](docs/ZOR_STUDIO_CI.md)

La versión inicial incluye edición de archivos `.zor`, apertura/guardado por ruta local y revisión básica de indentación. Todavía no ejecuta programas Zor ni genera ejecutables nativos: esa integración depende de completar el compilador y runtime.

## Herramientas previstas

| Componente | Responsabilidad |
|---|---|
| `zorc` | Crear, compilar y ejecutar proyectos Zor |
| Lexer/parser | Reconocer tokens, indentación y construir el AST |
| Analizador semántico | Validar tipos, propiedad, préstamos y capacidades |
| Codegen | Traducir el AST a Rust seguro por defecto |
| Runtime | Proveer valores, operaciones y APIs con permisos |
| Zor Shield | Orquestar módulos aislados y broker de capacidades |
| `zor_studio` | Editor gráfico y consola integrados |

## Comandos previstos

```text
zorc nuevo mi_proyecto
zorc compilar mi_archivo.zor
zorc ejecutar mi_archivo.zor
zorc --version
```

Estos comandos describen la interfaz objetivo; su disponibilidad se confirmará cuando exista una implementación ejecutable.

## Principios de precisión

La documentación distingue entre:

- **Diseñado:** forma parte de la especificación o del diseño arquitectónico.
- **Implementado:** existe código fuente que realiza la función.
- **Probado:** hay pruebas reproducibles que verifican su comportamiento.
- **Auditado:** existe una revisión de seguridad con alcance y resultados documentados.

No se debe presentar una característica como implementada, probada o auditada sin evidencia en el repositorio.

## Requisitos de desarrollo previstos

- Rust 1.75 o superior como referencia inicial.
- Cargo y la cadena de herramientas nativa correspondiente al sistema operativo.
- Windows 10/11 de 64 bits, Linux y macOS como objetivos de plataforma, sujetos a validación.

Consulta el [plan de desarrollo](docs/PLAN_DESARROLLO.md) antes de asumir que una plataforma o característica ya está soportada.
