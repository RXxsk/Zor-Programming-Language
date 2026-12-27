//! Fuzzing determinista de Zor (Etapa 7), sin dependencias externas.
//!
//! Arnés propio con semilla: muta un corpus semilla (programas,
//! manifiesto, `zor.lock` y marcos IPC válidos e inválidos) y lo pasa
//! por las superficies que reciben entrada no confiable: frontend
//! (lexer, parser, semántica, propiedad y capacidades), manifiesto,
//! deserialización de `zor.lock`, IPC de Zor Shield en ambos sentidos,
//! runtime con límites acotados y generación de Rust.
//!
//! Invariantes comprobadas en cada iteración: nunca panic ni cuelgue
//! (límites de pasos y salida acotada en el runtime), todo rechazo
//! lleva diagnósticos con categoría y posición, denegación por
//! defecto (el runtime de la campaña no concede ninguna capacidad),
//! un marco IPC aceptado se re-codifica y se vuelve a aceptar igual, y
//! el Rust generado siempre prohíbe `unsafe` sin contenerlo.
//!
//! La misma semilla produce siempre la misma campaña, así que un
//! hallazgo se reproduce con `ejecutar_campana(semilla, iteraciones)`
//! y queda como caso de regresión. La suite corre una campaña acotada
//! y rápida; para corridas largas está el ejemplo
//! `examples/fuzzing_extendido.rs`:
//!
//! ```sh
//! cargo run --release --example fuzzing_extendido -- 20261226 200000
//! ```
//!
//! Esto es fuzzing de mutación determinista, no un fuzzer con
//! cobertura (tipo libFuzzer/AFL): no se afirma cobertura de código.

use std::io::Cursor;

use crate::runtime::{ejecutar_con_opciones, EntradaSalida, ErrorEjecucion, OpcionesEjecucion};
use crate::shield::ipc::{
    enviar_supervisor, enviar_trabajador, recibir_supervisor, recibir_trabajador,
    MensajeSupervisor, MensajeTrabajador, VERSION_PROTOCOLO,
};

/// Resultado de una campaña de fuzzing: conteos por superficie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InformeFuzzing {
    /// Semilla de la campaña (reproduce la misma secuencia).
    pub semilla: u64,
    /// Iteraciones totales ejecutadas.
    pub iteraciones: usize,
    /// Programas mutados que el frontend aceptó.
    pub frontend_aceptados: usize,
    /// Programas mutados que el frontend rechazó con diagnósticos.
    pub frontend_rechazados: usize,
    /// Manifiestos mutados aceptados.
    pub manifiesto_aceptados: usize,
    /// Manifiestos mutados rechazados con diagnósticos.
    pub manifiesto_rechazados: usize,
    /// Marcos IPC mutados aceptados (y re-codificados iguales).
    pub ipc_aceptados: usize,
    /// Marcos IPC mutados rechazados como error de protocolo.
    pub ipc_rechazados: usize,
    /// Textos `zor.lock` mutados aceptados.
    pub bloqueo_aceptados: usize,
    /// Textos `zor.lock` mutados rechazados.
    pub bloqueo_rechazados: usize,
    /// Programas aceptados ejecutados en el runtime acotado.
    pub runtime_ejecutados: usize,
    /// Ejecuciones que terminaron con error tipado (no panic).
    pub runtime_con_error: usize,
    /// Programas para los que se generó Rust seguro comprobado.
    pub codegen_generados: usize,
}

/// Generador pseudoaleatorio xorshift64*: determinista por semilla,
/// sin dependencias. No es criptográfico ni pretende serlo.
struct Aleatorio(u64);

impl Aleatorio {
    fn nuevo(semilla: u64) -> Self {
        Self(semilla.max(1))
    }

    fn siguiente(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn indice(&mut self, limite: usize) -> usize {
        if limite == 0 {
            return 0;
        }
        usize::try_from(self.siguiente() % limite as u64).unwrap_or(0)
    }
}

const CORPUS_PROGRAMAS: &[&str] = &[
    "mostrar \"Hola, mundo desde Zor\"\n",
    "definir nombre = \"Ana\"\ndefinir edad = 31\nmostrar nombre\nmostrar edad + 1\n",
    "definir mutable total = 0\npor cada n en rango(5)\n    total = total + n\nmostrar total\n",
    "tarea saludar(quien: Texto) -> Texto\n    devolver \"Hola, \" + quien\nmostrar saludar(\"Zor\")\n",
    "definir lista = [1, 2, 3]\nmostrar lista[0]\nmostrar longitud(lista)\n",
    "definir mapa = {\"nombre\": \"Ana\"}\nmostrar mapa[\"nombre\"]\n",
    "intentar\n    mostrar 1 / 0\nsi falla error\n    mostrar error.categoria\n",
    "definir mutable texto = \"Hola\"\ntarea agregar(prestar mutable t: Texto)\n    t = t + \"!\"\nagregar(prestar mutable texto)\nmostrar texto\n",
    "en paralelo\n    hilo\n        mostrar \"Hola\"\n    hilo\n        mostrar \"desde otro hilo\"\nmostrar \"Fin\"\n",
    "definir respuesta = pedir \"¿Cómo te llamas? \"\nmostrar respuesta\n",
    "definir ahora = tiempo_actual()\nmostrar ahora\n",
    "mostrar leer_archivo(\"nota.txt\")\n",
    "si verdadero y no falso\n    mostrar \"sí\"\nsi no\n    mostrar \"no\"\n",
    "definir x = 9223372036854775807\nmostrar x + 1\n",
    "mostrar no_existe\n",
    "definir x = \"sin cerrar\n",
    "mostrar 1 mayor que 2 mayor que 3\n",
    "definir mutable compartido = 0\nen paralelo\n    hilo\n        compartido = 1\n",
    // `usar` sin proyecto lo rechaza el frontend; los canales no
    // entran en el corpus ejecutable porque un mutante con un
    // `recibir` sin envío bloquearía la campaña (contrapresión):
    // se prueban con casos deterministas en calidad_etapa7.
    "usar saludo\nmostrar 1\n",
];

const CORPUS_MANIFIESTO: &str = "aplicacion \"Prueba\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n        permitir archivos.leer en \"datos\"\n        permitir red.conectar a \"ejemplo.local\"\n        limite tiempo 5000 ms\ndependencia saludo en \"paquetes/saludo\" version \"0.1.0\"\n";

const CORPUS_BLOQUEO: &str = "formato = \"zor.lock\"\nversion = 1\n[[paquete]]\nnombre = \"saludo\"\nruta = \"paquetes/saludo\"\nversion = \"0.1.0\"\nhash = \"0000000000000000000000000000000000000000000000000000000000000000\"\n";

const DICCIONARIO: &[&str] = &[
    "definir",
    "mutable",
    "mostrar",
    "tarea",
    "devolver",
    "si",
    "si no",
    "mientras",
    "por cada",
    "en",
    "intentar",
    "si falla",
    "en paralelo",
    "hilo",
    "prestar",
    "clonar",
    "pedir",
    "verdadero",
    "falso",
    "nulo",
    "y",
    "o",
    "no",
    "es",
    "mayor que",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "=",
    "+",
    "-",
    "*",
    "/",
    "%",
    ",",
    ":",
    ".",
    "\"texto\"",
    "123",
    "1.5",
    "9223372036854775807",
    "nombre",
    "\n",
    "    ",
    "\t",
    "# comentario\n",
    "tiempo_actual()",
    "leer_archivo(\"x\")",
    "usar saludo\n",
    "crear_canal(1)",
    "permitir",
    "tiempo.consultar",
    "archivos.leer",
    "[[paquete]]",
    "hash = ",
    "\\u{1F600}",
    "ñandú",
];

/// Muta un texto del corpus: sustituye, inserta, borra, trunca o
/// duplica un fragmento, a veces con piezas del diccionario.
fn mutar(aleatorio: &mut Aleatorio, base: &str) -> String {
    let mut caracteres: Vec<char> = base.chars().collect();
    let mutaciones = 1 + aleatorio.indice(4);
    for _ in 0..mutaciones {
        if caracteres.is_empty() {
            caracteres.extend("mostrar 1\n".chars());
        }
        match aleatorio.indice(6) {
            0 => {
                let posicion = aleatorio.indice(caracteres.len());
                let pieza = DICCIONARIO[aleatorio.indice(DICCIONARIO.len())];
                caracteres.splice(posicion..posicion, pieza.chars());
            }
            1 => {
                let posicion = aleatorio.indice(caracteres.len());
                let pieza = DICCIONARIO[aleatorio.indice(DICCIONARIO.len())];
                caracteres.splice(posicion..=posicion, pieza.chars());
            }
            2 => {
                let posicion = aleatorio.indice(caracteres.len());
                caracteres.remove(posicion);
            }
            3 => {
                let corte = aleatorio.indice(caracteres.len());
                caracteres.truncate(corte);
            }
            4 => {
                let inicio = aleatorio.indice(caracteres.len());
                let fin = (inicio + 1 + aleatorio.indice(16)).min(caracteres.len());
                let fragmento: Vec<char> = caracteres[inicio..fin].to_vec();
                let destino = aleatorio.indice(caracteres.len() + 1);
                caracteres.splice(destino..destino, fragmento);
            }
            _ => {
                let posicion = aleatorio.indice(caracteres.len());
                caracteres[posicion] =
                    char::from_u32(u32::try_from(aleatorio.indice(0x300)).unwrap_or(0x61))
                        .unwrap_or('a');
            }
        }
        if caracteres.len() > 8192 {
            caracteres.truncate(8192);
        }
    }
    caracteres.into_iter().collect()
}

/// Muta bytes de un marco IPC ya codificado.
fn mutar_bytes(aleatorio: &mut Aleatorio, base: &[u8]) -> Vec<u8> {
    let mut bytes = base.to_vec();
    for _ in 0..=aleatorio.indice(4) {
        if bytes.is_empty() {
            bytes.push(0);
        }
        match aleatorio.indice(4) {
            0 => {
                let posicion = aleatorio.indice(bytes.len());
                bytes[posicion] = u8::try_from(aleatorio.indice(256)).unwrap_or(0);
            }
            1 => {
                let posicion = aleatorio.indice(bytes.len());
                bytes.remove(posicion);
            }
            2 => {
                let posicion = aleatorio.indice(bytes.len() + 1);
                bytes.insert(posicion, u8::try_from(aleatorio.indice(256)).unwrap_or(0));
            }
            _ => {
                let corte = aleatorio.indice(bytes.len());
                bytes.truncate(corte);
            }
        }
    }
    bytes
}

/// Salida de consola acotada para el runtime de la campaña: descarta
/// lo que pase del tope para que un programa mutado no agote memoria
/// a base de `mostrar`.
struct SalidaAcotada {
    guardado: usize,
}

impl EntradaSalida for SalidaAcotada {
    fn mostrar(&mut self, texto: &str) {
        self.guardado = self.guardado.saturating_add(texto.len()).min(64 * 1024);
    }

    fn pedir(&mut self, _mensaje: &str) -> Result<String, ErrorEjecucion> {
        Ok("Jefe".to_string())
    }

    fn ahora_millis(&mut self) -> i64 {
        1_700_000_000_000
    }
}

fn comprobar_diagnosticos(
    diagnosticos: &[crate::ast::Diagnostico],
    semilla: u64,
    iteracion: usize,
    entrada: &str,
) {
    assert!(
        !diagnosticos.is_empty(),
        "fuzzing semilla {semilla} iteración {iteracion}: rechazo sin diagnósticos para {entrada:?}"
    );
    for diagnostico in diagnosticos {
        assert!(
            diagnostico.posicion.linea >= 1 && diagnostico.posicion.columna >= 1,
            "fuzzing semilla {semilla} iteración {iteracion}: diagnóstico sin posición válida {diagnostico} para {entrada:?}"
        );
        assert!(
            !diagnostico.mensaje.is_empty(),
            "fuzzing semilla {semilla} iteración {iteracion}: diagnóstico sin mensaje para {entrada:?}"
        );
    }
}

/// Ejecuta una campaña determinista de `iteraciones` mutaciones
/// repartidas entre frontend, manifiesto, IPC, `zor.lock` y
/// runtime/codegen, comprobando las invariantes del módulo.
///
/// # Panics
///
/// Si una invariante se viola, con la semilla, la iteración y la
/// entrada que la disparó, para reproducir el hallazgo.
#[must_use]
// El arnés comunica un hallazgo abortando con semilla, iteración y
// entrada: panic/expect aquí son el mecanismo de reporte, no rutas
// de producción sobre entrada no confiable.
#[allow(
    clippy::too_many_lines,
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used
)]
pub fn ejecutar_campana(semilla: u64, iteraciones: usize) -> InformeFuzzing {
    let mut aleatorio = Aleatorio::nuevo(semilla);
    let mut informe = InformeFuzzing {
        semilla,
        iteraciones,
        frontend_aceptados: 0,
        frontend_rechazados: 0,
        manifiesto_aceptados: 0,
        manifiesto_rechazados: 0,
        ipc_aceptados: 0,
        ipc_rechazados: 0,
        bloqueo_aceptados: 0,
        bloqueo_rechazados: 0,
        runtime_ejecutados: 0,
        runtime_con_error: 0,
        codegen_generados: 0,
    };

    // Marcos IPC semilla en ambos sentidos.
    let mut marco_supervisor = Vec::new();
    enviar_supervisor(
        &mut marco_supervisor,
        &MensajeSupervisor::Iniciar {
            version: VERSION_PROTOCOLO,
            nonce: "nonce-de-prueba".to_string(),
            limite_pasos: 10_000,
            limite_llamadas: 256,
            limite_bytes_mensaje: 4096,
            fuente: "mostrar \"hola\"\n".to_string(),
            manifiesto: Some(CORPUS_MANIFIESTO.to_string()),
        },
        4096,
    )
    .expect("marco semilla supervisor");
    let mut marco_trabajador = Vec::new();
    enviar_trabajador(
        &mut marco_trabajador,
        &MensajeTrabajador::Capacidad {
            id: 7,
            capacidad: "archivos.leer".to_string(),
            operacion: "leer_archivo".to_string(),
            argumentos: vec!["nota.txt".to_string()],
        },
        4096,
    )
    .expect("marco semilla trabajador");

    for iteracion in 0..iteraciones {
        match iteracion % 5 {
            0 => {
                let base = CORPUS_PROGRAMAS[aleatorio.indice(CORPUS_PROGRAMAS.len())];
                let entrada = mutar(&mut aleatorio, base);
                match crate::analizar(&entrada) {
                    Ok(_) => informe.frontend_aceptados += 1,
                    Err(diagnosticos) => {
                        informe.frontend_rechazados += 1;
                        comprobar_diagnosticos(&diagnosticos, semilla, iteracion, &entrada);
                    }
                }
            }
            1 => {
                let entrada = mutar(&mut aleatorio, CORPUS_MANIFIESTO);
                match crate::capabilities::analizar_manifiesto(&entrada) {
                    Ok(_) => informe.manifiesto_aceptados += 1,
                    Err(diagnosticos) => {
                        informe.manifiesto_rechazados += 1;
                        comprobar_diagnosticos(&diagnosticos, semilla, iteracion, &entrada);
                    }
                }
            }
            2 => {
                if iteracion % 10 == 2 {
                    let bytes = mutar_bytes(&mut aleatorio, &marco_supervisor);
                    match recibir_supervisor(&mut Cursor::new(&bytes), 4096) {
                        Ok(Some(mensaje)) => {
                            informe.ipc_aceptados += 1;
                            let mut recodificado = Vec::new();
                            enviar_supervisor(&mut recodificado, &mensaje, 4096).unwrap_or_else(
                                |error| {
                                    panic!(
                                        "fuzzing semilla {semilla} iteración {iteracion}: marco supervisor aceptado no re-codifica: {error}"
                                    )
                                },
                            );
                            let releido = recibir_supervisor(&mut Cursor::new(&recodificado), 4096)
                                .expect("releer marco supervisor");
                            assert_eq!(
                                releido.as_ref(),
                                Some(&mensaje),
                                "fuzzing semilla {semilla} iteración {iteracion}: ida y vuelta IPC supervisor difiere"
                            );
                        }
                        Ok(None) | Err(_) => informe.ipc_rechazados += 1,
                    }
                } else {
                    let bytes = mutar_bytes(&mut aleatorio, &marco_trabajador);
                    match recibir_trabajador(&mut Cursor::new(&bytes), 4096) {
                        Ok(Some(mensaje)) => {
                            informe.ipc_aceptados += 1;
                            let mut recodificado = Vec::new();
                            enviar_trabajador(&mut recodificado, &mensaje, 4096).unwrap_or_else(
                                |error| {
                                    panic!(
                                        "fuzzing semilla {semilla} iteración {iteracion}: marco trabajador aceptado no re-codifica: {error}"
                                    )
                                },
                            );
                            let releido = recibir_trabajador(&mut Cursor::new(&recodificado), 4096)
                                .expect("releer marco trabajador");
                            assert_eq!(
                                releido.as_ref(),
                                Some(&mensaje),
                                "fuzzing semilla {semilla} iteración {iteracion}: ida y vuelta IPC trabajador difiere"
                            );
                        }
                        Ok(None) | Err(_) => informe.ipc_rechazados += 1,
                    }
                }
            }
            3 => {
                let entrada = mutar(&mut aleatorio, CORPUS_BLOQUEO);
                match crate::paquetes::analizar_bloqueo(&entrada) {
                    Ok(entradas) => {
                        informe.bloqueo_aceptados += 1;
                        for entrada_bloqueo in &entradas {
                            assert_eq!(
                                entrada_bloqueo.hash.len(),
                                64,
                                "fuzzing semilla {semilla} iteración {iteracion}: hash aceptado sin 64 dígitos"
                            );
                        }
                    }
                    Err(_) => informe.bloqueo_rechazados += 1,
                }
            }
            _ => {
                let base = CORPUS_PROGRAMAS[aleatorio.indice(CORPUS_PROGRAMAS.len())];
                let entrada = mutar(&mut aleatorio, base);
                if crate::analizar(&entrada).is_ok() {
                    informe.runtime_ejecutados += 1;
                    let opciones = OpcionesEjecucion::default()
                        .con_limite_pasos(20_000)
                        .con_limite_llamadas(64);
                    // Sin manifiesto y sin conceder nada: denegación
                    // por defecto también bajo fuzzing.
                    if ejecutar_con_opciones(
                        &entrada,
                        None,
                        opciones,
                        SalidaAcotada { guardado: 0 },
                    )
                    .is_err()
                    {
                        informe.runtime_con_error += 1;
                    }
                    let rust = crate::codegen::generar_desde_fuente(
                        &entrada,
                        None,
                        &crate::codegen::OpcionesGeneracion::default(),
                    )
                    .unwrap_or_else(|diagnosticos| {
                        panic!(
                            "fuzzing semilla {semilla} iteración {iteracion}: codegen rechazó un programa aceptado {diagnosticos:?} para {entrada:?}"
                        )
                    });
                    assert!(
                        rust.contains("#![forbid(unsafe_code)]")
                            && rust.matches("unsafe").count() == 1,
                        "fuzzing semilla {semilla} iteración {iteracion}: Rust generado sin prohibición de unsafe o con unsafe para {entrada:?}"
                    );
                    informe.codegen_generados += 1;
                }
            }
        }
    }
    informe
}
