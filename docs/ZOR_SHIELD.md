# Zor Shield: aislamiento y capacidades

**Estado:** diseño arquitectónico provisional; no implementado.

## 1. Propósito

Zor Shield define cómo separar módulos de una aplicación y restringir sus accesos. El caso de referencia es un dispositivo con módulos de cámara, pantalla y conectividad. Un compromiso del módulo de cámara no debe otorgar automáticamente acceso a pantalla, red, archivos o secretos.

## 2. Dos niveles distintos

### Aislamiento lógico
El compilador verifica interfaces, tipos y permisos entre módulos. Es útil para prevenir errores y limitar APIs, pero por sí solo no contiene un atacante que consiga ejecutar código nativo arbitrario dentro del mismo proceso.

### Aislamiento fuerte
Los módulos con diferentes niveles de confianza se ejecutan en procesos separados con controles del sistema operativo. Esta es la frontera recomendada para cámara, red, plugins y módulos de terceros.

## 3. Componentes

- **Manifiesto de aplicación:** declara módulos, permisos solicitados, límites y canales.
- **Compilador:** valida que el módulo solo invoque APIs para las que solicita capacidades.
- **Orquestador:** crea, supervisa y termina procesos aislados.
- **Broker de capacidades:** conserva los handles de dispositivos y entrega operaciones acotadas.
- **Canales IPC:** mensajes tipados, autenticados localmente, acotados y validados.
- **Monitor:** aplica límites y registra eventos sin exponer datos sensibles.

## 4. Ejemplo conceptual de manifiesto

La sintaxis es ilustrativa y no forma parte todavía de la gramática oficial:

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
        permitir red.conectar
        destinos permitidos "api.ejemplo.com"
```

Los permisos solicitados no son concesiones automáticas. El sistema operativo, administrador o usuario debe aprobarlos conforme a la política del producto.

## 5. Ejemplo de contención

1. El proceso Camara recibe únicamente un handle para capturar imágenes.
2. El proceso Pantalla recibe únicamente un handle para presentar imágenes.
3. El proceso Red recibe acceso de red restringido a destinos configurados.
4. La imagen se envía a Pantalla mediante un canal IPC validado.
5. Camara no recibe el handle de red ni el de pantalla.
6. Si Camara se compromete, el atacante queda limitado por el token, handles, sandbox y límites del proceso. No se afirma que el aislamiento sea infalible: los fallos del kernel, broker, IPC o configuración siguen siendo riesgos.

## 6. Requisitos IPC

- Esquemas/versiones explícitos.
- Validación de cada mensaje y longitud.
- Límites de tamaño, frecuencia y cola.
- Identidad del emisor y autorización por operación.
- Evitar serialización insegura y deserialización de tipos arbitrarios.
- Timeouts, cancelación y manejo de procesos caídos.
- No transmitir secretos innecesarios.
- Evitar canales genéricos que permitan ejecutar comandos o pasar handles sin política.

## 7. Límites de recursos

Cada proceso debe poder tener límites configurables de memoria, CPU, tiempo, número de procesos, archivos abiertos, tamaño de mensajes y ancho de banda cuando la plataforma lo permita. El comportamiento ante exceder un límite debe ser determinista y observable.

## 8. Integración con sistemas operativos

Los adaptadores se implementarán y probarán por separado:
- Linux: namespaces, seccomp y Landlock donde estén disponibles.
- Windows: AppContainer, ACL y Job Objects según soporte y escenario.
- macOS: sandbox y entitlements compatibles con la distribución.

La disponibilidad y fortaleza varían por versión y configuración. No se simulará un aislamiento fuerte si el host no puede aplicarlo. Una aplicación que requiera un control ausente debe fallar de forma cerrada o requerir confirmación explícita conforme a su política.

## 9. Recuperación y supervisión

- Reinicio controlado de módulos fallidos.
- Revocación de capacidades cuando sea viable.
- Broker con superficie mínima y sin privilegios innecesarios.
- Política explícita para colas y datos pendientes tras un fallo.
- Logs de seguridad con privacidad por defecto.
- Actualización y firma del runtime y los módulos.

## 10. Pruebas de contención

- Intentar abrir dispositivo no concedido.
- Intentar leer archivos fuera de la raíz permitida.
- Intentar conectar a destino no autorizado.
- Intentar acceder a memoria o handles de otro módulo.
- Enviar mensajes IPC malformados o gigantes.
- Agotar memoria, CPU, descriptores y colas.
- Terminar el broker o un módulo durante una operación.
- Comprobar que los módulos restantes siguen limitados y que el sistema falla de forma segura.

## 11. Estado

Zor Shield es una especificación de trabajo. No es un sandbox disponible ni una garantía de aislamiento hasta que existan implementaciones por plataforma, pruebas de escape y auditorías.
