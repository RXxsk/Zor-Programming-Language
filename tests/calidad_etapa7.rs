//! Pruebas de la Etapa 7: calidad y auditoría interna.
//!
//! Campaña de fuzzing determinista acotada sobre frontend,
//! manifiesto, IPC, `zor.lock`, runtime y codegen, más los casos de
//! regresión de los hallazgos de la auditoría interna: anidamiento y
//! cadenas que desbordaban la pila, valores colección sin tope de
//! profundidad, respuesta HTTP fragmentada que partía un carácter
//! UTF-8 (panic) e inyección CRLF por la ruta de la URL.
//!
//! Oráculo honesto: esto es auditoría interna y fuzzing de mutación
//! con semilla, no auditoría externa ni fuzzing con cobertura.

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zorc::biblioteca::http_obtener;
use zorc::runtime::{ejecutar_con_opciones, EntradaSalida, ErrorEjecucion, OpcionesEjecucion};

fn directorio_temporal(nombre: &str) -> PathBuf {
    static CONTADOR: AtomicUsize = AtomicUsize::new(0);
    let unico = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let ruta = std::env::temp_dir().join(format!(
        "zorc-etapa7-{nombre}-{}-{unico}",
        std::process::id()
    ));
    fs::create_dir_all(&ruta).expect("crear directorio temporal");
    ruta
}

#[derive(Clone, Default)]
struct SalidaCapturada(Arc<Mutex<String>>);

impl SalidaCapturada {
    fn texto(&self) -> String {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl EntradaSalida for SalidaCapturada {
    fn mostrar(&mut self, texto: &str) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push_str(texto);
    }

    fn pedir(&mut self, _mensaje: &str) -> Result<String, ErrorEjecucion> {
        Err(ErrorEjecucion::nuevo("entrada", "sin entrada en pruebas"))
    }
}

#[test]
fn campana_de_fuzzing_acotada_sin_hallazgos() {
    let informe = zorc::fuzzing::ejecutar_campana(20_261_226, 5_000);
    assert_eq!(informe.iteraciones, 5_000);
    // Cada superficie recibió su quinta parte y aceptó y rechazó
    // casos: la campaña no es vacía.
    assert!(informe.frontend_aceptados > 0 && informe.frontend_rechazados > 0);
    assert!(informe.manifiesto_aceptados > 0 && informe.manifiesto_rechazados > 0);
    assert!(informe.ipc_aceptados > 0 && informe.ipc_rechazados > 0);
    assert!(informe.bloqueo_aceptados > 0 && informe.bloqueo_rechazados > 0);
    assert!(informe.runtime_ejecutados > 0);
    assert_eq!(informe.codegen_generados, informe.runtime_ejecutados);
}

#[test]
fn la_campana_es_determinista_por_semilla() {
    let primera = zorc::fuzzing::ejecutar_campana(42, 500);
    let segunda = zorc::fuzzing::ejecutar_campana(42, 500);
    assert_eq!(primera, segunda);
}

#[test]
fn anidamiento_profundo_es_diagnostico_no_aborto() {
    // Regresión: 50 000 paréntesis desbordaban la pila (abort) en el
    // descenso recursivo antes de la Etapa 7.
    let parentesis = format!("mostrar {}1{}\n", "(".repeat(50_000), ")".repeat(50_000));
    let diagnosticos = zorc::analizar(&parentesis).expect_err("debe rechazar");
    assert_eq!(diagnosticos[0].categoria.nombre(), "sintaxis");
    assert!(diagnosticos[0].mensaje.contains("anidamiento"));

    let unarios = format!("mostrar {}1\n", "-".repeat(50_000));
    assert!(zorc::analizar(&unarios).is_err());

    let listas = format!("mostrar {}1{}\n", "[".repeat(50_000), "]".repeat(50_000));
    assert!(zorc::analizar(&listas).is_err());

    let mut bloques = String::new();
    for nivel in 0..5_000 {
        bloques.push_str(&"    ".repeat(nivel));
        bloques.push_str("si verdadero\n");
    }
    bloques.push_str(&"    ".repeat(5_000));
    bloques.push_str("mostrar 1\n");
    assert!(zorc::analizar(&bloques).is_err());
}

#[test]
fn cadena_de_operadores_larga_es_diagnostico_no_aborto() {
    // Regresión: el AST izquierdo de 50 000 sumas desbordaba la pila
    // al recorrerlo/soltarlo.
    let cadena = format!("mostrar {}\n", vec!["1"; 50_000].join(" + "));
    let diagnosticos = zorc::analizar(&cadena).expect_err("debe rechazar");
    assert!(diagnosticos[0].mensaje.contains("demasiado larga"));
    // Una cadena ordinaria sigue siendo válida.
    let ordinaria = format!("mostrar {}\n", vec!["1"; 50].join(" + "));
    zorc::analizar(&ordinaria).expect("cadena ordinaria válida");
}

#[test]
fn valor_coleccion_demasiado_anidado_es_limite_capturable() {
    // Regresión: `x = [x]` en bucle construía valores sin tope.
    let fuente = "definir mutable x = [1]\n\
                  definir mutable i = 0\n\
                  intentar\n    \
                      mientras i menor que 50000\n        \
                          x = [x]\n        \
                          i = i + 1\n\
                  si falla error\n    \
                      mostrar error.categoria\n";
    let salida = SalidaCapturada::default();
    ejecutar_con_opciones(fuente, None, OpcionesEjecucion::default(), salida.clone())
        .expect("el límite es capturable");
    assert_eq!(salida.texto(), "limite\n");
}

/// Servidor HTTP local de una respuesta cruda; devuelve el puerto.
fn servidor_http(respuesta: Vec<u8>) -> u16 {
    let oyente = TcpListener::bind("127.0.0.1:0").expect("bind");
    let puerto = oyente.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        if let Ok((mut flujo, _)) = oyente.accept() {
            let mut bufer = [0_u8; 4096];
            let _ = flujo.read(&mut bufer);
            let _ = flujo.write_all(&respuesta);
        }
    });
    puerto
}

#[test]
fn chunked_que_parte_un_caracter_utf8_es_error_no_panic() {
    // Regresión: el tamaño de fragmento cortaba «ñ» (2 bytes) por la
    // mitad y el corte de texto hacía panic.
    // Fragmento declarado de 1 byte cuyo contenido empieza por «ñ»
    // (2 bytes en UTF-8): el corte a 1 byte parte el carácter.
    let respuesta =
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nñ\r\n0\r\n\r\n".to_string();
    let puerto = servidor_http(respuesta.into_bytes());
    let destinos = vec![format!("127.0.0.1:{puerto}")];
    let resultado = http_obtener(
        &format!("http://127.0.0.1:{puerto}/"),
        &destinos,
        Duration::from_secs(2),
    );
    assert!(resultado.is_err(), "debe ser error tipado, no panic");
}

#[test]
fn chunked_con_extension_y_utf8_valido_funciona() {
    let respuesta =
        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3;ext=1\r\nñx\r\n0\r\n\r\n"
            .as_bytes()
            .to_vec();
    let puerto = servidor_http(respuesta);
    let destinos = vec![format!("127.0.0.1:{puerto}")];
    let cuerpo = http_obtener(
        &format!("http://127.0.0.1:{puerto}/"),
        &destinos,
        Duration::from_secs(2),
    )
    .expect("chunked válido");
    assert_eq!(cuerpo, "ñx");
}

#[test]
fn url_con_crlf_en_la_ruta_se_rechaza() {
    // Regresión: solo se revisaba la autoridad; un CRLF en la ruta
    // podía partir la petición HTTP (inyección de cabeceras).
    let destinos = vec!["ejemplo.local".to_string()];
    let resultado = http_obtener(
        "http://ejemplo.local/ruta\r\nX-Inyectada: 1",
        &destinos,
        Duration::from_secs(1),
    );
    let error = resultado.expect_err("CRLF rechazado");
    assert_eq!(error.categoria, "red");
    let resultado = http_obtener(
        "http://ejemplo.local/ruta con espacios",
        &destinos,
        Duration::from_secs(1),
    );
    assert!(resultado.is_err());
}

#[test]
fn cli_rechaza_fuente_que_supera_el_limite_de_lectura() {
    let directorio = directorio_temporal("fuente-enorme");
    let archivo = directorio.join("enorme.zor");
    let mut contenido = String::from("mostrar 1\n#");
    contenido.push_str(&"a".repeat(4 * 1024 * 1024));
    fs::write(&archivo, contenido).expect("escribir fuente enorme");
    let salida = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .arg("ejecutar")
        .arg(&archivo)
        .output()
        .expect("ejecutar zorc");
    assert_eq!(salida.status.code(), Some(1));
    let error = String::from_utf8_lossy(&salida.stderr);
    assert!(error.contains("límite"), "{error}");
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn unicode_e_indentacion_borde() {
    // Identificadores y texto Unicode válidos; tabulador y sangría
    // que no es múltiplo de cuatro, rechazados con diagnóstico.
    zorc::analizar("definir ñandú = \"🦀\"\nmostrar ñandú\n").expect("unicode válido");
    assert!(zorc::analizar("si verdadero\n\tmostrar 1\n").is_err());
    assert!(zorc::analizar("si verdadero\n   mostrar 1\n").is_err());
    assert!(zorc::analizar("mostrar \"\\u{1F600}\"\n").is_ok());
    assert!(zorc::analizar("mostrar \"\\u{110000}\"\n").is_err());
}
