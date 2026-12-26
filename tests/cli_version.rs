//! Pruebas de integración de la CLI `zorc` (Etapa 0).
//!
//! Solo `--version` y `--help` funcionan. Los comandos `nuevo`,
//! `compilar` y `ejecutar` deben fallar de forma clara hasta la Etapa 4,
//! sin fingir que compilan o ejecutan.

use std::process::Command;

fn zorc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
}

#[test]
fn version_muestra_implementacion_y_especificacion() {
    let salida = zorc().arg("--version").output().expect("ejecutar zorc");
    assert!(salida.status.success());
    let texto = String::from_utf8_lossy(&salida.stdout);
    assert!(texto.contains("zorc 0.3.0"), "{texto}");
    assert!(texto.contains("3.0.0"), "{texto}");
}

#[test]
fn ayuda_menciona_los_comandos_objetivo() {
    let salida = zorc().arg("--help").output().expect("ejecutar zorc");
    assert!(salida.status.success());
    let texto = String::from_utf8_lossy(&salida.stdout);
    assert!(texto.contains("compilar"), "{texto}");
    assert!(texto.contains("ejecutar"), "{texto}");
}

#[test]
fn compilar_todavia_no_esta_implementado() {
    let salida = zorc()
        .args(["compilar", "ejemplos/hola_mundo.zor"])
        .output()
        .expect("ejecutar zorc");
    assert!(!salida.status.success());
    let texto = String::from_utf8_lossy(&salida.stderr);
    assert!(texto.contains("no implementado"), "{texto}");
}

#[test]
fn comando_desconocido_falla_con_ayuda() {
    let salida = zorc().arg("inexistente").output().expect("ejecutar zorc");
    assert!(!salida.status.success());
}
