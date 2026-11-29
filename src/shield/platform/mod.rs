//! Adaptadores de plataforma para Zor Shield.
//!
//! Los adaptadores se implementan y prueban por separado, porque los
//! mecanismos de sandbox varían por sistema operativo y versión.
//! Véase `docs/ZOR_SHIELD.md` y `docs/SEGURIDAD.md`.
//! Implementación: Etapa 5 (Zor Shield).

pub mod linux;
pub mod macos;
pub mod windows;
