# Modelo de memoria segura de Zor

**Estado:** propuesta general pendiente de formalización e implementación completa. El frontend experimental v0.1 ya prueba una regla limitada de Copy/Move para enteros, decimales y texto; esto no equivale a implementar el modelo general descrito aquí.

## 1. Objetivo

Diseñar un modelo seguro por defecto inspirado en propiedad y préstamos, adaptado a la sintaxis y semántica de Zor. La meta es evitar use-after-free, double-free, dangling references, accesos fuera de límites y data races en código seguro.

La expresión **sin GC** significa que no se planea un recolector de basura trazador obligatorio. No significa memoria gratuita, ausencia de asignaciones ni imposibilidad de fugas de recursos.

## 2. Principios

1. Cada valor con recursos posee un propietario responsable.
2. Una transferencia de propiedad invalida el uso posterior por el propietario anterior, salvo que el tipo implemente una operación de copia segura.
3. Se permite cualquier número de préstamos de solo lectura o un préstamo mutable exclusivo, nunca ambos simultáneamente.
4. Las referencias no pueden sobrevivir al valor al que apuntan.
5. Las referencias no escapan de su ámbito válido.
6. Los datos compartidos entre hilos deben ser seguros para concurrencia y utilizar sincronización explícita.
7. El código seguro no puede fabricar referencias, alterar arbitrariamente direcciones ni omitir las comprobaciones.

## 3. Propiedad y préstamos

La sintaxis concreta todavía debe decidirse. Como ilustración conceptual, no normativa:

```zor
definir mensaje = "Hola"
definir referencia = prestar mensaje
mostrar referencia
```

El compilador debe comprobar el alcance del préstamo. La sintaxis definitiva debe distinguir préstamos de lectura y mutables sin ambigüedad y conservar la regla de indentación de cuatro espacios.

Para la siguiente etapa se mantiene una propuesta separada y no normativa: [Propuesta de préstamos y ámbitos v0.2](PROPUESTA_PRESTAMOS_V0_2.md). La sintaxis y sus reglas no se consideran aprobadas ni implementadas hasta completar su revisión y las pruebas de conformidad.

## 4. Mutabilidad

- Los valores son inmutables por defecto.
- La mutabilidad se declara explícitamente.
- Un préstamo mutable es exclusivo durante su duración.
- La mutación compartida entre tareas requiere primitivas seguras, por ejemplo un bloqueo o canal.
- No se permite data race en código seguro.

## 5. Colecciones y límites

Listas, mapas, cadenas y buffers deben validar índices y longitudes. Las APIs deben definir comportamiento ante overflow, tamaños excesivos y asignación fallida. No devolver referencias inválidas al redimensionar colecciones.

## 6. Recursos y fugas

La liberación determinista puede gestionarse mediante RAII/Drop del backend. Aun así, pueden existir fugas lógicas por ciclos de referencias, recursos olvidados o handles retenidos. Para reducirlas:
- preferir propiedad única;
- usar referencias débiles cuando existan grafos compartidos;
- cerrar recursos mediante ámbitos y tipos dedicados;
- definir límites de recursos y timeouts;
- revisar ciclos en estructuras de referencia compartida.

## 7. Concurrencia

El modelo seguro debe impedir que dos hilos accedan de forma conflictiva a la misma memoria. Transferir datos entre tareas requiere transferencia de propiedad, datos inmutables compartidos o tipos de sincronización aprobados. La semántica de `en paralelo` y `hilo` queda bloqueada hasta definir estas reglas.

## 8. Backend Rust

El backend Rust puede ayudar a hacer cumplir las reglas, pero no basta con generar Rust y asumir seguridad:
- el análisis semántico de Zor debe rechazar programas que violen propiedad y préstamos;
- el generador debe emitir Rust seguro por defecto;
- el runtime dinámico debe diseñarse para evitar aliasing mutable inseguro;
- los bloques `unsafe` deben estar prohibidos en código generado desde Zor ordinario;
- cualquier FFI o extensión nativa insegura debe estar detrás de una frontera explícita, revisada y documentada.

No introducir `unsafe` para eludir restricciones del compilador.

## 9. Compatibilidad con valores dinámicos

El tipo dinámico `ZorVal` requiere especial cuidado: clonar valores, compartir listas/mapas y referencias cíclicas puede complicar propiedad y concurrencia. Antes de implementar, decidir:
- qué tipos son Copy, Move o Clone;
- si las colecciones tienen propiedad única por defecto;
- cómo se expresa el préstamo;
- si existe estado compartido y qué tipos lo permiten;
- cómo se detectan o evitan ciclos;
- cómo se manejan fallos de asignación.

## 10. Pruebas obligatorias

- uso después de mover un valor;
- préstamo mutable duplicado;
- lectura durante préstamo mutable;
- referencia que escapa de su ámbito;
- índices fuera de rango;
- overflow aritmético;
- acceso concurrente conflictivo;
- caída durante liberación de recursos;
- ciclos y retención prolongada;
- pruebas diferenciales entre semántica Zor y código generado.

## 11. Criterio de aceptación

La memoria segura solo podrá anunciarse para el subconjunto y las operaciones cubiertas por reglas formales, implementación revisada y pruebas. No prometer ausencia absoluta de fugas de recursos ni de vulnerabilidades.
