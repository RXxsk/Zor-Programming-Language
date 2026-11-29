# Plan de desarrollo de Zor

Este plan define etapas verificables. La seguridad se incorpora desde el diseño, no al final. Ninguna tarea se considera completada solo por estar documentada.

## Etapa 0 — Base del repositorio
- [x] Documentación fundacional.
- [x] Diseño inicial de memoria segura.
- [x] Diseño inicial de seguridad por capacidades y Zor Shield.
- [ ] Licencia y política de contribución.
- [ ] Estructura Cargo, versiones, formato, lint y CI.

## Etapa 1 — Especificación formal
- [ ] Gramática léxica y sintáctica.
- [ ] Comentarios, cadenas, escapes e identificadores.
- [ ] Mutabilidad, ámbitos y tipos.
- [ ] Propiedad, movimientos, préstamos y duración de referencias.
- [ ] Precedencia y asociatividad.
- [ ] Errores y concurrencia sin data races.
- [ ] Manifiesto de capacidades y denegación por defecto.
- [ ] Límites de confianza y módulos que requieren procesos aislados.
- [ ] Ejemplos y pruebas de conformidad.

## Etapa 2 — Frontend seguro
- [ ] Lexer, indentación, parser y AST.
- [ ] Diagnósticos.
- [ ] Análisis semántico y de tipos.
- [ ] Comprobador de propiedad/préstamos.
- [ ] Comprobador de capacidades.
- [ ] Pruebas positivas y negativas.

## Etapa 3 — Runtime
- [ ] ZorVal y política Move/Clone.
- [ ] Operaciones y conversiones con límites.
- [ ] Variables, ámbitos, tareas y control de flujo.
- [ ] APIs con capacidades explícitas.
- [ ] Errores tipados y pruebas de memoria/recursos/concurrencia.

## Etapa 4 — Backend y CLI
- [ ] Generación de Rust seguro.
- [ ] Bloquear `unsafe` no autorizado.
- [ ] Integración segura con rustc/Cargo.
- [ ] `zorc nuevo`, `compilar`, `ejecutar`, `--version`.
- [ ] Pruebas end-to-end.

## Etapa 5 — Zor Shield
- [ ] Manifiesto de módulos y capacidades.
- [ ] Broker de capacidades de mínimo privilegio.
- [ ] IPC tipado, validado y limitado.
- [ ] Supervisor de procesos y límites de recursos.
- [ ] Adaptadores Linux, Windows y macOS.
- [ ] Pruebas de acceso denegado, contención y escape.
- [ ] Degradación segura si el sandbox no está disponible.

## Etapa 6 — Biblioteca y cadena de suministro
- [ ] Archivos con permisos y rutas delimitadas.
- [ ] HTTP con TLS, timeout y límites.
- [ ] Tiempo, colecciones y concurrencia.
- [ ] Criptografía de alto nivel mediante bibliotecas revisadas.
- [ ] Gestor de paquetes, lockfile, hashes y procedencia.
- [ ] Firmas de paquetes/actualizaciones y SBOM.
- [ ] Auditoría de dependencias.

## Etapa 7 — Calidad y auditoría
- [ ] Fuzzing de lexer, parser, runtime, deserialización e IPC.
- [ ] Pruebas de regresión.
- [ ] Análisis estático y revisión de dependencias.
- [ ] Auditoría externa antes de recomendar Zor para sistemas sensibles.
- [ ] Publicar alcance, resultados y limitaciones.
- [ ] Política de reporte y respuesta a vulnerabilidades.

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
