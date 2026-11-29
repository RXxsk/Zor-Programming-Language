//! Runtime de Zor.
//!
//! Diseño en `docs/RUNTIME.md`: valores dinámicos, operaciones y APIs
//! acotadas, con capacidades explícitas y sin accesos globales implícitos.
//! Implementación: Etapa 3 (Runtime).

pub mod builtins;
pub mod permissions;
pub mod value;
