//! Permisos del runtime: verificación de capacidades antes de acceder
//! a recursos.
//!
//! Diseño en `docs/RUNTIME.md` y `docs/SEGURIDAD.md`: denegación por
//! defecto; las APIs de sistema reciben handles o contextos de capacidad
//! explícitos, no permisos globales implícitos.
//! Implementación: Etapa 3 (Runtime).
