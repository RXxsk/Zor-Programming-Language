# Frontend Zor: subconjunto ejecutable v0.1

**Estado:** especificación de implementación limitada. No reemplaza la especificación general 3.0.0.

Este documento fija únicamente la primera porción que el frontend acepta sin inventar semánticas para las construcciones todavía pendientes.

## 1. Alcance

El frontend v0.1 acepta:
- declaraciones simples con `definir`;
- instrucciones de salida con `mostrar`;
- valores atómicos: enteros, decimales, cadenas de texto e identificadores;
- una instrucción por línea;
- líneas vacías.

No acepta todavía expresiones aritméticas, condiciones, bucles, tareas, funciones, bloques, comentarios, colecciones, mapas, manejo de errores ni concurrencia. El lexer puede reconocer algunos símbolos o palabras que el parser aún no admite.

## 2. Gramática del subconjunto

```ebnf
programa       = { linea } ;
linea          = [ instruccion ] , salto ;
instruccion    = declaracion | salida ;
declaracion    = "definir" , identificador , "=" , valor ;
salida         = "mostrar" , valor ;
valor          = entero | decimal | cadena | identificador ;
salto          = NEWLINE ;
```

El fin de archivo puede terminar la última instrucción sin salto final.

## 3. Reglas semánticas y de propiedad del subconjunto

Estas reglas solo se aplican al ámbito global y lineal del subconjunto v0.1; no anticipan el diseño de ámbitos anidados:

1. Las declaraciones son inmutables.
2. Una declaración se hace visible después de analizar su valor inicial.
3. Un identificador solo puede referirse a una declaración anterior.
4. No se permite declarar dos veces el mismo nombre en este ámbito.
5. El tipo se infiere de su valor inicial: entero, decimal o texto. Una referencia hereda el tipo de la declaración referida.
6. No hay asignación posterior, anotaciones explícitas ni conversiones en v0.1.
7. Enteros y decimales son valores `Copy` en este subconjunto. Los valores de texto tienen un único propietario y se mueven al inicializar otra variable mediante un identificador. Después del movimiento, el nombre anterior queda inutilizable.
8. `mostrar` solo lee el valor durante la instrucción y no consume la propiedad.

Esta regla de movimiento es deliberadamente limitada: no implementa todavía referencias explícitas, préstamos mutables, ámbitos anidados, lifetimes, colecciones ni concurrencia. No debe interpretarse como la implementación completa del modelo de memoria de Zor.

## 4. Reglas confirmadas por la línea base

- Los archivos usan la extensión `.zor`.
- Los bloques del lenguaje completo se diseñan con cuatro espacios por nivel.
- No se usan llaves para delimitar bloques ni punto y coma al final de instrucciones.
- El ejemplo canónico de salida es `mostrar "Hola, mundo desde Zor"`.
- La forma `definir nombre = valor` se usa como forma inicial de declaración.

## 5. Literales e identificadores

La implementación inicial reconoce enteros decimales no negativos, números decimales con punto y al menos un dígito a cada lado, cadenas de una línea delimitadas por comillas dobles e identificadores Unicode alfabéticos con dígitos o guion bajo posteriores.

Escapes reconocidos por el lexer: `\\n`, `\\r`, `\\t`, `\"` y `\\\\`.

Los escapes desconocidos producen diagnóstico léxico. Los signos de comentario y cadenas multilínea quedan pendientes de una decisión formal.

## 6. Diagnósticos y recuperación

El frontend diferencia diagnósticos léxicos, de indentación, sintácticos, semánticos y de propiedad. Cada diagnóstico incluye línea y columna. Ante un error sintáctico, el parser descarta el resto de esa línea y continúa con la siguiente para reportar más de un problema por ejecución.

## 7. Lo que todavía no se define

No se deben inferir reglas para:
- mutabilidad y ámbitos anidados;
- tipos dinámicos completos, booleanos, listas, mapas y nulo;
- precedencia y asociatividad de operadores;
- comparaciones textuales y operadores compuestos;
- bloques y condiciones;
- funciones/tareas, parámetros y retornos;
- préstamos explícitos, referencias, lifetimes y reglas de aliasing;
- errores, excepciones y propagación;
- concurrencia y transferencia entre hilos;
- comentarios y cadenas multilínea.

Estas reglas deben acordarse y añadirse a la especificación y a pruebas de conformidad antes de ampliar el parser.

## 8. Estado de implementación

El parser v0.1 construye un AST para las declaraciones y salidas descritas arriba. El análisis semántico comprueba nombres duplicados, referencias previas e inferencia limitada de los tres tipos soportados. El comprobador de propiedad aplica la regla Copy/Move descrita arriba y detecta usos posteriores a mover texto. No ejecuta programas, no implementa préstamos explícitos ni permisos y no genera código nativo. Un análisis exitoso no implica seguridad ni validez para el lenguaje completo.
