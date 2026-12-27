//! Núcleo local compartido por Zor Studio Android.
//!
//! Este crate delega análisis, generación y ejecución al compilador
//! oficial `zorc`. No contiene un parser ni un intérprete alternativos.
//! La capa JNI/Android expone esta API segura a Kotlin.

use std::sync::{Arc, Mutex};

use zorc::runtime::{
    ejecutar_con_opciones, EntradaSalida, ErrorEjecucion, OpcionesEjecucion,
};

/// Resultado de análisis del frontend oficial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoAnalisis {
    /// Indica que el programa superó todas las fases del frontend.
    pub valido: bool,
    /// Diagnósticos oficiales de Zor, en español y con ubicación.
    pub diagnosticos: Vec<String>,
}

/// Analiza una fuente con lexer, parser, semántica, tipos,
/// propiedad/préstamos y capacidades del compilador oficial.
#[must_use]
pub fn analizar(fuente: &str) -> ResultadoAnalisis {
    match zorc::analizar(fuente) {
        Ok(_) => ResultadoAnalisis {
            valido: true,
            diagnosticos: Vec::new(),
        },
        Err(errores) => ResultadoAnalisis {
            valido: false,
            diagnosticos: errores.into_iter().map(|error| error.to_string()).collect(),
        },
    }
}

/// Código Rust seguro generado por el backend oficial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoCompilacion {
    /// Código Rust generado para el programa.
    pub codigo_rust: String,
}

/// Analiza y genera código usando el backend real de Zor.
/// No invoca `rustc`: devuelve el artefacto Rust intermedio y no
/// afirma que exista un ejecutable nativo.
pub fn compilar_a_rust(fuente: &str) -> Result<ResultadoCompilacion, Vec<String>> {
    match zorc::codegen::generar_desde_fuente(
        fuente,
        None,
        &zorc::codegen::OpcionesGeneracion::default(),
    ) {
        Ok(codigo_rust) => Ok(ResultadoCompilacion { codigo_rust }),
        Err(errores) => Err(errores.into_iter().map(|error| error.to_string()).collect()),
    }
}

#[derive(Clone, Default)]
struct SalidaCompartida(Arc<Mutex<String>>);

impl EntradaSalida for SalidaCompartida {
    fn mostrar(&mut self, texto: &str) {
        if let Ok(mut salida) = self.0.lock() {
            salida.push_str(texto);
        }
    }

    fn pedir(&mut self, _mensaje: &str) -> Result<String, ErrorEjecucion> {
        Err(ErrorEjecucion::nuevo(
            "entrada",
            "la entrada interactiva todavía no está conectada a la consola Android",
        ))
    }
}

/// Resultado de ejecución del runtime oficial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoEjecucion {
    /// Salida producida por `mostrar`.
    pub salida: String,
    /// Error de compilación o ejecución, si ocurrió.
    pub error: Option<String>,
}

/// Ejecuta el programa localmente con el runtime oficial de Zor.
/// Por seguridad, no concede capacidades del sistema por defecto.
pub fn ejecutar(fuente: &str) -> ResultadoEjecucion {
    let salida = SalidaCompartida::default();
    let resultado = ejecutar_con_opciones(
        fuente,
        None,
        OpcionesEjecucion::default(),
        salida.clone(),
    );
    let texto = salida.0.lock().map(|valor| valor.clone()).unwrap_or_default();
    ResultadoEjecucion {
        salida: texto,
        error: resultado.err().map(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{analizar, compilar_a_rust, ejecutar};

    #[test]
    fn usa_el_frontend_oficial_para_aceptar_programas_validos() {
        let resultado = analizar("mostrar \"Hola desde Android\"\n");
        assert!(resultado.valido, "{:?}", resultado.diagnosticos);
        assert!(resultado.diagnosticos.is_empty());
    }

    #[test]
    fn devuelve_diagnosticos_reales_para_fuentes_invalidas() {
        let resultado = analizar("mostrar \"sin cerrar\n");
        assert!(!resultado.valido);
        assert!(!resultado.diagnosticos.is_empty());
        assert!(resultado.diagnosticos[0].contains("[lexico]"));
    }

    #[test]
    fn ejecuta_con_el_runtime_oficial_y_captura_la_salida() {
        let resultado = ejecutar("mostrar \"Hola desde Zor Studio\"\n");
        assert_eq!(resultado.salida, "Hola desde Zor Studio\n");
        assert_eq!(resultado.error, None);
    }

    #[test]
    fn genera_rust_seguro_con_el_backend_oficial() {
        let resultado = compilar_a_rust("mostrar \"Hola\"\n");
        let codigo = resultado.expect("el programa de prueba debe compilar");
        assert!(codigo.codigo_rust.contains("#![forbid(unsafe_code)]"));
        assert!(codigo.codigo_rust.contains("fn main"));
    }
}


// Las exportaciones JNI requieren atributos de símbolo externos. La excepción
// se limita a esta frontera ABI; el resto del crate conserva `unsafe_code = deny`.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod jni_bridge;
