# Etapa 8 — Zor Studio

Estado: implementada en la rama `feature/plan-desarrollo-zor`
(`zorc` 0.10.0, especificación 3.0.0), probada en Linux.

**Qué Studio hay en la rama y qué no.** En la rama vive el núcleo
de herramientas de Studio (`src/studio.rs`) y dos formas de usarlo:
un editor de terminal y un servidor LSP para editores externos.
**No** es la IDE gráfica: las aplicaciones Zor Studio de Android,
Linux y Windows que Jefe subió a Main (`e791b610`) no se
incorporaron, no se copiaron y esta etapa no las reconcilia. Esa
reconciliación sigue pendiente de su autorización, igual que la
fusión de la rama a Main.

## Checklist del plan

- [x] Editor, abrir/guardar, consola e integración CLI.
  `zorc studio <archivo.zor>` abre el editor de terminal: muestra
  el documento numerado, edita por líneas (`e`/`i`/`d`), guarda
  con `guardar` (avisa de cambios sin guardar al salir), ejecuta
  en la consola integrada con `ejecutar` (sin capacidades
  concedidas: declarar no es conceder) y se integra con la CLI
  (`zorc formatear`, `zorc studio --lsp`). Es scriptable por stdin,
  sin TTY. La interfaz gráfica queda en Main, sin reconciliar.
- [x] Mostrar permisos y diagnósticos de seguridad. El comando
  `permisos` del editor y `zorc::studio::informe_permisos` muestran
  aplicación, módulos, capacidades declaradas con su restricción
  `en`/`a`, proceso principal/aislado, qué capacidades exigen
  aislamiento (§12.2), límites declarados y las notas de denegación
  por defecto y «declarar no es conceder». Sin manifiesto se
  informa de que ninguna capacidad está declarada. Los
  diagnósticos del frontend se muestran estructurados (categoría,
  mensaje, línea y columna) con `diagnosticos` en el editor y como
  `publishDiagnostics` en LSP, usando la misma comprobación que
  `zorc ejecutar` y el manifiesto junto al archivo.
- [x] Pruebas. `tests/studio_etapa8.rs` (LSP extremo a extremo,
  robustez, formateador, editor, permisos, CLI) más unitarias en
  `src/studio.rs`, y regresión completa de Etapas 1–7.

## Servidor LSP (`zorc studio --lsp`)

JSON-RPC 2.0 por stdio con analizador JSON propio y acotado (sin
dependencias nuevas): mensajes de hasta 4 MiB, anidamiento JSON
hasta 64, hasta 256 documentos abiertos. JSON malformado responde
error -32700 y el servidor sigue vivo; cabecera inválida o
sobredimensionada lo termina sin pánico (fallo cerrado). Métodos:
`initialize`, `initialized`, `shutdown`, `exit`,
`textDocument/didOpen`/`didChange` (sincronización completa)/
`didClose` con `publishDiagnostics`, `textDocument/hover`
(catálogo de palabras clave e incorporadas §3/§13 y tareas del
documento), `textDocument/completion` (catálogo + tareas),
`textDocument/definition` (ir a la definición de una tarea) y
`textDocument/formatting`. Método desconocido: error -32601.
Posiciones convertidas entre caracteres Unicode (frontend) y
unidades UTF-16 (LSP). El manifiesto se lee, solo para
diagnósticos, junto al documento `file://`, con tope de 1 MiB.

## Formateador (`zorc formatear [--verificar]`)

Conservador e idempotente: indentación normalizada a múltiplos de
4 espacios según el nivel de cada línea (un tabulador cuenta un
nivel), sin espacios al final, como máximo una línea en blanco
seguida, sin blancos al principio ni al final y salto final. No
reescribe el contenido de ninguna línea: un programa válido
formateado sigue válido y con la misma semántica (probado sobre
los ejemplos), y una indentación inválida no se «arregla» en
silencio más allá del redondeo al múltiplo de 4. `--verificar`
sale con código 1 si el archivo no está formateado, para CI.

## Resaltado para editores

`editores/zor.tmLanguage.json`: gramática TextMate (comentarios,
cadenas con escapes, números, palabras clave simples y compuestas,
tipos, incorporadas y capacidades) para editores compatibles.

## Limitaciones honestas

- Sin interfaz gráfica en la rama; las apps de Main no están
  reconciliadas ni probadas contra este núcleo.
- El editor de terminal edita por líneas completas; no es un
  editor de pantalla completa y su consola no concede capacidades
  ni acepta entrada interactiva para `pedir` (error de entrada
  tipado).
- El LSP no implementa renombrado, referencias, símbolos del
  documento ni sincronización incremental.
- El formateador no reindenta bloques mal indentados ni alinea
  operadores: normaliza niveles existentes.
- Siguen pendientes: Etapa 9 (distribución), auditoría externa,
  CI en GitHub (permiso Workflows) y reconciliación/fusión con
  Main.
