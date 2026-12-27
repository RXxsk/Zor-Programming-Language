//! Pruebas de la Etapa 8 (Zor Studio): LSP extremo a extremo,
//! formateador sobre los ejemplos, editor de terminal, permisos y
//! CLI. Sin GUI: la IDE gráfica de Main no se prueba aquí porque no
//! vive en la rama.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::Cursor;
use std::path::PathBuf;
use std::process::Command;

use zorc::studio::{diagnosticos, editor_terminal, formatear, informe_permisos, servir_lsp};

fn mensaje_lsp(cuerpo: &str) -> String {
    format!("Content-Length: {}\r\n\r\n{}", cuerpo.len(), cuerpo)
}

fn correr_lsp(entrada: &str) -> String {
    let mut salida: Vec<u8> = Vec::new();
    servir_lsp(Cursor::new(entrada.as_bytes().to_vec()), &mut salida).expect("LSP");
    String::from_utf8(salida).expect("salida UTF-8")
}

#[test]
fn lsp_initialize_diagnosticos_hover_completado_definicion_y_formato() {
    let fuente = "tarea saludar(nombre: Texto) -> Texto\\n    devolver nombre\\nmostrar saludar(\\\"Zor\\\")\\nmostrar no_existe\\n";
    let entrada = [
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#),
        mensaje_lsp(&format!(
            r#"{{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{{"textDocument":{{"uri":"file:///tmp/prueba.zor","languageId":"zor","version":1,"text":"{fuente}"}}}}}}"#
        )),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///tmp/prueba.zor"},"position":{"line":2,"character":10}}}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///tmp/prueba.zor"},"position":{"line":2,"character":0}}}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/definition","params":{"textDocument":{"uri":"file:///tmp/prueba.zor"},"position":{"line":2,"character":10}}}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":5,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///tmp/prueba.zor"},"options":{"tabSize":4,"insertSpaces":true}}}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":6,"method":"metodo/inventado","params":{}}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":7,"method":"shutdown"}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","method":"exit"}"#),
    ]
    .concat();
    let salida = correr_lsp(&entrada);
    assert!(salida.contains("hoverProvider"), "{salida}");
    assert!(salida.contains("publishDiagnostics"), "{salida}");
    assert!(
        salida.contains("no_existe") || salida.contains("semantica"),
        "{salida}"
    );
    assert!(
        salida.contains("tarea saludar"),
        "hover/definición: {salida}"
    );
    assert!(salida.contains("leer_archivo"), "completado: {salida}");
    assert!(salida.contains("-32601"), "método desconocido: {salida}");
}

#[test]
fn lsp_sobrevive_json_malformado_y_cabecera_sobredimensionada() {
    let entrada = [
        mensaje_lsp("{esto no es json"),
        mensaje_lsp(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#),
        mensaje_lsp(r#"{"jsonrpc":"2.0","method":"exit"}"#),
    ]
    .concat();
    let salida = correr_lsp(&entrada);
    assert!(salida.contains("-32700"), "{salida}");
    assert!(salida.contains("hoverProvider"), "sigue vivo: {salida}");
    // Cabecera sobredimensionada: termina sin pánico ni respuesta.
    let salida = correr_lsp("Content-Length: 999999999\r\n\r\n");
    assert_eq!(salida.len(), 0);
}

#[test]
fn formateador_idempotente_sobre_ejemplos_y_siguen_validos() {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ejemplos");
    let mut revisados = 0;
    for entrada in std::fs::read_dir(&raiz).expect("ejemplos") {
        let ruta = entrada.expect("entrada").path();
        if ruta.extension().is_some_and(|ext| ext == "zor")
            && ruta
                .file_name()
                .is_some_and(|nombre| nombre != "manifiesto.zor")
        {
            let fuente = std::fs::read_to_string(&ruta).expect("leer ejemplo");
            let una = formatear(&fuente);
            assert_eq!(una, formatear(&una), "idempotente: {}", ruta.display());
            // Los ejemplos con capacidades necesitan manifiesto; el
            // formateador no debe introducir diagnósticos nuevos de
            // indentación/sintaxis.
            let antes: Vec<&str> = diagnosticos(&fuente, None)
                .iter()
                .map(|d| d.categoria.nombre())
                .collect();
            let despues: Vec<&str> = diagnosticos(&una, None)
                .iter()
                .map(|d| d.categoria.nombre())
                .collect();
            assert_eq!(antes, despues, "semántica: {}", ruta.display());
            revisados += 1;
        }
    }
    assert!(revisados >= 9, "ejemplos revisados: {revisados}");
}

#[test]
fn editor_terminal_abre_edita_ejecuta_y_guarda() {
    let directorio = std::env::temp_dir().join(format!("zor-studio-{}", std::process::id()));
    std::fs::create_dir_all(&directorio).expect("temporal");
    let ruta = directorio.join("principal.zor");
    std::fs::write(&ruta, "mostrar \"antes\"\n").expect("semilla");
    let comandos =
        "e 1 mostrar \"Hola desde Studio\"\ndiagnosticos\npermisos\nejecutar\nguardar\nsalir\n";
    let mut salida: Vec<u8> = Vec::new();
    let guardado = editor_terminal(
        &ruta,
        Cursor::new(comandos.as_bytes().to_vec()),
        &mut salida,
    )
    .expect("editor");
    assert!(guardado);
    assert_eq!(
        std::fs::read_to_string(&ruta).expect("guardado"),
        "mostrar \"Hola desde Studio\"\n"
    );
    let texto = String::from_utf8(salida).expect("consola UTF-8");
    assert!(texto.contains("Sin diagnósticos"), "{texto}");
    assert!(texto.contains("denegación por defecto"), "{texto}");
    assert!(texto.contains("[consola] Hola desde Studio"), "{texto}");
    let _ = std::fs::remove_dir_all(&directorio);
}

#[test]
fn informe_permisos_muestra_restricciones_y_aislamiento() {
    let manifiesto = "aplicacion \"Demo\"\n    modulo Principal\n        proceso principal\n        permitir archivos.leer en \"datos\"\n    modulo Red\n        proceso aislado\n        permitir red.conectar a \"ejemplo.com\"\n";
    let informe = informe_permisos(Some(manifiesto)).expect("manifiesto válido");
    assert_eq!(informe.aplicacion.as_deref(), Some("Demo"));
    assert_eq!(informe.permisos.len(), 2);
    assert_eq!(informe.permisos[0].restriccion.as_deref(), Some("datos"));
    assert!(informe.permisos[1].exige_aislamiento);
    assert!(informe.permisos[1].proceso_aislado);
    assert!(informe
        .notas
        .iter()
        .any(|nota| nota.contains("Declarar no es conceder")));
}

#[test]
fn cli_formatear_y_verificar() {
    let directorio = std::env::temp_dir().join(format!("zor-formatear-{}", std::process::id()));
    std::fs::create_dir_all(&directorio).expect("temporal");
    let ruta = directorio.join("a.zor");
    std::fs::write(&ruta, "mostrar \"x\"   \n\n\n\nmostrar \"y\"\n").expect("semilla");
    let binario = env!("CARGO_BIN_EXE_zorc");
    let verificar = Command::new(binario)
        .args(["formatear", "--verificar"])
        .arg(&ruta)
        .output()
        .expect("verificar");
    assert_eq!(verificar.status.code(), Some(1));
    let formatear_cmd = Command::new(binario)
        .arg("formatear")
        .arg(&ruta)
        .output()
        .expect("formatear");
    assert!(formatear_cmd.status.success());
    assert_eq!(
        std::fs::read_to_string(&ruta).expect("formateado"),
        "mostrar \"x\"\n\nmostrar \"y\"\n"
    );
    let verificar = Command::new(binario)
        .args(["formatear", "--verificar"])
        .arg(&ruta)
        .output()
        .expect("verificar de nuevo");
    assert!(verificar.status.success());
    let _ = std::fs::remove_dir_all(&directorio);
}
