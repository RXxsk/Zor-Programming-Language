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
