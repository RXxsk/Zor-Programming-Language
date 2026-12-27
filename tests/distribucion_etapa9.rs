//! Pruebas de la Etapa 9 (distribución local): empaquetado
//! determinista firmado, verificación con fallo cerrado,
//! instalación en temporal y actualizaciones firmadas.
//!
//! Ninguna prueba publica ni descarga nada; todo ocurre en
//! directorios temporales.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use zorc::distribucion::{
    desinstalar, empaquetar, generar_manifiesto_actualizacion, instalar_paquete,
    verificar_manifiesto_actualizacion, verificar_paquete, OpcionesEmpaquetado,
};

fn temporal(nombre: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("zorc-etapa9-{nombre}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).expect("crear temporal");
    base
}

/// Fuente mínima de release: licencia, README, changelog y el
/// ejemplo canónico. El binario por defecto es ficticio y pequeño;
/// solo la prueba de instalación usa el `zorc` real de la suite.
fn fuente_minima(base: &Path) -> PathBuf {
    let fuente = base.join("fuente");
    fs::create_dir_all(fuente.join("ejemplos")).expect("ejemplos");
    fs::write(fuente.join("LICENSE"), "MIT\n").expect("licencia");
    fs::write(fuente.join("README.md"), "# Zor\n").expect("readme");
    fs::write(fuente.join("CHANGELOG.md"), "# Cambios\n").expect("changelog");
    fs::write(
        fuente.join("ejemplos/hola_mundo.zor"),
        "mostrar \"Hola, mundo desde Zor\"\n",
    )
    .expect("ejemplo");
    fs::write(fuente.join("binario-falso"), b"zorc de prueba\n").expect("binario falso");
    fuente
}

fn nombre_binario_instalado() -> &'static str {
    if cfg!(windows) {
        "zorc.exe"
    } else {
        "zorc"
    }
}

fn opciones(fuente: &Path, salida: &Path, semilla: Option<String>) -> OpcionesEmpaquetado {
    OpcionesEmpaquetado {
        directorio_fuente: fuente.to_path_buf(),
        ruta_binario: fuente.join("binario-falso"),
        directorio_salida: salida.to_path_buf(),
        semilla_firma: semilla,
        commit: "abc123".to_string(),
        fecha_epoch: 1_767_225_600,
    }
}

#[test]
fn empaquetar_es_determinista_y_verifica_firmado() {
    let base = temporal("determinista");
    let fuente = fuente_minima(&base);
    let (semilla, publica) = zorc::cripto::generar_par_firma();

    let uno = empaquetar(&opciones(
        &fuente,
        &base.join("dist1"),
        Some(semilla.clone()),
    ))
    .expect("empaquetar 1");
    let dos =
        empaquetar(&opciones(&fuente, &base.join("dist2"), Some(semilla))).expect("empaquetar 2");
    assert_eq!(uno.sha256, dos.sha256, "mismo contenido, mismo paquete");
    assert_eq!(
        fs::read(&uno.ruta).expect("leer 1"),
        fs::read(&dos.ruta).expect("leer 2")
    );
    assert_eq!(uno.clave_publica.as_deref(), Some(publica.as_str()));

    let verificado = verificar_paquete(&uno.ruta, Some(&publica)).expect("verificar");
    assert!(verificado.firmado);
    assert_eq!(verificado.manifiesto.version, zorc::VERSION_IMPLEMENTACION);
    assert_eq!(verificado.manifiesto.commit, "abc123");
    assert!(verificado
        .archivos
        .iter()
        .any(|archivo| archivo == "sbom.cyclonedx.json"));
    assert!(verificado
        .archivos
        .iter()
        .any(|archivo| archivo == "ejemplos/hola_mundo.zor"));

    // Otra clave esperada: rechazo aunque la firma sea válida.
    let (_, otra_publica) = zorc::cripto::generar_par_firma();
    assert!(verificar_paquete(&uno.ruta, Some(&otra_publica)).is_err());
    // No sobrescribir un paquete existente.
    assert!(empaquetar(&opciones(&fuente, &base.join("dist1"), None)).is_err());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn paquete_alterado_o_sin_firmar_falla_cerrado() {
    let base = temporal("alterado");
    let fuente = fuente_minima(&base);
    let (semilla, publica) = zorc::cripto::generar_par_firma();
    let paquete =
        empaquetar(&opciones(&fuente, &base.join("dist"), Some(semilla))).expect("empaquetar");

    // Alterar un byte del contenido: la verificación lo detecta.
    let mut datos = fs::read(&paquete.ruta).expect("leer paquete");
    let posicion = datos
        .windows(4)
        .position(|ventana| ventana == b"# Zo")
        .expect("contenido del README en el tar");
    datos[posicion + 2] = b'X';
    let alterado = base.join("alterado.tar");
    fs::write(&alterado, &datos).expect("escribir alterado");
    assert!(verificar_paquete(&alterado, Some(&publica)).is_err());
    assert!(instalar_paquete(&alterado, &base.join("instalado"), Some(&publica)).is_err());
    assert!(!base.join("instalado").exists(), "no se instala nada");

    // Sin firmar: verifica integridad, pero con clave esperada no.
    let sin_firmar =
        empaquetar(&opciones(&fuente, &base.join("dist2"), None)).expect("empaquetar sin firmar");
    let verificado = verificar_paquete(&sin_firmar.ruta, None).expect("integridad");
    assert!(!verificado.firmado);
    assert!(verificar_paquete(&sin_firmar.ruta, Some(&publica)).is_err());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn instalar_ejecutar_y_desinstalar_en_temporal() {
    let base = temporal("instalar");
    let fuente = fuente_minima(&base);
    let (semilla, publica) = zorc::cripto::generar_par_firma();
    let mut opciones_reales = opciones(&fuente, &base.join("dist-real"), Some(semilla));
    opciones_reales.ruta_binario = PathBuf::from(env!("CARGO_BIN_EXE_zorc"));
    let paquete = empaquetar(&opciones_reales).expect("empaquetar con zorc real");
    let destino = base.join("zor-instalado");
    let verificado = instalar_paquete(&paquete.ruta, &destino, Some(&publica)).expect("instalar");
    assert_eq!(verificado.manifiesto.version, zorc::VERSION_IMPLEMENTACION);
    // Instalar encima no sobrescribe.
    assert!(instalar_paquete(&paquete.ruta, &destino, Some(&publica)).is_err());

    let zorc_instalado = destino.join("bin").join(nombre_binario_instalado());
    let salida = Command::new(&zorc_instalado)
        .arg("ejecutar")
        .arg(destino.join("ejemplos/hola_mundo.zor"))
        .output()
        .expect("ejecutar el zorc instalado");
    assert!(salida.status.success(), "{salida:?}");
    assert_eq!(
        String::from_utf8_lossy(&salida.stdout).trim(),
        "Hola, mundo desde Zor"
    );

    desinstalar(&destino).expect("desinstalar");
    assert!(!destino.exists());
    // Sin marcador no se retira nada.
    let ajeno = base.join("ajeno");
    fs::create_dir_all(&ajeno).expect("directorio ajeno");
    assert!(desinstalar(&ajeno).is_err());
    assert!(ajeno.exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn actualizacion_firmada_valida_alterada_y_degradada() {
    let base = temporal("actualizacion");
    let fuente = fuente_minima(&base);
    let (semilla, publica) = zorc::cripto::generar_par_firma();
    let paquete = empaquetar(&opciones(
        &fuente,
        &base.join("dist"),
        Some(semilla.clone()),
    ))
    .expect("empaquetar");

    let manifiesto =
        generar_manifiesto_actualizacion(&paquete.ruta, &semilla).expect("generar manifiesto");
    // Desde una versión anterior se acepta.
    let aceptada = verificar_manifiesto_actualizacion(&manifiesto, "0.10.0", Some(&publica))
        .expect("actualización válida");
    assert_eq!(aceptada.version, zorc::VERSION_IMPLEMENTACION);
    assert_eq!(aceptada.sha256, paquete.sha256);
    // Misma versión y degradación: rechazadas.
    assert!(verificar_manifiesto_actualizacion(
        &manifiesto,
        zorc::VERSION_IMPLEMENTACION,
        Some(&publica)
    )
    .is_err());
    assert!(verificar_manifiesto_actualizacion(&manifiesto, "99.0.0", Some(&publica)).is_err());
    // Alterado: la firma deja de valer.
    let alterado = manifiesto.replace("zor-", "zorX");
    assert!(verificar_manifiesto_actualizacion(&alterado, "0.10.0", Some(&publica)).is_err());
    // Otra clave esperada: rechazado.
    let (_, otra_publica) = zorc::cripto::generar_par_firma();
    assert!(
        verificar_manifiesto_actualizacion(&manifiesto, "0.10.0", Some(&otra_publica)).is_err()
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn cli_distribuir_verificar_e_instalar() {
    let base = temporal("cli");
    let fuente = fuente_minima(&base);
    let (semilla, publica) = zorc::cripto::generar_par_firma();
    let ruta_clave = base.join("clave.txt");
    fs::write(&ruta_clave, format!("{semilla}\n")).expect("clave");

    let salida = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(["distribuir", "empaquetar"])
        .arg("--fuente")
        .arg(&fuente)
        .arg("--salida")
        .arg(base.join("dist"))
        .arg("--clave")
        .arg(&ruta_clave)
        .arg("--commit")
        .arg("abc123")
        .arg("--fecha-epoch")
        .arg("1767225600")
        .arg("--binario")
        .arg(fuente.join("binario-falso"))
        .output()
        .expect("empaquetar por CLI");
    assert!(
        salida.status.success(),
        "{}",
        String::from_utf8_lossy(&salida.stderr)
    );
    let texto = String::from_utf8_lossy(&salida.stdout);
    assert!(texto.contains("Paquete creado"), "{texto}");
    assert!(texto.contains("firmado con Ed25519"), "{texto}");

    let paquete = base.join("dist").join(format!(
        "zor-{}-{}.tar",
        zorc::VERSION_IMPLEMENTACION,
        zorc::distribucion::plataforma_actual()
    ));
    let salida = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(["distribuir", "verificar"])
        .arg(&paquete)
        .arg("--clave-publica")
        .arg(&publica)
        .output()
        .expect("verificar por CLI");
    assert!(salida.status.success(), "{salida:?}");
    assert!(String::from_utf8_lossy(&salida.stdout).contains("Paquete válido"));

    let destino = base.join("instalado");
    let salida = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(["distribuir", "instalar"])
        .arg(&paquete)
        .arg(&destino)
        .arg("--clave-publica")
        .arg(&publica)
        .output()
        .expect("instalar por CLI");
    assert!(salida.status.success(), "{salida:?}");
    assert!(destino
        .join("bin")
        .join(nombre_binario_instalado())
        .is_file());
    let _ = fs::remove_dir_all(&base);
}
