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
    let path = format!(
        "{}/zor-cli-missing-{}-{}.zor",
        std::env::temp_dir().display(),
        std::process::id(),
        std::thread::current().name().unwrap_or("test")
    );
    let _ = std::fs::remove_file(&path);

    let output = run_zorc(&["analizar", &path]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("No se pudo leer"));
}
