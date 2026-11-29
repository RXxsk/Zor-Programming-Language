# Seguridad de Zor

**Estado:** diseño fundacional; no implementado ni auditado.  
**Alcance:** requisitos de seguridad del lenguaje, compilador, runtime, paquetes y aplicaciones Zor.

## 1. Objetivo y promesa realista

Zor adoptará seguridad por defecto y defensa en profundidad. El objetivo es prevenir clases completas de errores, reducir privilegios y limitar el impacto de una vulneración. Ningún lenguaje, compilador o sandbox puede garantizar que una aplicación sea imposible de vulnerar. La seguridad final también depende del sistema operativo, hardware, configuración, dependencias y lógica de la aplicación.

No se describirá una garantía como implementada hasta que exista código, pruebas reproducibles y revisión independiente apropiada.

## 2. Principios no negociables

1. **Denegar por defecto:** una capacidad no declarada no está disponible.
2. **Mínimo privilegio:** cada módulo recibe solo los permisos indispensables.
3. **Aislamiento por límites reales:** un módulo no se considera aislado por estar en otra función, archivo, crate o namespace lógico. Para contener código potencialmente hostil se requieren procesos separados y controles del sistema operativo.
4. **Memoria segura:** el subconjunto seguro del lenguaje no permite punteros arbitrarios ni acceso a memoria fuera de las reglas verificadas.
5. **Validación en fronteras:** validar datos procedentes de red, archivos, dispositivos, FFI y otros módulos.
6. **Fallos contenidos:** un módulo que falla no debe derribar ni adquirir autoridad de otros módulos.
7. **Criptografía estándar:** usar protocolos, algoritmos y bibliotecas mantenidas y revisadas; no diseñar criptografía propia.
8. **Transparencia verificable:** permisos, dependencias, versiones, firmas y eventos relevantes deben poder inspeccionarse.

## 3. Modelo de amenazas

### Activos
- Datos personales, imágenes, audio y credenciales.
- Cámara, micrófono, pantalla, almacenamiento y red.
- Integridad del ejecutable, actualizaciones y paquetes.
- Disponibilidad del sistema y secretos de la aplicación.

### Adversarios considerados
- Entrada maliciosa recibida por red, archivos o periféricos.
- Dependencia comprometida o vulnerable.
- Módulo/plugin de terceros malicioso.
- Explotación de un fallo en un módulo con permisos limitados.
- Usuario local sin privilegios administrativos.

### Fuera de la garantía del lenguaje
Zor no puede por sí solo defenderse de un kernel o hipervisor comprometido, acceso físico avanzado, firmware malicioso, administrador/root hostil, fallos de hardware ni errores de lógica de negocio. Estos riesgos deben documentarse en cada producto.

## 4. Capas de protección

| Capa | Requisitos |
|---|---|
| Lenguaje | Tipos, propiedad/ préstamos, ausencia de operaciones de memoria inseguras en código seguro |
| Compilador | Análisis de tipos, préstamos, capacidades, flujos de datos y llamadas privilegiadas |
| Generador | Rust seguro por defecto; no emitir bloques unsafe para código de usuario |
| Runtime | APIs acotadas, límites de recursos, errores tipados y handles de capacidades |
| Proceso | Separación de módulos sensibles y comunicación IPC validada |
| Sistema operativo | Sandbox y controles nativos específicos por plataforma |
| Cadena de suministro | Lockfile, hashes, auditoría, procedencia y firmas |
| Operación | Actualizaciones verificadas, logs protegidos y respuesta a incidentes |

## 5. Política de capacidades

Los módulos no obtienen acceso ambiental implícito. Cada capacidad debe ser concedida por el manifiesto de la aplicación y, cuando corresponda, por el usuario o administrador.

Capacidades iniciales candidatas:
- `camara.capturar`
- `microfono.capturar`
- `pantalla.mostrar`
- `archivos.leer` y `archivos.escribir` con rutas o directorios delimitados
- `red.conectar` con destinos/protocolos restringibles
- `tiempo.consultar`
- `proceso.crear` (no concedida por defecto)

Los permisos deben ser explícitos, revisables, revocables cuando sea viable y visibles en diagnósticos. No se debe convertir una declaración del código en consentimiento del usuario: el manifiesto solicita; el entorno de ejecución decide si concede.

## 6. Reglas para código seguro

- No exponer punteros crudos, aritmética de punteros ni lectura/escritura arbitraria de memoria.
- Comprobar límites de índices y tamaños.
- Detectar desbordamientos según una política definida; preferir operaciones comprobadas.
- Evitar conversiones de tipo silenciosas y validar deserialización.
- No permitir data races en el modelo seguro.
- Manejar errores explícitamente; evitar secretos en mensajes de error y logs.
- APIs de archivos deben proteger contra traversal y enlaces simbólicos cuando el modelo de permisos lo requiera.
- APIs de red deben imponer timeouts, límites de tamaño y validación de certificados.
- Secretos no deben imprimirse ni clonarse de forma accidental; definir tipos y APIs dedicadas.

## 7. Aislamiento de módulos con Zor Shield

Zor Shield es el nombre provisional de la arquitectura de aislamiento y políticas:
- El compilador produce metadatos de capacidades por módulo.
- El orquestador inicia módulos sensibles como procesos separados cuando se exige aislamiento fuerte.
- Cada proceso recibe solo handles/recursos autorizados.
- La comunicación usa IPC tipado, límites de tamaño, autenticación local y validación de mensajes.
- El broker de capacidades media cámara, red, archivos y otros recursos; los módulos no reciben handles globales.
- Límites de CPU, memoria, procesos, archivos abiertos y tiempo evitan abuso de recursos.
- Un fallo o compromiso de un proceso no concede acceso directo a los demás.

Un aislamiento dentro de un único proceso puede reducir errores accidentales, pero no se considerará una frontera fuerte frente a código nativo comprometido.

## 8. Plataforma y degradación segura

Los mecanismos de sandbox varían por sistema operativo y versión. El runtime debe detectar qué controles están disponibles y aplicar perfiles explícitos. Si una aplicación exige aislamiento fuerte y la plataforma no puede proporcionarlo, debe fallar de forma cerrada o advertir claramente según la política del producto; nunca fingir que el sandbox está activo.

La matriz de implementación deberá evaluar, entre otros:
- Linux: namespaces, seccomp y Landlock cuando estén disponibles.
- Windows: AppContainer, ACL y Job Objects según el caso.
- macOS: mecanismos de sandbox y entitlements admitidos por la plataforma.

No asumir equivalencia exacta entre plataformas.

## 9. Criptografía y comunicaciones

- TLS moderno mediante bibliotecas mantenidas y validación de certificados.
- APIs de alto nivel para cifrado autenticado, hashes y firmas.
- Aleatoriedad criptográfica del sistema operativo.
- Gestión de claves mediante almacenes del sistema o proveedores adecuados.
- Prohibir algoritmos obsoletos y configuraciones inseguras en APIs de alto nivel.
- No implementar algoritmos criptográficos propios.

## 10. Dependencias y distribución

- Archivo de bloqueo reproducible y versiones fijadas.
- Inventario/SBOM de dependencias directas y transitivas.
- Verificación de hashes y procedencia de paquetes.
- Firmas verificables para paquetes, instaladores y actualizaciones.
- Revisión de dependencias, alertas y proceso de divulgación responsable.
- Compilaciones reproducibles cuando sea viable.
- No ejecutar scripts de instalación de terceros con privilegios elevados por defecto.

## 11. Auditoría y privacidad

Los eventos de seguridad deben registrar concesiones/denegaciones, fallos de sandbox y errores de integridad sin registrar contraseñas, tokens, imágenes ni contenido privado. Los logs deben tener límites, control de acceso y política de retención.

## 12. Criterios de aceptación

No declarar Zor Shield listo hasta disponer de:
- Pruebas negativas que demuestren que capacidades no concedidas son inaccesibles.
- Pruebas de escape entre módulos y procesos.
- Pruebas de límites de memoria, CPU, archivos y mensajes IPC.
- Pruebas de revocación y fallo del broker.
- Matriz de plataformas y versiones realmente probadas.
- Fuzzing de parser, runtime, deserializadores y protocolos IPC.
- Auditoría de código y revisión externa antes de usarlo en productos sensibles.

## 13. Estado

Este documento define objetivos y requisitos. No afirma que Zor, su compilador o Zor Shield estén implementados, sean resistentes a ataques o hayan sido certificados.
