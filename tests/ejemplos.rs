//! Pruebas de conformidad de los ejemplos canónicos (Etapa 0).
//!
//! El ejemplo `hola_mundo.zor` es el único ejemplo actual y debe
//! mantenerse exactamente como está en `docs/ESPECIFICACION.md`.

use std::fs;
use std::path::Path;

#[test]
fn hola_mundo_sigue_el_ejemplo_canonico() {
    let ruta = Path::new("ejemplos/hola_mundo.zor");
    let contenido = fs::read_to_string(ruta).expect("leer ejemplos/hola_mundo.zor");
    // Git puede materializar LF como CRLF en Windows; compara el contenido lógico.
    let contenido = contenido.replace("\r\n", "\n");
    assert_eq!(contenido, "mostrar \"Hola, mundo desde Zor\"\n");
}
