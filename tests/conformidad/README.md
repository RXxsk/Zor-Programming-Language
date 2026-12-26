# Pruebas de conformidad de Zor (Etapa 1)

Casos que fijan el significado de `docs/ESPECIFICACION.md`. En la
Etapa 1 todavía no hay parser: ninguna prueba afirma que estos
programas compilen o se ejecuten. La prueba `tests/conformidad.rs`
verifica el catálogo, la existencia de cada caso y los invariantes
comprobables sin parser (indentación de cuatro espacios y ausencia de
tabuladores en los ejemplos positivos). Cuando exista el frontend
(Etapa 2), estos mismos casos se ejecutarán contra él.

## Casos positivos

Viven en `ejemplos/` y deben ser programas válidos según la
especificación:

| Archivo | Ejercita |
|---|---|
| `ejemplos/hola_mundo.zor` | `mostrar`, ejemplo canónico |
| `ejemplos/variables_tipos.zor` | `definir`, `mutable`, anotaciones, tipos |
| `ejemplos/control_flujo.zor` | `mientras`, `si`/`si no si`/`si no`, `por cada`, `continuar` |
| `ejemplos/tareas.zor` | `tarea`, parámetros, `prestar`, `devolver`, `longitud` |
| `ejemplos/colecciones.zor` | Listas, mapas, índices, `rango` |
| `ejemplos/errores.zor` | `intentar`, `si falla`, error tipado |
| `ejemplos/prestamos.zor` | `prestar mutable`, `clonar`, propiedad |
| `ejemplos/concurrencia.zor` | `en paralelo`, `hilo`, captura de lectura |
| `ejemplos/entrada_salida.zor` | `pedir`, `mostrar` |

## Casos negativos

Viven en `tests/conformidad/negativos/`. Cada uno declara en su primera
línea la categoría de error esperada (`# error-esperado: <categoría>`)
y debe ser rechazado por esa razón cuando exista el frontend:

| Archivo | Categoría | Razón |
|---|---|---|
| `negativos/cadena_sin_cerrar.zor` | `lexico` | Cadena sin cerrar |
| `negativos/escape_invalido.zor` | `lexico` | Escape `\q` no reconocido |
| `negativos/tabulador.zor` | `indentacion` | Tabulador en la indentación |
| `negativos/indentacion_tres_espacios.zor` | `indentacion` | Nivel que no es múltiplo de cuatro |
| `negativos/comparacion_encadenada.zor` | `sintaxis` | Comparaciones no asociativas |
| `negativos/reasignar_inmutable.zor` | `semantica` | Reasignar un valor inmutable |
| `negativos/nombre_no_declarado.zor` | `semantica` | Usar un nombre no declarado |
| `negativos/suma_texto_numero.zor` | `tipos` | Sin conversión implícita a `Texto` |
| `negativos/condicion_no_booleana.zor` | `tipos` | La condición debe ser `Booleano` |
| `negativos/uso_despues_de_mover.zor` | `propiedad` | Uso tras mover un `Texto` |
| `negativos/prestamo_mutable_duplicado.zor` | `propiedad` | Dos préstamos mutables a la vez |
| `negativos/prestamo_que_escapa.zor` | `propiedad` | Devolver un préstamo de un valor local |
| `negativos/capacidad_no_declarada.zor` | `capacidades` | `tiempo_actual` sin declarar `tiempo.consultar` |
| `negativos/mutable_compartido_en_paralelo.zor` | `propiedad` | Mutable compartido entre hilos (data race) |
