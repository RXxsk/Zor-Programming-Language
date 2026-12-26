//! Pruebas del cierre de parciales de la Etapa 6 sin dependencias
//! externas: canales de concurrencia acotados e importación de
//! tareas de paquetes locales bloqueados en `zor.lock`.
//!
//! Quedan fuera, como parciales honestos, TLS, criptografía,
//! firmas y el sandbox del sistema operativo.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use zorc::runtime::{
    ejecutar, ejecutar_con_opciones, EntradaSalida, EntradaSalidaMemoria, ErrorEjecucion,
    ErrorPrograma, OpcionesEjecucion,
};

#[derive(Clone)]
struct Compartida(Arc<Mutex<EntradaSalidaMemoria>>);

impl EntradaSalida for Compartida {
    fn mostrar(&mut self, texto: &str) {
        self.0.lock().expect("mutex").mostrar(texto);
    }
    fn pedir(&mut self, mensaje: &str) -> Result<String, ErrorEjecucion> {
        self.0.lock().expect("mutex").pedir(mensaje)
    }
    fn ahora_millis(&mut self) -> i64 {
        self.0.lock().expect("mutex").ahora_millis()
    }
}

fn correr(fuente: &str) -> (Result<(), ErrorPrograma>, String) {
    let compartida = Compartida(Arc::new(Mutex::new(
        EntradaSalidaMemoria::nueva(Vec::new()),
    )));
    let resultado = ejecutar(fuente, compartida.clone());
    let salida = compartida.0.lock().expect("mutex").salida().to_string();
    (resultado, salida)
}

fn directorio_temporal(nombre: &str) -> PathBuf {
    static CONTADOR: AtomicUsize = AtomicUsize::new(0);
    let unico = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let ruta = std::env::temp_dir().join(format!(
        "zorc-canales-importacion-{nombre}-{}-{unico}",
        std::process::id()
    ));
    fs::create_dir_all(&ruta).expect("crear directorio temporal");
    ruta
}

fn zorc(argumentos: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zorc"))
        .args(argumentos)
        .output()
        .expect("ejecutar zorc")
}

fn texto(salida: &Output) -> String {
    String::from_utf8_lossy(&salida.stdout).into_owned()
}

fn texto_error(salida: &Output) -> String {
    String::from_utf8_lossy(&salida.stderr).into_owned()
}

/// Proyecto con un paquete local `saludo` bloqueado en `zor.lock`.
fn proyecto_saludo(
    nombre: &str,
    principal: &str,
    paquete: &str,
    manifiesto_extra: &str,
) -> PathBuf {
    let base = directorio_temporal(nombre);
    fs::create_dir_all(base.join("paquetes/saludo")).expect("paquete");
    fs::write(base.join("principal.zor"), principal).expect("principal");
    fs::write(base.join("paquetes/saludo/principal.zor"), paquete).expect("paquete principal");
    let manifiesto = format!(
        "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n{manifiesto_extra}dependencia saludo en \"paquetes/saludo\" version \"0.1.0\"\n"
    );
    fs::write(base.join("manifiesto.zor"), &manifiesto).expect("manifiesto");
    let analizado =
        zorc::capabilities::analizar_manifiesto(&manifiesto).expect("manifiesto válido");
    let bloqueo = zorc::paquetes::generar_bloqueo(&base, &analizado).expect("bloqueo");
    fs::write(base.join("zor.lock"), bloqueo).expect("zor.lock");
    base
}

const PAQUETE_SALUDO: &str =
    "tarea saludar(nombre: Texto) -> Texto\n    devolver \"Hola, \" + nombre\n";

#[test]
fn canal_envia_y_recibe_entre_hilos_en_orden() {
    let (resultado, salida) = correr(
        "definir canal = crear_canal(2)\nen paralelo\n    hilo\n        enviar(canal, 1)\n        enviar(canal, 2)\n        cerrar_canal(canal)\n    hilo\n        mostrar recibir(canal)\n        mostrar recibir(canal)\nmostrar \"Fin\"\n",
    );
    resultado.expect("canal entre hilos");
    assert_eq!(salida, "1\n2\nFin\n");
}

#[test]
fn canal_acotado_lleno_aplica_contrapresion() {
    // Capacidad 1 y tres envíos: el hilo emisor espera a que el
    // principal reciba; el orden se conserva y nada se pierde.
    let (resultado, salida) = correr(
        "definir canal = crear_canal(1)\nen paralelo\n    hilo\n        enviar(canal, \"a\")\n        enviar(canal, \"b\")\n        enviar(canal, \"c\")\n    hilo\n        mostrar recibir(canal)\n        mostrar recibir(canal)\n        mostrar recibir(canal)\n",
    );
    resultado.expect("contrapresión");
    assert_eq!(salida, "a\nb\nc\n");
}

#[test]
fn cerrar_canal_drena_y_los_errores_son_tipados() {
    let (resultado, salida) = correr(
        "definir canal = crear_canal(2)\nenviar(canal, 7)\ncerrar_canal(canal)\nmostrar recibir(canal)\nintentar\n    mostrar recibir(canal)\nsi falla error\n    mostrar error.categoria\nintentar\n    enviar(canal, 8)\nsi falla error\n    mostrar error.categoria\ncerrar_canal(canal)\nmostrar \"cerrado dos veces sin error\"\n",
    );
    resultado.expect("cierre con drenaje");
    assert_eq!(salida, "7\ncanal\ncanal\ncerrado dos veces sin error\n");
}

#[test]
fn enviar_mueve_el_valor_sin_alias() {
    let (resultado, salida) = correr(
        "definir canal = crear_canal(2)\ndefinir mutable lista = [1, 2]\nenviar(canal, clonar lista)\nlista[0] = 99\nmostrar recibir(canal)\ndefinir texto = \"hola\"\nenviar(canal, texto)\nmostrar \"movido\"\n",
    );
    // El segundo envío es Texto en un canal de Lista: error tipos.
    assert!(matches!(
        resultado,
        Err(ErrorPrograma::Ejecucion(ref error)) if error.categoria == "tipos"
    ));
    assert_eq!(salida, "[1, 2]\n");

    // Usar el origen tras enviarlo es error de propiedad en frontend.
    let diagnosticos = zorc::analizar(
        "definir canal = crear_canal(1)\ndefinir texto = \"hola\"\nenviar(canal, texto)\nmostrar texto\n",
    )
    .expect_err("uso tras mover al canal");
    assert!(diagnosticos
        .iter()
        .any(|d| d.categoria.nombre() == "propiedad"));
}

#[test]
fn prestamo_y_canal_no_pueden_viajar_ni_guardarse() {
    for fuente in [
        "definir canal = crear_canal(1)\ndefinir texto = \"hola\"\nenviar(canal, prestar texto)\n",
        "definir canal = crear_canal(1)\ndefinir otro = crear_canal(1)\nenviar(canal, otro)\n",
        "definir canal = crear_canal(1)\ndefinir lista = [canal]\n",
    ] {
        assert!(zorc::analizar(fuente).is_err(), "debe rechazarse: {fuente}");
    }
    let diagnosticos = zorc::analizar(
        "definir canal = crear_canal(1)\ndefinir texto = \"hola\"\nenviar(canal, prestar texto)\n",
    )
    .expect_err("préstamo por canal");
    assert!(diagnosticos
        .iter()
        .any(|d| d.categoria.nombre() == "propiedad"));
}

#[test]
fn canal_es_homogeneo_y_la_capacidad_tiene_limites() {
    let (resultado, salida) = correr(
        "definir canal = crear_canal(2)\nenviar(canal, 1)\nintentar\n    enviar(canal, \"texto\")\nsi falla error\n    mostrar error.categoria\ndefinir numero: Entero = recibir(canal)\nmostrar numero\n",
    );
    resultado.expect("homogéneo capturable");
    assert_eq!(salida, "tipos\n1\n");

    for capacidad in ["0", "1025", "-1"] {
        let fuente = format!(
            "intentar\n    definir canal = crear_canal({capacidad})\nsi falla error\n    mostrar error.categoria\n"
        );
        let (resultado, salida) = correr(&fuente);
        resultado.expect("capacidad inválida capturable");
        assert_eq!(salida, "limite\n", "capacidad {capacidad}");
    }
}

#[test]
fn canales_en_modo_aislado_y_compilados() {
    let base = directorio_temporal("canales-cli");
    let programa = base.join("canales.zor");
    fs::write(
        &programa,
        "definir canal = crear_canal(1)\nen paralelo\n    hilo\n        enviar(canal, \"desde el hilo\")\n        cerrar_canal(canal)\n    hilo\n        mostrar recibir(canal)\nmostrar \"Fin\"\n",
    )
    .expect("programa");
    let ruta = programa.to_string_lossy().into_owned();

    let aislado = zorc(&["ejecutar", "--aislado", &ruta]);
    assert!(
        aislado.status.success(),
        "aislado: {}",
        texto_error(&aislado)
    );
    assert_eq!(texto(&aislado), "desde el hilo\nFin\n");

    let ejecutable = base.join("canales");
    let compilacion = zorc(&["compilar", &ruta, "-o", &ejecutable.to_string_lossy()]);
    assert!(
        compilacion.status.success(),
        "compilar: {}",
        texto_error(&compilacion)
    );
    let corrida = Command::new(&ejecutable).output().expect("ejecutable");
    assert!(corrida.status.success());
    assert_eq!(texto(&corrida), "desde el hilo\nFin\n");
}

#[test]
fn importacion_feliz_en_runtime_aislado_y_compilado() {
    let base = proyecto_saludo(
        "feliz",
        "usar saludo\nmostrar saludar(\"Zor\")\n",
        PAQUETE_SALUDO,
        "",
    );
    // Runtime vía resolvedor público.
    let manifiesto = fs::read_to_string(base.join("manifiesto.zor")).expect("manifiesto");
    let analizado = zorc::capabilities::analizar_manifiesto(&manifiesto).expect("analizado");
    let fuente = fs::read_to_string(base.join("principal.zor")).expect("principal");
    let resuelta =
        zorc::paquetes::resolver_importaciones(&base, &fuente, Some(&analizado)).expect("resolver");
    let compartida = Compartida(Arc::new(Mutex::new(
        EntradaSalidaMemoria::nueva(Vec::new()),
    )));
    ejecutar_con_opciones(
        &resuelta,
        Some(&manifiesto),
        OpcionesEjecucion::default().con_directorio_base(base.clone()),
        compartida.clone(),
    )
    .expect("runtime con importación");
    assert_eq!(compartida.0.lock().expect("mutex").salida(), "Hola, Zor\n");

    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    let normal = zorc(&["ejecutar", &principal]);
    assert!(normal.status.success(), "normal: {}", texto_error(&normal));
    assert_eq!(texto(&normal), "Hola, Zor\n");

    let aislado = zorc(&["ejecutar", "--aislado", &principal]);
    assert!(
        aislado.status.success(),
        "aislado: {}",
        texto_error(&aislado)
    );
    assert_eq!(texto(&aislado), "Hola, Zor\n");

    let ejecutable = base.join("programa");
    let compilacion = zorc(&["compilar", &principal, "-o", &ejecutable.to_string_lossy()]);
    assert!(
        compilacion.status.success(),
        "compilar: {}",
        texto_error(&compilacion)
    );
    let corrida = Command::new(&ejecutable).output().expect("ejecutable");
    assert!(corrida.status.success());
    assert_eq!(texto(&corrida), "Hola, Zor\n");
}

#[test]
fn paquete_no_declarado_y_usar_sin_manifiesto_se_rechazan() {
    let base = proyecto_saludo("no-declarado", "usar otro\nmostrar 1\n", PAQUETE_SALUDO, "");
    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    let salida = zorc(&["ejecutar", &principal]);
    assert!(!salida.status.success());
    assert!(texto_error(&salida).contains("no está declarado"));
    assert_eq!(texto(&salida), "");

    // Sin proyecto, el frontend rechaza `usar` sin resolver.
    let diagnosticos = zorc::analizar("usar saludo\nmostrar 1\n").expect_err("sin resolver");
    assert!(diagnosticos
        .iter()
        .any(|d| d.categoria.nombre() == "semantica"));
    let error =
        zorc::paquetes::resolver_importaciones(Path::new("."), "usar saludo\nmostrar 1\n", None)
            .expect_err("sin manifiesto");
    assert!(error.contains("manifiesto"));
}

#[test]
fn zor_lock_alterado_no_ejecuta_nada() {
    let base = proyecto_saludo(
        "lock-alterado",
        "usar saludo\nmostrar saludar(\"Zor\")\n",
        PAQUETE_SALUDO,
        "",
    );
    // Cambiar el paquete tras bloquear: el hash ya no coincide.
    fs::write(
        base.join("paquetes/saludo/principal.zor"),
        "tarea saludar(nombre: Texto) -> Texto\n    devolver \"alterado\"\n",
    )
    .expect("alterar paquete");
    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    for argumentos in [
        vec!["ejecutar", principal.as_str()],
        vec!["ejecutar", "--aislado", principal.as_str()],
    ] {
        let salida = zorc(&argumentos);
        assert!(!salida.status.success(), "{argumentos:?}");
        assert_eq!(texto(&salida), "", "no debe ejecutar nada");
    }
}

#[test]
fn ciclo_de_dependencias_es_error_claro() {
    let base = directorio_temporal("ciclo");
    // a importa b (anidado en a) y b importa a (anidado en b): el
    // ciclo se detecta por nombre en la pila de resolución.
    let dir_a = base.join("paquetes/a");
    let dir_b = dir_a.join("paquetes/b");
    let dir_a2 = dir_b.join("paquetes/a");
    fs::create_dir_all(&dir_a2).expect("directorios");
    fs::write(base.join("principal.zor"), "usar a\nmostrar 1\n").expect("principal");
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\ndependencia a en \"paquetes/a\" version \"0.1.0\"\n";
    fs::write(base.join("manifiesto.zor"), manifiesto).expect("manifiesto");
    fs::write(
        dir_a.join("principal.zor"),
        "usar b\ntarea de_a() -> Entero\n    devolver 1\n",
    )
    .expect("a");
    fs::write(
        dir_a.join("manifiesto.zor"),
        "aplicacion \"A\"\n    modulo A\n        proceso principal\ndependencia b en \"paquetes/b\" version \"0.1.0\"\n",
    )
    .expect("manifiesto a");
    fs::write(
        dir_b.join("principal.zor"),
        "usar a\ntarea de_b() -> Entero\n    devolver 2\n",
    )
    .expect("b");
    fs::write(
        dir_b.join("manifiesto.zor"),
        "aplicacion \"B\"\n    modulo B\n        proceso principal\ndependencia a en \"paquetes/a\" version \"0.1.0\"\n",
    )
    .expect("manifiesto b");
    fs::write(
        dir_a2.join("principal.zor"),
        "tarea de_a() -> Entero\n    devolver 1\n",
    )
    .expect("a anidado");
    // Bloqueos de b y de a para que la resolución llegue al ciclo.
    for (directorio, texto_manifiesto) in [
        (
            &dir_b,
            fs::read_to_string(dir_b.join("manifiesto.zor")).expect("mb"),
        ),
        (
            &dir_a,
            fs::read_to_string(dir_a.join("manifiesto.zor")).expect("ma"),
        ),
    ] {
        let analizado =
            zorc::capabilities::analizar_manifiesto(&texto_manifiesto).expect("manifiesto válido");
        let bloqueo = zorc::paquetes::generar_bloqueo(directorio, &analizado).expect("bloqueo");
        fs::write(directorio.join("zor.lock"), bloqueo).expect("zor.lock");
    }
    let analizado = zorc::capabilities::analizar_manifiesto(manifiesto).expect("principal válido");
    let error =
        zorc::paquetes::resolver_importaciones(&base, "usar a\nmostrar 1\n", Some(&analizado))
            .expect_err("ciclo");
    assert!(error.contains("ciclo"), "{error}");
    assert!(error.contains("a -> b -> a"), "{error}");
}

#[test]
fn paquete_no_puede_ampliar_capacidades() {
    let paquete = "tarea leer() -> Texto\n    devolver leer_archivo(\"nota.txt\")\n";
    // Sin declarar archivos.leer en el manifiesto principal: el
    // frontend rechaza la tarea importada aunque el paquete la use.
    let base = proyecto_saludo(
        "sin-capacidad",
        "usar saludo\nmostrar leer()\n",
        paquete,
        "",
    );
    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    let salida = zorc(&["ejecutar", &principal]);
    assert!(!salida.status.success());
    assert_eq!(texto(&salida), "");

    // Declarada pero no concedida: denegada en ejecución.
    let base = proyecto_saludo(
        "declarada-no-concedida",
        "usar saludo\nmostrar leer()\n",
        paquete,
        "        permitir archivos.leer en \"datos\"\n",
    );
    fs::create_dir_all(base.join("datos")).expect("datos");
    fs::write(base.join("datos/nota.txt"), "secreto").expect("nota");
    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    let salida = zorc(&["ejecutar", &principal]);
    assert!(!salida.status.success());
    assert_eq!(texto(&salida), "");
    // Declarada y concedida por el usuario: funciona.
    let salida = zorc(&["ejecutar", &principal, "--conceder", "archivos.leer"]);
    assert!(salida.status.success(), "{}", texto_error(&salida));
    assert_eq!(texto(&salida), "secreto\n");
}

#[test]
fn colision_de_nombres_con_el_paquete_es_error() {
    let base = proyecto_saludo(
        "colision",
        "usar saludo\ntarea saludar(nombre: Texto) -> Texto\n    devolver nombre\nmostrar saludar(\"Zor\")\n",
        PAQUETE_SALUDO,
        "",
    );
    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    let salida = zorc(&["ejecutar", &principal]);
    assert!(!salida.status.success());
    assert!(texto_error(&salida).contains("ya está definida"));
}

#[test]
fn importacion_transitiva_feliz() {
    let base = directorio_temporal("transitiva");
    let dir_saludo = base.join("paquetes/saludo");
    let dir_base = dir_saludo.join("paquetes/base");
    fs::create_dir_all(&dir_base).expect("directorios");
    fs::write(
        base.join("principal.zor"),
        "usar saludo\nmostrar saludar(\"Zor\")\n",
    )
    .expect("principal");
    let manifiesto = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\ndependencia saludo en \"paquetes/saludo\" version \"0.1.0\"\n";
    fs::write(base.join("manifiesto.zor"), manifiesto).expect("manifiesto");
    fs::write(
        dir_saludo.join("principal.zor"),
        "usar base\ntarea saludar(nombre: Texto) -> Texto\n    devolver prefijo() + nombre\n",
    )
    .expect("saludo");
    let manifiesto_saludo = "aplicacion \"Saludo\"\n    modulo Saludo\n        proceso principal\ndependencia base en \"paquetes/base\" version \"0.1.0\"\n";
    fs::write(dir_saludo.join("manifiesto.zor"), manifiesto_saludo).expect("manifiesto saludo");
    fs::write(
        dir_base.join("principal.zor"),
        "tarea prefijo() -> Texto\n    devolver \"Hola, \"\n",
    )
    .expect("base");
    let analizado_saludo =
        zorc::capabilities::analizar_manifiesto(manifiesto_saludo).expect("saludo válido");
    let bloqueo_saludo =
        zorc::paquetes::generar_bloqueo(&dir_saludo, &analizado_saludo).expect("bloqueo saludo");
    fs::write(dir_saludo.join("zor.lock"), bloqueo_saludo).expect("lock saludo");
    let analizado = zorc::capabilities::analizar_manifiesto(manifiesto).expect("principal válido");
    let bloqueo = zorc::paquetes::generar_bloqueo(&base, &analizado).expect("bloqueo");
    fs::write(base.join("zor.lock"), bloqueo).expect("lock");

    let principal = base.join("principal.zor").to_string_lossy().into_owned();
    let salida = zorc(&["ejecutar", &principal]);
    assert!(salida.status.success(), "{}", texto_error(&salida));
    assert_eq!(texto(&salida), "Hola, Zor\n");
    let aislado = zorc(&["ejecutar", "--aislado", &principal]);
    assert!(aislado.status.success(), "{}", texto_error(&aislado));
    assert_eq!(texto(&aislado), "Hola, Zor\n");
}
