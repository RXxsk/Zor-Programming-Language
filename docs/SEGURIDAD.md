# Seguridad de Zor

**Estado (cierre de parciales Etapa 6, `zorc` 0.8.0):** frontend seguro, runtime con
capacidades explícitas, backend de Rust seguro, Zor Shield como
separación de proceso con broker e IPC validado, biblioteca con
archivos delimitados y HTTP en claro a destinos declarados, gestor
de paquetes locales con `zor.lock` y SBOM, y calidad con fuzzing
determinista y auditoría interna, probados en Linux. Sin
aislamiento fuerte del sistema operativo, sin TLS, sin
criptografía de alto nivel, sin firmas y **sin auditoría externa**
(preparada en [AUDITORIA.md](AUDITORIA.md), pendiente de realizar).
Detalle: [ETAPA_7.md](ETAPA_7.md) y [ZOR_SHIELD.md](ZOR_SHIELD.md).
Reporte de vulnerabilidades: [../SECURITY.md](../SECURITY.md).

## Principios

- Denegación por defecto: ninguna capacidad sin declaración en el
  manifiesto **y** concesión explícita del entorno.
- Mínimo privilegio: cada operación con capacidad se autoriza una a
  una en el broker; denegar no tiene efectos secundarios.
- Fronteras reales o ninguna: si el aislamiento fuerte exigido no
  se puede aplicar, se falla de forma cerrada; jamás se simula un
  sandbox.
- Seguridad de memoria por construcción: propiedad y préstamos
  comprobados, `unsafe` prohibido en `zorc` y en el Rust generado.
- Validación en cada frontera: manifiesto, IPC, entrada y límites
  de recursos se validan antes de confiar.
- Fallos contenidos y observables: errores tipados, límites con
  diagnóstico y terminación del proceso trabajador sin tumbar al
  supervisor.
- Transparencia: Diseñado ≠ Implementado ≠ Probado ≠ Auditado.

## Modelo de amenazas

Dentro del alcance: entrada maliciosa, módulo o programa que intenta
usar capacidades no concedidas, abuso del canal IPC (marcos
malformados, sobredimensionados, inundación), agotamiento de
recursos (tiempo, salida, mensajes, memoria) y errores del programa
que deben propagarse sin tumbar al supervisor.

Fuera de la garantía del lenguaje: kernel o hipervisor
comprometidos, acceso físico, firmware malicioso, administrador
hostil, fallos de hardware y errores de lógica de negocio. También
fuera, por ahora: código nativo comprometido dentro del trabajador
(no hay sandbox del SO que lo contenga) y los ejecutables generados
con `zorc compilar`, que corren con los permisos del usuario.

## Matriz por plataforma

| Plataforma | Controles previstos | Estado en las Etapas 5–6 |
|---|---|---|
| Linux | namespaces, seccomp, Landlock | No aplicados; separación de proceso, broker, límites y memoria vía `/proc` probados |
| Windows | AppContainer, ACL, Job Objects | No implementados ni probados; degradación segura |
| macOS | sandbox, entitlements | No implementados ni probados; degradación segura |

## Criterios de aceptación pendientes

Pruebas negativas, de contención y de escape del IPC y del broker
existen desde la Etapa 5, y fuzzing determinista del
frontend/manifiesto/IPC/`zor.lock`/runtime/codegen desde la Etapa 7
(1 200 000 iteraciones sin hallazgos de campaña; no es fuzzing con
cobertura). Siguen pendientes antes de cualquier uso sensible:
sandbox real por plataforma con su matriz probada, revocación de
capacidades en caliente y auditoría externa.
