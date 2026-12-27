# Especificación del lenguaje Zor

**Versión de referencia:** 3.0.0
**Autor:** A. Vambella Dev
**Extensión de archivo:** `.zor`
**Estado:** especificación formal de la Etapa 1 del
[plan de desarrollo](PLAN_DESARROLLO.md). Este documento define el
lenguaje; no afirma que exista un compilador, un runtime o Zor Shield
implementados. Siguiendo los principios de precisión del proyecto:
**Diseñado** no es **Implementado**, **Probado** ni **Auditado**. Desde
la Etapa 2, la implementación `zorc` reconoce esta gramática con su
frontend seguro (lexer, parser, análisis semántico y de tipos,
propiedad/préstamos y capacidades), desde la Etapa 3 también la
ejecuta con su runtime intérprete como biblioteca, y desde la
Etapa 4 compila a ejecutables generando Rust seguro y ofrece la
CLI `nuevo` / `compilar` / `ejecutar` / `--version`, y desde la
Etapa 5 (`zorc` 0.5.0) `ejecutar --aislado` corre el programa en un
proceso hijo separado con broker de capacidades, IPC validado y
límites del supervisor (Zor Shield). Eso no es el aislamiento
fuerte del sistema operativo de la sección 12.2, que sigue sin
implementar: si se exige, la ejecución se rechaza de forma cerrada,
y un ejecutable generado corre con los permisos del usuario.

Las decisiones que la documentación fundacional dejaba abiertas se
resuelven aquí con valores por defecto coherentes con esa documentación
y se listan explícitamente en la sección 14. Son reversibles antes de
la Etapa 2 y quedan señaladas para revisión del autor del lenguaje.

## 1. Filosofía y alcance

Zor es un lenguaje imperativo, estructurado y procedimental, con
sintaxis minimalista y legible en español latino, bloques por
indentación y construcciones de concurrencia. La seguridad es una
propiedad predeterminada, no una opción:

- propiedad y préstamos comprobados, sin recolector de basura
  trazador obligatorio;
- inmutabilidad por defecto y mutabilidad explícita;
- capacidades explícitas con denegación por defecto;
- errores tipados y explícitos, sin excepciones invisibles;
- concurrencia sin data races por construcción.

Quedan **fuera** de esta versión de la especificación: clases y
herencia, macros, punteros y aritmética de punteros, FFI directa desde
código Zor ordinario, reflexión en tiempo de ejecución y anotaciones
de duración de referencias escritas por el programador (la duración se
infiere, sección 8). Ampliar este alcance exige revisar esta
especificación y registrar el cambio en el historial.

## 2. Reglas léxicas

### 2.1 Codificación y líneas

- Los archivos fuente son texto **UTF-8** válido. Un archivo que no sea
  UTF-8 válido es un error léxico.
- Los saltos de línea son `\n`; `\r\n` se normaliza a `\n` al leer.
- Cada instrucción ocupa una línea lógica. No hay punto y coma ni
  continuación de línea con `\`: una expresión no puede partirse entre
  líneas en esta versión.
- Las líneas en blanco se ignoran y no afectan a la indentación.

### 2.2 Indentación

- Cada nivel de bloque usa **exactamente cuatro espacios**.
- La indentación de una línea con contenido debe ser un múltiplo de
  cuatro espacios y diferir de la línea anterior en, como máximo, un
  nivel más; puede bajar cualquier número de niveles.
- Los **tabuladores están prohibidos** en la indentación y en cualquier
  posición fuera de una cadena: son un error de indentación.
- No se usan llaves `{}` para delimitar bloques. Las llaves solo
  aparecen en literales de mapa (sección 6.4).
- No se usa el prefijo `$` para variables.
- Los espacios al final de una línea no tienen significado; las
  herramientas de formato deben eliminarlos.

### 2.3 Comentarios

- Un comentario empieza con `#` y llega hasta el final de la línea.
- Puede ocupar una línea completa o seguir a una instrucción, separado
  por al menos un espacio.
- No hay comentarios de bloque en esta versión.
- Dentro de una cadena, `#` es un carácter literal.

```zor
# Esto es un comentario de línea completa
mostrar "Hola"  # Y esto, un comentario al final
```

### 2.4 Identificadores

- Un identificador empieza por una letra Unicode o `_` y continúa con
  letras Unicode, dígitos o `_`. Ejemplos válidos: `nombre`,
  `edad_maxima`, `año`, `_temporal`.
- Los identificadores distinguen mayúsculas y minúsculas: `nombre` y
  `Nombre` son distintos.
- La convención es `snake_case` para variables y tareas, y
  `PascalCase` para nombres de tipos y módulos. La convención no es un
  error, pero las herramientas pueden avisar.
- Las palabras clave de la sección 3 están reservadas y no pueden usarse
  como identificadores.

### 2.5 Literales

| Literal | Forma | Tipo |
|---|---|---|
| Entero | `42`, `-7`, `1_000_000` | `Entero` |
| Decimal | `3.14`, `-0.5`, `1.0e3` | `Decimal` |
| Texto | `"Hola, mundo"` | `Texto` |
| Booleano | `verdadero`, `falso` | `Booleano` |
| Nulo | `nulo` | `Nulo` |
| Lista | `[1, 2, 3]`, `[]` | `Lista` |
| Mapa | `{"nombre": "Ana"}`, `{}` | `Mapa` |

- En los enteros, `_` puede separar grupos de dígitos y se ignora;
  no puede abrir, cerrar ni duplicarse (`_1`, `1_`, `1__2` son errores
  léxicos).
- Un decimal exige dígitos a ambos lados del punto: `3.` y `.5` son
  errores léxicos. El exponente usa `e` o `E` con signo opcional.
- El signo `-` no forma parte del literal: es el operador unario
  (sección 5.3).

### 2.6 Cadenas y escapes

- Una cadena se escribe entre comillas dobles y **no puede contener un
  salto de línea literal**: las cadenas multilínea no existen en esta
  versión y son un error léxico.
- Escapes reconocidos: `\"`, `\\`, `\n`, `\t`, `\r`, `\0` y
  `\u{XXXXXX}` (de 1 a 6 dígitos hexadecimales, valor escalar Unicode
  válido). Cualquier otro escape es un error léxico.
- No hay interpolación de cadenas en esta versión. La concatenación se
  hace con `+` entre valores `Texto` (sección 5.2).
- Una cadena sin cerrar antes del fin de línea es un error léxico.

## 3. Palabras clave

Están reservadas las siguientes palabras y construcciones compuestas.
Las compuestas se reconocen como una sola unidad cuando aparecen juntas
separadas por un espacio:

| Construcción | Propósito |
|---|---|
| `definir` | Declarar una variable o valor |
| `mutable` | Declarar mutabilidad o préstamo mutable |
| `mostrar` | Mostrar información en la consola |
| `pedir` | Solicitar un dato al usuario (expresión) |
| `tarea` | Declarar una unidad invocable |
| `devolver` | Devolver un resultado desde una tarea |
| `si` / `si no si` / `si no` | Condicional |
| `por cada` … `en` | Iteración sobre una colección |
| `mientras` | Bucle condicional |
| `salir` | Salir del bucle más interno |
| `continuar` | Pasar a la siguiente iteración |
| `intentar` / `si falla` | Manejo protegido de errores |
| `en paralelo` / `hilo` | Ejecución concurrente |
| `prestar` | Crear un préstamo (sección 8) |
| `usar` | Importar las tareas de un paquete local (sección 11.3) |
| `clonar` | Copia profunda explícita (sección 8) |
| `verdadero` / `falso` / `nulo` | Literales |
| `es` / `no es` | Igualdad y desigualdad |
| `mayor que` / `menor que` | Comparación de orden |
| `mayor o igual que` / `menor o igual que` | Comparación de orden |
| `y` / `o` / `no` | Operadores lógicos |

`salir`, `continuar`, `mutable`, `prestar` y `clonar` se fijan en esta
especificación (la ilustración de `prestar` ya existía en
[MODELO_MEMORIA.md](MODELO_MEMORIA.md)); quedan señaladas para revisión
en la sección 14.

## 4. Gramática sintáctica

Notación EBNF: `::=` define, `|` alterna, `[ ]` es opcional, `{ }`
repite cero o más veces, `"…"` es literal. `BLOQUE` representa las
líneas indentadas un nivel más que la línea que lo introduce, según la
sección 2.2; el lexer produce los tokens implícitos de aumento y
disminución de indentación.

```ebnf
programa        ::= { linea }
linea           ::= instruccion | definicion_tarea | importacion
                  | linea_vacia | comentario
importacion     ::= "usar" IDENTIFICADOR   (* solo nivel superior *)

instruccion     ::= definicion | asignacion | mostrar | devolver
                  | condicional | bucle_mientras | bucle_por_cada
                  | salir | continuar | intentar | en_paralelo
                  | llamada_como_instruccion

definicion      ::= "definir" [ "mutable" ] IDENTIFICADOR
                    [ ":" tipo ] "=" expresion
asignacion      ::= IDENTIFICADOR "=" expresion
                  | expresion_indice "=" expresion
mostrar         ::= "mostrar" expresion
devolver        ::= "devolver" [ expresion ]

condicional     ::= "si" expresion BLOQUE
                    { "si no si" expresion BLOQUE }
                    [ "si no" BLOQUE ]
bucle_mientras  ::= "mientras" expresion BLOQUE
bucle_por_cada  ::= "por cada" IDENTIFICADOR "en" expresion BLOQUE
salir           ::= "salir"
continuar       ::= "continuar"

intentar        ::= "intentar" BLOQUE
                    "si falla" IDENTIFICADOR BLOQUE
en_paralelo     ::= "en paralelo" BLOQUE_HILOS
BLOQUE_HILOS    ::= { "hilo" BLOQUE }   (* al menos un hilo *)

definicion_tarea ::= "tarea" IDENTIFICADOR "(" [ parametros ] ")"
                     [ "->" tipo ] BLOQUE
parametros      ::= parametro { "," parametro }
parametro       ::= [ "prestar" [ "mutable" ] ] IDENTIFICADOR ":" tipo

llamada_como_instruccion ::= llamada

expresion       ::= expresion_o
expresion_o     ::= expresion_y { "o" expresion_y }
expresion_y     ::= expresion_comparacion { "y" expresion_comparacion }
expresion_comparacion
                ::= expresion_suma [ operador_comparacion expresion_suma ]
operador_comparacion
                ::= "es" | "no es" | "mayor que" | "menor que"
                  | "mayor o igual que" | "menor o igual que"
expresion_suma  ::= expresion_producto { ( "+" | "-" ) expresion_producto }
expresion_producto
                ::= expresion_unaria { ( "*" | "/" | "%" ) expresion_unaria }
expresion_unaria ::= [ "-" | "no" ] expresion_unaria | expresion_postfija
expresion_postfija
                ::= expresion_primaria { indice | llamada_argumentos | campo }
indice          ::= "[" expresion "]"
campo           ::= "." IDENTIFICADOR   (* solo error.categoria/mensaje, §9.1 *)
llamada_argumentos ::= "(" [ argumentos ] ")"
argumentos      ::= expresion { "," expresion }
llamada         ::= IDENTIFICADOR "(" [ argumentos ] ")"

expresion_primaria
                ::= literal | IDENTIFICADOR | "(" expresion ")"
                  | "pedir" expresion
                  | "prestar" [ "mutable" ] IDENTIFICADOR
                  | "clonar" expresion_primaria
                  | lista_literal | mapa_literal
lista_literal   ::= "[" [ expresion { "," expresion } ] "]"
mapa_literal    ::= "{" [ par_mapa { "," par_mapa } ] "}"
par_mapa        ::= ( CADENA | ENTERO ) ":" expresion

tipo            ::= "Entero" | "Decimal" | "Texto" | "Booleano"
                  | "Lista" | "Mapa" | "Nulo" | "Canal"
literal         ::= ENTERO | DECIMAL | CADENA
                  | "verdadero" | "falso" | "nulo"
expresion_indice ::= expresion_primaria indice { indice }
```

Reglas que la EBNF no expresa y también son normativas:

- Una definición de tarea solo puede aparecer en el nivel superior del
  archivo, no dentro de un bloque.
- `devolver` solo puede aparecer dentro de una tarea.
- `salir` y `continuar` solo pueden aparecer dentro de un bucle.
- Dentro de `en paralelo` solo pueden aparecer bloques `hilo`.
- `si falla` debe seguir inmediatamente al bloque de su `intentar`, con
  la misma indentación que `intentar`.
- La asignación no es una expresión: `a = b = 1` es un error de
  sintaxis, y no puede usarse dentro de una condición.
- No hay coma final en listas, mapas, parámetros ni argumentos.
- `usar <paquete>` solo puede aparecer en el nivel superior y se
  resuelve contra el proyecto (sección 11.3) antes del análisis
  completo; sin proyecto es un error semántico.

## 5. Operadores: precedencia y asociatividad

### 5.1 Tabla de precedencia

De mayor a menor precedencia:

| Nivel | Operadores | Asociatividad | Operandos |
|---|---|---|---|
| 1 | `[...]` índice, `(...)` llamada | izquierda | colección / tarea |
| 2 | `-` unario, `no` | derecha | numérico / `Booleano` |
| 3 | `*`, `/`, `%` | izquierda | numéricos |
| 4 | `+`, `-` | izquierda | numéricos; `+` también `Texto` |
| 5 | `es`, `no es`, `mayor que`, `menor que`, `mayor o igual que`, `menor o igual que` | **no asociativos** | ver 5.2 |
| 6 | `y` | izquierda | `Booleano` |
| 7 | `o` | izquierda | `Booleano` |

- Las comparaciones no se encadenan: `a menor que b menor que c` es un
  error de sintaxis; debe escribirse
  `a menor que b y b menor que c`.
- `y` y `o` evalúan en cortocircuito: el operando derecho solo se
  evalúa si el izquierdo no decide el resultado.
- Los paréntesis agrupan y tienen la precedencia más alta.

### 5.2 Semántica de operadores

- `+`, `-`, `*`, `/`, `%` entre dos `Entero` dan `Entero`; si alguno
  es `Decimal`, el otro se convierte a `Decimal` y el resultado es
  `Decimal`. Es la única conversión numérica implícita del lenguaje.
- La división de enteros trunca hacia cero; el resto `%` tiene el signo
  del dividendo. Dividir o sacar resto entre cero es un error tipado
  capturable (sección 9), nunca un valor silencioso.
- `+` entre dos `Texto` concatena. No hay conversión implícita de otros
  tipos a `Texto`: `"edad: " + 30` es un error de tipos.
- `es` y `no es` comparan por valor y exigen operandos del mismo tipo,
  salvo la pareja `Entero`/`Decimal`, que se compara tras la conversión
  de arriba. Comparar tipos distintos con `es` es un error de tipos,
  no `falso`. `nulo es nulo` es `verdadero`.
- `mayor que` y familia solo aceptan numéricos o dos `Texto`
  (orden lexicográfico por puntos de código Unicode).
- `y`, `o` y `no` solo aceptan `Booleano`. No hay «valores verdaderos»
  implícitos: `si 1` es un error de tipos.

### 5.3 Desbordamiento y límites numéricos

- `Entero` es un entero con signo de 64 bits. Toda operación cuyo
  resultado salga de ese rango es un error tipado capturable de
  desbordamiento; nunca hay envoltura silenciosa (*wrap*).
- `Decimal` es IEEE 754 de 64 bits. Las operaciones siguen IEEE 754,
  incluidos infinitos y `NaN` como resultados de operaciones con
  decimales; cualquier comparación de orden con `NaN` es `falso`, y
  `NaN es NaN` es `falso`. La división decimal entre cero sigue IEEE
  754 y no es error.

## 6. Tipos

### 6.1 Tipos de valor

| Tipo | Descripción | Categoría |
|---|---|---|
| `Entero` | Entero con signo de 64 bits | Copia |
| `Decimal` | IEEE 754 de 64 bits | Copia |
| `Booleano` | `verdadero` o `falso` | Copia |
| `Nulo` | Ausencia de valor; único valor `nulo` | Copia |
| `Texto` | Cadena UTF-8 inmutable en su contenido | Movimiento |
| `Lista` | Colección ordenada y homogénea de valores | Movimiento |
| `Mapa` | Colección de pares clave-valor | Movimiento |
| `Canal` | Canal de concurrencia acotado (sección 10) | Copia (manejador) |

La categoría (copia o movimiento) se define en la sección 8. La
representación interna prevista es `ZorVal`
([RUNTIME.md](RUNTIME.md)); esta especificación define la semántica,
no la representación.

### 6.2 Tipado

- Zor es de **tipado dinámico en la superficie** con comprobación
  estática oportunista: una anotación `: Tipo` es un contrato. Si el
  compilador puede demostrar que un valor viola su anotación, es un
  error de tipos en compilación; si no puede demostrarlo ni refutarlo,
  la comprobación se hace en ejecución y violarla es un error tipado
  capturable.
- Sin anotación, el tipo de una variable es el del valor inicial y
  puede cambiar al reasignar si la variable es mutable. Con anotación,
  toda reasignación debe respetar el tipo anotado.
- No hay conversiones implícitas salvo `Entero` → `Decimal` en
  operaciones mixtas (5.2). Las conversiones explícitas pertenecen a la
  biblioteca estándar (Etapa 6).
- Los parámetros de tarea siempre llevan anotación de tipo. El tipo de
  retorno se declara con `-> Tipo`; sin declaración, la tarea devuelve
  `Nulo` y `devolver` con valor es un error de tipos.

### 6.3 Listas

- Una lista es homogénea: todos sus elementos comparten tipo. Una lista
  literal con tipos mezclados es un error de tipos. La lista vacía
  adopta el tipo de su contexto (anotación o primer uso que lo fije);
  sin contexto, es error de tipos.
- El índice empieza en 0. Acceder o asignar fuera de rango es un error
  tipado capturable; nunca se devuelve un valor inventado.
- `longitud(lista)` devuelve un `Entero`. Añadir y quitar elementos
  pertenece a la biblioteca estándar (Etapa 6); la asignación por
  índice sobre una lista mutable sí forma parte del lenguaje.

### 6.4 Mapas

- Las claves son `Texto` o `Entero`, homogéneas dentro de un mapa; los
  valores comparten tipo, con las mismas reglas que las listas.
- Acceder a una clave ausente es un error tipado capturable. Asignar a
  una clave nueva la crea; asignar a una existente la reemplaza.
- El orden de iteración de un mapa es el de inserción de sus claves.

## 7. Variables, mutabilidad y ámbitos

- `definir nombre = expresión` declara un valor **inmutable**: no
  puede reasignarse ni modificarse por índice.
- `definir mutable nombre = expresión` declara una variable mutable:
  puede reasignarse y, si es colección, modificarse por índice.
- Asignar a un nombre no declarado, o reasignar un valor inmutable, es
  un error semántico.
- Cada bloque crea un **ámbito**. Un nombre declarado en un bloque deja
  de existir al salir de él. Redeclarar el mismo nombre en el mismo
  ámbito es un error semántico; declararlo en un ámbito interior lo
  oculta (*shadowing*) hasta salir de ese ámbito.
- La variable de `por cada` es inmutable y su ámbito es el cuerpo del
  bucle. Cada iteración crea un valor nuevo: capturarla en un `hilo`
  mueve esa copia, no la de otra iteración.
- Las tareas declaradas en el nivel superior son visibles en todo el
  archivo, también antes de su definición. No hay variables globales
  mutables: el nivel superior solo contiene definiciones de tareas e
  instrucciones del programa principal, y las instrucciones no pueden
  leer variables declaradas dentro de una tarea.
- La recursión está permitida. Una recursión sin fin agota la pila y es
  un error tipado no capturable que termina el programa con
  diagnóstico; los límites concretos son de la implementación.

## 8. Propiedad, movimientos, préstamos y duración

Esta sección formaliza [MODELO_MEMORIA.md](MODELO_MEMORIA.md). El
objetivo es impedir uso después de mover, doble liberación, referencias
colgantes, aliasing mutable inválido y data races en código seguro,
sin recolector de basura trazador obligatorio.

### 8.1 Propiedad y movimiento

- Cada valor de tipo movimiento (`Texto`, `Lista`, `Mapa`) tiene
  exactamente un propietario: una variable, un elemento de colección,
  un parámetro o el valor de retorno en tránsito.
- Asignar, pasar como argumento por valor o devolver un valor de tipo
  movimiento **transfiere la propiedad** (movimiento). Después del
  movimiento, usar el nombre origen es un error de propiedad en
  compilación.
- Los tipos copia (`Entero`, `Decimal`, `Booleano`, `Nulo`) se copian
  al asignar, pasar y devolver; el origen sigue siendo usable.
- `clonar expresión` produce una copia profunda e independiente de un
  valor de tipo movimiento. Clonar es siempre explícito y visible en el
  código; ninguna operación clona en silencio.
- Cuando el propietario sale de ámbito, el valor se libera de forma
  determinista. No hay liberación manual ni doble liberación posible
  en código seguro.

```zor
definir saludo = "Hola"
definir copia = clonar saludo
mostrar saludo
mostrar copia
```

### 8.2 Préstamos

- `prestar nombre` crea un **préstamo de lectura**: permite leer sin
  transferir la propiedad. Pueden coexistir varios préstamos de
  lectura del mismo valor.
- `prestar mutable nombre` crea un **préstamo mutable exclusivo**:
  mientras vive, no puede existir ningún otro préstamo, de lectura o
  mutable, ni usarse el propietario directamente. Solo puede prestarse
  mutablemente una variable declarada `mutable`.
- Un préstamo se guarda con `definir` o se pasa a una tarea cuyo
  parámetro se declara `prestar` o `prestar mutable`. El tipo de un
  préstamo no se anota: se infiere del valor prestado. A través de un
  préstamo mutable se puede asignar al valor prestado
  (`texto = texto + "!"` dentro de la tarea que lo recibió); a través
  de un préstamo de lectura, no.
- Mientras un préstamo de lectura vive, el propietario no puede
  mutarse ni moverse. Mientras un préstamo mutable vive, el
  propietario no puede leerse, mutarse ni moverse por otra vía.
- Un préstamo no puede guardarse dentro de una lista o un mapa, ni
  devolverse desde una tarea salvo que derive de un parámetro prestado
  (8.3). Los préstamos son valores de ámbito, no datos almacenables.

```zor
tarea contar(prestar texto: Texto) -> Entero
    devolver longitud(texto)

definir mensaje = "Hola, Zor"
mostrar contar(prestar mensaje)
mostrar mensaje
```

### 8.3 Duración de referencias

- La **duración** de un préstamo empieza al crearlo y termina en su
  último uso dentro de su ámbito; nunca puede superar la vida del
  propietario. Un préstamo que escaparía de su ámbito es un error de
  propiedad en compilación.
- No hay sintaxis de anotación de duración en esta versión: el
  compilador la infiere. La única regla de retorno es que una tarea
  puede devolver un préstamo solo si deriva de exactamente un
  parámetro prestado, y ese préstamo devuelto dura lo que dure el
  préstamo del llamante.
- Redimensionar una colección invalida cualquier préstamo de sus
  elementos; el compilador debe rechazar usos posteriores.

### 8.4 Parámetros y retorno

- Un parámetro sin `prestar` recibe el valor por copia o por
  movimiento, según su categoría, y es propietario dentro de la tarea.
  Los parámetros son inmutables salvo que la tarea los redeclare con
  `definir mutable` a partir de ellos.
- Un parámetro `prestar` es un préstamo de lectura; `prestar mutable`
  es un préstamo mutable exclusivo. Pasar un valor a un parámetro
  prestado de una tarea exige escribir `prestar` o `prestar mutable`
  en la llamada: ningún préstamo de tarea es implícito. La única
  excepción son las funciones incorporadas de la sección 13, que
  reciben préstamo de lectura implícito y nunca mueven su argumento.
- `devolver expresión` transfiere el valor al llamante. `devolver` sin
  expresión, o llegar al final de la tarea, devuelve `nulo`.

## 9. Errores

### 9.1 Modelo

- Los fallos recuperables son **errores tipados**: valores con una
  categoría y un mensaje, no excepciones invisibles ni códigos mágicos.
  Las categorías mínimas son: `tipos`, `indice`, `clave`, `division`,
  `desbordamiento`, `entrada`, `capacidad`, `concurrencia` y las que
  defina la biblioteca estándar.
- `intentar` ejecuta su bloque; si dentro ocurre un error tipado, la
  ejecución salta al bloque `si falla nombre`, donde `nombre` es el
  valor de error, inmutable y con ámbito en ese bloque. El error tiene
  al menos los campos de solo lectura `categoria` (Texto) y `mensaje`
  (Texto), accesibles como `error.categoria` y `error.mensaje` solo
  dentro de ese bloque; no es un mapa y no puede guardarse en
  colecciones ni devolverse.
- Un error dentro del bloque `si falla` no lo captura el mismo
  `intentar`: se propaga al `intentar` envolvente, si existe.
- Un error tipado que ningún `intentar` captura **termina el programa**
  con un diagnóstico (categoría, mensaje y ubicación) y código de
  salida distinto de cero. Nunca se continúa en silencio.
- Los errores de compilación (léxicos, indentación, sintaxis,
  semántica, tipos demostrables, propiedad, capacidades) no son
  capturables: impiden ejecutar el programa y se reportan con archivo,
  línea y columna.
- No hay valores centinela: una operación que falla no devuelve `nulo`
  ni un número especial para indicar el fallo.

```zor
definir numeros = [10, 20, 30]
intentar
    mostrar numeros[5]
si falla error
    mostrar "No se pudo: " + error.mensaje
```

### 9.2 Interacción con propiedad y concurrencia

- Al saltar a `si falla`, los valores propietarios creados dentro del
  bloque `intentar` se liberan en orden inverso de creación, igual que
  al salir de cualquier ámbito. Ningún préstamo puede cruzar la
  frontera de un `intentar`.
- En concurrencia, el error de un `hilo` se propaga en el punto de
  unión de su `en paralelo` (sección 10).

## 10. Concurrencia sin data races

- `en paralelo` contiene uno o más bloques `hilo`. Cada `hilo` se
  ejecuta concurrentemente con los demás y con el código anterior no:
  el bloque `en paralelo` actúa como barrera. Al terminar el último
  `hilo`, la ejecución continúa tras el bloque (**unión implícita**);
  no hay hilos sueltos ni olvidados en esta versión.
- El orden de ejecución y de salida entre hilos no está garantizado;
  un programa correcto no debe depender de él.
- **Captura:** un `hilo` solo puede usar valores del ámbito envolvente
  de estas formas:
  - tipos copia: se copian al hilo;
  - valores inmutables de tipo movimiento: se comparten por préstamo de
    lectura durante todo el `en paralelo`;
  - variables mutables: solo si su propiedad se **mueve** a un único
    `hilo`; tras el `en paralelo`, la variable ya no es usable en el
    ámbito envolvente.
- Ningún dato mutable puede ser accesible desde dos hilos a la vez. No
  hay memoria compartida mutable, ni bloqueos, ni variables atómicas en
  el lenguaje de esta versión; la comunicación entre hilos es por
  canales con transferencia de propiedad (abajo). Estas reglas hacen
  los data races imposibles en código seguro: violarlas es un error de
  propiedad en compilación.
- **Canales (cierre de parciales de la Etapa 6):**
  `crear_canal(capacidad) -> Canal` crea un canal FIFO acotado y
  homogéneo, con capacidad entre 1 y 1024 mensajes (fuera de rango,
  error `limite`). El manejador `Canal` es tipo copia: copiarlo o
  capturarlo en varios `hilo` comparte el mismo canal, sincronizado
  internamente, sin dar alias mutable a ningún valor. `enviar(canal,
  valor)` **mueve** el valor al canal (el origen queda inutilizable;
  un préstamo nunca puede enviarse, error de propiedad) y espera si
  el canal está lleno (contrapresión). `recibir(canal)` espera si
  está vacío y abierto y devuelve el mensaje más antiguo, ya como
  valor propio del receptor. El primer envío fija el tipo de
  elemento; enviar otro tipo es error `tipos`, y el tipo recibido se
  comprueba contra la anotación en ejecución (6.2). Ni un canal ni el
  valor de error pueden enviarse ni guardarse en colecciones. Un
  mensaje admite hasta 1 000 000 de bytes aproximados (error
  `limite`). `cerrar_canal(canal)` es idempotente y despierta a los
  bloqueados: enviar a un canal cerrado es error `canal` capturable;
  recibir drena lo que quede y, cerrado y vacío, es error `canal`.
  No hay selección entre canales ni timeout de canal en esta versión:
  un programa que espera un mensaje que nunca llega se bloquea hasta
  el límite de tiempo del supervisor en modo aislado. Los canales son
  internos al programa y no requieren capacidad; en modo aislado
  viven dentro del proceso hijo y no dan ninguna capacidad nueva.
- Si un `hilo` termina con un error tipado no capturado dentro de él,
  los demás hilos se dejan terminar y el error se propaga al salir del
  `en paralelo`, como si hubiera ocurrido en ese punto; si varios
  fallan, se propaga el primero en orden de declaración de los hilos.
- No hay cancelación externa de hilos en esta versión. Un `hilo` que no
  termina bloquea la unión; los límites de tiempo son del manifiesto
  y del supervisor (secciones 11 y 12), no del lenguaje.

```zor
definir saludo = "Hola"
en paralelo
    hilo
        mostrar saludo
    hilo
        mostrar "desde otro hilo"
mostrar "Fin"
```

## 11. Manifiesto de capacidades y denegación por defecto

### 11.1 Principio

Ningún módulo tiene acceso ambiental implícito a cámara, micrófono,
pantalla, archivos, red, procesos o reloj. Toda capacidad debe estar
**declarada** en el manifiesto de la aplicación y **concedida** por el
entorno de ejecución (usuario, administrador o política del producto).
Declarar no es conceder: el manifiesto solicita; el entorno decide.
Una capacidad no declarada no está disponible, y usar una API que la
requiere sin declararla es un error de capacidades en compilación; si
está declarada pero no concedida, la operación falla con un error
tipado de categoría `capacidad`.

La única entrada/salida sin capacidad es la consola del módulo
principal: `mostrar` y `pedir`. En un módulo aislado, mostrar en
pantalla requiere `pantalla.mostrar` y no hay `pedir` interactivo.

### 11.2 Capacidades conocidas

| Capacidad | Permite | Restricción obligatoria |
|---|---|---|
| `camara.capturar` | Capturar imágenes | — |
| `microfono.capturar` | Capturar audio | — |
| `pantalla.mostrar` | Presentar en pantalla | — |
| `archivos.leer` | Leer archivos | Raíz o rutas delimitadas |
| `archivos.escribir` | Escribir archivos | Raíz o rutas delimitadas |
| `red.conectar` | Conexiones de red salientes | Destinos permitidos |
| `tiempo.consultar` | Reloj y temporizadores | — |
| `proceso.crear` | Crear procesos | Nunca concedida por defecto |

Una capacidad desconocida en el manifiesto es un error, no un aviso:
así un error de escritura no se convierte en un permiso fantasma.

### 11.3 Formato del manifiesto

El manifiesto es un archivo `manifiesto.zor` junto al programa
principal, con la misma indentación de cuatro espacios. Su gramática:

```ebnf
manifiesto   ::= "aplicacion" CADENA [ clave_firma ] { modulo }
                 { dependencia }
clave_firma  ::= "clave_firma" CADENA  (* 0.9.0: clave pública
                 Ed25519 esperada, 64 dígitos hexadecimales *)
dependencia  ::= "dependencia" IDENTIFICADOR "en" CADENA
                 "version" CADENA   (* Etapa 6, nivel superior *)
modulo       ::= "modulo" IDENTIFICADOR BLOQUE_MANIFIESTO
BLOQUE_MANIFIESTO ::= { linea_manifiesto }
linea_manifiesto
             ::= "proceso" ( "aislado" | "principal" )
               | "permitir" CAPACIDAD [ restriccion ]
               | "limite" ( "memoria" | "tiempo" | "procesos" )
                 ENTERO UNIDAD
restriccion  ::= "en" CADENA            (* raíz para archivos *)
               | "a" CADENA             (* destino para red *)
CAPACIDAD    ::= IDENTIFICADOR "." IDENTIFICADOR
UNIDAD       ::= "MB" | "s" | "ms"
```

Ejemplo (evolución del ejemplo conceptual de
[ZOR_SHIELD.md](ZOR_SHIELD.md), ahora normativo):

```text
aplicacion "DispositivoSeguro"
    modulo Camara
        proceso aislado
        permitir camara.capturar
        limite memoria 128 MB
        limite tiempo 5 s
    modulo Pantalla
        proceso aislado
        permitir pantalla.mostrar
    modulo Red
        proceso aislado
        permitir red.conectar a "api.ejemplo.com"
```

Reglas:

- Sin manifiesto, la aplicación tiene un solo módulo principal sin
  ninguna capacidad. Es el caso de los ejemplos de este repositorio.
- Cada módulo declara sus capacidades; no se heredan entre módulos ni
  del módulo principal.
- `archivos.leer` y `archivos.escribir` exigen restricción `en` con la
  raíz permitida; `red.conectar` exige al menos un destino `a`. Sin la
  restricción, el manifiesto es inválido.
- Los límites son techos, no garantías de recursos. Excederlos es un
  fallo contenido del módulo (sección 12), observable y determinista.
- El manifiesto no contiene secretos ni credenciales; esos viven en los
  almacenes del sistema operativo.
- **Dependencias locales (Etapa 6):** una línea de nivel superior
  `dependencia saludo en "paquetes/saludo" version "0.1.0"` declara un
  paquete local por ruta relativa dentro del proyecto. No hay registro
  remoto ni descarga en esta etapa. `zorc paquetes bloquear` genera
  `zor.lock` con nombre, procedencia (ruta), versión y hash de contenido
  de cada dependencia; `ejecutar` y `compilar` exigen un `zor.lock`
  íntegro si hay dependencias declaradas, y un hash distinto es error
  sin ejecutar nada. El hash es integridad local; desde 0.9.0 el
  bloqueo puede firmarse con Ed25519 (`zorc claves generar` y
  `zorc paquetes firmar --clave <ruta>`): la sección `[firma]` final
  cubre el texto anterior byte a byte, una firma inválida es error
  sin ejecutar nada, y si el manifiesto fija `clave_firma` la firma
  es obligatoria y debe ser de esa clave. Sin fijarla, una firma
  válida de cualquier clave pasa y la confianza exige comparar la
  clave pública por otro canal. Las
  tareas de un paquete son importables con `usar <paquete>` en el
  nivel superior del programa (cierre de parciales de la Etapa 6): el
  punto de entrada es `principal.zor` en la raíz del paquete y solo
  puede contener definiciones de tareas y otros `usar` transitivos
  (declarados en el `manifiesto.zor` del paquete y bloqueados en su
  `zor.lock`). La resolución es determinista (dependencias antes que
  dependientes, cada paquete una vez, máximo 64 paquetes y 16 niveles)
  y un ciclo, un paquete no declarado o instrucciones sueltas en un
  paquete son errores sin ejecutar nada. Las tareas importadas se
  llaman sin cualificar; una colisión de nombres con el programa o
  entre paquetes es error semántico. Se analizan contra el manifiesto
  principal y las concesiones del usuario: el manifiesto de un paquete
  solo declara sus dependencias y nunca concede capacidades, así que
  un paquete no puede ampliar privilegios. En modo aislado la
  importación se resuelve antes de lanzar el hijo, que recibe la
  fuente ya fusionada y nunca lee paquetes del disco.

## 12. Límites de confianza y módulos aislados

### 12.1 Dos niveles

- **Aislamiento lógico:** módulos en el mismo proceso, separados por
  interfaces tipadas y comprobación de capacidades en compilación.
  Previene errores y limita APIs, pero **no** contiene código nativo
  comprometido dentro del proceso.
- **Aislamiento fuerte:** módulos en procesos separados con controles
  del sistema operativo (Zor Shield). Es la única frontera que se
  considera contención frente a código potencialmente hostil.

### 12.2 Cuándo se exige proceso aislado

Un módulo debe declararse `proceso aislado` si cumple alguna de estas
condiciones; declararlo `principal` en esos casos es un error de
capacidades:

- ejecuta código de terceros, plugins o código descargado;
- solicita `camara.capturar`, `microfono.capturar`, `red.conectar` o
  `proceso.crear`;
- procesa datos no confiables de red, archivos o periféricos con un
  analizador complejo;
- maneja secretos o datos personales de otros módulos.

Si la plataforma no puede aplicar el aislamiento fuerte exigido, la
aplicación debe fallar de forma cerrada o pedir confirmación explícita
según su política; nunca fingir que el sandbox está activo
([SEGURIDAD.md](SEGURIDAD.md)).

Aclaración de la Etapa 6: en modo aislado, `archivos.leer`,
`archivos.escribir` y `red.conectar` los atiende el broker en el
proceso supervisor y el trabajador nunca toca el sistema de archivos
ni abre sockets; por eso una capacidad efectiva de red ya no bloquea
la ejecución aislada por sí sola. Cámara, micrófono y `proceso.crear`
siguen exigiendo controles del SO. Desde 0.9.0 esos controles existen
en Linux con Landlock utilizable: el trabajador se aplica Landlock
(sistema de archivos restringido a su directorio controlado) y
seccomp (lista blanca mínima de llamadas al sistema) antes de
ejecutar código Zor, y reporta lo aplicado; solo entonces hay
aislamiento fuerte. En Windows, macOS o kernels sin Landlock, exigir
aislamiento fuerte falla de forma cerrada sin ejecutar nada.

### 12.3 Comunicación entre módulos

- Los módulos se comunican solo por mensajes tipados. Un mensaje es un
  valor del subconjunto serializable: `Entero`, `Decimal`, `Texto`,
  `Booleano`, `Nulo`, y listas y mapas de esos tipos. Los préstamos
  nunca cruzan una frontera de módulo: al enviar, el valor se mueve o
  se clona explícitamente.
- Todo mensaje se valida al recibirse: esquema y versión, tamaño
  máximo, frecuencia y identidad del emisor. Un mensaje inválido es un
  error tipado en el receptor, no un fallo del proceso.
- Ningún canal permite ejecutar comandos arbitrarios ni pasar handles
  de dispositivos sin pasar por el broker de capacidades.
- El fallo o compromiso de un módulo no concede acceso a los demás ni
  a sus capacidades. El supervisor puede reiniciar un módulo aislado
  fallido según la política del manifiesto; el módulo principal no se
  reinicia solo.

## 13. Biblioteca estándar prevista

La biblioteca se especifica por áreas en las Etapas 3 y 6; esta
especificación fija solo las piezas que la gramática y los ejemplos ya
usan:

| Pieza | Firma | Notas |
|---|---|---|
| `mostrar` | instrucción | Consola del módulo principal (11.1) |
| `pedir` | `pedir Texto -> Texto` | Muestra el texto y devuelve la línea leída, sin el salto final. Fin de entrada: error `entrada` |
| `longitud` | `longitud(prestar Texto o Lista o Mapa) -> Entero` | Caracteres Unicode en `Texto`; elementos en colecciones |
| `rango` | `rango(Entero, Entero) -> Lista` de `Entero` | Desde el primero, sin incluir el segundo; vacío si el primero no es menor |
| `tiempo_actual` | `-> Entero` | Requiere `tiempo.consultar`; milisegundos Unix |
| `esperar` | `esperar(Entero) -> Nulo` | Etapa 6. Requiere `tiempo.consultar`; milisegundos entre 0 y 60000, fuera de rango error `limite` |
| `agregar` | `agregar(Lista, valor) -> Lista` | Etapa 6. Sin capacidad: devuelve una lista nueva, no muta la original; límite de 1 000 000 de elementos |
| `contiene` | `contiene(Lista, valor) -> Booleano` o `contiene(Texto, Texto) -> Booleano` | Etapa 6. Sin capacidad: pertenencia por igualdad de valor (§5.2) o subcadena |
| `leer_archivo` | `leer_archivo(Texto) -> Texto` | Etapa 6. Requiere `archivos.leer en "<raíz>"` declarada y concedida |
| `escribir_archivo` | `escribir_archivo(Texto, Texto) -> Nulo` | Etapa 6. Requiere `archivos.escribir en "<raíz>"` declarada y concedida |
| `http_obtener` | `http_obtener(Texto) -> Texto` | Etapa 6. Requiere `red.conectar a "<destino>"` declarada y concedida; `http://` en claro y `https://` con TLS verificado desde 0.9.0 |
| `crear_canal` | `crear_canal(Entero) -> Canal` | Sin capacidad. Capacidad 1–1024 mensajes; fuera de rango error `limite` (§10) |
| `enviar` | `enviar(Canal, valor) -> Nulo` | Sin capacidad. Mueve el valor; espera si el canal está lleno; cerrado error `canal` |
| `recibir` | `recibir(Canal) -> valor` | Sin capacidad. Espera si está vacío y abierto; cerrado y vacío error `canal` |
| `cerrar_canal` | `cerrar_canal(Canal) -> Nulo` | Sin capacidad. Idempotente; despierta a los bloqueados |
| `resumen_sha256` | `resumen_sha256(Texto) -> Texto` | 0.9.0. Sin capacidad. Resumen SHA-256 en hexadecimal |
| `autenticar_hmac` | `autenticar_hmac(Texto, Texto) -> Texto` | 0.9.0. Sin capacidad. HMAC-SHA-256 con clave hexadecimal de 32 bytes |
| `verificar_hmac` | `verificar_hmac(Texto, Texto, Texto) -> Booleano` | 0.9.0. Sin capacidad. Verificación en tiempo constante |
| `cifrar` | `cifrar(Texto, Texto) -> Texto` | 0.9.0. Sin capacidad. XChaCha20-Poly1305, nonce aleatorio antepuesto, hexadecimal |
| `descifrar` | `descifrar(Texto, Texto) -> Texto` | 0.9.0. Sin capacidad. Clave incorrecta o manipulación: error `cripto` |
| `generar_clave` | `generar_clave() -> Texto` | 0.9.0. Sin capacidad. Clave aleatoria segura de 32 bytes en hexadecimal |
| `aleatorio_seguro` | `aleatorio_seguro(Entero) -> Texto` | 0.9.0. Sin capacidad. 1–1024 bytes aleatorios seguros en hexadecimal |

Toda API de sistema requiere su capacidad, valida entradas, impone
límites y devuelve errores tipados.

**Archivos delimitados (Etapa 6).** La ruta del programa es relativa a
la raíz declarada (`en "..."`, relativa al directorio del proyecto; en
un ejecutable generado, relativa a su directorio de trabajo). Se
deniega con error `archivo` cualquier ruta con `..`, absoluta, o cuyo
destino real —resueltos los enlaces simbólicos— salga de la raíz.
Leer exige un archivo de texto UTF-8 de hasta 1 000 000 de bytes;
escribir no crea directorios y el contenido admite el mismo límite
(error `limite`). La misma delimitación aplican el runtime, el broker
de Zor Shield y el ejecutable generado.

**HTTP y TLS (Etapa 6, TLS desde 0.9.0).** `http_obtener` hace un GET
solo a un destino declarado (`a "host"` o `a "host:puerto"`), con
timeout de 5 s, cuerpo de hasta 1 000 000 de bytes y redirecciones
rechazadas (nunca se sigue a un destino no declarado). `http://` va en
claro; `https://` usa TLS de una biblioteca revisada (`rustls`) con
verificación de certificado y de host (SNI) contra las raíces
públicas de Mozilla: un certificado inválido o de otro host es error
`red` y nunca se degrada a claro. La misma operación atiende el
runtime y el broker en modo aislado. El ejecutable generado por
`compilar` no enlaza la biblioteca TLS y rechaza `https://` de forma
cerrada con error `red` explícito.

**Criptografía (0.9.0).** API mínima y segura por defecto, sin
capacidad (computación local pura; el aleatorio seguro no revela el
entorno) y sin primitivas peligrosas: claves como texto hexadecimal
de 32 bytes, nonce de cifrado aleatorio en cada operación y
autenticación siempre verificada. Todo viene de bibliotecas
revisadas (`sha2`, `hmac`, `chacha20poly1305`, aleatorio del SO; ver
[DEPENDENCIAS.md](DEPENDENCIAS.md)); nada se implementa a mano. En
modo aislado la cripto corre dentro del trabajador, también bajo
sandbox. El ejecutable generado no enlaza estas bibliotecas y las
operaciones criptográficas fallan allí de forma cerrada con error
`cripto` explícito; la paridad completa vive en `ejecutar` y
`ejecutar --aislado`.

**Concurrencia.** `en paralelo`/`hilo` (§10), `esperar` y los canales
acotados con transferencia de propiedad (`crear_canal`, `enviar`,
`recibir`, `cerrar_canal`) cubren la biblioteca de concurrencia; la
semántica completa de canales está en la sección 10 y la de
importación de paquetes en la 11.3.

## 14. Decisiones de esta especificación

La hoja de decisiones preparada para esta etapa quedó sin responder;
estas son las decisiones adoptadas por defecto, coherentes con la
documentación fundacional, **reversibles antes de la Etapa 2** y
señaladas para revisión del autor:

1. **Precio primero: seguridad.** Los errores de propiedad, tipos
   demostrables y capacidades se atrapan al compilar, aunque la curva
   inicial sea más empinada que la de un lenguaje permisivo. La
   sintaxis en español y la indentación simple compensan en legibilidad.
2. **Memoria: propiedad y préstamos, sin GC trazador obligatorio.**
   Inmutable por defecto; `mutable`, `prestar`, `prestar mutable` y
   `clonar` explícitos. Tipos copia y movimiento según la tabla de 6.1.
3. **Errores: valores tipados con `intentar`/`si falla`.** Sin
   excepciones invisibles ni valores centinela. Desbordamiento,
   división entera entre cero e índices fuera de rango son errores
   capturables; no capturados, terminan el programa con diagnóstico.
4. **Concurrencia: `en paralelo`/`hilo` con unión implícita y captura
   regulada.** Sin memoria compartida mutable ni bloqueos en el
   lenguaje; data races imposibles por construcción.
5. **Fuera de la primera versión:** clases/herencia, macros, punteros,
   FFI directa, reflexión, anotaciones de duración escritas,
   interpolación de cadenas, cadenas multilínea y cancelación externa
   de hilos (sección 1).
6. **Sintaxis fijada aquí:** comentarios con `#`; `definir mutable`;
   asignación con `=` solo sobre mutables; `pedir` como expresión que
   devuelve `Texto`; parámetros con anotación obligatoria y préstamo
   explícito; retorno con `-> Tipo`; `salir` y `continuar` en bucles;
   manifiesto en `manifiesto.zor` con la gramática de 11.3.
7. **Versiones sin cambio:** la especificación sigue siendo la línea
   base **3.0.0** porque esta etapa la formaliza sin cambios
   incompatibles con lo documentado, y la implementación `zorc` sigue
   en **0.1.0** porque todavía no implementa nada de esta gramática.

## 15. Conformidad

- Los programas de `ejemplos/` son ejemplos válidos de esta
  especificación y deben seguir siéndolo en cada etapa.
- Los casos de conformidad positivos y negativos viven en
  `tests/conformidad/`, catalogados en su `README.md`. Cada caso
  negativo declara la categoría de error esperada
  (`# error-esperado: <categoría>`) en su primera línea.
- Desde la Etapa 2, estos casos se ejecutan contra el frontend real:
  los ejemplos positivos deben pasar el análisis completo sin errores
  y cada caso negativo debe ser rechazado con su categoría esperada.
  Desde la Etapa 3, los ejemplos positivos además se ejecutan contra
  el runtime con entrada/salida inyectada y deben producir la salida
  esperada; los casos negativos siguen fallando en el frontend antes
  de ejecutar nada. Desde la Etapa 4, los ejemplos positivos además
  se compilan con `zorc compilar` y los ejecutables producen la
  misma salida; los casos negativos no generan ejecutable.
- Desde la Etapa 7 (`zorc` 0.7.0) hay límites de implementación
  contra entrada hostil, sin cambio de gramática ni semántica:
  anidamiento de bloques/expresiones y cadenas de operadores de
  hasta 200, valores colección anidados hasta 200 niveles (error
  `limite` capturable) y lectura CLI acotada (fuente 4 MiB,
  manifiesto y `zor.lock` 1 MiB). Superarlos es diagnóstico o error
  tipado, nunca aborto del proceso. La auditoría de la Etapa 7 es
  interna con fuzzing determinista; la externa sigue pendiente.
- Un cambio incompatible con esta especificación exige registrarlo en
  el historial de cambios y reflejarlo en gramática, ejemplos,
  documentación y pruebas, como ya pedía la versión inicial.

## 16. Ejemplo completo

```zor
# Promedio de una lista de notas, con manejo de error
tarea promedio(prestar notas: Lista) -> Decimal
    definir mutable suma = 0.0
    por cada nota en notas
        suma = suma + nota
    devolver suma / longitud(notas)

definir notas = [8, 9, 10]
intentar
    mostrar promedio(prestar notas)
si falla error
    mostrar "No se pudo calcular: " + error.mensaje
```
