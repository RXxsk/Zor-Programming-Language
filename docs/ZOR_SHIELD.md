# Zor Shield: aislamiento y capacidades

**Estado (`zorc` 0.9.0):** implementado y probado en Linux como
separación de proceso con broker de capacidades, IPC validado y
límites del supervisor, con sandbox del SO (Landlock + seccomp)
cuando el kernel ofrece Landlock. En Windows/macOS no hay sandbox
todavía y **no** está auditado externamente.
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
  declarados (HTTP en claro y HTTPS con TLS verificado). El hijo
  nunca toca el sistema de archivos ni abre sockets. Cámara,
  micrófono, pantalla y `proceso.crear` se siguen denegando aunque
  se declaren y concedan.
- **IPC tipado, validado y limitado**: marcos con longitud acotada,
  mensajes tipados sin canal de comandos ni de handles, validación
  estricta de cada marco, límites de tamaño, número y ritmo. Solo
  valores serializables cruzan la frontera; los préstamos, nunca.
- **Adaptadores de plataforma**: declaran qué controles aplica cada
  sistema operativo. Desde 0.9.0 Linux aplica Landlock y seccomp en
  el trabajador si el kernel ofrece Landlock; Windows
  (AppContainer/ACL/Job Objects) y macOS (sandbox/entitlements)
  siguen sin implementar y no se finge que estén activos.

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
