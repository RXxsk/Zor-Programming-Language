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
- [ ] Adaptadores Linux, Windows y macOS. (Parcial en la Etapa 5:
  adaptadores con detección y degradación segura; Linux aplica
  separación de proceso, broker y límites, pero ningún sistema
  operativo aplica todavía su sandbox fuerte y Windows/macOS no
  están implementados ni probados. Véase `docs/ETAPA_5.md`.)
- [x] Pruebas de acceso denegado, contención y escape.
- [x] Degradación segura si el sandbox no está disponible.

## Etapa 6 — Biblioteca y cadena de suministro
- [x] Archivos con permisos y rutas delimitadas.
- [ ] HTTP con TLS, timeout y límites. (Parcial: HTTP en claro con
  timeout, límites y destinos declarados; sin TLS —`https://` se
  rechaza de forma cerrada— hasta introducir una biblioteca revisada.
  Véase docs/ETAPA_6.md.)
- [x] Tiempo, colecciones y concurrencia. (`esperar`, `agregar` y
  `contiene`, y canales acotados con transferencia de propiedad
  `crear_canal`/`enviar`/`recibir`/`cerrar_canal` en el cierre de
  parciales de la Etapa 6, `zorc` 0.8.0; véase docs/ETAPA_6.md.)
- [ ] Criptografía de alto nivel mediante bibliotecas revisadas.
  (Sin implementar: cero dependencias externas en esta etapa; no se
  implementan primitivas a mano como seguridad.)
- [x] Gestor de paquetes, lockfile, hashes y procedencia. (La
  importación de tareas con `usar <paquete>` se cerró en 0.8.0.)
- [ ] Firmas de paquetes/actualizaciones y SBOM. (Parcial: SBOM
  CycloneDX de `zorc` y del proyecto implementado; firmas no, sin
  biblioteca revisada. Un hash no es una firma.)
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
- [ ] Editor, abrir/guardar, consola e integración CLI.
- [ ] Mostrar permisos y diagnósticos de seguridad.
- [ ] Pruebas.

## Etapa 9 — Distribución
- [ ] Builds reproducibles.
- [ ] Instaladores y paquetes por plataforma.
- [ ] Firma de artefactos y actualizaciones.
- [ ] Documentación y versionado.

## Criterios de cierre
Cada etapa requiere implementación, pruebas y documentación coherente. Registrar plataformas realmente probadas. No anunciar seguridad, aislamiento o auditoría fuera del alcance demostrado.
