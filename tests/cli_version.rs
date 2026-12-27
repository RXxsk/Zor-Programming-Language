//! Pruebas de integración de la CLI `zorc`: versión, ayuda y uso.
//!
//! La Etapa 4 implementa `nuevo`, `compilar` y `ejecutar`; sus
//! pruebas end-to-end viven en `tests/cli_etapa4.rs`.

use std::process::Command;

fn zorc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
}

#[test]
fn version_muestra_implementacion_y_especificacion() {
    let salida = zorc().arg("--version").output().expect("ejecutar zorc");
    assert!(salida.status.success());
    let texto = String::from_utf8_lossy(&salida.stdout);
    assert!(texto.contains("zorc 0.11.0"), "{texto}");
    assert!(texto.contains("3.0.0"), "{texto}");
}

#[test]
fn ayuda_menciona_los_comandos_y_las_opciones() {
    let salida = zorc().arg("--help").output().expect("ejecutar zorc");
    assert!(salida.status.success());
    let texto = String::from_utf8_lossy(&salida.stdout);
    assert!(texto.contains("nuevo"), "{texto}");
    assert!(texto.contains("compilar"), "{texto}");
    assert!(texto.contains("ejecutar"), "{texto}");
    assert!(texto.contains("--conceder"), "{texto}");
    assert!(texto.contains("Códigos de salida"), "{texto}");
}

#[test]
fn comando_desconocido_falla_con_ayuda_y_codigo_de_uso() {
    let salida = zorc().arg("inexistente").output().expect("ejecutar zorc");
    assert_eq!(salida.status.code(), Some(2));
}

#[test]
fn sin_comando_es_error_de_uso() {
    let salida = zorc().output().expect("ejecutar zorc");
    assert_eq!(salida.status.code(), Some(2));
}
