# Frontend Zor: subconjunto ejecutable v0.1

**Estado:** especificación de implementación limitada. No reemplaza la especificación general 3.0.0.

Este documento fija únicamente la primera porción que el parser puede aceptar sin inventar semánticas para las construcciones todavía pendientes.

## 1. Alcance

El frontend v0.1 acepta:
- declaraciones simples con `definir`;
- instrucciones de salida con `mostrar`;
- valores atómicos: enteros, decimales, cadenas de texto e identificadores;
- una instrucción por línea;
- líneas vacías.

No acepta todavía expresiones aritméticas, condiciones, bucles, tareas, funciones, bloques, comentarios, colecciones, mapas, manejo de errores ni concurrencia. El lexer puede reconocer algunos símbolos o palabras que el parser aún no admite.

## 2. Gramática del subconjunto

La siguiente gramática describe exclusivamente lo que acepta el parser v0.1:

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

## 3. Reglas confirmadas por la línea base

- Los archivos usan la extensión `.zor`.
- Los bloques del lenguaje completo se diseñan con cuatro espacios por nivel.
- No se usan llaves para delimitar bloques ni punto y coma al final de instrucciones.
- El ejemplo canónico de salida es `mostrar "Hola, mundo desde Zor"`.
- La forma `definir nombre = valor` se usa como forma inicial de declaración.

## 4. Literales e identificadores

La implementación inicial reconoce enteros decimales no negativos, números decimales con punto y al menos un dígito a cada lado, cadenas de una línea delimitadas por comillas dobles e identificadores Unicode alfabéticos con dígitos o guion bajo posteriores.

Escapes reconocidos por el lexer: `\\n`, `\\r`, `\\t`, `\"` y `\\\\`.

Los escapes desconocidos producen diagnóstico léxico. Los signos de comentario y cadenas multilínea quedan pendientes de una decisión formal.

## 5. Diagnósticos y recuperación

El frontend diferencia diagnósticos léxicos, de indentación y sintácticos. Cada diagnóstico incluye línea y columna. Ante un error sintáctico, el parser descarta el resto de esa línea y continúa con la siguiente para reportar más de un problema por ejecución.

## 6. Lo que todavía no se define

No se deben inferir reglas para:
- mutabilidad, tipos e inferencia;
- ámbitos y reglas de nombres;
- precedencia y asociatividad de operadores;
- comparaciones textuales y operadores compuestos;
- bloques y condiciones;
- funciones/tareas, parámetros y retornos;
- ownership, préstamos y duración de referencias;
- errores, excepciones y propagación;
- concurrencia y transferencia entre hilos;
- comentarios y cadenas multilínea.

Estas reglas deben acordarse y añadirse a la especificación y a pruebas de conformidad antes de ampliar el parser.

## 7. Estado de implementación

El parser v0.1 construye un AST para las declaraciones y salidas descritas arriba. No ejecuta programas, no valida nombres ni tipos y no genera código nativo. Un AST correcto no implica validez semántica ni seguridad del programa.
