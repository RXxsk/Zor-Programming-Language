//! Pruebas de la Etapa 6: biblioteca (archivos delimitados, HTTP
//! local, tiempo/colecciones) y cadena de suministro (paquetes
//! locales, `zor.lock`, SBOM).
//!
//! Oráculo honesto: no hay TLS, criptografía de alto nivel ni
//! firmas en esta etapa (sin dependencias revisadas); `https://`
//! se rechaza de forma cerrada y el hash de paquetes es integridad
//! local, no una firma. Ninguna prueba usa red externa: el servidor
//! HTTP es local, en `127.0.0.1`.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use zorc::runtime::{
    ejecutar_con_opciones, CapacidadesConcedidas, EntradaSalida, ErrorEjecucion, ErrorPrograma,
    OpcionesEjecucion,
};
use zorc::shield::{ejecutar_aislado, OpcionesAislado};

fn directorio_temporal(nombre: &str) -> PathBuf {
    static CONTADOR: AtomicUsize = AtomicUsize::new(0);
    let unico = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let ruta = std::env::temp_dir().join(format!(
        "zorc-etapa6-{nombre}-{}-{unico}",
        std::process::id()
    ));
    fs::create_dir_all(&ruta).expect("crear directorio temporal");
    ruta
}

#[derive(Clone, Default)]
struct SalidaCapturada(Arc<Mutex<String>>);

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

fn manifiesto_archivos() -> &'static str {
    "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n        permitir archivos.leer en \"datos\"\n        permitir archivos.escribir en \"datos\"\n"
}

fn concedidas(capacidades: &[&str]) -> CapacidadesConcedidas {
    let mut concedidas = CapacidadesConcedidas::ninguna();
    for capacidad in capacidades {
        concedidas.conceder(capacidad);
    }
    concedidas
}

fn correr_normal(
    fuente: &str,
    manifiesto: Option<&str>,
    capacidades: &[&str],
    base: &Path,
) -> (Result<(), ErrorPrograma>, String) {
    let salida = SalidaCapturada::default();
    let opciones = OpcionesEjecucion::default()
        .con_capacidades(concedidas(capacidades))
        .con_directorio_base(base.to_path_buf());
    let resultado = ejecutar_con_opciones(fuente, manifiesto, opciones, salida.clone());
    let texto = salida
        .0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    (resultado, texto)
}

fn categoria(resultado: &Result<(), ErrorPrograma>) -> String {
    match resultado {
        Err(ErrorPrograma::Ejecucion(error)) => error.categoria.clone(),
        Err(ErrorPrograma::Compilacion(diagnosticos)) => {
            diagnosticos[0].categoria.nombre().to_string()
        }
        Ok(()) => "ok".to_string(),
    }
}

const PROGRAMA_ARCHIVO: &str =
    "escribir_archivo(\"nota.txt\", \"hola desde Zor\")\nmostrar leer_archivo(\"nota.txt\")\n";

#[test]
fn archivos_dentro_de_la_raiz_en_runtime_normal() {
    let base = directorio_temporal("normal");
    fs::create_dir_all(base.join("datos")).expect("datos");
    let (resultado, salida) = correr_normal(
        PROGRAMA_ARCHIVO,
        Some(manifiesto_archivos()),
        &["archivos.leer", "archivos.escribir"],
        &base,
    );
    resultado.expect("dentro de la raíz");
    assert_eq!(salida, "hola desde Zor\n");
    assert_eq!(
        fs::read_to_string(base.join("datos/nota.txt")).expect("archivo"),
        "hola desde Zor"
    );
}

#[test]
fn escape_de_la_raiz_se_deniega_en_todas_sus_formas() {
    let base = directorio_temporal("escape");
    fs::create_dir_all(base.join("datos")).expect("datos");
    fs::write(base.join("secreto.txt"), "secreto").expect("secreto");
    for ruta in ["../secreto.txt", "sub/../../secreto.txt", "/etc/passwd"] {
        let fuente = format!("mostrar leer_archivo(\"{ruta}\")\n");
        let (resultado, salida) = correr_normal(
            &fuente,
            Some(manifiesto_archivos()),
            &["archivos.leer"],
            &base,
        );
        assert_eq!(categoria(&resultado), "archivo", "{ruta}");
        assert_eq!(salida, "", "{ruta}");
    }
    // Escritura fuera de raíz tampoco toca nada.
    let (resultado, _) = correr_normal(
        "escribir_archivo(\"../fuera.txt\", \"x\")\n",
        Some(manifiesto_archivos()),
        &["archivos.escribir"],
        &base,
    );
    assert_eq!(categoria(&resultado), "archivo");
    assert!(!base.join("fuera.txt").exists());
}

#[cfg(unix)]
#[test]
fn symlink_que_sale_de_la_raiz_se_deniega() {
    let base = directorio_temporal("symlink");
    fs::create_dir_all(base.join("datos")).expect("datos");
    fs::write(base.join("secreto.txt"), "secreto").expect("secreto");
    std::os::unix::fs::symlink(base.join("secreto.txt"), base.join("datos/enlace.txt"))
        .expect("symlink");
    let (resultado, salida) = correr_normal(
        "mostrar leer_archivo(\"enlace.txt\")\n",
        Some(manifiesto_archivos()),
        &["archivos.leer"],
        &base,
    );
    assert_eq!(categoria(&resultado), "archivo");
    assert_eq!(salida, "");
}

#[test]
fn sin_declarar_y_declarado_sin_conceder_se_deniegan() {
    let base = directorio_temporal("capacidad");
    fs::create_dir_all(base.join("datos")).expect("datos");
    // Sin declarar: el frontend lo rechaza.
    let (resultado, _) = correr_normal(
        "mostrar leer_archivo(\"nota.txt\")\n",
        None,
        &["archivos.leer"],
        &base,
    );
    assert_eq!(categoria(&resultado), "capacidades");
    // Declarado pero no concedido: error tipado en ejecución.
    let (resultado, salida) = correr_normal(
        "mostrar leer_archivo(\"nota.txt\")\n",
        Some(manifiesto_archivos()),
        &[],
        &base,
    );
    assert_eq!(categoria(&resultado), "capacidad");
    assert_eq!(salida, "");
}

#[test]
fn limite_de_tamano_de_archivo() {
    let base = directorio_temporal("limite");
    fs::create_dir_all(base.join("datos")).expect("datos");
    fs::write(base.join("datos/grande.txt"), "x".repeat(1_000_001)).expect("grande");
    let (resultado, _) = correr_normal(
        "mostrar leer_archivo(\"grande.txt\")\n",
        Some(manifiesto_archivos()),
        &["archivos.leer"],
        &base,
    );
    assert_eq!(categoria(&resultado), "limite");
}

#[test]
fn paridad_aislado_y_compilado_con_archivos() {
    let base = directorio_temporal("paridad");
    fs::create_dir_all(base.join("datos")).expect("datos");
    // Aislado: el hijo pide al broker; nunca toca el FS directo.
    let mut salida_aislada = String::new();
    let opciones = OpcionesAislado {
        ejecutable_trabajador: Some(PathBuf::from(env!("CARGO_BIN_EXE_zorc"))),
        directorio_base: base.clone(),
        concedidas: ["archivos.leer", "archivos.escribir"]
            .iter()
            .map(ToString::to_string)
            .collect::<BTreeSet<_>>(),
        ..OpcionesAislado::default()
    };
    let resultado = ejecutar_aislado(
        PROGRAMA_ARCHIVO,
        Some(manifiesto_archivos()),
        opciones,
        &mut || None,
        &mut |texto| salida_aislada.push_str(texto),
    );
    let resultado = resultado.expect("aislado con archivos");
    assert_eq!(salida_aislada, "hola desde Zor\n");
    assert_eq!(resultado.peticiones_atendidas, 2);
    assert_eq!(
        fs::read_to_string(base.join("datos/nota.txt")).expect("archivo"),
        "hola desde Zor"
    );

    // Compilado: mismo programa, misma salida, misma delimitación.
    let proyecto = directorio_temporal("compilado");
    fs::create_dir_all(proyecto.join("datos")).expect("datos");
    fs::write(proyecto.join("principal.zor"), PROGRAMA_ARCHIVO).expect("principal");
    fs::write(proyecto.join("manifiesto.zor"), manifiesto_archivos()).expect("manifiesto");
    let ejecutable = proyecto.join("programa");
    let compilacion = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .arg("compilar")
        .arg(proyecto.join("principal.zor"))
        .arg("-o")
        .arg(&ejecutable)
        .arg("--conceder")
        .arg("archivos.leer")
        .arg("--conceder")
        .arg("archivos.escribir")
        .output()
        .expect("compilar");
    assert!(
        compilacion.status.success(),
        "{}",
        String::from_utf8_lossy(&compilacion.stderr)
    );
    let corrida = Command::new(&ejecutable)
        .current_dir(&proyecto)
        .output()
        .expect("ejecutar compilado");
    assert!(
        corrida.status.success(),
        "{}",
        String::from_utf8_lossy(&corrida.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&corrida.stdout), "hola desde Zor\n");
    assert_eq!(
        fs::read_to_string(proyecto.join("datos/nota.txt")).expect("archivo"),
        "hola desde Zor"
    );

    // Compilado sin concesión: denegado por defecto.
    let sin_concesion = proyecto.join("programa_sin");
    let compilacion = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .arg("compilar")
        .arg(proyecto.join("principal.zor"))
        .arg("-o")
        .arg(&sin_concesion)
        .output()
        .expect("compilar sin concesión");
    assert!(compilacion.status.success());
    let corrida = Command::new(&sin_concesion)
        .current_dir(&proyecto)
        .output()
        .expect("ejecutar sin concesión");
    assert!(!corrida.status.success());
    assert!(String::from_utf8_lossy(&corrida.stderr).contains("[capacidad]"));
}

fn servidor_local(respuesta: &'static [u8]) -> u16 {
    let oyente = TcpListener::bind("127.0.0.1:0").expect("escuchar");
    let puerto = oyente.local_addr().expect("dirección").port();
    std::thread::spawn(move || {
        if let Ok((mut flujo, _)) = oyente.accept() {
            let mut bufer = [0_u8; 4096];
            let _ = flujo.read(&mut bufer);
            let _ = flujo.write_all(respuesta);
        }
    });
    puerto
}

fn manifiesto_red(puerto: u16) -> String {
    format!(
        "aplicacion \"Prueba\"\n    modulo Principal\n        proceso aislado\n        permitir red.conectar a \"127.0.0.1:{puerto}\"\n"
    )
}

#[test]
fn http_local_permitido_y_denegado_por_destino() {
    let base = directorio_temporal("http");
    let puerto = servidor_local(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 4\r\nConnection: close\r\n\r\nhola",
    );
    let fuente = format!("mostrar http_obtener(\"http://127.0.0.1:{puerto}/saludo\")\n");
    let (resultado, salida) = correr_normal(
        &fuente,
        Some(&manifiesto_red(puerto)),
        &["red.conectar"],
        &base,
    );
    resultado.expect("http local permitido");
    assert_eq!(salida, "hola\n");

    // Destino no declarado: denegado sin conectar.
    let fuente = "mostrar http_obtener(\"http://otro.example/\")\n";
    let (resultado, salida) = correr_normal(
        fuente,
        Some(&manifiesto_red(puerto)),
        &["red.conectar"],
        &base,
    );
    assert_eq!(categoria(&resultado), "capacidad");
    assert_eq!(salida, "");

    // Declarado pero no concedido.
    let fuente = format!("mostrar http_obtener(\"http://127.0.0.1:{puerto}/\")\n");
    let (resultado, _) = correr_normal(&fuente, Some(&manifiesto_red(puerto)), &[], &base);
    assert_eq!(categoria(&resultado), "capacidad");
}

#[test]
fn https_se_rechaza_de_forma_cerrada_sin_tls() {
    let base = directorio_temporal("https");
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso aislado\n        permitir red.conectar a \"api.ejemplo.com\"\n";
    let (resultado, salida) = correr_normal(
        "mostrar http_obtener(\"https://api.ejemplo.com/\")\n",
        Some(manifiesto),
        &["red.conectar"],
        &base,
    );
    assert_eq!(categoria(&resultado), "red");
    assert_eq!(salida, "");
    match resultado {
        Err(ErrorPrograma::Ejecucion(error)) => assert!(error.mensaje.contains("TLS")),
        otro => panic!("se esperaba error de red: {otro:?}"),
    }
}

#[test]
fn colecciones_y_esperar() {
    let base = directorio_temporal("colecciones");
    let fuente = "definir numeros = [1, 2]\ndefinir mas = agregar(numeros, 3)\nmostrar mas\nmostrar contiene(mas, 3)\nmostrar contiene(\"hola zor\", \"zor\")\nmostrar longitud(numeros)\n";
    let (resultado, salida) = correr_normal(fuente, None, &[], &base);
    resultado.expect("colecciones sin capacidad");
    assert_eq!(salida, "[1, 2, 3]\nverdadero\nverdadero\n2\n");

    // esperar exige tiempo.consultar declarada y concedida.
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n";
    let (resultado, _) = correr_normal(
        "esperar(1)\nmostrar \"listo\"\n",
        Some(manifiesto),
        &[],
        &base,
    );
    assert_eq!(categoria(&resultado), "capacidad");
    let (resultado, salida) = correr_normal(
        "esperar(1)\nmostrar \"listo\"\n",
        Some(manifiesto),
        &["tiempo.consultar"],
        &base,
    );
    resultado.expect("esperar concedido");
    assert_eq!(salida, "listo\n");
}

fn proyecto_con_paquete() -> PathBuf {
    let base = directorio_temporal("paquetes");
    fs::create_dir_all(base.join("paquetes/saludo")).expect("paquete");
    fs::write(
        base.join("paquetes/saludo/saludo.zor"),
        "tarea saludar() -> Texto\n    devolver \"hola\"\n",
    )
    .expect("saludo");
    fs::write(base.join("principal.zor"), "mostrar \"hola\"\n").expect("principal");
    fs::write(
        base.join("manifiesto.zor"),
        "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\ndependencia saludo en \"paquetes/saludo\" version \"0.1.0\"\n",
    )
    .expect("manifiesto");
    base
}

fn zorc(argumentos: &[&str], directorio: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(argumentos)
        .current_dir(directorio)
        .output()
        .expect("zorc")
}

#[test]
fn paquetes_bloquear_verificar_y_alterado_falla() {
    let base = proyecto_con_paquete();
    let bloquear = zorc(
        &["paquetes", "bloquear", base.to_str().expect("ruta")],
        &base,
    );
    assert!(
        bloquear.status.success(),
        "{}",
        String::from_utf8_lossy(&bloquear.stderr)
    );
    let bloqueo = fs::read_to_string(base.join("zor.lock")).expect("zor.lock");
    assert!(bloqueo.contains("saludo"));
    assert!(bloqueo.contains("paquetes/saludo"));
    assert!(bloqueo.contains("0.1.0"));

    // Determinista: bloquear otra vez produce el mismo texto.
    let bloquear2 = zorc(
        &["paquetes", "bloquear", base.to_str().expect("ruta")],
        &base,
    );
    assert!(bloquear2.status.success());
    assert_eq!(
        fs::read_to_string(base.join("zor.lock")).expect("zor.lock"),
        bloqueo
    );

    let verificar = zorc(
        &["paquetes", "verificar", base.to_str().expect("ruta")],
        &base,
    );
    assert!(
        verificar.status.success(),
        "{}",
        String::from_utf8_lossy(&verificar.stderr)
    );

    // Ejecutar con bloqueo íntegro funciona.
    let ejecutar = zorc(&["ejecutar", "principal.zor"], &base);
    assert!(
        ejecutar.status.success(),
        "{}",
        String::from_utf8_lossy(&ejecutar.stderr)
    );

    // Contenido alterado: verificar y ejecutar fallan sin ejecutar.
    fs::write(
        base.join("paquetes/saludo/saludo.zor"),
        "tarea saludar() -> Texto\n    devolver \"alterado\"\n",
    )
    .expect("alterar");
    let verificar = zorc(
        &["paquetes", "verificar", base.to_str().expect("ruta")],
        &base,
    );
    assert!(!verificar.status.success());
    let ejecutar = zorc(&["ejecutar", "principal.zor"], &base);
    assert!(!ejecutar.status.success());
    assert_eq!(String::from_utf8_lossy(&ejecutar.stdout), "");
}

#[test]
fn dependencia_sin_bloqueo_no_se_ejecuta() {
    let base = proyecto_con_paquete();
    let ejecutar = zorc(&["ejecutar", "principal.zor"], &base);
    assert!(!ejecutar.status.success());
    assert!(String::from_utf8_lossy(&ejecutar.stderr).contains("zor.lock"));
}

#[test]
fn sbom_de_zorc_y_del_proyecto() {
    let base = proyecto_con_paquete();
    let bloquear = zorc(
        &["paquetes", "bloquear", base.to_str().expect("ruta")],
        &base,
    );
    assert!(bloquear.status.success());

    let sbom = zorc(&["paquetes", "sbom", base.to_str().expect("ruta")], &base);
    assert!(
        sbom.status.success(),
        "{}",
        String::from_utf8_lossy(&sbom.stderr)
    );
    let texto = String::from_utf8_lossy(&sbom.stdout).into_owned();
    assert!(texto.contains("\"bomFormat\": \"CycloneDX\""), "{texto}");
    assert!(texto.contains("saludo"), "{texto}");
    assert!(texto.contains("SHA-256"), "{texto}");
    assert!(texto.contains("paquetes/saludo"), "{texto}");

    let sbom_zorc = zorc(&["sbom"], &base);
    assert!(sbom_zorc.status.success());
    let texto = String::from_utf8_lossy(&sbom_zorc.stdout).into_owned();
    assert!(texto.contains("zorc"), "{texto}");
    assert!(texto.contains("MIT"), "{texto}");
    assert!(texto.contains("\"components\": []"), "{texto}");
}
