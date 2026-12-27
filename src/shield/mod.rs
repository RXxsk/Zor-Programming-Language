//! Zor Shield: supervisor, broker e IPC (Etapa 5).
//!
//! Ejecución aislada de un programa Zor en un **proceso hijo
//! separado** (el mismo binario `zorc` en modo trabajador interno),
//! con entorno limpio, directorio de trabajo controlado y vacío,
//! comunicación solo por el IPC tipado y validado de [`ipc`] y
//! operaciones de capacidad atendidas una a una por el [`broker`] en
//! el proceso supervisor. El trabajador no recibe ninguna capacidad
//! concedida localmente: si el programa usa `tiempo_actual`, la
//! petición viaja al broker, que aplica la política efectiva
//! (declarado en el manifiesto ∩ concedido por el entorno).
//!
//! Precisión (especificación §12): desde 0.9.0, en Linux con
//! Landlock utilizable el trabajador se aplica además sandbox del
//! SO (Landlock + seccomp, ver [`platform::linux`]) antes de
//! ejecutar código Zor y reporta lo aplicado en su saludo IPC; solo
//! entonces hay aislamiento fuerte. En Windows, macOS o kernels
//! Linux sin Landlock sigue siendo separación de proceso con broker
//! y límites, sin frontera del SO frente a código nativo
//! comprometido. Si una ejecución exige aislamiento fuerte
//! ([`OpcionesAislado::exigir_aislamiento_fuerte`]) o la política
//! efectiva incluye capacidades que lo exigen (§12.2) y la
//! plataforma no lo aplica de verdad, el supervisor **falla de
//! forma cerrada** antes de ejecutar nada. Nada de esto está
//! auditado por un tercero.

pub mod broker;
pub mod ipc;
pub mod platform;

use std::collections::BTreeSet;
use std::fmt;
use std::io::{BufReader, Read as _};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::ast::{Diagnostico, Posicion};
use crate::capabilities;
use crate::runtime::{
    ejecutar_con_opciones, CapacidadesConcedidas, EntradaSalida, ErrorEjecucion, ErrorPrograma,
    OpcionesEjecucion, LIMITE_LLAMADAS_POR_DEFECTO, LIMITE_PASOS_POR_DEFECTO,
};

pub use broker::{Broker, Politica};
pub use ipc::{ErrorIpc, MensajeSupervisor, MensajeTrabajador};
pub use platform::CapacidadesPlataforma;

/// Argumento interno que pone al binario en modo trabajador. No es
/// un comando público: sin el nonce de sesión en el entorno, el
/// trabajador se niega a ejecutar nada.
pub const ARGUMENTO_TRABAJADOR: &str = "__shield_trabajador";

/// Variable de entorno con el nonce de sesión supervisor→trabajador.
/// El entorno del hijo se limpia entero salvo esta variable.
pub const VARIABLE_NONCE: &str = "ZOR_SHIELD_NONCE";

/// Variable de entorno que dice al trabajador si la ejecución exige
/// aislamiento fuerte: si vale `1` y el sandbox del SO no se puede
/// aplicar entero, el trabajador sale antes de ejecutar nada.
pub const VARIABLE_EXIGIR_FUERTE: &str = "ZOR_SHIELD_EXIGIR_FUERTE";

/// Tiempo máximo de ejecución aislada por defecto.
pub const TIEMPO_MAXIMO_POR_DEFECTO: Duration = Duration::from_secs(60);
/// Salida máxima capturada/emitida por defecto, en bytes.
pub const LIMITE_SALIDA_POR_DEFECTO: usize = 1024 * 1024;
/// Mensajes IPC máximos por ejecución, por defecto.
pub const LIMITE_MENSAJES_POR_DEFECTO: usize = 100_000;
/// Mensajes IPC máximos por segundo, por defecto.
pub const LIMITE_MENSAJES_POR_SEGUNDO_POR_DEFECTO: usize = 20_000;

const LIMITE_STDERR_BYTES: usize = 64 * 1024;
const GRACIA_CIERRE: Duration = Duration::from_secs(2);

/// Opciones de una ejecución aislada con Zor Shield.
#[derive(Debug, Clone)]
pub struct OpcionesAislado {
    /// Capacidades que el entorno concede explícitamente. La
    /// política efectiva es declarado ∩ concedido.
    pub concedidas: BTreeSet<String>,
    /// Tiempo máximo de ejecución; el límite `tiempo` del
    /// manifiesto puede acortarlo, nunca alargarlo.
    pub tiempo_maximo: Duration,
    /// Bytes máximos de salida de consola emitidos.
    pub limite_salida_bytes: usize,
    /// Mensajes IPC máximos del trabajador.
    pub limite_mensajes: usize,
    /// Mensajes IPC máximos por segundo.
    pub limite_mensajes_por_segundo: usize,
    /// Tamaño máximo de cada marco IPC, en bytes.
    pub limite_bytes_mensaje: usize,
    /// Límite de pasos del runtime en el trabajador.
    pub limite_pasos: u64,
    /// Límite de profundidad de llamadas en el trabajador.
    pub limite_llamadas: usize,
    /// Si es `true`, exige aislamiento fuerte del SO y falla de
    /// forma cerrada si la plataforma no lo aplica de verdad (en
    /// Linux con Landlock, el trabajador aplica Landlock+seccomp).
    pub exigir_aislamiento_fuerte: bool,
    /// Reloj fijo del broker, para pruebas deterministas.
    pub reloj_fijo_millis: Option<i64>,
    /// Directorio base del proyecto: las raíces `en "..."` que el
    /// broker aplica se resuelven relativas a él (Etapa 6).
    pub directorio_base: PathBuf,
    /// Ejecutable trabajador alternativo. Solo para pruebas de
    /// contención del supervisor y uso embebido; la CLI nunca lo
    /// expone y por defecto es el propio binario.
    pub ejecutable_trabajador: Option<PathBuf>,
}

impl Default for OpcionesAislado {
    fn default() -> Self {
        Self {
            concedidas: BTreeSet::new(),
            tiempo_maximo: TIEMPO_MAXIMO_POR_DEFECTO,
            limite_salida_bytes: LIMITE_SALIDA_POR_DEFECTO,
            limite_mensajes: LIMITE_MENSAJES_POR_DEFECTO,
            limite_mensajes_por_segundo: LIMITE_MENSAJES_POR_SEGUNDO_POR_DEFECTO,
            limite_bytes_mensaje: ipc::LIMITE_BYTES_MENSAJE_POR_DEFECTO,
            limite_pasos: LIMITE_PASOS_POR_DEFECTO,
            limite_llamadas: LIMITE_LLAMADAS_POR_DEFECTO,
            exigir_aislamiento_fuerte: false,
            reloj_fijo_millis: None,
            directorio_base: PathBuf::from("."),
            ejecutable_trabajador: None,
        }
    }
}

impl OpcionesAislado {
    /// Opciones concediendo las capacidades dadas.
    #[must_use]
    pub fn con_concedidas(mut self, concedidas: BTreeSet<String>) -> Self {
        self.concedidas = concedidas;
        self
    }

    /// Opciones con otro tiempo máximo de ejecución.
    #[must_use]
    pub const fn con_tiempo_maximo(mut self, tiempo: Duration) -> Self {
        self.tiempo_maximo = tiempo;
        self
    }
}

/// Resultado de una ejecución aislada que terminó bien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoAislado {
    /// Mensajes IPC recibidos del trabajador.
    pub mensajes_recibidos: usize,
    /// Bytes de salida de consola emitidos.
    pub bytes_salida: usize,
    /// Peticiones de capacidad atendidas por el broker.
    pub peticiones_atendidas: u64,
    /// Peticiones de capacidad denegadas por el broker.
    pub peticiones_denegadas: u64,
    /// Sandbox del SO realmente aplicado por el trabajador, según su
    /// saludo IPC: `landlock+seccomp` o `ninguno`.
    pub sandbox_aplicado: String,
    /// Si el sandbox aplicado es aislamiento fuerte del SO.
    pub aislamiento_fuerte_aplicado: bool,
}

/// Por qué una ejecución aislada no se hizo o no terminó bien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorShield {
    /// El frontend rechazó el programa o el manifiesto antes de
    /// crear el proceso hijo: no se ejecutó nada.
    Compilacion(Vec<Diagnostico>),
    /// Error tipado del programa que ningún `intentar` capturó.
    Ejecucion(ErrorEjecucion),
    /// El trabajador superó el tiempo máximo y fue terminado.
    TiempoAgotado(Duration),
    /// La salida superó el límite y el trabajador fue terminado.
    LimiteSalida(usize),
    /// La memoria residente superó el límite del manifiesto y el
    /// trabajador fue terminado (solo donde se puede observar).
    LimiteMemoria(u64),
    /// Protocolo IPC inválido, inundación de mensajes o trabajador
    /// que no sigue el protocolo: fue terminado.
    Ipc(ErrorIpc),
    /// Se exigía aislamiento fuerte y la plataforma no lo aplica:
    /// no se ejecutó nada (fallo cerrado, §12.2).
    AislamientoFuerteNoDisponible(String),
    /// Fallo del supervisor: no se pudo crear el hijo, terminó sin
    /// avisar, etc.
    Supervisor(String),
}

impl fmt::Display for ErrorShield {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compilacion(diagnosticos) => {
                for (indice, diagnostico) in diagnosticos.iter().enumerate() {
                    if indice > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{diagnostico}")?;
                }
                Ok(())
            }
            Self::Ejecucion(error) => write!(f, "{error}"),
            Self::TiempoAgotado(tiempo) => write!(
                f,
                "[limite] tiempo máximo de ejecución aislada superado ({} ms); proceso terminado",
                tiempo.as_millis()
            ),
            Self::LimiteSalida(limite) => write!(
                f,
                "[limite] salida máxima superada ({limite} bytes); proceso terminado"
            ),
            Self::LimiteMemoria(limite) => write!(
                f,
                "[limite] memoria máxima del manifiesto superada ({limite} bytes); proceso terminado"
            ),
            Self::Ipc(error) => write!(f, "[concurrencia] {error}; proceso terminado"),
            Self::AislamientoFuerteNoDisponible(mensaje) => {
                write!(f, "[capacidad] {mensaje}; no se ejecutó nada")
            }
            Self::Supervisor(mensaje) => write!(f, "[concurrencia] supervisor: {mensaje}"),
        }
    }
}

impl std::error::Error for ErrorShield {}

/// Ejecuta un programa Zor en un proceso hijo separado, con broker
/// de capacidades y límites del supervisor.
///
/// El análisis completo (frontend + manifiesto) ocurre en el
/// supervisor antes de crear el hijo: un programa inválido no crea
/// proceso. La salida de consola se entrega a `salida` a medida que
/// llega (con tope); `pedir` muestra su mensaje por `salida` y
/// obtiene la línea de `entrada` (`None` = fin de entrada). El
/// tiempo esperando una línea de entrada cuenta dentro del tiempo
/// máximo, aunque el supervisor no puede interrumpir la espera de
/// `entrada` mientras está bloqueada.
///
/// # Errores
///
/// [`ErrorShield`] según la causa; en todos los caminos el hijo
/// queda terminado y recogido, y su directorio temporal borrado.
#[allow(
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::needless_pass_by_value,
    clippy::too_many_lines
)]
pub fn ejecutar_aislado(
    fuente: &str,
    manifiesto: Option<&str>,
    opciones: OpcionesAislado,
    entrada: &mut dyn FnMut() -> Option<String>,
    salida: &mut dyn FnMut(&str),
) -> Result<ResultadoAislado, ErrorShield> {
    if opciones.limite_bytes_mensaje < 8192 {
        return Err(ErrorShield::Supervisor(
            "el límite de mensaje IPC debe ser de al menos 8192 bytes".to_string(),
        ));
    }
    if fuente.len() + manifiesto.map_or(0, str::len) > opciones.limite_bytes_mensaje {
        return Err(ErrorShield::Ipc(ErrorIpc(
            "el programa y su manifiesto superan el tamaño máximo de mensaje IPC".to_string(),
        )));
    }

    // Análisis y política antes de crear ningún proceso.
    let manifiesto_analizado = match manifiesto {
        Some(texto) => {
            Some(capabilities::analizar_manifiesto(texto).map_err(ErrorShield::Compilacion)?)
        }
        None => None,
    };
    crate::analizar_con_manifiesto(fuente, manifiesto).map_err(ErrorShield::Compilacion)?;
    let politica = Politica::nueva(manifiesto_analizado.as_ref(), opciones.concedidas.clone());
    let plataforma = platform::capacidades();
    if opciones.exigir_aislamiento_fuerte && !plataforma.aislamiento_fuerte {
        return Err(ErrorShield::AislamientoFuerteNoDisponible(format!(
            "se exige aislamiento fuerte y el adaptador {} no lo aplica: {}",
            plataforma.plataforma, plataforma.no_implementado
        )));
    }
    let exigen: Vec<String> = politica
        .efectivas_que_exigen_aislamiento_fuerte()
        .iter()
        .map(|capacidad| (*capacidad).to_string())
        .collect();
    if !exigen.is_empty() && !plataforma.aislamiento_fuerte {
        return Err(ErrorShield::AislamientoFuerteNoDisponible(format!(
            "las capacidades efectivas {} exigen proceso aislado con controles del SO (§12.2) y el adaptador {} no los aplica: {}",
            exigen.join(", "),
            plataforma.plataforma,
            plataforma.no_implementado
        )));
    }

    let tiempo_maximo = match politica.limite_tiempo_ms() {
        Some(ms) => opciones.tiempo_maximo.min(Duration::from_millis(ms)),
        None => opciones.tiempo_maximo,
    };
    let limite_memoria = politica.limite_memoria_bytes();
    let mut broker = Broker::nuevo(politica).con_directorio_base(opciones.directorio_base.clone());
    if let Some(reloj) = opciones.reloj_fijo_millis {
        broker = broker.con_reloj_fijo(reloj);
    }

    let ejecutable = match &opciones.ejecutable_trabajador {
        Some(ruta) => ruta.clone(),
        None => std::env::current_exe().map_err(|fallo| {
            ErrorShield::Supervisor(format!("no se pudo localizar el propio binario: {fallo}"))
        })?,
    };
    let directorio = directorio_temporal()?;
    let nonce = generar_nonce();
    let mut comando = Command::new(&ejecutable);
    comando.arg(ARGUMENTO_TRABAJADOR);
    let exigir_fuerte = opciones.exigir_aislamiento_fuerte || !exigen.is_empty();
    platform::preparar_comando(&mut comando, &directorio, &nonce, exigir_fuerte);
    let hijo = comando.spawn().map_err(|fallo| {
        let _ = std::fs::remove_dir_all(&directorio);
        ErrorShield::Supervisor(format!(
            "no se pudo crear el proceso trabajador {}: {fallo}",
            ejecutable.display()
        ))
    })?;
    let mut guardia = GuardiaHijo { hijo, directorio };
    let pid = guardia.hijo.id();
    let (Some(mut stdin_hijo), Some(stdout_hijo), Some(stderr_hijo)) = (
        guardia.hijo.stdin.take(),
        guardia.hijo.stdout.take(),
        guardia.hijo.stderr.take(),
    ) else {
        return Err(ErrorShield::Supervisor(
            "no se pudieron canalizar las tuberías del proceso trabajador".to_string(),
        ));
    };

    // stderr capturado con tope, para que el hijo nunca se bloquee
    // escribiendo diagnósticos ni agote la memoria del supervisor.
    let stderr_capturado = Arc::new(Mutex::new(Vec::<u8>::new()));
    let hilo_stderr = {
        let destino = Arc::clone(&stderr_capturado);
        std::thread::spawn(move || {
            let mut lector = stderr_hijo;
            let mut bufer = [0_u8; 4096];
            loop {
                match lector.read(&mut bufer) {
                    Ok(0) | Err(_) => break,
                    Ok(leidos) => {
                        let mut guardado = destino
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let hueco = LIMITE_STDERR_BYTES.saturating_sub(guardado.len());
                        guardado.extend_from_slice(&bufer[..leidos.min(hueco)]);
                    }
                }
            }
        })
    };

    // Lector de marcos IPC con cola acotada: una inundación bloquea
    // al trabajador en la tubería, no acumula memoria aquí.
    let (emisor, receptor) = mpsc::sync_channel::<Result<MensajeTrabajador, ErrorIpc>>(64);
    let limite_bytes = opciones.limite_bytes_mensaje;
    let hilo_ipc = std::thread::spawn(move || {
        let mut lector = BufReader::new(stdout_hijo);
        loop {
            match ipc::recibir_trabajador(&mut lector, limite_bytes) {
                Ok(Some(mensaje)) => {
                    if emisor.send(Ok(mensaje)).is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    let _ = emisor.send(Err(error));
                    break;
                }
            }
        }
    });

    let inicio = MensajeSupervisor::Iniciar {
        version: ipc::VERSION_PROTOCOLO,
        nonce,
        limite_pasos: opciones.limite_pasos,
        limite_llamadas: opciones.limite_llamadas,
        limite_bytes_mensaje: opciones.limite_bytes_mensaje,
        fuente: fuente.to_string(),
        manifiesto: manifiesto.map(str::to_string),
    };
    if let Err(error) = ipc::enviar_supervisor(&mut stdin_hijo, &inicio, limite_bytes) {
        guardia.terminar();
        let _ = hilo_ipc.join();
        let _ = hilo_stderr.join();
        return Err(ErrorShield::Supervisor(format!(
            "no se pudo enviar el inicio al trabajador: {error}{}",
            extracto_stderr(&stderr_capturado)
        )));
    }

    let limite = Instant::now() + tiempo_maximo;
    let mut listo = false;
    let mut sandbox_aplicado = "ninguno".to_string();
    let mut mensajes_recibidos = 0_usize;
    let mut bytes_salida = 0_usize;
    let mut ultimo_id = 0_u64;
    let mut ventana = Instant::now();
    let mut en_ventana = 0_usize;

    // Emite salida contando el tope; devuelve Err si se supera.
    macro_rules! emitir {
        ($texto:expr) => {{
            let texto: &str = $texto;
            let hueco = opciones.limite_salida_bytes.saturating_sub(bytes_salida);
            if texto.len() > hueco {
                if hueco > 0 {
                    let corte = corte_utf8(texto, hueco);
                    salida(&texto[..corte]);
                }
                guardia.terminar();
                let _ = hilo_ipc.join();
                let _ = hilo_stderr.join();
                return Err(ErrorShield::LimiteSalida(opciones.limite_salida_bytes));
            }
            salida(texto);
            bytes_salida += texto.len();
        }};
    }

    let resultado = loop {
        let ahora = Instant::now();
        if ahora >= limite {
            guardia.terminar();
            break Err(ErrorShield::TiempoAgotado(tiempo_maximo));
        }
        if let Some(limite_memoria) = limite_memoria {
            if let Some(residente) = platform::memoria_residente_bytes(pid) {
                if residente > limite_memoria {
                    guardia.terminar();
                    break Err(ErrorShield::LimiteMemoria(limite_memoria));
                }
            }
        }
        let espera = Duration::from_millis(5).min(limite - ahora);
        let mensaje = match receptor.recv_timeout(espera) {
            Ok(Ok(mensaje)) => mensaje,
            Ok(Err(error)) => {
                guardia.terminar();
                break Err(ErrorShield::Ipc(error));
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                let estado = guardia.esperar();
                break Err(ErrorShield::Supervisor(format!(
                    "el trabajador terminó sin avisar (estado: {}){}",
                    estado.map_or_else(|| "desconocido".to_string(), |estado| estado.to_string()),
                    extracto_stderr(&stderr_capturado)
                )));
            }
        };

        mensajes_recibidos += 1;
        if mensajes_recibidos > opciones.limite_mensajes {
            guardia.terminar();
            break Err(ErrorShield::Ipc(ErrorIpc(format!(
                "inundación de mensajes IPC: más de {} mensajes",
                opciones.limite_mensajes
            ))));
        }
        if ventana.elapsed() >= Duration::from_secs(1) {
            ventana = Instant::now();
            en_ventana = 0;
        }
        en_ventana += 1;
        if en_ventana > opciones.limite_mensajes_por_segundo {
            guardia.terminar();
            break Err(ErrorShield::Ipc(ErrorIpc(format!(
                "inundación de mensajes IPC: más de {} mensajes por segundo",
                opciones.limite_mensajes_por_segundo
            ))));
        }

        match mensaje {
            MensajeTrabajador::Listo { version, sandbox } => {
                if listo || version != ipc::VERSION_PROTOCOLO {
                    guardia.terminar();
                    break Err(ErrorShield::Ipc(ErrorIpc(format!(
                        "saludo del trabajador inválido (versión {version})"
                    ))));
                }
                if exigir_fuerte && sandbox != "landlock+seccomp" {
                    guardia.terminar();
                    break Err(ErrorShield::AislamientoFuerteNoDisponible(format!(
                        "se exige aislamiento fuerte y el trabajador solo aplicó «{sandbox}»"
                    )));
                }
                sandbox_aplicado = sandbox;
                listo = true;
            }
            MensajeTrabajador::Salida { texto } => {
                if !listo {
                    guardia.terminar();
                    break Err(ErrorShield::Ipc(ErrorIpc(
                        "salida antes del saludo del trabajador".to_string(),
                    )));
                }
                emitir!(&texto);
            }
            MensajeTrabajador::Pedir { id, mensaje } => {
                if !listo || id != ultimo_id + 1 {
                    guardia.terminar();
                    break Err(ErrorShield::Ipc(ErrorIpc(format!(
                        "petición de entrada fuera de secuencia (id {id})"
                    ))));
                }
                ultimo_id = id;
                emitir!(&mensaje);
                let linea = entrada();
                let respuesta = MensajeSupervisor::Entrada { id, linea };
                if ipc::enviar_supervisor(&mut stdin_hijo, &respuesta, limite_bytes).is_err() {
                    guardia.terminar();
                    break Err(ErrorShield::Supervisor(
                        "no se pudo responder la entrada al trabajador".to_string(),
                    ));
                }
            }
            MensajeTrabajador::Capacidad {
                id,
                capacidad,
                operacion,
                argumentos,
            } => {
                if !listo || id != ultimo_id + 1 {
                    guardia.terminar();
                    break Err(ErrorShield::Ipc(ErrorIpc(format!(
                        "petición de capacidad fuera de secuencia (id {id})"
                    ))));
                }
                ultimo_id = id;
                let resultado = broker.atender(&capacidad, &operacion, &argumentos);
                let respuesta = MensajeSupervisor::Capacidad { id, resultado };
                if ipc::enviar_supervisor(&mut stdin_hijo, &respuesta, limite_bytes).is_err() {
                    guardia.terminar();
                    break Err(ErrorShield::Supervisor(
                        "no se pudo responder la capacidad al trabajador".to_string(),
                    ));
                }
            }
            MensajeTrabajador::Terminado => {
                if !listo {
                    guardia.terminar();
                    break Err(ErrorShield::Ipc(ErrorIpc(
                        "terminado antes del saludo del trabajador".to_string(),
                    )));
                }
                match guardia.esperar_con_gracia(GRACIA_CIERRE) {
                    Some(estado) if estado.success() => {
                        break Ok(ResultadoAislado {
                            mensajes_recibidos,
                            bytes_salida,
                            peticiones_atendidas: broker.atendidas(),
                            peticiones_denegadas: broker.denegadas(),
                            aislamiento_fuerte_aplicado: sandbox_aplicado == "landlock+seccomp",
                            sandbox_aplicado: sandbox_aplicado.clone(),
                        });
                    }
                    Some(estado) => {
                        break Err(ErrorShield::Supervisor(format!(
                            "el trabajador avisó terminado pero salió con estado {estado}{}",
                            extracto_stderr(&stderr_capturado)
                        )));
                    }
                    None => {
                        guardia.terminar();
                        break Err(ErrorShield::Supervisor(
                            "el trabajador avisó terminado pero no salió".to_string(),
                        ));
                    }
                }
            }
            MensajeTrabajador::Error {
                categoria,
                mensaje,
                linea,
                columna,
                capturable,
            } => {
                let _ = guardia.esperar_con_gracia(GRACIA_CIERRE);
                break Err(ErrorShield::Ejecucion(ErrorEjecucion {
                    categoria,
                    mensaje,
                    posicion: (linea > 0).then(|| Posicion::nueva(linea, columna.max(1))),
                    capturable,
                }));
            }
        }
    };

    drop(stdin_hijo);
    drop(receptor);
    let _ = hilo_ipc.join();
    let _ = hilo_stderr.join();
    resultado
}

/// Hijo supervisado con limpieza garantizada: al soltar la guardia
/// se termina y recoge el proceso y se borra su directorio.
struct GuardiaHijo {
    hijo: Child,
    directorio: PathBuf,
}

impl GuardiaHijo {
    fn terminar(&mut self) {
        let _ = self.hijo.kill();
        let _ = self.hijo.wait();
    }

    fn esperar(&mut self) -> Option<ExitStatus> {
        self.hijo.wait().ok()
    }

    fn esperar_con_gracia(&mut self, gracia: Duration) -> Option<ExitStatus> {
        let limite = Instant::now() + gracia;
        loop {
            match self.hijo.try_wait() {
                Ok(Some(estado)) => return Some(estado),
                Ok(None) if Instant::now() < limite => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                _ => return None,
            }
        }
    }
}

impl Drop for GuardiaHijo {
    fn drop(&mut self) {
        self.terminar();
        let _ = std::fs::remove_dir_all(&self.directorio);
    }
}

fn directorio_temporal() -> Result<PathBuf, ErrorShield> {
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let base = std::env::temp_dir();
    for _ in 0..100 {
        let unico = CONTADOR.fetch_add(1, Ordering::Relaxed);
        let ruta = base.join(format!("zorc-shield-{}-{unico}", std::process::id()));
        match std::fs::create_dir(&ruta) {
            Ok(()) => return Ok(ruta),
            Err(fallo) if fallo.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(fallo) => {
                return Err(ErrorShield::Supervisor(format!(
                    "no se pudo crear el directorio controlado del trabajador: {fallo}"
                )));
            }
        }
    }
    Err(ErrorShield::Supervisor(
        "no se pudo crear el directorio controlado del trabajador".to_string(),
    ))
}

fn generar_nonce() -> String {
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mezcla = nanos
        ^ (u128::from(std::process::id()) << 64)
        ^ u128::from(CONTADOR.fetch_add(1, Ordering::Relaxed));
    format!("{mezcla:032x}")
}

fn corte_utf8(texto: &str, maximo: usize) -> usize {
    let mut corte = maximo.min(texto.len());
    while corte > 0 && !texto.is_char_boundary(corte) {
        corte -= 1;
    }
    corte
}

fn extracto_stderr(capturado: &Arc<Mutex<Vec<u8>>>) -> String {
    let bytes = capturado
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if bytes.is_empty() {
        return String::new();
    }
    let texto = String::from_utf8_lossy(&bytes);
    let extracto: String = texto.trim().chars().take(500).collect();
    if extracto.is_empty() {
        String::new()
    } else {
        format!("; stderr del trabajador: {extracto}")
    }
}

/// Entrada/salida del trabajador: `mostrar` viaja como mensaje IPC,
/// `pedir` y `tiempo_actual` son peticiones al supervisor/broker.
/// El trabajador no tiene capacidades concedidas localmente.
struct EntradaSalidaTrabajador {
    lector: BufReader<std::io::Stdin>,
    escritor: std::io::Stdout,
    siguiente_id: u64,
    limite_bytes: usize,
}

impl EntradaSalidaTrabajador {
    fn enviar(&mut self, mensaje: &MensajeTrabajador) -> Result<(), ErrorEjecucion> {
        ipc::enviar_trabajador(&mut self.escritor, mensaje, self.limite_bytes).map_err(|error| {
            ErrorEjecucion::no_capturable(
                "concurrencia",
                format!("canal IPC con el supervisor roto: {error}"),
            )
        })
    }

    fn pedir_id(&mut self) -> u64 {
        let id = self.siguiente_id;
        self.siguiente_id += 1;
        id
    }
}

impl EntradaSalida for EntradaSalidaTrabajador {
    fn mostrar(&mut self, texto: &str) {
        // Trocea salidas grandes en marcos dentro del límite, sin
        // partir caracteres UTF-8.
        let maximo = self.limite_bytes.saturating_sub(1024).max(1024);
        let mut resto = texto;
        loop {
            if resto.len() <= maximo {
                if self
                    .enviar(&MensajeTrabajador::Salida {
                        texto: resto.to_string(),
                    })
                    .is_err()
                {
                    std::process::exit(70);
                }
                return;
            }
            let corte = corte_utf8(resto, maximo);
            let (trozo, siguiente) = resto.split_at(corte);
            if self
                .enviar(&MensajeTrabajador::Salida {
                    texto: trozo.to_string(),
                })
                .is_err()
            {
                std::process::exit(70);
            }
            resto = siguiente;
        }
    }

    fn pedir(&mut self, mensaje: &str) -> Result<String, ErrorEjecucion> {
        let id = self.pedir_id();
        self.enviar(&MensajeTrabajador::Pedir {
            id,
            mensaje: mensaje.to_string(),
        })?;
        match ipc::recibir_supervisor(&mut self.lector, self.limite_bytes) {
            Ok(Some(MensajeSupervisor::Entrada {
                id: respuesta,
                linea,
            })) if respuesta == id => linea.ok_or_else(|| {
                ErrorEjecucion::nuevo("entrada", "fin de la entrada: no hay más líneas que leer")
            }),
            _ => Err(ErrorEjecucion::no_capturable(
                "concurrencia",
                "respuesta IPC de entrada inválida del supervisor",
            )),
        }
    }

    fn consultar_tiempo(&mut self) -> Option<Result<i64, ErrorEjecucion>> {
        let id = self.pedir_id();
        let peticion = MensajeTrabajador::Capacidad {
            id,
            capacidad: "tiempo.consultar".to_string(),
            operacion: "tiempo_actual".to_string(),
            argumentos: Vec::new(),
        };
        if let Err(error) = self.enviar(&peticion) {
            return Some(Err(error));
        }
        Some(
            match ipc::recibir_supervisor(&mut self.lector, self.limite_bytes) {
                Ok(Some(MensajeSupervisor::Capacidad {
                    id: respuesta,
                    resultado,
                })) if respuesta == id => resultado
                    .map_err(|(categoria, mensaje)| ErrorEjecucion::nuevo(&categoria, mensaje))
                    .and_then(|texto| {
                        texto.parse::<i64>().map_err(|_| {
                            ErrorEjecucion::no_capturable(
                                "concurrencia",
                                "el broker devolvió un tiempo inválido",
                            )
                        })
                    }),
                _ => Err(ErrorEjecucion::no_capturable(
                    "concurrencia",
                    "respuesta IPC de capacidad inválida del supervisor",
                )),
            },
        )
    }

    fn operacion_capacidad(
        &mut self,
        capacidad: &str,
        operacion: &str,
        argumentos: &[String],
    ) -> Option<Result<String, ErrorEjecucion>> {
        let id = self.pedir_id();
        let peticion = MensajeTrabajador::Capacidad {
            id,
            capacidad: capacidad.to_string(),
            operacion: operacion.to_string(),
            argumentos: argumentos.to_vec(),
        };
        if let Err(error) = self.enviar(&peticion) {
            return Some(Err(error));
        }
        Some(
            match ipc::recibir_supervisor(&mut self.lector, self.limite_bytes) {
                Ok(Some(MensajeSupervisor::Capacidad {
                    id: respuesta,
                    resultado,
                })) if respuesta == id => resultado
                    .map_err(|(categoria, mensaje)| ErrorEjecucion::nuevo(&categoria, mensaje)),
                _ => Err(ErrorEjecucion::no_capturable(
                    "concurrencia",
                    "respuesta IPC de capacidad inválida del supervisor",
                )),
            },
        )
    }
}

/// Modo trabajador interno: lo invoca el supervisor con
/// [`ARGUMENTO_TRABAJADOR`], nunca la CLI pública. Sin el nonce de
/// sesión en el entorno, o con un inicio inválido, se niega a
/// ejecutar nada y sale con código 2. Devuelve el código de salida
/// del proceso trabajador.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn ejecutar_trabajador() -> i32 {
    let Ok(nonce_esperado) = std::env::var(VARIABLE_NONCE) else {
        eprintln!("trabajador Zor Shield sin sesión de supervisor: no se ejecuta nada");
        return 2;
    };
    if nonce_esperado.is_empty() {
        eprintln!("trabajador Zor Shield sin sesión de supervisor: no se ejecuta nada");
        return 2;
    }
    // BufReader propio: el lector debe ser Send para el runtime y
    // StdinLock no lo es.
    #[allow(clippy::bufreader_stdin)]
    let mut lector = BufReader::new(std::io::stdin());
    let inicio = match ipc::recibir_supervisor(&mut lector, ipc::LIMITE_BYTES_MENSAJE_POR_DEFECTO) {
        Ok(Some(MensajeSupervisor::Iniciar {
            version,
            nonce,
            limite_pasos,
            limite_llamadas,
            limite_bytes_mensaje,
            fuente,
            manifiesto,
        })) if version == ipc::VERSION_PROTOCOLO
            && nonce == nonce_esperado
            && (1..=1_000_000_000).contains(&limite_pasos)
            && (1..=4096).contains(&limite_llamadas)
            && (8192..=ipc::LIMITE_BYTES_MENSAJE_POR_DEFECTO).contains(&limite_bytes_mensaje) =>
        {
            (
                limite_pasos,
                limite_llamadas,
                limite_bytes_mensaje,
                fuente,
                manifiesto,
            )
        }
        _ => {
            eprintln!("inicio IPC inválido para el trabajador Zor Shield: no se ejecuta nada");
            return 2;
        }
    };
    let (limite_pasos, limite_llamadas, limite_bytes, fuente, manifiesto) = inicio;
    // Sandbox del SO antes de ejecutar código Zor y antes del
    // saludo: el supervisor sabe qué se aplicó de verdad. Si se
    // exige aislamiento fuerte y no se puede aplicar entero, se
    // sale sin ejecutar nada (fallo cerrado).
    let exigir_fuerte = std::env::var(VARIABLE_EXIGIR_FUERTE).is_ok_and(|valor| valor == "1");
    let directorio_actual = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let sandbox = match platform::aplicar_sandbox(&directorio_actual) {
        Ok(nombre) => nombre.to_string(),
        Err(motivo) => {
            if exigir_fuerte {
                eprintln!(
                    "trabajador Zor Shield sin aislamiento fuerte ({motivo}): no se ejecuta nada"
                );
                return 71;
            }
            "ninguno".to_string()
        }
    };
    let mut escritor = std::io::stdout();
    if ipc::enviar_trabajador(
        &mut escritor,
        &MensajeTrabajador::Listo {
            version: ipc::VERSION_PROTOCOLO,
            sandbox,
        },
        limite_bytes,
    )
    .is_err()
    {
        return 70;
    }
    // El lector ya consumió el inicio; la E/S del programa sigue por
    // el mismo canal. Sin capacidades concedidas localmente: toda
    // operación con capacidad la decide el broker del supervisor.
    let entrada_salida = EntradaSalidaTrabajador {
        lector,
        escritor,
        siguiente_id: 1,
        limite_bytes,
    };
    let opciones = OpcionesEjecucion::default()
        .con_capacidades(CapacidadesConcedidas::ninguna())
        .con_limite_pasos(limite_pasos)
        .con_limite_llamadas(limite_llamadas);
    let resultado = ejecutar_con_opciones(&fuente, manifiesto.as_deref(), opciones, entrada_salida);
    let mut escritor = std::io::stdout();
    match resultado {
        Ok(()) => {
            let _ =
                ipc::enviar_trabajador(&mut escritor, &MensajeTrabajador::Terminado, limite_bytes);
            0
        }
        Err(ErrorPrograma::Ejecucion(error)) => {
            let (linea, columna) = error
                .posicion
                .map_or((0, 0), |posicion| (posicion.linea, posicion.columna));
            let _ = ipc::enviar_trabajador(
                &mut escritor,
                &MensajeTrabajador::Error {
                    categoria: error.categoria,
                    mensaje: error.mensaje,
                    linea,
                    columna,
                    capturable: error.capturable,
                },
                limite_bytes,
            );
            1
        }
        Err(ErrorPrograma::Compilacion(diagnosticos)) => {
            // El supervisor ya analizó; llegar aquí sería una
            // divergencia entre procesos. Se reporta el primer
            // diagnóstico sin ejecutar nada más.
            let diagnostico = &diagnosticos[0];
            let _ = ipc::enviar_trabajador(
                &mut escritor,
                &MensajeTrabajador::Error {
                    categoria: diagnostico.categoria.nombre().to_string(),
                    mensaje: diagnostico.mensaje.clone(),
                    linea: diagnostico.posicion.linea,
                    columna: diagnostico.posicion.columna,
                    capturable: false,
                },
                limite_bytes,
            );
            1
        }
    }
}
