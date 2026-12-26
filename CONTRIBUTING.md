# Cómo contribuir a Zor

Gracias por querer contribuir. Zor es un lenguaje en desarrollo; la
documentación fundacional está en `docs/` y el plan de trabajo en
`docs/PLAN_DESARROLLO.md`. Lee ambos antes de proponer cambios.

## Reglas básicas

1. **No toques `main` directamente.** Trabaja siempre en una rama
   `feature/<tema>` creada desde `main` y abre un pull request.
2. **Sigue el plan por etapas.** No implementes una etapa posterior sin
   haber completado la anterior, y no marques una tarea como hecha solo
   por estar documentada: cada etapa requiere implementación, pruebas y
   documentación coherente.
3. **Precisión ante todo.** Distingue entre diseñado, implementado,
   probado y auditado (véase el README). No presentes una característica
   como implementada, probada o auditada sin evidencia en el repositorio.
4. **Seguridad por defecto.** Denegación por defecto y mínimo privilegio.
   No uses `unsafe` para eludir restricciones de Zor; el código generado
   desde Zor ordinario no debe contener `unsafe` no autorizado. Véase
   `docs/SEGURIDAD.md` y `docs/MODELO_MEMORIA.md`.
5. **Español latino** en la sintaxis de Zor, la documentación y los
   mensajes visibles. Los identificadores de código siguen las
   convenciones de Rust.

## Antes de abrir un pull request

```sh
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo run --release --example fuzzing_extendido -- 20261226 200000
```

El CI ejecuta lo mismo en Linux, Windows y macOS. Si el CI falla, el
cambio no está listo.

## Estilo de código

- Rust 1.75 o superior, edición 2021.
- Formato con `rustfmt` (`rustfmt.toml` en la raíz).
- Sin dependencias nuevas sin revisarlas: la cadena de suministro se
  gestiona en la Etapa 6 (lockfile, hashes y procedencia).
- No ejecutes scripts de dependencias con privilegios elevados.
- No incluyas secretos, tokens ni credenciales en ningún commit.

## Reportar vulnerabilidades

No abras un issue público con detalles de una vulnerabilidad. Sigue la
política de reporte y respuesta de [SECURITY.md](SECURITY.md):
contacta al autor del lenguaje, A. Vambella Dev, por un canal
privado y describe el alcance, los pasos para reproducirla y el impacto
sin incluir datos sensibles.

## Licencia

Al contribuir aceptas que tu aportación se publique bajo la licencia MIT
del repositorio (`LICENSE`).
