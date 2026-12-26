# Política de seguridad de Zor

Zor está en desarrollo (`zorc` 0.7.0, especificación 3.0.0) y
**todavía no ha pasado una auditoría externa**: no se recomienda
para sistemas sensibles. Alcance, resultados internos y
limitaciones están publicados en [docs/ETAPA_7.md](docs/ETAPA_7.md),
[docs/SEGURIDAD.md](docs/SEGURIDAD.md) y
[docs/AUDITORIA.md](docs/AUDITORIA.md).

## Cómo reportar una vulnerabilidad

No abras un issue público con detalles de una vulnerabilidad.
Contacta al autor del lenguaje, **A. Vambella Dev**, por un canal
privado (p. ej. el reporte privado de vulnerabilidades de GitHub en
este repositorio, si está habilitado) e incluye:

- Superficie afectada (frontend, runtime, codegen/CLI, Zor Shield,
  biblioteca o paquetes) y versión de `zorc` (`zorc --version`).
- Pasos mínimos para reproducirla: programa `.zor`, manifiesto y
  comando exactos, sin datos sensibles ni secretos.
- Impacto observado (p. ej. capacidad usada sin concesión, escape
  de la raíz de archivos, aborto del proceso, agotamiento de
  recursos) y qué esperabas que pasara según la especificación.

## Respuesta

- Acuse de recibo y triaje con severidad en cuanto sea posible; al
  ser un proyecto personal, no se garantizan plazos concretos.
- Corrección en una rama, con caso de regresión en la suite y
  entrada en el historial de cambios, antes de publicar detalles.
- Divulgación coordinada: los detalles se publican cuando la
  corrección está disponible o de común acuerdo con quien reporta.
- Si el reporte afecta a un parcial ya declarado (sin sandbox del
  SO, sin TLS, sin criptografía, sin firmas), se responde indicando
  el estado publicado y si el hallazgo va más allá de ese alcance.

Gracias por ayudar a que Zor sea seguro por defecto.
