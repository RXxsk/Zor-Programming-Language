//! Zor: biblioteca del compilador `zorc`.
//!
//! Etapa 4: frontend seguro (Etapa 2), runtime intérprete
//! (Etapa 3) y backend con generación de Rust seguro y CLI
//! (`nuevo`, `compilar`, `ejecutar`, `--version`) implementados según
//! la especificación formal de la Etapa 1 (`docs/ESPECIFICACION.md`).
//! La API de ejecución vive en [`runtime`] y la de generación en
//! [`codegen`]. Todavía no hay Zor Shield (Etapa 5): un ejecutable
//! generado corre con los permisos del usuario, sin aislamiento
//! fuerte.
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
pub const VERSION_IMPLEMENTACION: &str = "0.4.0";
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

/// Texto de ayuda de la CLI (Etapa 4).
#[must_use]
pub fn ayuda() -> &'static str {
    "zorc — compilador de Zor

Uso:
    zorc --version
    zorc --help
    zorc nuevo <nombre>
    zorc compilar <archivo.zor> [-o <salida>] [--emitir-rust <ruta>]
                 [--manifiesto <ruta>] [--conceder <capacidad>]...
    zorc ejecutar <archivo.zor> [--manifiesto <ruta>]
                 [--conceder <capacidad>]...

Comandos:
    nuevo       Crea un proyecto nuevo (principal.zor y
                manifiesto.zor) sin sobrescribir nada.
    compilar    Analiza el programa, genera Rust seguro y lo
                compila con rustc a un ejecutable. Sin -o, la
                salida es el nombre del archivo sin extensión, en
                el directorio actual.
    ejecutar    Ejecuta el programa con el runtime intérprete,
                sin compilarlo a ejecutable.

Capacidades: si junto al archivo hay un manifiesto.zor, se usa
para declarar capacidades (o el indicado con --manifiesto).
Declarar no concede: ninguna capacidad se concede por defecto;
--conceder la concede de forma explícita (p. ej.
--conceder tiempo.consultar). Un ejecutable generado corre con
los permisos del usuario: no es un sandbox (Zor Shield, Etapa 5).

Códigos de salida: 0 éxito; 1 error de análisis, compilación o
ejecución; 2 error de uso."
}

#[cfg(test)]
mod pruebas {
    use super::{
        analizar, analizar_con_manifiesto, ayuda, version, VERSION_ESPECIFICACION,
        VERSION_IMPLEMENTACION,
    };

    #[test]
    fn la_version_indica_implementacion_y_especificacion() {
        assert_eq!(VERSION_IMPLEMENTACION, "0.4.0");
        assert_eq!(VERSION_ESPECIFICACION, "3.0.0");
        assert!(version().contains("zorc 0.4.0"));
        assert!(version().contains("3.0.0"));
    }

    #[test]
    fn la_ayuda_menciona_los_comandos_objetivo() {
        assert!(ayuda().contains("nuevo"));
        assert!(ayuda().contains("compilar"));
        assert!(ayuda().contains("ejecutar"));
    }

    #[test]
    fn la_ayuda_documenta_opciones_y_codigos_de_salida() {
        assert!(ayuda().contains("--conceder"));
        assert!(ayuda().contains("Códigos de salida"));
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
