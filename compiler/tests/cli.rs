use std::process::Command;

fn run_zorc(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(arguments)
        .output()
        .expect("zorc debe poder iniciarse durante las pruebas")
}

#[test]
fn version_command_succeeds_without_extra_arguments() {
    let output = run_zorc(&["--version"]);
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("zorc "));
}

#[test]
fn version_command_rejects_extra_arguments() {
    let output = run_zorc(&["--version", "extra"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("no acepta argumentos adicionales"));
}

#[test]
fn analyze_command_requires_a_file_path() {
    let output = run_zorc(&["analizar"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Falta la ruta"));
}

#[test]
fn analyze_command_rejects_non_zor_extensions_before_reading() {
    let output = run_zorc(&["analizar", "archivo.txt"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("extensión .zor"));
}

#[test]
fn analyze_command_rejects_multiple_paths() {
    let output = run_zorc(&["analizar", "primero.zor", "segundo.zor"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("más de una ruta"));
}

#[test]
fn analyze_command_reports_a_missing_file_without_panicking() {
    let path = std::env::temp_dir().join(format!(
        "zor-cli-missing-{}.zor",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let path = path.to_string_lossy().into_owned();

    let output = run_zorc(&["analizar", &path]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("No se pudo leer"));
}

#[test]
fn analyze_command_accepts_a_valid_zor_program() {
    let path = std::env::temp_dir().join(format!(
        "zor-cli-valid-{}.zor",
        std::process::id()
    ));
    std::fs::write(&path, "definir saludo = \"Hola\"\\nmostrar saludo")
        .expect("debe poder escribirse el archivo temporal");
    let path_string = path.to_string_lossy().into_owned();

    let output = run_zorc(&["analizar", &path_string]);
    let _ = std::fs::remove_file(&path);

    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout)
        .contains("Análisis léxico, sintáctico, semántico"));
}

#[test]
fn analyze_command_reports_semantic_errors_with_source_location() {
    let path = std::env::temp_dir().join(format!(
        "zor-cli-invalid-{}.zor",
        std::process::id()
    ));
    std::fs::write(&path, "mostrar fantasma")
        .expect("debe poder escribirse el archivo temporal");
    let path_string = path.to_string_lossy().into_owned();

    let output = run_zorc(&["analizar", &path_string]);
    let _ = std::fs::remove_file(&path);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no está declarado"));
    assert!(stderr.contains("línea 1, columna 9"));
}
