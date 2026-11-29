//! Zor Shield: aislamiento y capacidades.
//!
//! Diseño en `docs/ZOR_SHIELD.md`: aislamiento lógico frente a aislamiento
//! fuerte (procesos separados con controles del SO). Separar funciones
//! dentro de un proceso no es una frontera fuerte.
//! Implementación: Etapa 5 (Zor Shield).

pub mod broker;
pub mod ipc;
pub mod platform;
