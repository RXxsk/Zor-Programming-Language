# Diseño del compilador Zor

## 1. Objetivo

Definir el pipeline que transforma un archivo `.zor` en un ejecutable nativo mediante generación de código Rust y la cadena de herramientas Rust.

## 2. Fases

1. **Lectura:** cargar el archivo y conservar su ruta y contenido.
2. **Análisis léxico:** producir tokens con posiciones de línea y columna.
3. **Análisis de indentación:** validar niveles de cuatro espacios y representar el inicio/fin de bloques.
4. **Análisis sintáctico:** construir nodos AST.
5. **Análisis semántico:** validar declaraciones, ámbitos, llamadas, retornos y operaciones.
6. **Generación:** traducir el AST a una unidad o proyecto Rust.
7. **Compilación:** invocar `rustc` o Cargo con argumentos controlados.
8. **Resultado:** informar errores o ubicar el ejecutable generado.

## 3. Módulos previstos

| Archivo | Responsabilidad |
|---|---|
| `src/lexer.rs` | Tokens y posiciones |
| `src/parser.rs` | Gramática y AST |
| `src/ast.rs` | Tipos de nodos |
| `src/semantic.rs` | Validación semántica |
| `src/codegen.rs` | Generación de Rust |
| `src/main.rs` | CLI y coordinación |

Los nombres son una propuesta de estructura. Deben armonizarse con los módulos existentes al iniciar la implementación.

## 4. AST

El AST debe representar, como mínimo, declaraciones, literales, expresiones, llamadas, bloques, condicionales, bucles, tareas, retornos y construcciones de concurrencia/error que se formalicen.

Cada nodo que derive de una ubicación fuente debería conservar línea y columna para diagnósticos útiles.

## 5. Errores

Los diagnósticos deben distinguir:

- Error léxico: carácter o token inválido.
- Error de indentación: nivel o mezcla de espacios/tabuladores no permitida.
- Error sintáctico: secuencia que no pertenece a la gramática.
- Error semántico: referencia, tipo o retorno inválido.
- Error de backend: fallo al generar o compilar Rust.

Los mensajes dirigidos al usuario deben ser claros y, cuando sea posible, indicar archivo, línea, columna y sugerencia.

## 6. Seguridad al invocar herramientas

- No concatenar entrada de usuario en comandos de shell.
- Preferir invocación de procesos con argumentos separados.
- Validar rutas de entrada y salida.
- Capturar stdout, stderr y código de salida.
- No sobrescribir archivos del usuario sin una política explícita.

## 7. Pruebas requeridas

- Tokens para cada palabra clave y operador.
- Indentación válida y casos inválidos.
- Precedencia y asociatividad de operadores.
- AST esperado para cada construcción.
- Diagnósticos con posiciones correctas.
- Golden tests del código Rust generado.
- Compilación y ejecución de ejemplos mínimos.

## 8. Estado

Este documento describe el diseño del pipeline. Cada fase pasará a estado **implementado** cuando exista código y a **probado** cuando haya pruebas reproducibles que la cubran.
