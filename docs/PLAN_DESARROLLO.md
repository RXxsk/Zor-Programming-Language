# Plan de desarrollo de Zor

Este plan define etapas verificables. La seguridad se incorpora desde el diseño, no al final. Ninguna tarea se considera completada solo por estar documentada.

## Etapa 0 — Base del repositorio
- [x] Documentación fundacional.
- [x] Diseño inicial de memoria segura.
- [x] Diseño inicial de seguridad por capacidades y Zor Shield.
- [x] Licencia y política de contribución.
- [x] Estructura Cargo, versiones, formato, lint y CI.

## Etapa 1 — Especificación formal
- [x] Gramática léxica y sintáctica.
- [x] Comentarios, cadenas, escapes e identificadores.
- [x] Mutabilidad, ámbitos y tipos.
- [x] Propiedad, movimientos, préstamos y duración de referencias.
- [x] Precedencia y asociatividad.
- [x] Errores y concurrencia sin data races.
- [x] Manifiesto de capacidades y denegación por defecto.
- [x] Límites de confianza y módulos que requieren procesos aislados.
- [x] Ejemplos y pruebas de conformidad.

## Etapa 2 — Frontend seguro
- [x] Lexer, indentación, parser y AST.
- [x] Diagnósticos.
- [x] Análisis semántico y de tipos.
- [x] Comprobador de propiedad/préstamos.
- [x] Comprobador de capacidades.
- [x] Pruebas positivas y negativas.

## Etapa 3 — Runtime
- [x] ZorVal y política Move/Clone.
- [x] Operaciones y conversiones con límites.
- [x] Variables, ámbitos, tareas y control de flujo.
- [x] APIs con capacidades explícitas.
- [x] Errores tipados y pruebas de memoria/recursos/concurrencia.

## Etapa 4 — Backend y CLI
- [x] Generación de Rust seguro.
- [x] Bloquear `unsafe` no autorizado.
- [x] Integración segura con rustc/Cargo.
- [x] `zorc nuevo`, `compilar`, `ejecutar`, `--version`.
- [x] Pruebas end-to-end.

## Etapa 5 — Zor Shield
- [x] Manifiesto de módulos y capacidades.
- [x] Broker de capacidades de mínimo privilegio.
- [x] IPC tipado, validado y limitado.
- [x] Supervisor de procesos y límites de recursos.
- [ ] Adaptadores Linux, Windows y macOS. (Parcial: Linux aplica
  sandbox fuerte desde 0.9.0 —Landlock y seccomp en el trabajador,
  con pruebas de contención— cuando el kernel ofrece Landlock;
  Windows/macOS siguen sin sandbox implementado ni probado y
  exigir aislamiento fuerte allí falla de forma cerrada. Véase
  `docs/ETAPA_5.md`.)
- [x] Pruebas de acceso denegado, contención y escape.
- [x] Degradación segura si el sandbox no está disponible.

## Etapa 6 — Biblioteca y cadena de suministro
- [x] Archivos con permisos y rutas delimitadas.
- [x] HTTP con TLS, timeout y límites. (`https://` con verificación
  de certificado y host vía rustls desde 0.9.0, en runtime y broker;
  el ejecutable generado lo rechaza de forma cerrada. Véase
  docs/ETAPA_6.md y docs/DEPENDENCIAS.md.)
- [x] Tiempo, colecciones y concurrencia. (`esperar`, `agregar` y
  `contiene`, y canales acotados con transferencia de propiedad
  `crear_canal`/`enviar`/`recibir`/`cerrar_canal` en el cierre de
  parciales de la Etapa 6, `zorc` 0.8.0; véase docs/ETAPA_6.md.)
- [x] Criptografía de alto nivel mediante bibliotecas revisadas.
  (Desde 0.9.0: SHA-256, HMAC, XChaCha20-Poly1305 y aleatorio
  seguro, en runtime y modo aislado; el ejecutable generado falla
  de forma cerrada. Véase docs/DEPENDENCIAS.md.)
- [x] Gestor de paquetes, lockfile, hashes y procedencia. (La
  importación de tareas con `usar <paquete>` se cerró en 0.8.0.)
- [x] Firmas de paquetes/actualizaciones y SBOM. (SBOM CycloneDX
  con el árbol completo de dependencias y firma Ed25519 de
  `zor.lock` desde 0.9.0; firma de artefactos y actualizaciones
  firmadas en la Etapa 9, 0.11.0.)
- [x] Auditoría de dependencias.

## Etapa 7 — Calidad y auditoría
- [x] Fuzzing de lexer, parser, runtime, deserialización e IPC.
- [x] Pruebas de regresión.
- [x] Análisis estático y revisión de dependencias.
- [ ] Auditoría externa antes de recomendar Zor para sistemas sensibles.
  (Sin realizar: la Etapa 7 hizo auditoría interna y preparó el
  paquete para un tercero en docs/AUDITORIA.md; Zor no se recomienda
  para sistemas sensibles hasta completarla. Véase docs/ETAPA_7.md.)
- [x] Publicar alcance, resultados y limitaciones.
- [x] Política de reporte y respuesta a vulnerabilidades.

## Etapa 8 — Zor Studio
- [x] Editor, abrir/guardar, consola e integración CLI.
  (En la rama: editor de terminal `zorc studio`, servidor LSP
  `zorc studio --lsp`, formateador `zorc formatear` y gramática
  TextMate. La IDE gráfica de Main se incorporó a la rama en la
  reconciliación del 2026-12-26; fusionar la rama en Main sigue
  pendiente de autorización. Ver docs/ETAPA_8.md y
  docs/RECONCILIACION.md.)
- [x] Mostrar permisos y diagnósticos de seguridad.
- [x] Pruebas.

## Etapa 9 — Distribución
- [ ] Builds reproducibles. (Parcial: release con `--locked`, sin
  incremental, `SOURCE_DATE_EPOCH`, rutas remapeadas y empaquetado
  tar determinista probado byte a byte; reproducibilidad bit a bit
  del binario entre máquinas/toolchains no demostrada. Véase
  docs/ETAPA_9.md.)
- [ ] Instaladores y paquetes por plataforma. (Parcial: paquete
  `.tar` por plataforma e instalación local verificada, probados
  en Linux; sin instaladores .msi/.pkg/.deb/.rpm y sin probar en
  Windows/macOS.)
- [x] Firma de artefactos y actualizaciones. (Ed25519 sobre
  manifiesto y checksums del paquete; manifiesto de actualización
  firmado con rechazo de alteraciones y degradaciones. Proceso
  local, sin publicar nada.)
- [x] Documentación y versionado. (docs/DISTRIBUCION.md y
  docs/ETAPA_9.md; `zorc` 0.11.0, sin saltar a 1.0.0 mientras
  queden los parciales documentados.)

## Criterios de cierre
Cada etapa requiere implementación, pruebas y documentación coherente. Registrar plataformas realmente probadas. No anunciar seguridad, aislamiento o auditoría fuera del alcance demostrado.
