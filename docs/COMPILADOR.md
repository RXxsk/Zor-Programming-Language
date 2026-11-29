# Diseño del compilador Zor

## 1. Objetivo
Transformar archivos `.zor` en ejecutables nativos mediante generación de Rust y rustc, con verificaciones de seguridad obligatorias antes del codegen.

## 2. Pipeline
1. Lectura y conservación de ruta/contenido.
2. Lexer con posiciones.
3. Validación de indentación de cuatro espacios.
4. Parser y AST.
5. Análisis semántico y de tipos.
6. Comprobación de propiedad, movimientos, préstamos y duración de referencias.
7. Comprobación de capacidades por módulo y llamadas a APIs sensibles.
8. Generación de Rust seguro por defecto.
9. Compilación mediante rustc/Cargo con argumentos separados y controlados.
10. Empaquetado de manifiesto/metadatos de capacidades.
11. Diagnósticos y artefacto final.

El análisis estático no sustituye al sandbox del SO cuando se requiere contener código comprometido.

## 3. Módulos previstos

| Archivo | Responsabilidad |
|---|---|
| `src/lexer.rs` | Tokens y posiciones |
| `src/parser.rs` | Gramática y AST |
| `src/ast.rs` | Nodos |
| `src/semantic.rs` | Tipos, ámbitos y llamadas |
| `src/ownership.rs` | Propiedad y préstamos |
| `src/capabilities.rs` | Permisos |
| `src/codegen.rs` | Generación de Rust |
| `src/main.rs` | CLI |

## 4. AST y metadatos
Los nodos deben conservar ubicación de origen. El análisis debe asociar a cada módulo sus capacidades requeridas y a cada expresión su tipo, propietario y préstamos activos. Los metadatos no conceden permisos por sí solos.

## 5. Diagnósticos
Distinguir errores léxicos, indentación, sintaxis, semántica, memoria, permisos y backend. Incluir archivo, línea, columna y sugerencia cuando sea posible.

## 6. Seguridad al invocar herramientas
- Nunca concatenar entrada del usuario en comandos de shell.
- Invocar procesos con argumentos separados.
- Validar rutas y prevenir traversal.
- Capturar salida y código de retorno.
- No sobrescribir archivos sin política explícita.
- No ejecutar scripts de dependencias con privilegios elevados por defecto.
- Fijar y verificar versiones de herramientas.

## 7. Reglas del generador
- Emitir Rust seguro por defecto.
- No generar `unsafe` para código Zor ordinario.
- No insertar código fuente como texto sin validar y escapar.
- Usar APIs tipadas para runtime y capacidades.
- No degradar silenciosamente a modo inseguro si falla el análisis.

## 8. Pruebas
Lexer/parser, indentación, precedencia, AST, diagnósticos, movimientos/préstamos inválidos, permisos denegados, golden tests, ausencia de `unsafe` no autorizado, compilación de ejemplos y fuzzing.

## 9. Estado
Diseño pendiente de implementación y pruebas. Una fase solo se marcará implementada/probada con evidencia en código y tests.
