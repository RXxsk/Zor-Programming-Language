//! Pruebas de Zor Shield (Etapa 5): denegación, contención, abuso
//! de IPC, supervisor y degradación segura.
//!
//! Oráculo honesto: el modo aislado es separación de proceso con
//! broker y límites del supervisor, y desde 0.9.0 sandbox del SO
//! (Landlock+seccomp) en Linux con soporte.
//! Estas pruebas comprueban exactamente eso: política declarado ∩
//! concedido atendida por el broker, IPC validado que no tumba al
//! supervisor, terminación por tiempo/salida/memoria y fallo
//! cerrado cuando se exige aislamiento fuerte no disponible.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use zorc::shield::{ejecutar_aislado, ErrorShield, OpcionesAislado, ResultadoAislado};

const MANIFIESTO_TIEMPO: &str = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n";
const PROGRAMA_TIEMPO: &str = "mostrar tiempo_actual()\n";

fn opciones() -> OpcionesAislado {
    OpcionesAislado {
        ejecutable_trabajador: Some(PathBuf::from(env!("CARGO_BIN_EXE_zorc"))),
        ..OpcionesAislado::default()
    }
}

fn concedidas(capacidades: &[&str]) -> BTreeSet<String> {
    capacidades.iter().map(ToString::to_string).collect()
}

fn correr(
    fuente: &str,
    manifiesto: Option<&str>,
    opciones: OpcionesAislado,
    entrada: Vec<String>,
) -> (Result<ResultadoAislado, ErrorShield>, String) {
    let mut lineas = entrada.into_iter();
    let mut salida = String::new();
    let resultado = ejecutar_aislado(
        fuente,
        manifiesto,
        opciones,
        &mut || lineas.next(),
        &mut |texto| salida.push_str(texto),
    );
    (resultado, salida)
}

#[test]
fn hola_mundo_aislado_produce_la_salida_esperada() {
    let fuente = fs::read_to_string("ejemplos/hola_mundo.zor").expect("ejemplo");
    let (resultado, salida) = correr(&fuente, None, opciones(), vec![]);
    let resultado = resultado.expect("ejecución aislada");
    assert_eq!(salida, "Hola, mundo desde Zor\n");
    assert_eq!(resultado.bytes_salida, salida.len());
}

#[test]
fn pedir_aislado_pasa_por_el_supervisor() {
    let fuente = fs::read_to_string("ejemplos/entrada_salida.zor").expect("ejemplo");
    let (resultado, salida) = correr(&fuente, None, opciones(), vec!["Jefe".to_string()]);
    resultado.expect("ejecución aislada con pedir");
    assert_eq!(salida, "¿Cómo te llamas? Hola, Jefe\n");
}

#[test]
fn tiempo_actual_declarado_y_concedido_pasa_por_el_broker() {
    let mut opciones = opciones().con_concedidas(concedidas(&["tiempo.consultar"]));
    opciones.reloj_fijo_millis = Some(1_700_000_000_000);
    let (resultado, salida) = correr(PROGRAMA_TIEMPO, Some(MANIFIESTO_TIEMPO), opciones, vec![]);
    let resultado = resultado.expect("broker atiende tiempo_actual");
    assert_eq!(salida, "1700000000000\n");
    assert_eq!(resultado.peticiones_atendidas, 1);
    assert_eq!(resultado.peticiones_denegadas, 0);
}

#[test]
fn tiempo_actual_sin_declarar_se_rechaza_sin_salida() {
    let opciones = opciones().con_concedidas(concedidas(&["tiempo.consultar"]));
    let (resultado, salida) = correr(PROGRAMA_TIEMPO, None, opciones, vec![]);
    assert!(
        matches!(resultado, Err(ErrorShield::Compilacion(_))),
        "{resultado:?}"
    );
    assert_eq!(salida, "");
}

#[test]
fn tiempo_actual_declarado_sin_conceder_lo_deniega_el_broker() {
    let (resultado, salida) = correr(PROGRAMA_TIEMPO, Some(MANIFIESTO_TIEMPO), opciones(), vec![]);
    match resultado {
        Err(ErrorShield::Ejecucion(error)) => {
            assert_eq!(error.categoria, "capacidad");
            assert!(
                error.mensaje.contains("declarada pero no concedida"),
                "{}",
                error.mensaje
            );
        }
        otro => panic!("se esperaba denegación del broker: {otro:?}"),
    }
    assert_eq!(salida, "");
}

#[test]
fn la_denegacion_del_broker_es_un_error_tipado_capturable() {
    let fuente =
        "intentar\n    mostrar tiempo_actual()\nsi falla error\n    mostrar error.categoria\n";
    let (resultado, salida) = correr(fuente, Some(MANIFIESTO_TIEMPO), opciones(), vec![]);
    let resultado = resultado.expect("la denegación se captura, no tumba nada");
    assert_eq!(salida, "capacidad\n");
    assert_eq!(resultado.peticiones_denegadas, 1);
}

#[test]
fn capacidad_efectiva_que_exige_aislamiento_fuerte_segun_plataforma() {
    // proceso.crear declarada y concedida exige controles del SO
    // (§12.2): en Linux con Landlock el trabajador aplica
    // Landlock+seccomp y corre; sin sandbox, fallo cerrado sin
    // ejecutar nada. (red.conectar salió de esta lista en la Etapa
    // 6: la media el broker y el hijo nunca abre sockets.)
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Procesos\n        proceso aislado\n        permitir proceso.crear\n";
    let opciones = opciones().con_concedidas(concedidas(&["proceso.crear"]));
    let (resultado, salida) = correr(
        "mostrar \"no debe salir\"\n",
        Some(manifiesto),
        opciones,
        vec![],
    );
    if zorc::shield::platform::capacidades().aislamiento_fuerte {
        let resultado = resultado.expect("con sandbox Linux sí corre");
        assert_eq!(resultado.sandbox_aplicado, "landlock+seccomp");
        assert!(resultado.aislamiento_fuerte_aplicado);
        assert_eq!(salida, "no debe salir\n");
    } else {
        assert!(
            matches!(
                resultado,
                Err(ErrorShield::AislamientoFuerteNoDisponible(_))
            ),
            "{resultado:?}"
        );
        assert_eq!(salida, "");
    }
}

#[test]
fn exigir_aislamiento_fuerte_segun_plataforma() {
    let mut opciones = opciones();
    opciones.exigir_aislamiento_fuerte = true;
    let (resultado, salida) = correr("mostrar \"hola\"\n", None, opciones, vec![]);
    if zorc::shield::platform::capacidades().aislamiento_fuerte {
        let resultado = resultado.expect("con sandbox Linux sí corre");
        assert_eq!(resultado.sandbox_aplicado, "landlock+seccomp");
        assert!(resultado.aislamiento_fuerte_aplicado);
        assert_eq!(salida, "hola\n");
    } else {
        assert!(
            matches!(
                resultado,
                Err(ErrorShield::AislamientoFuerteNoDisponible(_))
            ),
            "{resultado:?}"
        );
        assert_eq!(salida, "");
    }
}

#[test]
fn el_supervisor_termina_un_bucle_que_excede_el_tiempo() {
    let fuente = "definir mutable n = 0\nmientras verdadero\n    n = n + 1\n";
    let mut opciones = opciones().con_tiempo_maximo(Duration::from_millis(300));
    opciones.limite_pasos = 1_000_000_000;
    let (resultado, salida) = correr(fuente, None, opciones, vec![]);
    assert!(
        matches!(resultado, Err(ErrorShield::TiempoAgotado(_))),
        "{resultado:?}"
    );
    assert_eq!(salida, "");
}

#[test]
fn el_limite_de_tiempo_del_manifiesto_acorta_el_del_supervisor() {
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n        limite tiempo 300 ms\n";
    let fuente = "definir mutable n = 0\nmientras verdadero\n    n = n + 1\n";
    let mut opciones = opciones().con_tiempo_maximo(Duration::from_secs(30));
    opciones.limite_pasos = 1_000_000_000;
    let (resultado, _) = correr(fuente, Some(manifiesto), opciones, vec![]);
    match resultado {
        Err(ErrorShield::TiempoAgotado(tiempo)) => {
            assert_eq!(tiempo, Duration::from_millis(300));
        }
        otro => panic!("se esperaba timeout del manifiesto: {otro:?}"),
    }
}

#[test]
fn la_salida_enorme_se_corta_en_el_limite() {
    let fuente = "definir mutable n = 0\nmientras n menor que 100000\n    mostrar \"0123456789\"\n    n = n + 1\n";
    let mut opciones = opciones();
    opciones.limite_salida_bytes = 100;
    let (resultado, salida) = correr(fuente, None, opciones, vec![]);
    assert!(
        matches!(resultado, Err(ErrorShield::LimiteSalida(100))),
        "{resultado:?}"
    );
    assert_eq!(salida.len(), 100);
}

#[test]
fn el_error_del_programa_se_propaga_con_categoria_y_posicion() {
    let (resultado, salida) = correr("mostrar 10 / 0\n", None, opciones(), vec![]);
    match resultado {
        Err(ErrorShield::Ejecucion(error)) => {
            assert_eq!(error.categoria, "division");
            assert_eq!(error.posicion.map(|posicion| posicion.linea), Some(1));
        }
        otro => panic!("se esperaba error del programa: {otro:?}"),
    }
    assert_eq!(salida, "");
}

#[cfg(target_os = "linux")]
#[test]
fn el_limite_de_memoria_del_manifiesto_termina_el_trabajador() {
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n        limite memoria 1 MB\n";
    let fuente = "definir mutable n = 0\nmientras verdadero\n    n = n + 1\n";
    let mut opciones = opciones().con_tiempo_maximo(Duration::from_secs(10));
    opciones.limite_pasos = 1_000_000_000;
    let (resultado, _) = correr(fuente, Some(manifiesto), opciones, vec![]);
    assert!(
        matches!(resultado, Err(ErrorShield::LimiteMemoria(_))),
        "{resultado:?}"
    );
}

/// Trabajador falso (script) para probar la contención del
/// supervisor frente a IPC abusivo. Solo en Unix.
#[cfg(unix)]
fn trabajador_falso(nombre: &str, cuerpo: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let ruta = std::env::temp_dir().join(format!(
        "zorc-shield-falso-{}-{nombre}.sh",
        std::process::id()
    ));
    // El sleep da tiempo a que el supervisor envíe el inicio
    // antes de que el script escriba y salga (si no, carrera EPIPE).
    fs::write(&ruta, format!("#!/bin/sh\nsleep 0.3\n{cuerpo}\n")).expect("script falso");
    fs::set_permissions(&ruta, fs::Permissions::from_mode(0o755)).expect("permiso de ejecución");
    ruta
}

#[cfg(unix)]
fn correr_con_falso(script: &PathBuf, opciones_extra: impl FnOnce(&mut OpcionesAislado)) {
    let mut opciones = opciones();
    opciones.ejecutable_trabajador = Some(script.clone());
    opciones.tiempo_maximo = Duration::from_secs(10);
    opciones_extra(&mut opciones);
    let (resultado, _) = correr("mostrar \"hola\"\n", None, opciones, vec![]);
    let _ = fs::remove_file(script);
    assert!(
        matches!(resultado, Err(ErrorShield::Ipc(_))),
        "el supervisor debe sobrevivir y rechazar el IPC: {resultado:?}"
    );
}

#[cfg(unix)]
#[test]
fn ipc_malformado_no_tumba_el_supervisor() {
    // Marco de 1 byte con payload no UTF-8.
    let script = trabajador_falso("malformado", "printf '\\000\\000\\000\\001\\377'");
    correr_con_falso(&script, |_| {});
}

#[cfg(unix)]
#[test]
fn ipc_sobredimensionado_se_rechaza_por_la_cabecera() {
    // Cabecera que anuncia ~4 GiB: se rechaza sin leer el payload.
    let script = trabajador_falso("sobredimensionado", "printf '\\377\\377\\377\\377'");
    correr_con_falso(&script, |_| {});
}

#[cfg(unix)]
#[test]
fn ipc_con_tipo_desconocido_se_rechaza() {
    // listo válido y después un tipo inventado.
    let script = trabajador_falso(
        "desconocido",
        "printf '\\000\\000\\000\\017listo\\t3\\tninguno\\000\\000\\000\\013inventado\\t1'",
    );
    correr_con_falso(&script, |_| {});
}

#[cfg(unix)]
#[test]
fn inundacion_de_mensajes_ipc_se_corta() {
    // listo válido y después salida sin fin: el límite de mensajes
    // corta y el supervisor sobrevive.
    let script = trabajador_falso(
        "inundacion",
        "printf '\\000\\000\\000\\017listo\\t3\\tninguno'; while true; do printf '\\000\\000\\000\\007salida\\t'; done",
    );
    correr_con_falso(&script, |opciones| {
        opciones.limite_mensajes = 100;
        opciones.limite_salida_bytes = 1_000_000;
    });
}

fn zorc(argumentos: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(argumentos)
        .output()
        .expect("ejecutar zorc")
}

fn directorio_prueba(nombre: &str) -> PathBuf {
    let ruta =
        std::env::temp_dir().join(format!("zorc-shield-cli-{}-{nombre}", std::process::id()));
    let _ = fs::remove_dir_all(&ruta);
    fs::create_dir_all(&ruta).expect("directorio de prueba");
    ruta
}

#[test]
fn cli_aislado_ejecuta_hola_mundo_y_deniega_sin_concesion() {
    let salida = zorc(&["ejecutar", "--aislado", "ejemplos/hola_mundo.zor"]);
    assert!(salida.status.success(), "{salida:?}");
    assert_eq!(
        String::from_utf8_lossy(&salida.stdout),
        "Hola, mundo desde Zor\n"
    );

    let directorio = directorio_prueba("denegado");
    fs::write(directorio.join("reloj.zor"), PROGRAMA_TIEMPO).expect("programa");
    fs::write(directorio.join("manifiesto.zor"), MANIFIESTO_TIEMPO).expect("manifiesto");
    let programa = directorio.join("reloj.zor");
    let programa = programa.to_str().expect("ruta utf8");

    // Declarado sin conceder: el broker deniega, sin salida.
    let salida = zorc(&["ejecutar", "--aislado", programa]);
    assert_eq!(salida.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&salida.stdout), "");
    assert!(
        String::from_utf8_lossy(&salida.stderr).contains("capacidad"),
        "{}",
        String::from_utf8_lossy(&salida.stderr)
    );

    // Declarado y concedido: funciona vía broker.
    let salida = zorc(&[
        "ejecutar",
        "--aislado",
        programa,
        "--conceder",
        "tiempo.consultar",
    ]);
    assert!(salida.status.success(), "{salida:?}");
    let texto = String::from_utf8_lossy(&salida.stdout);
    let millis: i64 = texto.trim().parse().expect("milisegundos Unix");
    assert!(millis > 0);

    // Exigir aislamiento fuerte: en Linux con Landlock corre con
    // sandbox (y el broker sigue denegando tiempo sin conceder);
    // sin sandbox, fallo cerrado sin ejecutar nada.
    let salida = zorc(&[
        "ejecutar",
        "--aislado",
        programa,
        "--exigir-aislamiento-fuerte",
    ]);
    assert_eq!(salida.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&salida.stdout), "");
    let esperado = if zorc::shield::platform::capacidades().aislamiento_fuerte {
        "capacidad"
    } else {
        "no se ejecutó nada"
    };
    assert!(
        String::from_utf8_lossy(&salida.stderr).contains(esperado),
        "{}",
        String::from_utf8_lossy(&salida.stderr)
    );
    let _ = fs::remove_dir_all(&directorio);
}

#[test]
fn cli_compilar_no_admite_aislado() {
    let salida = zorc(&["compilar", "--aislado", "ejemplos/hola_mundo.zor"]);
    assert_eq!(salida.status.code(), Some(2));
}

#[test]
fn el_trabajador_sin_sesion_no_ejecuta_ordenes() {
    let salida = Command::new(env!("CARGO_BIN_EXE_zorc"))
        .arg(zorc::shield::ARGUMENTO_TRABAJADOR)
        .env_remove(zorc::shield::VARIABLE_NONCE)
        .output()
        .expect("trabajador sin sesión");
    assert_eq!(salida.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&salida.stdout), "");
}
