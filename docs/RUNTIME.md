# Diseño del runtime de Zor

## 1. Propósito

El runtime implementa las operaciones dinámicas que el código generado necesita para preservar la semántica de Zor.

## 2. Representación ZorVal

El diseño contempla una enumeración o representación equivalente denominada `ZorVal`, con estas variantes conceptuales:

- Entero
- Decimal
- Texto
- Booleano
- Lista
- Mapa
- Nulo

La representación Rust concreta, las reglas de igualdad, el comportamiento de clonación y la política de mutabilidad deben fijarse en código y pruebas.

## 3. Responsabilidades

- Crear y representar valores Zor.
- Ejecutar operaciones aritméticas, lógicas y de comparación.
- Aplicar conversiones explícitas o implícitas permitidas por la especificación.
- Proporcionar acceso seguro a listas y mapas.
- Exponer funciones incorporadas.
- Traducir fallos del runtime a errores que el lenguaje pueda manejar.

## 4. Memoria y Zero-GC

El diseño utiliza el sistema de propiedad y préstamos de Rust como base de gestión de memoria y no contempla un recolector de basura trazador propio.

Esto no elimina la necesidad de definir:
- Cuándo se clonan valores.
- Cómo se comparte estado entre tareas o hilos.
- Qué datos requieren sincronización.
- Cómo se representan referencias y ciclos, si se permiten.
- Qué garantías ofrece la API del runtime.

La implementación debe evitar prometer semántica de memoria segura hasta que las reglas y pruebas la respalden.

## 5. Biblioteca estándar prevista

Capacidades mencionadas para el ecosistema:

| Área | API o capacidad |
|---|---|
| Tiempo | `tiempo_actual` y temporizadores |
| Colecciones | `longitud`, `rango`, listas y mapas |
| Archivos | Lectura y escritura del sistema de archivos |
| HTTP | Solicitudes GET y POST |
| Concurrencia | Primitivas asociadas a `en paralelo` y `hilo` |

Las firmas, errores, límites y comportamiento asíncrono deben documentarse antes de estabilizar la API pública.

## 6. Pruebas

Cada tipo de valor y operación debe contar con pruebas unitarias. Las funciones de sistema requieren pruebas de integración aisladas, incluyendo errores, permisos, timeouts y diferencias entre plataformas.
