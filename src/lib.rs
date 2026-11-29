//! Zor: biblioteca del compilador `zorc`.
//!
//! Etapa 0: estructura base. Los módulos del frontend, el runtime y
//! Zor Shield son esqueletos documentados; su implementación corresponde
//! a las etapas 1 a 8 del plan en `docs/PLAN_DESARROLLO.md`.
//!
//! Principio de precisión del README: no presentar una característica
//! como implementada, probada o auditada sin evidencia en el repositorio.

#![forbid(unsafe_code)]

pub mod ast;
pub mod capabilities;
pub mod codegen;
pub mod lexer;
pub mod ownership;
pub mod parser;
pub mod runtime;
pub mod semantic;
pub mod shield;
pub mod studio;

/// Versión de la implementación (crate `zorc`).
pub const VERSION_IMPLEMENTACION: &str = "0.1.0";
/// Versión de referencia del diseño del lenguaje Zor.
pub const VERSION_ESPECIFICACION: &str = "3.0.0";

/// Cadena de versión que muestra `zorc --version`.
#[must_use]
pub fn version() -> String {
    format!("zorc {VERSION_IMPLEMENTACION} (especificación Zor {VERSION_ESPECIFICACION})")
}

/// Texto de ayuda de la CLI. Describe la interfaz objetivo; los comandos
/// `nuevo`, `compilar` y `ejecutar` se implementan en la Etapa 4.
#[must_use]
pub fn ayuda() -> &'static str {
    "zorc — compilador de Zor

Uso:
    zorc --version
    zorc --help
    zorc nuevo <nombre>
    zorc compilar <archivo.zor>
    zorc ejecutar <archivo.zor>

Etapa actual: 0 (estructura base). Los comandos nuevo, compilar y
ejecutar todavía no están implementados; véase docs/PLAN_DESARROLLO.md."
}

/// Mensaje honesto para un comando todavía no implementado.
#[must_use]
pub fn no_implementado(comando: &str, etapa: u8) -> String {
    format!("{comando}: no implementado aún (Etapa {etapa} del plan de desarrollo)")
}

#[cfg(test)]
mod pruebas {
    use super::{ayuda, no_implementado, version, VERSION_ESPECIFICACION, VERSION_IMPLEMENTACION};

    #[test]
    fn la_version_indica_implementacion_y_especificacion() {
        assert_eq!(VERSION_IMPLEMENTACION, "0.1.0");
        assert_eq!(VERSION_ESPECIFICACION, "3.0.0");
        assert!(version().contains("zorc 0.1.0"));
        assert!(version().contains("3.0.0"));
    }

    #[test]
    fn la_ayuda_menciona_los_comandos_objetivo() {
        assert!(ayuda().contains("nuevo"));
        assert!(ayuda().contains("compilar"));
        assert!(ayuda().contains("ejecutar"));
    }

    #[test]
    fn un_comando_pendiente_no_finge_exito() {
        assert!(no_implementado("compilar", 4).contains("no implementado"));
    }
}
