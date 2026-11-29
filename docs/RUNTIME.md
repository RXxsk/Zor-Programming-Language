# Diseño del runtime de Zor

## 1. Propósito
Implementar operaciones dinámicas de Zor con APIs seguras, permisos explícitos y sin accesos globales implícitos.

## 2. ZorVal
Representación conceptual: Entero, Decimal, Texto, Booleano, Lista, Mapa y Nulo. La representación Rust, clonación, mutabilidad y compartición deben definirse con pruebas; no deben introducir aliasing mutable no controlado.

## 3. Responsabilidades
- Crear y representar valores.
- Ejecutar operaciones y conversiones permitidas.
- Acceder a colecciones con límites comprobados.
- Exponer funciones incorporadas.
- Traducir fallos a errores del lenguaje.
- Verificar capacidades antes de acceder a recursos.
- Aplicar límites de tamaño, tiempo y concurrencia.

## 4. Memoria y Zero-GC
Se prevé propiedad y préstamos de Rust y no un GC trazador obligatorio. La semántica de Zor debe comprobarse en el frontend: generar Rust no hace seguro automáticamente al modelo dinámico.

Deben definirse movimientos/clonación, estado compartido, sincronización, ciclos, liberación determinista y fallos de asignación. Zero-GC no significa ausencia de fugas lógicas. Véase [MODELO_MEMORIA.md](MODELO_MEMORIA.md).

## 5. Capacidades
Denegación por defecto. APIs de sistema reciben handles/contextos de capacidad explícitos. Capacidades candidatas: `camara.capturar`, `microfono.capturar`, `pantalla.mostrar`, `archivos.leer`, `archivos.escribir` y `red.conectar`. El permiso declarado es una solicitud; broker/SO/usuario determina su concesión.

## 6. Zor Shield
Para módulos no confiables o con distintos niveles de confianza, usar procesos separados, sandbox del SO y límites de recursos. IPC debe ser tipado, validado, autenticado localmente y limitado. La separación dentro de un solo proceso no es aislamiento fuerte. Véase [ZOR_SHIELD.md](ZOR_SHIELD.md).

## 7. Biblioteca estándar
| Área | Capacidad |
|---|---|
| Tiempo | `tiempo_actual`, temporizadores |
| Colecciones | `longitud`, `rango`, listas/mapas |
| Archivos | Capacidades y rutas delimitadas |
| HTTP | TLS, timeout y límites |
| Concurrencia | `en paralelo`, `hilo` con reglas seguras |

## 8. Criptografía y secretos
Usar bibliotecas mantenidas, protocolos estándar, aleatoriedad del sistema y TLS con validación de certificados. No inventar criptografía ni registrar secretos. Usar almacenes de claves del sistema cuando proceda.

## 9. Pruebas
Pruebas unitarias de valores; integración de APIs con errores, permisos, timeouts y límites; pruebas negativas de acceso; fuzzing del broker, IPC y deserialización.
