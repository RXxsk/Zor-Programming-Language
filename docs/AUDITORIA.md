# Paquete de auditoría externa de Zor

Estado: preparado en la Etapa 7 y actualizado en 0.9.0 (TLS,
criptografía, firmas y sandbox Linux con dependencias revisadas)
para que un tercero independiente audite Zor. **La auditoría
externa todavía no se ha realizado** y Zor no se recomienda para
sistemas sensibles hasta completarla y atender sus hallazgos
(Etapa 7 del [plan de desarrollo](PLAN_DESARROLLO.md), sin marcar).

## Alcance propuesto

Código en la rama `feature/plan-desarrollo-zor`, con `unsafe`
prohibido en el código propio y dependencias revisadas desde 0.9.0
(ver [DEPENDENCIAS.md](DEPENDENCIAS.md); las dependencias sí
contienen `unsafe` interno):

| Superficie | Archivos | Qué revisar |
|---|---|---|
| Frontend | `src/lexer.rs`, `src/parser.rs`, `src/semantic.rs`, `src/ownership.rs`, `src/capabilities.rs` | Entrada hostil: límites de anidamiento/cadena, diagnósticos, propiedad/préstamos, capacidades denegadas por defecto |
| Runtime | `src/runtime/` | Move/Clone, límites (pasos, llamadas, profundidad de valor, texto), errores tipados, concurrencia sin data races |
| Backend y CLI | `src/codegen.rs`, `src/main.rs` | Rust generado sin `unsafe`, invocación de `rustc` con argumentos separados, lectura acotada, directorio temporal |
| Zor Shield | `src/shield/` | Supervisor, broker declarado ∩ concedido, IPC tipado/validado/limitado, sandbox Linux Landlock+seccomp, fallo cerrado sin aislamiento fuerte |
| Biblioteca | `src/biblioteca.rs`, `src/cripto.rs` | Archivos delimitados por raíz (symlinks, TOCTOU), HTTP/HTTPS con TLS verificado a destinos declarados, criptografía de alto nivel, límites y timeout |
| Cadena de suministro | `src/paquetes.rs`, `src/dependencias.rs` | Paquetes locales, `zor.lock` con firma Ed25519 opcional/obligatoria según manifiesto, SBOM CycloneDX con árbol de dependencias |

Fuera de alcance por no existir todavía: sandbox de Windows/macOS
(AppContainer, sandbox de macOS), namespaces/cgroups en Linux,
firmas de actualizaciones, Zor Studio y distribución (Etapas 8–9).
El ejecutable generado no enlaza TLS ni criptografía y falla de
forma cerrada en esas operaciones.

## Modelo de amenazas

El de [SEGURIDAD.md](SEGURIDAD.md): entrada maliciosa, programa que
intenta capacidades no concedidas, abuso del IPC, agotamiento de
recursos y errores que deben propagarse sin tumbar al supervisor.
Fuera de la garantía: kernel/hipervisor comprometidos, acceso
físico, administrador hostil, código nativo comprometido dentro del
trabajador en Windows/macOS o sin Landlock, y ejecutables
generados, que corren con los permisos del usuario.

## Cómo reproducir

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo run --release --example fuzzing_extendido -- 20261226 200000
./target/release/examples/fuzzing_extendido 777 1000000
zorc --version        # zorc 0.7.0 (especificación Zor 3.0.0)
zorc sbom             # SBOM CycloneDX con el árbol de dependencias
cargo tree            # solo zorc
```

Resultados internos de referencia (Linux, Etapa 7): suite completa
en verde, 1 200 000 iteraciones de fuzzing determinista sin
hallazgos de campaña y siete hallazgos de auditoría interna
corregidos con regresión, detallados en [ETAPA_7.md](ETAPA_7.md).
Eso es evidencia interna, no sustituye la auditoría externa.

## Qué se espera del auditor

Hallazgos con severidad, superficie, pasos de reproducción mínimos
y recomendación; confirmación o refutación de los residuales
declarados (TOCTOU en rutas delimitadas, DNS sin fijar IP,
directorio temporal predecible con creación atómica); y opinión
explícita sobre si Zor puede recomendarse para sistemas sensibles y
bajo qué condiciones. Reporte de vulnerabilidades según
[../SECURITY.md](../SECURITY.md).
