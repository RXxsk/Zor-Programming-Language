# Seguridad de Zor

**Estado (`zorc` 0.9.0):** frontend seguro, runtime con capacidades
explícitas, backend de Rust seguro, Zor Shield con broker e IPC
validado y sandbox Linux (Landlock + seccomp) cuando el kernel lo
ofrece, biblioteca con archivos delimitados, HTTP/HTTPS con TLS
verificado a destinos declarados y criptografía de alto nivel,
gestor de paquetes locales con `zor.lock` firmable (Ed25519) y SBOM
con el árbol de dependencias, y calidad con fuzzing determinista y
auditoría interna, probados en Linux. Sin sandbox en Windows/macOS,
sin TLS ni criptografía en el ejecutable generado (fallo cerrado) y
**sin auditoría externa** (preparada en [AUDITORIA.md](AUDITORIA.md),
pendiente de realizar). Dependencias: [DEPENDENCIAS.md](DEPENDENCIAS.md).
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
fuera: código nativo comprometido dentro del trabajador en
Windows/macOS o sin Landlock (sin sandbox que lo contenga; en Linux
con sandbox queda contenido por Landlock/seccomp, sin namespaces ni
cgroups) y los ejecutables generados con `zorc compilar`, que
corren con los permisos del usuario.

## Matriz por plataforma

| Plataforma | Controles previstos | Estado en las Etapas 5–6 |
|---|---|---|
| Linux | Landlock, seccomp (namespaces/cgroups no) | Aplicados desde 0.9.0 si el kernel ofrece Landlock, con pruebas de contención; proceso, broker, límites y memoria vía `/proc` probados |
| Windows | AppContainer, ACL, Job Objects | No implementados ni probados; degradación segura |
| macOS | sandbox, entitlements | No implementados ni probados; degradación segura |

## Criterios de aceptación pendientes

Pruebas negativas, de contención y de escape del IPC y del broker
existen desde la Etapa 5, y fuzzing determinista del
frontend/manifiesto/IPC/`zor.lock`/runtime/codegen desde la Etapa 7
(1 200 000 iteraciones sin hallazgos de campaña; no es fuzzing con
cobertura). Siguen pendientes antes de cualquier uso sensible:
sandbox en Windows/macOS con su matriz probada, revocación de
capacidades en caliente y auditoría externa.
