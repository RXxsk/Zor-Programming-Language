# Zor

**Zor** es un lenguaje de programación de alto nivel con sintaxis en español latino. Su objetivo es ofrecer una forma clara, minimalista y estructurada de expresar programas, con una arquitectura orientada a compilación nativa.

- **Nombre:** Zor
- **Extensión:** `.zor`
- **Versión de referencia del diseño:** 3.0.0
- **Autor del lenguaje:** A. Vambella Dev
- **Backend previsto:** Rust y LLVM, mediante generación de código Rust y herramientas del ecosistema Rust

> **Estado del proyecto:** este repositorio inicia su documentación fundacional. Las capacidades descritas aquí representan la especificación y arquitectura objetivo compartidas por el creador; no implican que el compilador, runtime o IDE ya estén implementados o validados.

## Objetivos

1. Sintaxis legible en español latino.
2. Bloques delimitados por indentación exacta de cuatro espacios.
3. Tipado dinámico en el nivel del lenguaje, con representación interna explícita.
4. Programación imperativa, estructurada, procedimental y concurrente.
5. Herramientas integradas: compilador `zorc`, runtime y entorno visual Zor Studio.
6. Posibilidad de generar ejecutables nativos para las plataformas soportadas por la cadena de herramientas.

## Documentación

- [Especificación del lenguaje](docs/ESPECIFICACION.md)
- [Arquitectura general](docs/ARQUITECTURA.md)
- [Diseño del compilador](docs/COMPILADOR.md)
- [Diseño del runtime](docs/RUNTIME.md)
- [Plan de desarrollo](docs/PLAN_DESARROLLO.md)
- [Ejemplo: Hola, mundo](ejemplos/hola_mundo.zor)

## Herramientas previstas

| Componente | Responsabilidad |
|---|---|
| `zorc` | Crear, compilar y ejecutar proyectos Zor |
| Lexer | Reconocer tokens e indentación |
| Parser | Construir el AST y validar la gramática |
| Codegen | Traducir el AST a código Rust |
| Runtime | Proveer valores y operaciones del lenguaje |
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

No se debe presentar una característica como implementada o probada sin evidencia en el repositorio.

## Requisitos de desarrollo previstos

- Rust 1.75 o superior como referencia inicial.
- Cargo y la cadena de herramientas nativa correspondiente al sistema operativo.
- Windows 10/11 de 64 bits, Linux y macOS como objetivos de plataforma, sujetos a validación.

Consulta el [plan de desarrollo](docs/PLAN_DESARROLLO.md) antes de asumir que una plataforma o característica ya está soportada.
