//! Pruebas end-to-end de la Etapa 4: backend y CLI.
//!
//! Compila los ejemplos con `zorc compilar` (generación de Rust
//! seguro + `rustc`) en directorios temporales y ejecuta los
//! binarios comprobando la misma salida que verificó el runtime de
//! la Etapa 3. También cubre `nuevo`, `ejecutar`, los casos
//! negativos sin ejecutable y los errores de uso.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

fn zorc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
}

fn directorio_temporal(nombre: &str) -> PathBuf {
    static CONTADOR: AtomicUsize = AtomicUsize::new(0);
    let unico = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let ruta = std::env::temp_dir().join(format!(
        "zorc-etapa4-{nombre}-{}-{unico}",
        std::process::id()
    ));
    fs::create_dir_all(&ruta).expect("crear directorio temporal");
    ruta
}

fn ejecutar_con_entrada(comando: &mut Command, entrada: &str) -> Output {
    let mut hijo = comando
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("lanzar proceso");
    hijo.stdin
        .as_mut()
        .expect("stdin")
        .write_all(entrada.as_bytes())
        .expect("escribir entrada");
    hijo.wait_with_output().expect("esperar proceso")
}

fn texto(salida: &Output) -> String {
    String::from_utf8_lossy(&salida.stdout).into_owned()
}

fn texto_error(salida: &Output) -> String {
    String::from_utf8_lossy(&salida.stderr).into_owned()
}

/// Compila un ejemplo en el directorio dado y devuelve la ruta del
/// ejecutable producido.
fn compilar_ejemplo(directorio: &Path, ejemplo: &str) -> PathBuf {
    let fuente = Path::new("ejemplos").join(ejemplo);
    let salida = directorio.join(if cfg!(windows) {
        format!("{}.exe", ejemplo.trim_end_matches(".zor"))
    } else {
        ejemplo.trim_end_matches(".zor").to_string()
    });
    let resultado = zorc()
        .arg("compilar")
        .arg(&fuente)
        .arg("-o")
        .arg(&salida)
        .output()
        .expect("ejecutar zorc compilar");
    assert!(
        resultado.status.success(),
        "compilar {ejemplo}: {}",
        texto_error(&resultado)
    );
    assert!(salida.is_file(), "debe existir {}", salida.display());
    salida
}

#[test]
fn los_ejemplos_compilan_y_producen_la_salida_esperada() {
    let directorio = directorio_temporal("ejemplos");
    let casos: [(&str, &str, &str); 9] = [
        ("hola_mundo.zor", "", "Hola, mundo desde Zor\n"),
        ("variables_tipos.zor", "", "Ana\n31\n1.68\nverdadero\n"),
        (
            "control_flujo.zor",
            "",
            "1\n3\nAprobado\nExcelente\nExcelente\n",
        ),
        ("tareas.zor", "", "Hola, Zor\n9\nHola, Zor\n"),
        ("colecciones.zor", "", "manzana\n2\nAna\n0\n1\n2\n"),
        ("prestamos.zor", "", "Hola!\nHola\n"),
        (
            "entrada_salida.zor",
            "Jefe\n",
            "¿Cómo te llamas? Hola, Jefe\n",
        ),
        ("errores.zor", "", ""),
        ("canales.zor", "", "Hola\ndesde un canal\nFin\n"),
    ];
    for (ejemplo, entrada, esperado) in casos {
        let ejecutable = compilar_ejemplo(&directorio, ejemplo);
        let salida = ejecutar_con_entrada(&mut Command::new(&ejecutable), entrada);
        assert!(
            salida.status.success(),
            "ejecutar {ejemplo}: {}",
            texto_error(&salida)
        );
        if ejemplo == "errores.zor" {
            let texto = texto(&salida);
            assert!(texto.starts_with("No se pudo: "), "{texto}");
            assert!(texto.contains("fuera de rango"), "{texto}");
            assert!(texto.ends_with("division\n"), "{texto}");
        } else {
            assert_eq!(texto(&salida), esperado, "{ejemplo}");
        }
    }
    // Concurrencia: orden entre hilos no garantizado, «Fin» tras la
    // unión (especificación §10).
    let ejecutable = compilar_ejemplo(&directorio, "concurrencia.zor");
    let salida = ejecutar_con_entrada(&mut Command::new(&ejecutable), "");
    assert!(salida.status.success(), "{}", texto_error(&salida));
    let texto = texto(&salida);
    let mut lineas: Vec<&str> = texto.lines().collect();
    assert_eq!(lineas.pop(), Some("Fin"), "{texto}");
    lineas.sort_unstable();
    assert_eq!(lineas, ["Hola", "desde otro hilo"], "{texto}");
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn el_rust_emitido_prohibe_unsafe_y_no_lo_contiene() {
    let directorio = directorio_temporal("emitir");
    let ruta_rust = directorio.join("hola.rs");
    let salida = directorio.join("hola");
    let resultado = zorc()
        .args(["compilar", "ejemplos/hola_mundo.zor", "-o"])
        .arg(&salida)
        .arg("--emitir-rust")
        .arg(&ruta_rust)
        .output()
        .expect("ejecutar zorc compilar");
    assert!(resultado.status.success(), "{}", texto_error(&resultado));
    let rust = fs::read_to_string(&ruta_rust).expect("leer Rust generado");
    assert!(rust.contains("#![forbid(unsafe_code)]"));
    assert_eq!(rust.matches("unsafe").count(), 1, "solo la prohibición");
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn los_casos_negativos_no_generan_ejecutable() {
    let directorio = directorio_temporal("negativos");
    let negativos = Path::new("tests/conformidad/negativos");
    let mut cantidad = 0;
    for entrada in fs::read_dir(negativos).expect("leer negativos") {
        let ruta = entrada.expect("entrada").path();
        if ruta.extension() != Some(std::ffi::OsStr::new("zor")) {
            continue;
        }
        cantidad += 1;
        let salida = directorio.join(format!("salida{cantidad}"));
        let resultado = zorc()
            .arg("compilar")
            .arg(&ruta)
            .arg("-o")
            .arg(&salida)
            .output()
            .expect("ejecutar zorc compilar");
        assert_eq!(resultado.status.code(), Some(1), "{}", ruta.display());
        assert!(!salida.exists(), "no debe generar {}", salida.display());
        assert!(
            texto_error(&resultado).contains('['),
            "diagnóstico con categoría: {}",
            texto_error(&resultado)
        );
    }
    assert_eq!(cantidad, 14);
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn nuevo_crea_proyecto_y_no_sobrescribe() {
    let directorio = directorio_temporal("nuevo");
    let resultado = zorc()
        .args(["nuevo", "mi_proyecto"])
        .current_dir(&directorio)
        .output()
        .expect("ejecutar zorc nuevo");
    assert!(resultado.status.success(), "{}", texto_error(&resultado));
    let principal = directorio.join("mi_proyecto/principal.zor");
    let manifiesto = directorio.join("mi_proyecto/manifiesto.zor");
    assert!(principal.is_file());
    assert!(manifiesto.is_file());
    // El proyecto creado se ejecuta tal cual.
    let ejecucion = zorc()
        .arg("ejecutar")
        .arg(&principal)
        .output()
        .expect("ejecutar proyecto nuevo");
    assert!(ejecucion.status.success(), "{}", texto_error(&ejecucion));
    assert_eq!(texto(&ejecucion), "Hola, mundo desde Zor\n");
    // Segunda vez: no sobrescribe.
    let repetido = zorc()
        .args(["nuevo", "mi_proyecto"])
        .current_dir(&directorio)
        .output()
        .expect("repetir zorc nuevo");
    assert_eq!(repetido.status.code(), Some(1));
    // Nombre inválido: error de uso.
    let invalido = zorc()
        .args(["nuevo", "../fuera"])
        .current_dir(&directorio)
        .output()
        .expect("zorc nuevo inválido");
    assert_eq!(invalido.status.code(), Some(2));
    assert!(!directorio.join("fuera").exists());
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn ejecutar_interpreta_y_reporta_errores() {
    let salida = zorc()
        .args(["ejecutar", "ejemplos/hola_mundo.zor"])
        .output()
        .expect("ejecutar zorc ejecutar");
    assert!(salida.status.success(), "{}", texto_error(&salida));
    assert_eq!(texto(&salida), "Hola, mundo desde Zor\n");

    let directorio = directorio_temporal("ejecutar-error");
    let programa = directorio.join("falla.zor");
    fs::write(&programa, "mostrar \"antes\"\nmostrar 1 / 0\n").expect("escribir programa");
    let salida = zorc()
        .arg("ejecutar")
        .arg(&programa)
        .output()
        .expect("ejecutar programa que falla");
    assert_eq!(salida.status.code(), Some(1));
    assert_eq!(texto(&salida), "antes\n");
    assert!(
        texto_error(&salida).contains("[division]"),
        "{}",
        texto_error(&salida)
    );
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn tiempo_actual_exige_manifiesto_y_concesion_explicita() {
    let directorio = directorio_temporal("capacidades");
    let programa = directorio.join("reloj.zor");
    fs::write(&programa, "mostrar tiempo_actual()\n").expect("escribir programa");
    // Sin manifiesto: el frontend lo rechaza.
    let sin_manifiesto = zorc()
        .arg("ejecutar")
        .arg(&programa)
        .output()
        .expect("ejecutar sin manifiesto");
    assert_eq!(sin_manifiesto.status.code(), Some(1));
    assert!(texto_error(&sin_manifiesto).contains("[capacidades]"));
    // Con manifiesto junto al archivo pero sin conceder: denegado.
    fs::write(
        directorio.join("manifiesto.zor"),
        "aplicacion \"Reloj\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n",
    )
    .expect("escribir manifiesto");
    let sin_conceder = zorc()
        .arg("ejecutar")
        .arg(&programa)
        .output()
        .expect("ejecutar sin conceder");
    assert_eq!(sin_conceder.status.code(), Some(1));
    assert!(texto_error(&sin_conceder).contains("[capacidad]"));
    // Concedida de forma explícita: se ejecuta.
    let concedida = zorc()
        .arg("ejecutar")
        .arg(&programa)
        .args(["--conceder", "tiempo.consultar"])
        .output()
        .expect("ejecutar concedida");
    assert!(concedida.status.success(), "{}", texto_error(&concedida));
    assert!(texto(&concedida).trim().parse::<i64>().is_ok());
    // Y compilado con la concesión, el ejecutable también puede.
    let ejecutable = directorio.join("reloj");
    let compilado = zorc()
        .arg("compilar")
        .arg(&programa)
        .arg("-o")
        .arg(&ejecutable)
        .args(["--conceder", "tiempo.consultar"])
        .output()
        .expect("compilar con concesión");
    assert!(compilado.status.success(), "{}", texto_error(&compilado));
    let salida = ejecutar_con_entrada(&mut Command::new(&ejecutable), "");
    assert!(salida.status.success(), "{}", texto_error(&salida));
    assert!(texto(&salida).trim().parse::<i64>().is_ok());
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn archivo_inexistente_y_uso_incorrecto() {
    let inexistente = zorc()
        .args(["compilar", "no_existe.zor"])
        .output()
        .expect("compilar inexistente");
    assert_eq!(inexistente.status.code(), Some(1));

    let sin_archivo = zorc()
        .arg("compilar")
        .output()
        .expect("compilar sin archivo");
    assert_eq!(sin_archivo.status.code(), Some(2));

    let opcion_rara = zorc()
        .args(["ejecutar", "ejemplos/hola_mundo.zor", "--inventada"])
        .output()
        .expect("opción desconocida");
    assert_eq!(opcion_rara.status.code(), Some(2));

    let capacidad_rara = zorc()
        .args([
            "ejecutar",
            "ejemplos/hola_mundo.zor",
            "--conceder",
            "inventada.total",
        ])
        .output()
        .expect("capacidad desconocida");
    assert_eq!(capacidad_rara.status.code(), Some(2));
}
