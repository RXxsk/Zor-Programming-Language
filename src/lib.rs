//! Zor: biblioteca del compilador `zorc`.
//!
//! Etapa 2: frontend seguro implementado —lexer, parser, AST,
//! diagnósticos, análisis semántico y de tipos, comprobador de
//! propiedad/préstamos y comprobador de capacidades— según la
//! especificación formal de la Etapa 1 (`docs/ESPECIFICACION.md`).
//! Todavía no hay runtime (Etapa 3), backend ni CLI de compilación
//! (Etapa 4) ni Zor Shield (Etapa 5): analizar un programa no lo compila
//! ni lo ejecuta.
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

use ast::{Diagnostico, Programa};

/// Versión de la implementación (crate `zorc`).
pub const VERSION_IMPLEMENTACION: &str = "0.2.0";
/// Versión de referencia del diseño del lenguaje Zor.
pub const VERSION_ESPECIFICACION: &str = "3.0.0";

/// Analiza un programa Zor con el frontend completo: lexer, parser,
/// análisis semántico y de tipos, propiedad/préstamos y capacidades con
/// denegación por defecto (sin manifiesto, ninguna capacidad).
///
/// Devuelve el AST si el programa es válido según la especificación.
///
/// # Errores
///
/// Devuelve los diagnósticos de la primera fase que falle, con
/// categoría, mensaje, línea y columna.
#[allow(clippy::missing_errors_doc)]
pub fn analizar(fuente: &str) -> Result<Programa, Vec<Diagnostico>> {
    analizar_con_manifiesto(fuente, None)
}

/// Como [`analizar`], pero con el contenido de un `manifiesto.zor` que
/// declara las capacidades solicitadas (especificación §11).
///
/// # Errores
///
/// Devuelve los diagnósticos del manifiesto si es inválido, o los de la
/// primera fase del frontend que falle.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_con_manifiesto(
    fuente: &str,
    manifiesto: Option<&str>,
) -> Result<Programa, Vec<Diagnostico>> {
    let manifiesto = match manifiesto {
        Some(texto) => Some(capabilities::analizar_manifiesto(texto)?),
        None => None,
    };
    let programa = parser::analizar_sintaxis(fuente)?;
    semantic::analizar_semantica(&programa)?;
    ownership::analizar_propiedad(&programa)?;
    capabilities::comprobar_capacidades(&programa, manifiesto.as_ref())?;
    Ok(programa)
}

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

Etapa actual: 2 (frontend seguro: lexer, parser, análisis semántico,
propiedad/préstamos y capacidades, como biblioteca). Los comandos
nuevo, compilar y ejecutar todavía no están implementados; véase
docs/PLAN_DESARROLLO.md."
}

/// Mensaje honesto para un comando todavía no implementado.
#[must_use]
pub fn no_implementado(comando: &str, etapa: u8) -> String {
    format!("{comando}: no implementado aún (Etapa {etapa} del plan de desarrollo)")
}

#[cfg(test)]
mod pruebas {
    use super::{
        analizar, analizar_con_manifiesto, ayuda, no_implementado, version, VERSION_ESPECIFICACION,
        VERSION_IMPLEMENTACION,
    };

    #[test]
    fn la_version_indica_implementacion_y_especificacion() {
        assert_eq!(VERSION_IMPLEMENTACION, "0.2.0");
        assert_eq!(VERSION_ESPECIFICACION, "3.0.0");
        assert!(version().contains("zorc 0.2.0"));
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

    #[test]
    fn analizar_acepta_hola_mundo_y_rechaza_errores() {
        analizar("mostrar \"Hola, mundo desde Zor\"\n").expect("válido");
        assert!(analizar("mostrar no_existe\n").is_err());
    }

    #[test]
    fn analizar_con_manifiesto_habilita_tiempo() {
        let fuente = "definir ahora = tiempo_actual()\nmostrar ahora\n";
        assert!(analizar(fuente).is_err());
        let manifiesto = "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n";
        analizar_con_manifiesto(fuente, Some(manifiesto)).expect("con capacidad declarada");
    }
}
