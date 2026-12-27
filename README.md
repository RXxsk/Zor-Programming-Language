# Zor

**Zor** es un lenguaje de programación de alto nivel con sintaxis en español latino. Su objetivo es ofrecer una forma clara, minimalista y estructurada de expresar programas, con una arquitectura orientada a compilación nativa y seguridad por defecto.

- **Nombre:** Zor
- **Extensión:** `.zor`
- **Versión de referencia del diseño:** 3.0.0
- **Autor del lenguaje:** A. Vambella Dev
- **Backend:** generación de código Rust seguro compilado con `rustc` (Etapa 4); LLVM queda como posibilidad futura

> **Estado del proyecto (rama `feature/plan-desarrollo-zor`):** Etapas 0 a 9 del [plan de desarrollo](docs/PLAN_DESARROLLO.md) implementadas y probadas en Linux, con parciales explícitos (`zorc` 0.11.0, especificación 3.0.0): especificación formal, frontend seguro, runtime intérprete, backend con CLI, Zor Shield, biblioteca/cadena de suministro y calidad/auditoría interna con fuzzing determinista, Zor Studio en la rama (editor de terminal, LSP y formateador, más la IDE gráfica de Main incorporada a la rama en la reconciliación del 2026-12-26; la fusión de la rama a Main sigue pendiente de autorización) y distribución local (paquete determinista firmado, instalación verificada y actualizaciones firmadas, sin publicar nada). Hay archivos delimitados por raíz declarada, HTTP/HTTPS con TLS verificado a destinos declarados, criptografía de alto nivel, canales de concurrencia acotados, paquetes locales con `zor.lock` firmable con Ed25519, importación de sus tareas con `usar` y SBOM con el árbol de dependencias revisadas ([docs/DEPENDENCIAS.md](docs/DEPENDENCIAS.md)). Zor Shield es separación de proceso con broker de capacidades e IPC validado (`zorc ejecutar --aislado`) y en Linux con Landlock aplica además sandbox del SO (Landlock + seccomp); en Windows/macOS no hay sandbox todavía, el ejecutable generado corre con los permisos del usuario y rechaza HTTPS y la criptografía de forma cerrada. La auditoría de la Etapa 7 es interna: la **auditoría externa sigue pendiente** y Zor no se recomienda para sistemas sensibles. Véanse [docs/ETAPA_7.md](docs/ETAPA_7.md), [docs/AUDITORIA.md](docs/AUDITORIA.md) y [SECURITY.md](SECURITY.md).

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
- [Arquitectura general](docs/ARQUITECTURA.md)
- [Diseño del compilador](docs/COMPILADOR.md)
- [Diseño del runtime](docs/RUNTIME.md)
- [Seguridad de Zor](docs/SEGURIDAD.md)
- [Modelo de memoria segura](docs/MODELO_MEMORIA.md)
- [Zor Shield: aislamiento y capacidades](docs/ZOR_SHIELD.md)
- [Plan de desarrollo](docs/PLAN_DESARROLLO.md)
- [Ejemplo: Hola, mundo](ejemplos/hola_mundo.zor)

## Zor Studio

La primera versión del entorno gráfico está organizada por plataforma:

- [Zor Studio para Windows](ZorStudio-Windows/README.md)
- [Zor Studio para Android](ZorStudio-Android/README.md)
- [Zor Studio para Linux](ZorStudio-Linux/README.md)
- [Compilación, pruebas y Releases](docs/ZOR_STUDIO_CI.md)

La versión inicial incluye edición de archivos `.zor`, apertura/guardado por ruta local y revisión básica de indentación. Las aplicaciones gráficas todavía no ejecutan ni compilan programas Zor por sí mismas: el compilador ya existe en esta rama (`zorc`), y la integración prevista es que Studio lo invoque o consuma `zorc studio --lsp` (diagnósticos, hover, completado, ir a definición y formateo), `zorc formatear` y el informe de permisos; véase [docs/RECONCILIACION.md](docs/RECONCILIACION.md). En la rama también hay editor de terminal con `zorc studio <archivo.zor>` (Etapa 8).

## Herramientas

| Componente | Responsabilidad |
|---|---|
| `zorc` | Crear, compilar y ejecutar proyectos Zor |
| Lexer/parser | Reconocer tokens, indentación y construir el AST |
| Analizador semántico | Validar tipos, propiedad, préstamos y capacidades |
| Codegen | Traducir el AST a Rust seguro por defecto |
| Runtime | Proveer valores, operaciones y APIs con permisos |
| Zor Shield | Proceso hijo separado, broker de capacidades e IPC validado (Etapa 5; sandbox Linux Landlock+seccomp desde 0.9.0) |
| Zor Studio | Editor de terminal, LSP, formateador y permisos/diagnósticos (Etapa 8) e IDE gráfica por plataforma incorporada desde Main (`ZorStudio-Android/`, `ZorStudio-Linux/`, `ZorStudio-Windows/`) |

## Comandos

```text
zorc nuevo mi_proyecto
zorc compilar mi_archivo.zor [-o salida] [--emitir-rust ruta]
zorc ejecutar mi_archivo.zor
zorc ejecutar --aislado mi_archivo.zor [--conceder capacidad]...
zorc paquetes bloquear|verificar|sbom [directorio]
zorc paquetes firmar [directorio] --clave ruta
zorc claves generar ruta-clave-privada
zorc sbom
zorc distribuir empaquetar|verificar|instalar|desinstalar …
zorc studio mi_archivo.zor | zorc studio --lsp
zorc formatear mi_archivo.zor [--verificar]
zorc --version
```

Implementados en las Etapas 4, 5 y 6 (véanse
[docs/ETAPA_4.md](docs/ETAPA_4.md), [docs/ETAPA_5.md](docs/ETAPA_5.md)
y [docs/ETAPA_6.md](docs/ETAPA_6.md)).
`compilar` genera Rust seguro y lo compila con `rustc`; `ejecutar`
interpreta con el runtime, y con `--aislado` corre en un proceso
hijo separado con broker y límites del supervisor (con sandbox
Landlock+seccomp en Linux si el kernel lo ofrece). Las capacidades
se declaran en `manifiesto.zor` y se
conceden solo con `--conceder <capacidad>`; declarar no concede.
`paquetes` gestiona dependencias locales con `zor.lock` (sin
registro remoto) y `sbom` emite el SBOM CycloneDX de `zorc`.
`distribuir` empaqueta una release local determinista y firmada,
la verifica y la instala sin tocar el sistema (Etapa 9, véase
[docs/DISTRIBUCION.md](docs/DISTRIBUCION.md)); nada se publica.

## Instalación desde un paquete local

```text
zorc distribuir verificar zor-0.11.0-linux-x86_64.tar --clave-publica <hex>
zorc distribuir instalar zor-0.11.0-linux-x86_64.tar ~/zor --clave-publica <hex>
~/zor/bin/zorc ejecutar ~/zor/ejemplos/hola_mundo.zor
zorc distribuir desinstalar ~/zor
```

Probado en Linux; Windows/macOS sin probar todavía. Sin
`--clave-publica`, una firma válida prueba integridad, no el
origen.

## Principios de precisión

La documentación distingue entre:

- **Diseñado:** forma parte de la especificación o del diseño arquitectónico.
- **Implementado:** existe código fuente que realiza la función.
- **Probado:** hay pruebas reproducibles que verifican su comportamiento.
- **Auditado:** existe una revisión de seguridad con alcance y resultados documentados.

No se debe presentar una característica como implementada, probada o auditada sin evidencia en el repositorio.

## Requisitos de desarrollo

- Rust 1.75 o superior como referencia inicial.
- Cargo y la cadena de herramientas nativa correspondiente al sistema operativo.
- Windows 10/11 de 64 bits, Linux y macOS como objetivos de plataforma, sujetos a validación.

Consulta el [plan de desarrollo](docs/PLAN_DESARROLLO.md) antes de asumir que una plataforma o característica ya está soportada.
