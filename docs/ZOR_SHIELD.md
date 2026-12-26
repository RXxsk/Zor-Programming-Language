# Zor Shield: aislamiento y capacidades

**Estado (Etapas 5–6, `zorc` 0.6.0):** implementado y probado en Linux
como separación de proceso con broker de capacidades, IPC validado
y límites del supervisor. **No** es aislamiento fuerte del sistema
operativo en ninguna plataforma todavía y **no** está auditado.
Detalle honesto de qué hay y qué no: [ETAPA_5.md](ETAPA_5.md) y
[ETAPA_6.md](ETAPA_6.md).

## Diseño

Zor Shield es la capa que ejecuta programas Zor con mínimo
privilegio. Sus componentes:

- **Manifiesto** (`manifiesto.zor`): declara módulos, tipo de proceso
  (`principal`/`aislado`), capacidades solicitadas con sus
  restricciones y límites de recursos. Declarar no concede.
- **Supervisor**: carga y valida el manifiesto, calcula la política
  efectiva (declarado ∩ concedido por el entorno), analiza el
  programa antes de crear ningún proceso y orquesta al trabajador
  con límites de tiempo, salida, mensajes y memoria.
- **Trabajador**: proceso hijo separado que interpreta el programa
  sin ninguna capacidad concedida localmente, con entorno limpio y
  directorio de trabajo controlado y vacío.
- **Broker de capacidades**: vive en el supervisor y atiende o
  deniega cada operación con capacidad una a una. Denegación por
  defecto: solo se atiende lo que la política efectiva permite y
  cuya API existe. Desde la Etapa 6 atiende `tiempo_actual` y
  `esperar` (`tiempo.consultar`), `leer_archivo`/`escribir_archivo`
  delimitados por la raíz declarada y `http_obtener` solo a destinos
  declarados (HTTP en claro; `https://` se rechaza sin TLS). El hijo
  nunca toca el sistema de archivos ni abre sockets. Cámara,
  micrófono, pantalla y `proceso.crear` se siguen denegando aunque
  se declaren y concedan.
- **IPC tipado, validado y limitado**: marcos con longitud acotada,
  mensajes tipados sin canal de comandos ni de handles, validación
  estricta de cada marco, límites de tamaño, número y ritmo. Solo
  valores serializables cruzan la frontera; los préstamos, nunca.
- **Adaptadores de plataforma**: declaran qué controles aplica cada
  sistema operativo. En esta etapa ninguno aplica sandbox del SO
  (namespaces/seccomp/Landlock en Linux, AppContainer/ACL/Job
  Objects en Windows, sandbox/entitlements en macOS): se detecta su
  presencia donde es viable sin `unsafe` ni dependencias, pero no
  se activan y no se finge que estén activos.

## Reglas que no se negocian

- Denegación por defecto y mínimo privilegio.
- Si una ejecución exige aislamiento fuerte y la plataforma no lo
  aplica, **fallo cerrado**: se rechaza ejecutar, nunca se degrada
  en silencio. Lo mismo si la política efectiva incluye capacidades
  que la especificación §12.2 reserva a proceso aislado con
  controles del SO.
- Ningún canal IPC ejecuta comandos arbitrarios ni pasa handles de
  dispositivo fuera del broker.
- Diseñado ≠ Implementado ≠ Probado ≠ Auditado: cada afirmación de
  este documento debe poder señalar su código y su prueba.

## Uso

```text
zorc ejecutar --aislado programa.zor [--manifiesto ruta]
             [--conceder capacidad]...
             [--exigir-aislamiento-fuerte] [--limite-tiempo-ms ms]
```

El modo por defecto de `ejecutar` y los ejecutables de `compilar`
no llevan Zor Shield. Véase [ETAPA_5.md](ETAPA_5.md) para la matriz
por plataforma, las amenazas no cubiertas y las pruebas.
