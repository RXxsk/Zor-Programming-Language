# Propuesta de préstamos y ámbitos para Zor (borrador v0.2)

**Estado:** propuesta técnica para revisión. No es sintaxis normativa ni una característica implementada.
**Compatibilidad:** no modifica las reglas del frontend v0.1 ni amplía el parser actual.

## 1. Objetivo

Extender el modelo limitado Copy/Move de v0.1 hacia préstamos verificables por el compilador. La meta es impedir referencias colgantes, uso después de mover, aliasing mutable conflictivo y accesos incompatibles durante la vida de un préstamo.

La implementación debe rechazar código no demostrado como seguro. No se utilizará `unsafe` como atajo para aceptar programas.

## 2. Sintaxis candidata (pendiente de aprobación)

Se propone estudiar estas formas:

```zor
definir mensaje = "Hola"
definir lectura = prestar mensaje
mostrar lectura
```

Para un préstamo exclusivo:

```zor
definir lectura_escritura = prestar mutable mensaje
```

Estas formas son ejemplos de diseño, no sintaxis confirmada. En particular, todavía debe decidirse cómo declarar un propietario mutable y qué instrucción permite modificar el valor a través de una referencia. No se debe habilitar la segunda forma en el parser hasta cerrar esas decisiones.

## 3. Reglas propuestas

### 3.1 Préstamos de lectura

- Se permiten varios préstamos de lectura simultáneos al mismo valor.
- Mientras exista al menos un préstamo de lectura activo, no se permite mover ni modificar el propietario.
- Leer mediante un préstamo de lectura no consume la referencia ni el propietario.
- Los préstamos solo pueden apuntar a valores con una ubicación estable durante toda la duración del préstamo.

### 3.2 Préstamo mutable

- Solo puede existir un préstamo mutable activo por ubicación.
- Un préstamo mutable excluye cualquier otro préstamo de lectura o mutable incompatible sobre la misma ubicación.
- Mientras esté activo, el propietario no puede leerse, modificarse ni moverse directamente.
- Al terminar el préstamo, el propietario recupera el acceso permitido por su estado de mutabilidad.
- La exclusividad se comprueba también entre alias que apunten a la misma ubicación, no solo comparando nombres.

### 3.3 Propiedad y movimientos

- No se puede mover un valor mientras exista un préstamo activo que lo referencie.
- Mover un propietario invalida cualquier uso posterior de su nombre.
- Una referencia no transfiere la propiedad del valor referenciado.
- Los tipos Copy mantienen su comportamiento únicamente cuando copiar no puede crear aliasing mutable ni duplicar recursos con propiedad.

### 3.4 Ámbitos y duración

- Los ámbitos serán léxicos y estarán delimitados por la indentación de cuatro espacios.
- La duración efectiva de un préstamo no puede superar la vida del propietario.
- Una referencia no puede salir del ámbito en el que su propietario sigue siendo válido.
- No se permitirá retornar, almacenar globalmente ni transferir a otra tarea una referencia cuya validez no pueda demostrarse.
- La duración se inferirá cuando sea posible; no se propone exigir anotaciones explícitas de lifetime en la primera versión.
- En uniones de flujo de control, el préstamo se considera activo si puede seguir activo en cualquiera de las rutas que llegan al punto de unión.

## 4. Casos que el compilador debe rechazar

1. Dos préstamos mutables simultáneos sobre la misma ubicación.
2. Un préstamo de lectura mientras exista un préstamo mutable activo.
3. Un préstamo mutable mientras exista un préstamo de lectura activo.
4. Mover el propietario mientras exista un préstamo activo.
5. Usar el propietario directamente durante un préstamo mutable.
6. Usar una referencia después de terminar su ámbito.
7. Retornar una referencia a una variable local que deja de existir.
8. Crear una referencia a un temporal que no tenga duración suficiente.
9. Usar una referencia cuyo propietario ya fue movido o invalidado.
10. Extender una referencia a través de una ruta de control donde su propietario ya no sea válido.

## 5. Diseño del análisis

No se debe resolver el préstamo mediante una lista global de nombres movidos. El análisis futuro necesita identificar ubicaciones y relaciones entre referencias.

Modelo intermedio propuesto:

- `PlaceId`: identidad de la ubicación de memoria, independiente del nombre.
- `BorrowId`: identidad única de cada préstamo.
- `BorrowKind`: lectura compartida o mutable exclusivo.
- `BorrowOrigin`: ubicación propietaria de la que nace el préstamo.
- `ScopeId`: ámbito léxico.
- `LoanRegion`: región donde el préstamo puede estar activo.
- `MoveState`: disponible, movido o parcialmente inicializado (cuando existan agregados).
- `AccessKind`: lectura, escritura, movimiento o préstamo.

El análisis deberá construir primero un grafo de flujo de control (CFG) para las construcciones que lo requieran. La comprobación de préstamos se realizará sobre estados de flujo de datos y uniones conservadoras. No se aceptará un análisis por texto o por nombre que ignore alias y ramas.

## 6. Plan de implementación incremental

### Fase A — especificación y pruebas de conformidad

- Resolver la sintaxis de préstamo compartido y mutable.
- Definir cómo se declara la mutabilidad del propietario.
- Definir asignación, retorno, parámetros y captura de referencias.
- Fijar la semántica de ámbitos y de uniones entre ramas.
- Mantener este documento como borrador hasta la aprobación.

### Fase B — representación interna

- Añadir nodos AST para referencias y préstamos, solo después de aprobar la sintaxis.
- Añadir identidades de ubicaciones y préstamos.
- Añadir ámbitos y diagnósticos específicos.
- Mantener compatibilidad de los programas válidos de v0.1.

### Fase C — préstamos compartidos

- Permitir varios préstamos de lectura.
- Rechazar movimiento y escritura mientras exista un préstamo activo.
- Añadir pruebas de ámbito, propietario movido y referencia colgante.

### Fase D — préstamos mutables

- Implementar exclusividad por ubicación, incluidos alias.
- Rechazar lectura, escritura, movimiento y préstamos incompatibles durante la exclusividad.
- Añadir pruebas de aliasing y re-préstamos.

### Fase E — flujo de control y lifetimes inferidos

- Introducir CFG para condiciones, bloques y retornos cuando esas construcciones estén especificadas.
- Comprobar préstamos en todas las rutas.
- Rechazar referencias que escapen del ámbito o excedan la vida del propietario.

No se debe implementar Fase D o E con reglas ficticias antes de que el parser y la semántica de bloques estén definidos.

## 7. Matriz mínima de pruebas

| Caso | Resultado esperado |
|---|---|
| Dos lecturas simultáneas | Aceptar |
| Lectura seguida de otra lectura | Aceptar |
| Escritura durante lectura compartida | Rechazar |
| Movimiento durante lectura compartida | Rechazar |
| Una referencia mutable exclusiva | Aceptar cuando el propietario sea mutable |
| Dos referencias mutables al mismo lugar | Rechazar |
| Lectura durante préstamo mutable | Rechazar |
| Movimiento durante préstamo mutable | Rechazar |
| Uso de referencia fuera del ámbito | Rechazar |
| Referencia a propietario ya movido | Rechazar |
| Referencia retornada a local | Rechazar |
| Préstamos a ubicaciones distintas | Aceptar si no existe alias |
| Alias que oculta la misma ubicación | Rechazar acceso conflictivo |
| Ramas donde el préstamo sigue vivo en una ruta | Mantenerlo activo en la unión |

Cada rechazo debe comprobar categoría del diagnóstico, mensaje estable y ubicación de fuente. Cada aceptación debe tener una prueba de regresión.

## 8. Decisiones abiertas antes de implementar

- Sintaxis final para préstamo compartido y mutable.
- Declaración de variables mutables y mutación mediante referencia.
- Re-préstamos y reanudación del préstamo padre.
- Préstamos de campos y elementos de colecciones.
- Referencias en parámetros, retornos y cierres.
- Reglas para valores dinámicos, colecciones y buffers que puedan realocarse.
- Interacción con tareas, hilos, canales y Zor Shield.

## 9. Criterio de aceptación

La seguridad de memoria solo se anunciará para las construcciones cubiertas por especificación, implementación y pruebas reproducibles. Un análisis exitoso de este futuro subconjunto no certificará automáticamente el lenguaje completo ni eliminará toda posibilidad de fugas de recursos o vulnerabilidades.

## 10. Estado actual del repositorio

El frontend v0.1 continúa limitado a declaraciones simples y salida. Su comprobador Copy/Move de texto no implementa préstamos. Este documento prepara el diseño de la siguiente etapa sin alterar el comportamiento actual.
