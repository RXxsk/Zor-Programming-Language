//! Pruebas de integración del runtime (Etapa 3).
//!
//! Oráculo de conformidad en ejecución: los ejemplos de `ejemplos/`
//! se ejecutan con entrada/salida inyectada y deben producir la
//! salida esperada según la especificación; los 14 casos negativos
//! deben seguir fallando en el frontend antes de ejecutar nada.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use zorc::runtime::{
    ejecutar, ejecutar_con_opciones, EntradaSalida, EntradaSalidaMemoria, ErrorEjecucion,
    ErrorPrograma, OpcionesEjecucion,
};

/// Envoltorio compartido para leer la salida tras ejecutar.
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

fn correr(fuente: &str, entrada: Vec<String>) -> (Result<(), ErrorPrograma>, String) {
    let compartida = Compartida(Arc::new(Mutex::new(EntradaSalidaMemoria::nueva(entrada))));
    let resultado = ejecutar(fuente, compartida.clone());
    let salida = compartida.0.lock().expect("mutex").salida().to_string();
    (resultado, salida)
}

fn correr_ejemplo(nombre: &str, entrada: Vec<String>) -> String {
    let fuente = fs::read_to_string(Path::new("ejemplos").join(nombre))
        .unwrap_or_else(|error| panic!("leer ejemplos/{nombre}: {error}"));
    let (resultado, salida) = correr(&fuente, entrada);
    resultado.unwrap_or_else(|error| panic!("ejemplos/{nombre} debe ejecutarse: {error}"));
    salida
}

#[test]
fn los_ejemplos_producen_la_salida_esperada() {
    assert_eq!(
        correr_ejemplo("hola_mundo.zor", Vec::new()),
        "Hola, mundo desde Zor\n"
    );
    assert_eq!(
        correr_ejemplo("variables_tipos.zor", Vec::new()),
        "Ana\n31\n1.68\nverdadero\n"
    );
    assert_eq!(
        correr_ejemplo("control_flujo.zor", Vec::new()),
        "1\n3\nAprobado\nExcelente\nExcelente\n"
    );
    assert_eq!(
        correr_ejemplo("tareas.zor", Vec::new()),
        "Hola, Zor\n9\nHola, Zor\n"
    );
    assert_eq!(
        correr_ejemplo("colecciones.zor", Vec::new()),
        "manzana\n2\nAna\n0\n1\n2\n"
    );
    assert_eq!(correr_ejemplo("prestamos.zor", Vec::new()), "Hola!\nHola\n");
    assert_eq!(
        correr_ejemplo("canales.zor", Vec::new()),
        "Hola\ndesde un canal\nFin\n"
    );
    assert_eq!(
        correr_ejemplo("entrada_salida.zor", vec!["Jefe".to_string()]),
        "¿Cómo te llamas? Hola, Jefe\n"
    );
    // Errores: el mensaje exacto es del runtime; la categoría, de la
    // especificación (§9.1).
    let salida_errores = correr_ejemplo("errores.zor", Vec::new());
    let lineas: Vec<&str> = salida_errores.lines().collect();
    assert_eq!(lineas.len(), 2, "{salida_errores}");
    assert!(
        lineas[0].starts_with("No se pudo: ") && lineas[0].contains("fuera de rango"),
        "{salida_errores}"
    );
    assert_eq!(lineas[1], "division");
    // Concurrencia: el orden entre hilos no está garantizado (§10),
    // pero «Fin» va tras la unión implícita.
    let salida_concurrencia = correr_ejemplo("concurrencia.zor", Vec::new());
    let lineas: Vec<&str> = salida_concurrencia.lines().collect();
    assert_eq!(lineas.len(), 3, "{salida_concurrencia}");
    assert!(lineas.contains(&"Hola"), "{salida_concurrencia}");
    assert!(lineas.contains(&"desde otro hilo"), "{salida_concurrencia}");
    assert_eq!(lineas[2], "Fin");
}

#[test]
fn los_casos_negativos_siguen_fallando_en_el_frontend() {
    let directorio = Path::new("tests/conformidad/negativos");
    let mut rutas: Vec<_> = fs::read_dir(directorio)
        .expect("leer negativos")
        .map(|entrada| entrada.expect("entrada").path())
        .filter(|ruta| ruta.extension().is_some_and(|ext| ext == "zor"))
        .collect();
    rutas.sort();
    assert_eq!(rutas.len(), 14);
    for ruta in rutas {
        let fuente = fs::read_to_string(&ruta).expect("leer caso negativo");
        let (resultado, salida) = correr(&fuente, Vec::new());
        assert!(
            matches!(resultado, Err(ErrorPrograma::Compilacion(_))),
            "{} debe fallar en compilación y fue {resultado:?}",
            ruta.display()
        );
        assert_eq!(salida, "", "{} no debe producir salida", ruta.display());
    }
}

#[test]
fn aritmetica_decimal_y_mixta_sigue_ieee_754() {
    let (resultado, salida) = correr(
        "mostrar 7.0 / 2\nmostrar 1 + 0.5\nmostrar 1.0 / 0.0\nmostrar 0.0 / 0.0 es 0.0 / 0.0\n",
        Vec::new(),
    );
    resultado.expect("sin error");
    assert_eq!(salida, "3.5\n1.5\ninfinito\nfalso\n");
}

#[test]
fn cortocircuito_no_evalua_el_lado_que_no_decide() {
    let (resultado, salida) = correr(
        "mostrar falso y 1 / 0 es 0\nmostrar verdadero o 1 / 0 es 0\n",
        Vec::new(),
    );
    resultado.expect("sin error: el lado derecho no se evalúa");
    assert_eq!(salida, "falso\nverdadero\n");
}

#[test]
fn recursion_y_ambitos_en_ejecucion() {
    let fuente = "tarea factorial(n: Entero) -> Entero\n    si n menor o igual que 1\n        devolver 1\n    devolver n * factorial(n - 1)\n\nmostrar factorial(5)\ndefinir x = 1\nsi verdadero\n    definir x = 2\n    mostrar x\nmostrar x\n";
    let (resultado, salida) = correr(fuente, Vec::new());
    resultado.expect("sin error");
    assert_eq!(salida, "120\n2\n1\n");
}

#[test]
fn mapa_conserva_orden_de_insercion_y_crea_claves() {
    let fuente = "definir mutable mapa = {\"b\": 2, \"a\": 1}\nmapa[\"c\"] = 3\nmapa[\"b\"] = 20\nmostrar mapa\nmostrar longitud(mapa)\n";
    let (resultado, salida) = correr(fuente, Vec::new());
    resultado.expect("sin error");
    assert_eq!(salida, "{\"b\": 20, \"a\": 1, \"c\": 3}\n3\n");
}

#[test]
fn error_dentro_de_si_falla_se_propaga_al_intentar_externo() {
    let fuente = "intentar\n    intentar\n        mostrar 1 / 0\n    si falla error\n        mostrar 2 / 0\nsi falla error\n    mostrar error.categoria\n";
    let (resultado, salida) = correr(fuente, Vec::new());
    resultado.expect("capturado por el externo");
    assert_eq!(salida, "division\n");
}

#[test]
fn en_paralelo_mueve_una_mutable_a_un_solo_hilo() {
    let fuente = "definir mutable mensaje = \"hola\"\nen paralelo\n    hilo\n        mensaje = mensaje + \" desde el hilo\"\n        mostrar mensaje\nmostrar \"Fin\"\n";
    let (resultado, salida) = correr(fuente, Vec::new());
    resultado.expect("sin error");
    assert_eq!(salida, "hola desde el hilo\nFin\n");
}

#[test]
fn uso_tras_mover_en_segunda_iteracion_es_error_de_propiedad() {
    // El frontend analiza el cuerpo del bucle una vez; la segunda
    // iteración detecta el uso tras mover en ejecución.
    let fuente = "definir texto = \"a\"\ndefinir mutable vueltas = 0\nmientras vueltas menor que 2\n    vueltas = vueltas + 1\n    definir copia = texto\n    mostrar copia\n";
    let (resultado, salida) = correr(fuente, Vec::new());
    match resultado {
        Err(ErrorPrograma::Ejecucion(error)) => {
            assert_eq!(error.categoria, "propiedad");
            assert!(!error.capturable);
        }
        otro => panic!("se esperaba error de propiedad y fue {otro:?}"),
    }
    assert_eq!(salida, "a\n");
}

#[test]
fn limite_de_llamadas_es_configurable() {
    let io = EntradaSalidaMemoria::nueva(Vec::new());
    let resultado = ejecutar_con_opciones(
        "tarea cuenta(n: Entero) -> Entero\n    si n es 0\n        devolver 0\n    devolver cuenta(n - 1)\n\nmostrar cuenta(10)\n",
        None,
        OpcionesEjecucion::default().con_limite_llamadas(5),
        io,
    );
    match resultado {
        Err(ErrorPrograma::Ejecucion(error)) => assert_eq!(error.categoria, "limite"),
        otro => panic!("se esperaba límite y fue {otro:?}"),
    }
}
