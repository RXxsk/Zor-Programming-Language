//! Pruebas del cierre de parciales de seguridad (0.9.0): TLS con
//! verificación, criptografía de alto nivel, firmas Ed25519 de
//! `zor.lock` y sandbox Linux (Landlock+seccomp) del trabajador.
//!
//! Ningún test depende de internet: el servidor TLS es local con
//! certificado autofirmado generado al vuelo (`rcgen`, solo
//! desarrollo) y raíz inyectada solo en la prueba.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use zorc::biblioteca::{http_obtener, http_obtener_con_raices_tls};
use zorc::runtime::{
    ejecutar_con_opciones, CapacidadesConcedidas, EntradaSalida, EntradaSalidaMemoria,
    ErrorEjecucion, OpcionesEjecucion,
};

struct Compartida(std::sync::Arc<std::sync::Mutex<EntradaSalidaMemoria>>);

impl EntradaSalida for Compartida {
    fn mostrar(&mut self, texto: &str) {
        self.0.lock().expect("io").mostrar(texto);
    }
    fn pedir(&mut self, mensaje: &str) -> Result<String, ErrorEjecucion> {
        self.0.lock().expect("io").pedir(mensaje)
    }
}
use zorc::shield::{ejecutar_aislado, OpcionesAislado};

fn temporal(nombre: &str) -> PathBuf {
    let ruta = std::env::temp_dir().join(format!("zor-seguridad-{}-{nombre}", std::process::id()));
    let _ = fs::remove_dir_all(&ruta);
    fs::create_dir_all(&ruta).expect("temporal");
    ruta
}

fn zorc(argumentos: &[&str], directorio: &std::path::Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(argumentos)
        .current_dir(directorio)
        .output()
        .expect("ejecutar zorc")
}

/// Servidor HTTPS local de una petición, con certificado autofirmado
/// para `localhost`. Devuelve puerto, raíz DER y el hilo.
fn servidor_https() -> (u16, Vec<u8>, std::thread::JoinHandle<()>) {
    let certificado =
        rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).expect("certificado");
    let raiz_der = certificado.cert.der().to_vec();
    #[allow(deprecated)]
    let configuracion = rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .expect("versiones TLS")
    .with_no_client_auth()
    .with_single_cert(
        vec![certificado.cert.der().clone()],
        rustls_pki_types::PrivateKeyDer::Pkcs8(certificado.key_pair.serialize_der().into()),
    )
    .expect("configuración TLS servidor");
    let oyente = TcpListener::bind("127.0.0.1:0").expect("bind");
    let puerto = oyente.local_addr().expect("addr").port();
    let hilo = std::thread::spawn(move || {
        // Atiende hasta 3 conexiones (ok, sin raíz, host distinto).
        for _ in 0..3 {
            let Ok((flujo_tcp, _)) = oyente.accept() else {
                return;
            };
            let conexion =
                rustls::ServerConnection::new(std::sync::Arc::new(configuracion.clone()))
                    .expect("conexión TLS");
            let mut flujo = rustls::StreamOwned::new(conexion, flujo_tcp);
            let mut bufer = [0_u8; 4096];
            if flujo.read(&mut bufer).unwrap_or(0) > 0 {
                let _ = flujo.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\nhola https",
                );
                let _ = flujo.flush();
            }
        }
    });
    (puerto, raiz_der, hilo)
}

#[test]
fn https_local_con_raiz_inyectada_y_rechazos() {
    let (puerto, raiz, hilo) = servidor_https();
    let destinos = vec![format!("localhost:{puerto}"), format!("127.0.0.1:{puerto}")];

    // Certificado válido para localhost y raíz de prueba: ok.
    let url = format!("https://localhost:{puerto}/saludo");
    let cuerpo = http_obtener_con_raices_tls(
        &url,
        &destinos,
        Duration::from_secs(5),
        std::slice::from_ref(&raiz),
    )
    .expect("https local verificado");
    assert_eq!(cuerpo, "hola https");

    // Sin la raíz inyectada (raíces públicas): autofirmado rechazado.
    let error = http_obtener(&url, &destinos, Duration::from_secs(5))
        .expect_err("autofirmado sin raíz debe rechazarse");
    assert_eq!(error.categoria, "red");

    // Host distinto del certificado (127.0.0.1 no está en el SAN):
    // rechazado aunque la raíz sea la de prueba.
    let url_ip = format!("https://127.0.0.1:{puerto}/saludo");
    let error = http_obtener_con_raices_tls(
        &url_ip,
        &destinos,
        Duration::from_secs(5),
        std::slice::from_ref(&raiz),
    )
    .expect_err("host distinto debe rechazarse");
    assert_eq!(error.categoria, "red");

    hilo.join().expect("servidor https");
}

#[test]
fn cripto_en_programa_runtime_y_aislado() {
    let fuente = "definir clave = generar_clave()\n\
                  mostrar longitud(clave)\n\
                  definir cifrado = cifrar(clave, \"secreto\")\n\
                  mostrar descifrar(clave, cifrado)\n\
                  definir codigo = autenticar_hmac(clave, \"mensaje\")\n\
                  mostrar verificar_hmac(clave, \"mensaje\", codigo)\n\
                  mostrar verificar_hmac(clave, \"otro\", codigo)\n\
                  mostrar resumen_sha256(\"abc\")\n\
                  intentar\n    \
                      mostrar descifrar(clave, \"00\")\n\
                  si falla error\n    \
                      mostrar error.categoria\n";
    let esperado = "64\nsecreto\nverdadero\nfalso\n\
                    ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\ncripto\n";

    let io = std::sync::Arc::new(std::sync::Mutex::new(EntradaSalidaMemoria::nueva(
        Vec::new(),
    )));
    ejecutar_con_opciones(
        fuente,
        None,
        OpcionesEjecucion::default().con_capacidades(CapacidadesConcedidas::ninguna()),
        Compartida(std::sync::Arc::clone(&io)),
    )
    .expect("cripto en runtime");
    assert_eq!(io.lock().expect("io").salida(), esperado);

    // En aislado la cripto es computación local del trabajador
    // (también bajo sandbox Linux): misma salida.
    let opciones = OpcionesAislado {
        ejecutable_trabajador: Some(PathBuf::from(env!("CARGO_BIN_EXE_zorc"))),
        ..OpcionesAislado::default()
    };
    let mut salida = String::new();
    let resultado = ejecutar_aislado(fuente, None, opciones, &mut || None, &mut |texto| {
        salida.push_str(texto);
    })
    .expect("cripto en aislado");
    assert_eq!(salida, esperado);
    if zorc::shield::platform::capacidades().aislamiento_fuerte {
        assert_eq!(resultado.sandbox_aplicado, "landlock+seccomp");
    }
}

#[test]
fn cripto_y_https_en_compilado_fallan_cerrado() {
    // El ejecutable generado no enlaza bibliotecas TLS/cripto: error
    // tipado explícito, nunca implementación casera.
    let base = temporal("compilado");
    fs::write(
        base.join("principal.zor"),
        "definir clave = generar_clave()\nmostrar descifrar(clave, cifrar(clave, \"x\"))\n",
    )
    .expect("programa");
    let compilar = zorc(&["compilar", "principal.zor", "-o", "programa"], &base);
    assert!(
        compilar.status.success(),
        "{}",
        String::from_utf8_lossy(&compilar.stderr)
    );
    let salida = Command::new(base.join("programa"))
        .current_dir(&base)
        .output()
        .expect("ejecutable");
    assert_eq!(salida.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&salida.stderr).contains("cripto"),
        "{}",
        String::from_utf8_lossy(&salida.stderr)
    );
    let _ = fs::remove_dir_all(&base);
}

fn proyecto_con_paquete(base: &std::path::Path, clave_publica: Option<&str>) {
    fs::create_dir_all(base.join("paquetes/saludo")).expect("paquete");
    fs::write(
        base.join("paquetes/saludo/principal.zor"),
        "tarea saludar() -> Texto\n    devolver \"Hola desde el paquete\"\n",
    )
    .expect("principal paquete");
    fs::write(
        base.join("principal.zor"),
        "usar saludo\nmostrar saludar()\n",
    )
    .expect("principal");
    let clave = clave_publica
        .map(|publica| format!("clave_firma \"{publica}\"\n"))
        .unwrap_or_default();
    fs::write(
        base.join("manifiesto.zor"),
        format!(
            "aplicacion \"Prueba\"\n{clave}dependencia saludo en \"paquetes/saludo\" version \"0.1.0\"\n    modulo Principal\n        proceso principal\n"
        ),
    )
    .expect("manifiesto");
}

#[test]
fn firmas_de_zor_lock_por_cli() {
    let base = temporal("firmas");
    // Generar clave: privada 0600, pública impresa, no sobrescribe.
    let generar = zorc(&["claves", "generar", "clave.privada"], &base);
    assert!(
        generar.status.success(),
        "{}",
        String::from_utf8_lossy(&generar.stderr)
    );
    let texto = String::from_utf8_lossy(&generar.stdout).into_owned();
    let publica = texto
        .lines()
        .find_map(|linea| linea.strip_prefix("Clave pública: "))
        .expect("clave pública impresa")
        .trim()
        .to_string();
    assert_eq!(publica.len(), 64);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let modo = fs::metadata(base.join("clave.privada"))
            .expect("clave")
            .permissions()
            .mode();
        assert_eq!(modo & 0o777, 0o600, "la clave privada debe ser 0600");
    }
    assert!(!zorc(&["claves", "generar", "clave.privada"], &base)
        .status
        .success());

    proyecto_con_paquete(&base, Some(&publica));
    assert!(zorc(&["paquetes", "bloquear"], &base).status.success());
    // Con clave fijada y sin firma: verificar y ejecutar fallan.
    assert!(!zorc(&["paquetes", "verificar"], &base).status.success());
    let sin_firma = zorc(&["ejecutar", "principal.zor"], &base);
    assert!(!sin_firma.status.success());
    assert_eq!(String::from_utf8_lossy(&sin_firma.stdout), "");

    // Firmar y verificar: ok, y el programa corre.
    let firmar = zorc(&["paquetes", "firmar", "--clave", "clave.privada"], &base);
    assert!(
        firmar.status.success(),
        "{}",
        String::from_utf8_lossy(&firmar.stderr)
    );
    let verificar = zorc(&["paquetes", "verificar"], &base);
    assert!(verificar.status.success());
    assert!(String::from_utf8_lossy(&verificar.stdout).contains("firmado"));
    let ejecutar = zorc(&["ejecutar", "principal.zor"], &base);
    assert!(ejecutar.status.success(), "{ejecutar:?}");
    assert_eq!(
        String::from_utf8_lossy(&ejecutar.stdout),
        "Hola desde el paquete\n"
    );

    // Manipular la firma: verificar y ejecutar fallan sin salida.
    let bloqueo = fs::read_to_string(base.join("zor.lock")).expect("bloqueo");
    let mut manipulado = bloqueo.clone();
    let posicion = manipulado.rfind('"').expect("cierre") - 1;
    let original = manipulado.as_bytes()[posicion] as char;
    manipulado.replace_range(posicion..=posicion, if original == '0' { "1" } else { "0" });
    fs::write(base.join("zor.lock"), &manipulado).expect("manipular");
    assert!(!zorc(&["paquetes", "verificar"], &base).status.success());
    let ejecutar = zorc(&["ejecutar", "principal.zor"], &base);
    assert!(!ejecutar.status.success());
    assert_eq!(String::from_utf8_lossy(&ejecutar.stdout), "");

    // Otra clave no puede firmar un manifiesto que fija la primera.
    assert!(zorc(&["claves", "generar", "otra.privada"], &base)
        .status
        .success());
    fs::write(base.join("zor.lock"), &bloqueo).expect("restaurar");
    assert!(
        !zorc(&["paquetes", "firmar", "--clave", "otra.privada"], &base)
            .status
            .success()
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn sbom_inventario_coincide_con_cargo_lock() {
    let lock = include_str!("../Cargo.lock");
    let paquetes_lock = lock.matches("[[package]]").count() - 1; // sin zorc
    assert_eq!(
        zorc::dependencias::DEPENDENCIAS_ZORC.len(),
        paquetes_lock,
        "regenera src/dependencias.rs si Cargo.lock cambió"
    );
    for (nombre, version, licencia, checksum) in zorc::dependencias::DEPENDENCIAS_ZORC {
        assert!(!licencia.is_empty(), "{nombre} sin licencia");
        assert!(
            lock.contains(&format!("name = \"{nombre}\""))
                && lock.contains(&format!("version = \"{version}\"")),
            "{nombre} {version} no está en Cargo.lock"
        );
        if !checksum.is_empty() {
            assert!(lock.contains(checksum), "{nombre} checksum distinto");
        }
    }
}

/// Hijo de contención: solo actúa con la variable de entorno puesta
/// por la prueba padre; en la suite normal no hace nada.
#[test]
fn sandbox_contencion_hijo() {
    if std::env::var("ZOR_TEST_SANDBOX_HIJO").is_err() {
        return;
    }
    let directorio = std::env::current_dir().expect("cwd");
    let aplicado = zorc::shield::platform::aplicar_sandbox(&directorio)
        .expect("sandbox aplicable en este host");
    assert_eq!(aplicado, "landlock+seccomp");
    // Fuera del directorio controlado: denegado por el kernel.
    assert!(fs::read_to_string("/etc/passwd").is_err(), "leer fuera");
    assert!(
        fs::write(
            directorio.parent().expect("padre").join("escape-zor.txt"),
            "x"
        )
        .is_err(),
        "escribir fuera"
    );
    // Sockets directos: seccomp los deniega (EPERM).
    assert!(
        std::net::TcpStream::connect("127.0.0.1:9").is_err(),
        "socket directo"
    );
    assert!(
        TcpListener::bind("127.0.0.1:0").is_err(),
        "escuchar directo"
    );
    // Ni siquiera dentro: seccomp no permite openat en absoluto
    // (Landlock además restringiría al directorio controlado).
    assert!(
        fs::write(directorio.join("dentro.txt"), "ok").is_err(),
        "abrir archivos en general"
    );
    println!("CONTENCION-OK");
}

#[test]
fn sandbox_linux_contiene_al_trabajador() {
    if !zorc::shield::platform::capacidades().aislamiento_fuerte {
        // Sin Landlock en el host no hay contención que probar; la
        // degradación segura se prueba en shield_etapa5.
        return;
    }
    let base = temporal("sandbox");
    let salida = Command::new(std::env::current_exe().expect("exe de prueba"))
        .args(["sandbox_contencion_hijo", "--exact", "--nocapture"])
        .env("ZOR_TEST_SANDBOX_HIJO", "1")
        .current_dir(&base)
        .output()
        .expect("hijo de contención");
    assert!(
        salida.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&salida.stdout),
        String::from_utf8_lossy(&salida.stderr)
    );
    assert!(String::from_utf8_lossy(&salida.stdout).contains("CONTENCION-OK"));
    assert!(!base
        .parent()
        .expect("padre")
        .join("escape-zor.txt")
        .exists());
    let _ = fs::remove_dir_all(&base);

    // Y el modo aislado completo reporta el sandbox aplicado.
    let opciones = OpcionesAislado {
        ejecutable_trabajador: Some(PathBuf::from(env!("CARGO_BIN_EXE_zorc"))),
        concedidas: BTreeSet::new(),
        exigir_aislamiento_fuerte: true,
        ..OpcionesAislado::default()
    };
    let mut salida = String::new();
    let resultado = ejecutar_aislado(
        "mostrar \"hola\"\n",
        None,
        opciones,
        &mut || None,
        &mut |texto| salida.push_str(texto),
    )
    .expect("aislado con sandbox");
    assert_eq!(salida, "hola\n");
    assert_eq!(resultado.sandbox_aplicado, "landlock+seccomp");
    assert!(resultado.aislamiento_fuerte_aplicado);
}
