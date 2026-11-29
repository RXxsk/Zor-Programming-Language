# Especificación del lenguaje Zor

**Versión de referencia:** 3.0.0  
**Autor:** A. Vambella Dev  
**Extensión de archivo:** `.zor`

Este documento consolida el diseño del lenguaje compartido por su creador. Es una especificación inicial viva: las decisiones que todavía no estén completamente definidas se marcarán como pendientes en vez de inventar semánticas.

## 1. Filosofía

Zor busca una sintaxis minimalista y legible en español latino. El lenguaje es imperativo, estructurado y procedimental, con construcciones previstas para concurrencia. La seguridad debe ser una propiedad predeterminada del lenguaje y sus herramientas, no una opción que el programador tenga que recordar activar.

## 2. Reglas léxicas y de formato

- Los bloques se delimitan mediante indentación.
- Cada nivel de indentación utiliza exactamente cuatro espacios.
- No se utilizan llaves `{}` para delimitar bloques.
- Las instrucciones no requieren punto y coma.
- La sintaxis del lenguaje no utiliza prefijos `$` para variables.
- La extensión convencional de los archivos fuente es `.zor`.

La política exacta sobre tabuladores, comentarios, cadenas multilínea, escapes, identificadores Unicode y saltos de línea deberá fijarse en la gramática formal.

## 3. Palabras clave y construcciones

| Construcción | Propósito |
|---|---|
| `definir` | Declarar una variable o valor |
| `mostrar` | Mostrar información |
| `pedir` | Solicitar entrada |
| `tarea` | Declarar una tarea o unidad invocable |
| `devolver` | Devolver un resultado |
| `si` | Condición |
| `si no si` | Rama condicional alternativa |
| `si no` | Rama alternativa final |
| `por cada` | Iteración sobre una colección |
| `mientras` | Bucle condicional |
| `intentar` | Inicio de manejo protegido de errores |
| `si falla` | Rama de error |
| `en paralelo` | Ejecución concurrente de un bloque |
| `hilo` | Construcción relacionada con hilos |

Operadores textuales documentados:

- `es`
- `no es`
- `mayor que`
- `menor que`
- `y`
- `o`

La precedencia, asociatividad, coerciones y equivalencias exactas de estos operadores deben formalizarse en la gramática y las pruebas.

## 4. Variables y tipos

El diseño contempla variables mutables e inmutables y los siguientes tipos de valor:

| Tipo | Descripción |
|---|---|
| Entero | Número entero |
| Decimal | Número con parte fraccionaria |
| Texto | Cadena de caracteres |
| Booleano | Valor lógico |
| Lista | Colección ordenada |
| Mapa | Colección de pares clave-valor |
| Nulo | Ausencia de valor |

La sintaxis exacta para indicar mutabilidad, anotaciones de tipo, inferencia y reglas de conversión debe permanecer consistente con los ejemplos canónicos del proyecto.

## 5. Funciones y tareas

La palabra clave `tarea` introduce una unidad invocable. `devolver` expresa el resultado de una tarea. La especificación final debe definir parámetros, argumentos, alcance, recursión, valores de retorno y propagación de errores.

## 6. Control de flujo

El diseño incluye condicionales (`si`, `si no si`, `si no`), iteración por colección (`por cada`) y bucles condicionales (`mientras`). Las condiciones usan operadores del lenguaje.

## 7. Errores

El diseño contempla bloques `intentar` y ramas `si falla`. Queda por formalizar la forma del valor de error, el alcance de captura, la propagación, el comportamiento ante errores no capturados y la interacción con concurrencia.

## 8. Concurrencia

Se contemplan las construcciones `en paralelo` y `hilo`. La semántica precisa —captura de variables, propiedad de datos, sincronización, cancelación, orden de ejecución y manejo de fallos— deberá definirse antes de considerar estable esta parte. El modelo seguro debe impedir data races y exigir transferencia de propiedad o sincronización explícita para estado compartido.

## 9. Requisitos de seguridad del lenguaje

Los siguientes son objetivos normativos para el subconjunto seguro de Zor; quedan pendientes de formalización e implementación:

- Propiedad y préstamos comprobados estáticamente para prevenir uso después de liberar, doble liberación, referencias colgantes y aliasing mutable inválido.
- Mutabilidad explícita y datos inmutables por defecto.
- Sin punteros crudos ni aritmética de punteros en código seguro.
- Comprobación de límites de colecciones y política definida para desbordamientos.
- Capacidades y permisos explícitos; denegación por defecto.
- Ningún acceso ambiental implícito a cámara, micrófono, archivos, procesos o red.
- Comunicación entre módulos mediante interfaces tipadas y autorizadas.
- Operaciones nativas/FFI inseguras detrás de fronteras explícitas y revisables.

La propuesta de sintaxis de permisos y módulos está en [Zor Shield](ZOR_SHIELD.md). No es todavía gramática oficial.

## 10. Biblioteca estándar prevista

Se han descrito las siguientes capacidades:

- Sistema de archivos.
- Solicitudes HTTP GET y POST.
- Temporizadores.
- `tiempo_actual`.
- `longitud`.
- `rango`.

Las APIs de sistema deberán requerir capacidades específicas, validar entradas, imponer límites y devolver errores tipados. Sus firmas, tipos de retorno, errores y garantías de portabilidad deberán especificarse en documentos de API y pruebas.

## 11. Ejemplo introductorio

```zor
mostrar "Hola, mundo desde Zor"
```

Este ejemplo ilustra la forma prevista de una instrucción de salida. Su ejecución real dependerá de que el intérprete/compilador correspondiente esté disponible.

## 12. Compatibilidad y evolución

La versión 3.0.0 se usa como línea base documental. Cualquier cambio incompatible deberá registrarse en el historial de cambios y reflejarse en gramática, ejemplos, documentación y pruebas.
