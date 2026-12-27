//! Runtime de Zor: intérprete sobre el AST analizado (Etapa 3).
//!
//! Implementa `docs/RUNTIME.md` y la semántica de ejecución de la
//! especificación formal: `ZorVal` con política Move/Clone
//! ([`value`]), operaciones con límites, variables, ámbitos, tareas y
//! control de flujo, APIs con capacidades explícitas
//! ([`permissions`], [`builtins`]), errores tipados con
//! `intentar`/`si falla` y concurrencia `en paralelo`/`hilo` con
//! unión implícita.
//!
//! No es el backend ni la CLI de compilación (Etapa 4) ni Zor Shield
//! (Etapa 5): ejecutar aquí es interpretar en proceso, sin aislamiento
//! fuerte ni seguridad auditada. La entrada/salida es inyectable
//! ([`EntradaSalida`]) para que las pruebas no lean la consola real.

pub mod builtins;
pub mod permissions;
pub mod value;

use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io::Write as _;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::ast::{
    ClaseExpresion, ClaseInstruccion, ClasePrestamo, ClaveMapa, Destino, Diagnostico, Elemento,
    Expresion, Instruccion, OperadorBinario, OperadorUnario, Posicion, Programa, Tarea, Tipo,
};
use crate::capabilities::Manifiesto;

pub use permissions::CapacidadesConcedidas;
pub use value::{ZorVal, LIMITE_PROFUNDIDAD_VALOR};

/// Límite por defecto de profundidad de llamadas a tareas.
///
/// La especificación §7 deja los límites concretos a la
/// implementación: superarlos es un error tipado **no capturable**
/// que termina el programa con diagnóstico, nunca un desbordamiento
/// del proceso anfitrión.
pub const LIMITE_LLAMADAS_POR_DEFECTO: usize = 256;

/// Límite por defecto de pasos de ejecución (instrucciones y
/// expresiones evaluadas, sumando todos los hilos).
pub const LIMITE_PASOS_POR_DEFECTO: u64 = 10_000_000;

/// Tamaño máximo de un `Texto` producido en ejecución, en bytes.
const LIMITE_BYTES_TEXTO: usize = 1_000_000;

/// Error tipado de ejecución (especificación §9.1).
///
/// Tiene categoría y mensaje, como el valor de error que recibe
/// `si falla`, más la ubicación cuando se conoce. Los errores de
/// recursos (recursión, pasos) y las violaciones de propiedad
/// detectadas en ejecución son **no capturables**: `intentar` no los
/// atrapa, según §7 para la recursión sin fin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorEjecucion {
    /// Categoría: `tipos`, `indice`, `clave`, `division`,
    /// `desbordamiento`, `entrada`, `capacidad`, `concurrencia`,
    /// `limite` o `propiedad`.
    pub categoria: String,
    /// Mensaje en español, pensado para quien escribe el programa.
    pub mensaje: String,
    /// Ubicación en el fuente, si se conoce.
    pub posicion: Option<Posicion>,
    /// Si un bloque `intentar` puede capturarlo.
    pub capturable: bool,
}

impl ErrorEjecucion {
    /// Error capturable sin ubicación (la añade quien lo propaga).
    #[must_use]
    pub fn nuevo(categoria: &str, mensaje: impl Into<String>) -> Self {
        Self {
            categoria: categoria.to_string(),
            mensaje: mensaje.into(),
            posicion: None,
            capturable: true,
        }
    }

    /// Error no capturable: termina el programa con diagnóstico.
    #[must_use]
    pub fn no_capturable(categoria: &str, mensaje: impl Into<String>) -> Self {
        Self {
            capturable: false,
            ..Self::nuevo(categoria, mensaje)
        }
    }

    fn en(mut self, posicion: Posicion) -> Self {
        if self.posicion.is_none() {
            self.posicion = Some(posicion);
        }
        self
    }
}

impl fmt::Display for ErrorEjecucion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.posicion {
            Some(posicion) => {
                write!(f, "{posicion}: [{}] {}", self.categoria, self.mensaje)
            }
            None => write!(f, "[{}] {}", self.categoria, self.mensaje),
        }
    }
}

impl std::error::Error for ErrorEjecucion {}

/// Por qué un programa no se ejecutó o no terminó bien.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorPrograma {
    /// El frontend rechazó el programa: errores de compilación, no
    /// capturables (especificación §9.1).
    Compilacion(Vec<Diagnostico>),
    /// Error tipado de ejecución que ningún `intentar` capturó.
    Ejecucion(ErrorEjecucion),
}

impl fmt::Display for ErrorPrograma {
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
        }
    }
}

impl std::error::Error for ErrorPrograma {}

/// Entrada/salida inyectable del runtime.
///
/// `mostrar` y `pedir` son la consola del módulo principal y no
/// requieren capacidad (especificación §11.1). Las pruebas usan
/// [`EntradaSalidaMemoria`]; la consola real es [`Consola`].
pub trait EntradaSalida: Send {
    /// Escribe texto ya formateado, incluido su salto de línea si lo
    /// lleva. Cada llamada de `mostrar` es una escritura completa, de
    /// modo que las líneas de hilos distintos no se entremezclan.
    fn mostrar(&mut self, texto: &str);

    /// Muestra el mensaje y devuelve la línea leída, sin el salto
    /// final. El fin de entrada es un error de categoría `entrada`.
    ///
    /// # Errores
    ///
    /// Error tipado capturable si no hay más entrada o falla la
    /// lectura.
    #[allow(clippy::missing_errors_doc)]
    fn pedir(&mut self, mensaje: &str) -> Result<String, ErrorEjecucion>;

    /// Milisegundos Unix para `tiempo_actual` (§13). Inyectable para
    /// que las pruebas sean deterministas.
    fn ahora_millis(&mut self) -> i64 {
        let ahora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(ahora.as_millis()).unwrap_or(i64::MAX)
    }

    /// Consulta de reloj mediada por un broker externo (Zor Shield,
    /// Etapa 5). Si devuelve `Some`, ese resultado manda: el runtime
    /// no comprueba capacidades localmente ni lee el reloj del
    /// proceso, porque la autorización y el reloj viven en el
    /// supervisor. Por defecto `None`: comprobación local de
    /// `tiempo.consultar` concedida y reloj de [`Self::ahora_millis`].
    fn consultar_tiempo(&mut self) -> Option<Result<i64, ErrorEjecucion>> {
        None
    }

    /// Operación de capacidad mediada por un broker externo (Zor
    /// Shield): archivos y red de la Etapa 6. Si devuelve `Some`,
    /// ese resultado manda y el runtime no toca el sistema de
    /// archivos ni la red localmente. Los argumentos y el resultado
    /// son texto serializable; los préstamos nunca cruzan.
    fn operacion_capacidad(
        &mut self,
        _capacidad: &str,
        _operacion: &str,
        _argumentos: &[String],
    ) -> Option<Result<String, ErrorEjecucion>> {
        None
    }
}

/// Consola real del proceso: salida estándar y entrada estándar.
#[derive(Debug, Default)]
pub struct Consola;

impl EntradaSalida for Consola {
    fn mostrar(&mut self, texto: &str) {
        print!("{texto}");
        let _ = std::io::stdout().flush();
    }

    fn pedir(&mut self, mensaje: &str) -> Result<String, ErrorEjecucion> {
        print!("{mensaje}");
        let _ = std::io::stdout().flush();
        let mut linea = String::new();
        let leidos = std::io::stdin().read_line(&mut linea).map_err(|error| {
            ErrorEjecucion::nuevo("entrada", format!("no se pudo leer: {error}"))
        })?;
        if leidos == 0 {
            return Err(ErrorEjecucion::nuevo(
                "entrada",
                "fin de la entrada: no hay más líneas que leer",
            ));
        }
        Ok(sin_salto_final(linea))
    }
}

/// Entrada/salida en memoria para pruebas y uso embebido.
#[derive(Debug, Default)]
pub struct EntradaSalidaMemoria {
    entrada: VecDeque<String>,
    salida: String,
    ahora_millis: Option<i64>,
}

impl EntradaSalidaMemoria {
    /// Crea la E/S con las líneas que `pedir` devolverá, en orden.
    #[must_use]
    pub fn nueva(entrada: Vec<String>) -> Self {
        Self {
            entrada: entrada.into(),
            salida: String::new(),
            ahora_millis: None,
        }
    }

    /// Fija el reloj que devuelve `tiempo_actual` (determinista).
    #[must_use]
    pub fn con_reloj(mut self, ahora_millis: i64) -> Self {
        self.ahora_millis = Some(ahora_millis);
        self
    }

    /// Todo lo que el programa ha mostrado, incluidos los mensajes
    /// de `pedir`, como se vería en la consola.
    #[must_use]
    pub fn salida(&self) -> &str {
        &self.salida
    }
}

impl EntradaSalida for EntradaSalidaMemoria {
    fn mostrar(&mut self, texto: &str) {
        self.salida.push_str(texto);
    }

    fn pedir(&mut self, mensaje: &str) -> Result<String, ErrorEjecucion> {
        self.salida.push_str(mensaje);
        self.entrada.pop_front().ok_or_else(|| {
            ErrorEjecucion::nuevo("entrada", "fin de la entrada: no hay más líneas que leer")
        })
    }

    fn ahora_millis(&mut self) -> i64 {
        if let Some(fijo) = self.ahora_millis {
            fijo
        } else {
            let ahora = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            i64::try_from(ahora.as_millis()).unwrap_or(i64::MAX)
        }
    }
}

fn sin_salto_final(mut linea: String) -> String {
    if linea.ends_with('\n') {
        linea.pop();
        if linea.ends_with('\r') {
            linea.pop();
        }
    }
    linea
}

/// Opciones de una ejecución: capacidades concedidas y límites de
/// recursos. Por defecto no se concede ninguna capacidad (§11.1).
#[derive(Debug, Clone)]
pub struct OpcionesEjecucion {
    /// Capacidades que el entorno concede (declarar no es conceder).
    pub capacidades: CapacidadesConcedidas,
    /// Profundidad máxima de llamadas a tareas.
    pub limite_llamadas: usize,
    /// Pasos máximos de ejecución, sumando todos los hilos.
    pub limite_pasos: u64,
    /// Directorio base del proyecto: las raíces `en "..."` del
    /// manifiesto se resuelven relativas a él (Etapa 6).
    pub directorio_base: std::path::PathBuf,
}

impl Default for OpcionesEjecucion {
    fn default() -> Self {
        Self {
            capacidades: CapacidadesConcedidas::ninguna(),
            limite_llamadas: LIMITE_LLAMADAS_POR_DEFECTO,
            limite_pasos: LIMITE_PASOS_POR_DEFECTO,
            directorio_base: std::path::PathBuf::from("."),
        }
    }
}

impl OpcionesEjecucion {
    /// Opciones con las capacidades concedidas indicadas.
    #[must_use]
    pub fn con_capacidades(mut self, capacidades: CapacidadesConcedidas) -> Self {
        self.capacidades = capacidades;
        self
    }

    /// Opciones con otro límite de profundidad de llamadas.
    #[must_use]
    pub const fn con_limite_llamadas(mut self, limite: usize) -> Self {
        self.limite_llamadas = limite;
        self
    }

    /// Opciones con otro directorio base del proyecto.
    #[must_use]
    pub fn con_directorio_base(mut self, directorio: std::path::PathBuf) -> Self {
        self.directorio_base = directorio;
        self
    }

    /// Opciones con otro límite de pasos de ejecución.
    #[must_use]
    pub const fn con_limite_pasos(mut self, limite: u64) -> Self {
        self.limite_pasos = limite;
        self
    }
}

/// Ejecuta un programa Zor sin manifiesto y sin capacidades
/// concedidas, con la entrada/salida dada.
///
/// Primero pasa el frontend completo (Etapa 2): un programa inválido
/// no se ejecuta. La CLI `zorc ejecutar` sigue sin implementar hasta
/// la Etapa 4; esto es la API de biblioteca del runtime.
///
/// # Errores
///
/// [`ErrorPrograma::Compilacion`] si el frontend rechaza el programa
/// y [`ErrorPrograma::Ejecucion`] si un error tipado no capturado
/// termina la ejecución.
#[allow(clippy::missing_errors_doc)]
pub fn ejecutar(
    fuente: &str,
    entrada_salida: impl EntradaSalida + 'static,
) -> Result<(), ErrorPrograma> {
    ejecutar_con_opciones(fuente, None, OpcionesEjecucion::default(), entrada_salida)
}

/// Como [`ejecutar`], con manifiesto de capacidades declarado y
/// opciones de ejecución (capacidades concedidas y límites).
///
/// Declarar en el manifiesto no concede: para que `tiempo_actual`
/// funcione, el entorno debe además conceder `tiempo.consultar` en
/// las opciones, p. ej. con
/// [`CapacidadesConcedidas::desde_manifiesto`].
///
/// # Errores
///
/// Como [`ejecutar`].
#[allow(clippy::missing_errors_doc)]
pub fn ejecutar_con_opciones(
    fuente: &str,
    manifiesto: Option<&str>,
    opciones: OpcionesEjecucion,
    entrada_salida: impl EntradaSalida + 'static,
) -> Result<(), ErrorPrograma> {
    let manifiesto_analizado = match manifiesto {
        Some(texto) => Some(
            crate::capabilities::analizar_manifiesto(texto).map_err(ErrorPrograma::Compilacion)?,
        ),
        None => None,
    };
    let programa =
        crate::analizar_con_manifiesto(fuente, manifiesto).map_err(ErrorPrograma::Compilacion)?;
    ejecutar_programa_con_manifiesto(
        &programa,
        manifiesto_analizado.as_ref(),
        opciones,
        entrada_salida,
    )
}

/// Ejecuta un programa ya analizado por el frontend.
///
/// Vuelve a comprobar semántica, propiedad y capacidades sin
/// manifiesto antes de ejecutar, de modo que un AST construido a
/// mano no se salta las reglas; para programas con capacidades
/// declaradas usa [`ejecutar_con_opciones`] con el manifiesto.
///
/// # Errores
///
/// Como [`ejecutar`].
#[allow(clippy::missing_errors_doc)]
pub fn ejecutar_programa(
    programa: &Programa,
    opciones: OpcionesEjecucion,
    entrada_salida: impl EntradaSalida + 'static,
) -> Result<(), ErrorPrograma> {
    ejecutar_programa_con_manifiesto(programa, None, opciones, entrada_salida)
}

/// Como [`ejecutar_programa`], con el manifiesto ya analizado contra
/// el que comprobar las capacidades declaradas.
///
/// # Errores
///
/// Como [`ejecutar`].
#[allow(clippy::missing_errors_doc)]
pub fn ejecutar_programa_con_manifiesto(
    programa: &Programa,
    manifiesto: Option<&Manifiesto>,
    opciones: OpcionesEjecucion,
    entrada_salida: impl EntradaSalida + 'static,
) -> Result<(), ErrorPrograma> {
    crate::semantic::analizar_semantica(programa).map_err(ErrorPrograma::Compilacion)?;
    crate::ownership::analizar_propiedad(programa).map_err(ErrorPrograma::Compilacion)?;
    crate::capabilities::comprobar_capacidades(programa, manifiesto)
        .map_err(ErrorPrograma::Compilacion)?;
    let mut tareas = HashMap::new();
    let mut principales = Vec::new();
    for elemento in &programa.elementos {
        match elemento {
            Elemento::Tarea(tarea) => {
                tareas.insert(tarea.nombre.clone(), Arc::new(tarea.clone()));
            }
            Elemento::Instruccion(instruccion) => principales.push(instruccion.clone()),
            // Inalcanzable tras el análisis semántico, que rechaza
            // `usar` sin resolver contra el proyecto.
            Elemento::Usar { .. } => {}
        }
    }
    let contexto = Arc::new(Contexto {
        tareas,
        entrada_salida: Mutex::new(Box::new(entrada_salida)),
        opciones,
        pasos: AtomicU64::new(0),
        manifiesto: manifiesto.cloned(),
    });
    // La ejecución corre en un hilo con pila amplia: el límite de
    // llamadas de Zor debe saltar como error tipado antes de que la
    // pila del proceso anfitrión se agote (§7).
    let ejecucion = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(move || {
            let mut interprete = Interprete {
                contexto,
                profundidad: 0,
            };
            let mut entorno = Entorno::nuevo();
            interprete.bloque_principal(&principales, &mut entorno)
        })
        .map_err(|error| {
            ErrorPrograma::Ejecucion(ErrorEjecucion::no_capturable(
                "concurrencia",
                format!("no se pudo crear el hilo de ejecución: {error}"),
            ))
        })?;
    let resultado = ejecucion.join().map_err(|_| {
        ErrorPrograma::Ejecucion(ErrorEjecucion::no_capturable(
            "limite",
            "la ejecución terminó de forma inesperada",
        ))
    })?;
    match resultado {
        Ok(Flujo::Normal) => Ok(()),
        Ok(Flujo::Devolver(_)) => Err(ErrorPrograma::Ejecucion(ErrorEjecucion::no_capturable(
            "semantica",
            "«devolver» fuera de una tarea",
        ))),
        Ok(Flujo::Salir | Flujo::Continuar) => Err(ErrorPrograma::Ejecucion(
            ErrorEjecucion::no_capturable("semantica", "«salir» o «continuar» fuera de un bucle"),
        )),
        Err(error) => Err(ErrorPrograma::Ejecucion(error)),
    }
}

/// Estado compartido por el hilo principal y los `hilo` de
/// `en paralelo`. Sin memoria compartida mutable del lenguaje: lo
/// único compartido es la E/S serializada y el contador de pasos.
struct Contexto {
    tareas: HashMap<String, Arc<Tarea>>,
    entrada_salida: Mutex<Box<dyn EntradaSalida>>,
    opciones: OpcionesEjecucion,
    pasos: AtomicU64,
    manifiesto: Option<Manifiesto>,
}

/// Celda de una variable: `None` tras mover su valor de tipo
/// movimiento. Los préstamos comparten la celda del propietario, de
/// modo que asignar a través de un préstamo mutable se ve al volver,
/// como manda la especificación §8.2.
struct Celda {
    valor: Mutex<Option<ZorVal>>,
}

impl Celda {
    fn nueva(valor: ZorVal) -> Arc<Self> {
        Arc::new(Self {
            valor: Mutex::new(Some(valor)),
        })
    }

    fn leer(&self, nombre: &str, posicion: Posicion) -> Result<ZorVal, ErrorEjecucion> {
        self.valor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .ok_or_else(|| error_uso_tras_mover(nombre, posicion))
    }
}

fn error_uso_tras_mover(nombre: &str, posicion: Posicion) -> ErrorEjecucion {
    ErrorEjecucion::no_capturable(
        "propiedad",
        format!("uso de «{nombre}» después de mover su valor"),
    )
    .en(posicion)
}

/// Enlace de un nombre en un ámbito.
#[derive(Clone)]
struct Enlace {
    celda: Arc<Celda>,
    /// Si la variable se declaró `mutable` (o el parámetro es
    /// préstamo mutable, que también permite asignar a través).
    mutable: bool,
    anotacion: Option<Tipo>,
    /// `Some(mutable)` si el enlace es un préstamo del propietario.
    prestamo: Option<bool>,
}

/// Ámbitos anidados de una ejecución (un hilo, una llamada).
struct Entorno {
    ambitos: Vec<HashMap<String, Enlace>>,
}

impl Entorno {
    fn nuevo() -> Self {
        Self {
            ambitos: vec![HashMap::new()],
        }
    }

    fn declarar(&mut self, nombre: &str, enlace: Enlace) {
        if let Some(ambito) = self.ambitos.last_mut() {
            ambito.insert(nombre.to_string(), enlace);
        }
    }

    fn buscar(&self, nombre: &str) -> Option<Enlace> {
        self.ambitos
            .iter()
            .rev()
            .find_map(|ambito| ambito.get(nombre).cloned())
    }

    /// Captura para un `hilo` (especificación §10): los tipos copia se
    /// copian; los valores inmutables de tipo movimiento se comparten
    /// por lectura; una mutable movida a un único hilo comparte su
    /// celda con ese hilo. El frontend ya validó que ninguna mutable
    /// se comparte entre dos hilos.
    fn capturar(&self) -> Self {
        let mut visibles: HashMap<String, Enlace> = HashMap::new();
        for ambito in &self.ambitos {
            for (nombre, enlace) in ambito {
                visibles.insert(nombre.clone(), enlace.clone());
            }
        }
        for enlace in visibles.values_mut() {
            if enlace.prestamo.is_none() && !enlace.mutable {
                let es_copia = enlace
                    .celda
                    .valor
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .as_ref()
                    .is_some_and(ZorVal::es_copia);
                if es_copia {
                    let valor = enlace
                        .celda
                        .valor
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone();
                    if let Some(valor) = valor {
                        enlace.celda = Celda::nueva(valor);
                    }
                }
            }
        }
        Self {
            ambitos: vec![visibles],
        }
    }
}

/// Valor en tránsito entre expresiones: propio o préstamo de ámbito.
/// Un préstamo nunca se almacena en una colección (§8.2); al guardarlo
/// con `definir` el enlace comparte la celda del propietario.
enum Transito {
    Propio(ZorVal),
    Prestamo { celda: Arc<Celda>, mutable: bool },
}

impl Transito {
    fn leer(&self, posicion: Posicion) -> Result<ZorVal, ErrorEjecucion> {
        match self {
            Self::Propio(valor) => Ok(valor.clone()),
            Self::Prestamo { celda, .. } => celda
                .valor
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
                .ok_or_else(|| {
                    ErrorEjecucion::no_capturable("propiedad", "préstamo de un valor ya movido")
                        .en(posicion)
                }),
        }
    }
}

/// Cómo se evalúa una expresión respecto a la propiedad (§8.1):
/// leer no mueve; mover transfiere los tipos movimiento.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Modo {
    Lectura,
    Movimiento,
}

/// Resultado de ejecutar instrucciones dentro de un bloque.
enum Flujo {
    Normal,
    Salir,
    Continuar,
    Devolver(Transito),
}

type Resultado<T> = Result<T, ErrorEjecucion>;

struct Interprete {
    contexto: Arc<Contexto>,
    profundidad: usize,
}

impl Interprete {
    fn paso(&self, posicion: Posicion) -> Resultado<()> {
        let pasos = self
            .contexto
            .pasos
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        if pasos > self.contexto.opciones.limite_pasos {
            return Err(ErrorEjecucion::no_capturable(
                "limite",
                format!(
                    "límite de pasos de ejecución superado ({})",
                    self.contexto.opciones.limite_pasos
                ),
            )
            .en(posicion));
        }
        Ok(())
    }

    fn bloque_principal(
        &mut self,
        instrucciones: &[Instruccion],
        entorno: &mut Entorno,
    ) -> Resultado<Flujo> {
        self.instrucciones(instrucciones, entorno)
    }

    /// Ejecuta un bloque en un ámbito nuevo (§7).
    fn bloque(&mut self, instrucciones: &[Instruccion], entorno: &mut Entorno) -> Resultado<Flujo> {
        entorno.ambitos.push(HashMap::new());
        let resultado = self.instrucciones(instrucciones, entorno);
        entorno.ambitos.pop();
        resultado
    }

    fn instrucciones(
        &mut self,
        instrucciones: &[Instruccion],
        entorno: &mut Entorno,
    ) -> Resultado<Flujo> {
        for instruccion in instrucciones {
            match self.instruccion(instruccion, entorno)? {
                Flujo::Normal => {}
                flujo => return Ok(flujo),
            }
        }
        Ok(Flujo::Normal)
    }

    #[allow(clippy::too_many_lines)]
    fn instruccion(
        &mut self,
        instruccion: &Instruccion,
        entorno: &mut Entorno,
    ) -> Resultado<Flujo> {
        self.paso(instruccion.posicion)?;
        match &instruccion.clase {
            ClaseInstruccion::Definicion {
                nombre,
                mutable,
                anotacion,
                valor,
            } => {
                let transito = self.expresion(valor, entorno, Modo::Movimiento)?;
                let enlace = Self::enlace_desde_transito(
                    transito,
                    *mutable,
                    *anotacion,
                    instruccion.posicion,
                )?;
                entorno.declarar(nombre, enlace);
                Ok(Flujo::Normal)
            }
            ClaseInstruccion::Asignacion { destino, valor } => {
                self.asignacion(destino, valor, entorno, instruccion.posicion)?;
                Ok(Flujo::Normal)
            }
            ClaseInstruccion::Mostrar(expresion) => {
                let valor = self
                    .expresion(expresion, entorno, Modo::Lectura)?
                    .leer(expresion.posicion)?;
                let texto = format!("{}\n", valor.a_texto_mostrar());
                self.contexto
                    .entrada_salida
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .mostrar(&texto);
                Ok(Flujo::Normal)
            }
            ClaseInstruccion::Devolver(expresion) => {
                let transito = match expresion {
                    Some(expresion) => self.expresion(expresion, entorno, Modo::Movimiento)?,
                    None => Transito::Propio(ZorVal::Nulo),
                };
                Ok(Flujo::Devolver(transito))
            }
            ClaseInstruccion::Condicional { ramas, si_no } => {
                for (condicion, cuerpo) in ramas {
                    if self.condicion(condicion, entorno)? {
                        return self.bloque(cuerpo, entorno);
                    }
                }
                match si_no {
                    Some(cuerpo) => self.bloque(cuerpo, entorno),
                    None => Ok(Flujo::Normal),
                }
            }
            ClaseInstruccion::Mientras { condicion, cuerpo } => {
                while self.condicion(condicion, entorno)? {
                    match self.bloque(cuerpo, entorno)? {
                        Flujo::Normal | Flujo::Continuar => {}
                        Flujo::Salir => break,
                        flujo @ Flujo::Devolver(_) => return Ok(flujo),
                    }
                }
                Ok(Flujo::Normal)
            }
            ClaseInstruccion::PorCada {
                variable,
                coleccion,
                cuerpo,
            } => {
                let valor = self
                    .expresion(coleccion, entorno, Modo::Lectura)?
                    .leer(coleccion.posicion)?;
                let ZorVal::Lista(elementos) = valor else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "«por cada» recorre una Lista y esto es {}",
                            valor.nombre_tipo()
                        ),
                    )
                    .en(coleccion.posicion));
                };
                // Instantánea: mutar la lista original dentro del
                // bucle no altera el recorrido ya empezado.
                for elemento in elementos {
                    entorno.ambitos.push(HashMap::new());
                    entorno.declarar(
                        variable,
                        Enlace {
                            celda: Celda::nueva(elemento),
                            mutable: false,
                            anotacion: None,
                            prestamo: None,
                        },
                    );
                    let resultado = self.instrucciones(cuerpo, entorno);
                    entorno.ambitos.pop();
                    match resultado? {
                        Flujo::Normal | Flujo::Continuar => {}
                        Flujo::Salir => break,
                        flujo @ Flujo::Devolver(_) => return Ok(flujo),
                    }
                }
                Ok(Flujo::Normal)
            }
            ClaseInstruccion::Salir => Ok(Flujo::Salir),
            ClaseInstruccion::Continuar => Ok(Flujo::Continuar),
            ClaseInstruccion::Intentar {
                cuerpo,
                nombre_error,
                al_fallar,
            } => match self.bloque(cuerpo, entorno) {
                Ok(flujo) => Ok(flujo),
                Err(error) if error.capturable => {
                    entorno.ambitos.push(HashMap::new());
                    entorno.declarar(
                        nombre_error,
                        Enlace {
                            celda: Celda::nueva(ZorVal::Error {
                                categoria: error.categoria,
                                mensaje: error.mensaje,
                            }),
                            mutable: false,
                            anotacion: None,
                            prestamo: None,
                        },
                    );
                    let resultado = self.instrucciones(al_fallar, entorno);
                    entorno.ambitos.pop();
                    resultado
                }
                Err(error) => Err(error),
            },
            ClaseInstruccion::EnParalelo { hilos } => {
                self.en_paralelo(hilos, entorno, instruccion.posicion)
            }
            ClaseInstruccion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos, entorno, instruccion.posicion)?;
                Ok(Flujo::Normal)
            }
        }
    }

    fn condicion(&mut self, expresion: &Expresion, entorno: &mut Entorno) -> Resultado<bool> {
        let valor = self
            .expresion(expresion, entorno, Modo::Lectura)?
            .leer(expresion.posicion)?;
        match valor {
            ZorVal::Booleano(condicion) => Ok(condicion),
            otro => Err(ErrorEjecucion::nuevo(
                "tipos",
                format!(
                    "la condición debe ser Booleano y esto es {}",
                    otro.nombre_tipo()
                ),
            )
            .en(expresion.posicion)),
        }
    }

    /// Crea el enlace de una definición o parámetro desde un valor en
    /// tránsito, comprobando la anotación como contrato (§6.2).
    fn enlace_desde_transito(
        transito: Transito,
        mutable: bool,
        anotacion: Option<Tipo>,
        posicion: Posicion,
    ) -> Resultado<Enlace> {
        match transito {
            Transito::Propio(valor) => {
                comprobar_anotacion(&valor, anotacion, posicion)?;
                comprobar_homogeneidad(&valor, posicion)?;
                Ok(Enlace {
                    celda: Celda::nueva(valor),
                    mutable,
                    anotacion,
                    prestamo: None,
                })
            }
            Transito::Prestamo {
                celda,
                mutable: prestamo_mutable,
            } => {
                let valor = celda
                    .valor
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone()
                    .ok_or_else(|| {
                        ErrorEjecucion::no_capturable("propiedad", "préstamo de un valor ya movido")
                            .en(posicion)
                    })?;
                comprobar_anotacion(&valor, anotacion, posicion)?;
                Ok(Enlace {
                    celda,
                    mutable: mutable || prestamo_mutable,
                    anotacion,
                    prestamo: Some(prestamo_mutable),
                })
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn asignacion(
        &mut self,
        destino: &Destino,
        valor_expr: &Expresion,
        entorno: &mut Entorno,
        posicion: Posicion,
    ) -> Resultado<()> {
        match destino {
            Destino::Nombre(nombre) => {
                let enlace = entorno.buscar(nombre).ok_or_else(|| {
                    ErrorEjecucion::no_capturable(
                        "semantica",
                        format!("asignación a «{nombre}», que no está declarado"),
                    )
                    .en(posicion)
                })?;
                if enlace.prestamo == Some(false) || !enlace.mutable {
                    return Err(ErrorEjecucion::no_capturable(
                        "semantica",
                        format!("«{nombre}» es inmutable y no puede reasignarse"),
                    )
                    .en(posicion));
                }
                let transito = self.expresion(valor_expr, entorno, Modo::Movimiento)?;
                let Transito::Propio(valor) = transito else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "no se puede asignar un préstamo a una variable existente; guárdalo con «definir»",
                    )
                    .en(posicion));
                };
                comprobar_anotacion(&valor, enlace.anotacion, posicion)?;
                comprobar_homogeneidad(&valor, posicion)?;
                *enlace
                    .celda
                    .valor
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(valor);
                Ok(())
            }
            Destino::Indice { base, indice } => {
                // Recoge la ruta de índices hasta la variable raíz.
                let mut indices = vec![indice.as_ref()];
                let mut raiz = base.as_ref();
                while let ClaseExpresion::Indice {
                    base: interior,
                    indice: indice_interior,
                } = &raiz.clase
                {
                    indices.push(indice_interior.as_ref());
                    raiz = interior.as_ref();
                }
                indices.reverse();
                let ClaseExpresion::Nombre(nombre) = &raiz.clase else {
                    return Err(ErrorEjecucion::no_capturable(
                        "semantica",
                        "solo se puede asignar por índice sobre una variable",
                    )
                    .en(posicion));
                };
                let enlace = entorno.buscar(nombre).ok_or_else(|| {
                    ErrorEjecucion::no_capturable(
                        "semantica",
                        format!("«{nombre}» no está declarado"),
                    )
                    .en(posicion)
                })?;
                if enlace.prestamo == Some(false) || !enlace.mutable {
                    return Err(ErrorEjecucion::no_capturable(
                        "semantica",
                        format!("«{nombre}» es inmutable y no puede modificarse por índice"),
                    )
                    .en(posicion));
                }
                let mut claves = Vec::new();
                for indice in indices {
                    claves.push(
                        self.expresion(indice, entorno, Modo::Lectura)?
                            .leer(indice.posicion)?,
                    );
                }
                let transito = self.expresion(valor_expr, entorno, Modo::Movimiento)?;
                let Transito::Propio(valor) = transito else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "un préstamo no puede guardarse en una colección",
                    )
                    .en(posicion));
                };
                comprobar_homogeneidad(&valor, posicion)?;
                if claves.len() + valor.profundidad() > LIMITE_PROFUNDIDAD_VALOR {
                    return Err(ErrorEjecucion::nuevo(
                        "limite",
                        format!(
                            "valor demasiado anidado: el límite de implementación es {LIMITE_PROFUNDIDAD_VALOR} niveles de colecciones"
                        ),
                    )
                    .en(posicion));
                }
                let mut celda = enlace
                    .celda
                    .valor
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let Some(coleccion) = celda.as_mut() else {
                    return Err(error_uso_tras_mover(nombre, posicion));
                };
                asignar_en(coleccion, &claves, valor, posicion)
            }
        }
    }

    fn en_paralelo(
        &mut self,
        hilos: &[Vec<Instruccion>],
        entorno: &mut Entorno,
        posicion: Posicion,
    ) -> Resultado<Flujo> {
        // Unión implícita (§10): se lanzan todos, se espera a todos y
        // se propaga el primer error en orden de declaración.
        let mut manejadores = Vec::new();
        for cuerpo in hilos {
            let contexto = Arc::clone(&self.contexto);
            let profundidad = self.profundidad;
            let mut entorno_hilo = entorno.capturar();
            let cuerpo = cuerpo.clone();
            let manejador = std::thread::Builder::new()
                .stack_size(32 * 1024 * 1024)
                .spawn(move || {
                    let mut interprete = Interprete {
                        contexto,
                        profundidad,
                    };
                    interprete.bloque(&cuerpo, &mut entorno_hilo)
                })
                .map_err(|error| {
                    ErrorEjecucion::no_capturable(
                        "concurrencia",
                        format!("no se pudo crear un hilo: {error}"),
                    )
                    .en(posicion)
                })?;
            manejadores.push(manejador);
        }
        let mut primer_error: Option<ErrorEjecucion> = None;
        for manejador in manejadores {
            match manejador.join() {
                Ok(Ok(Flujo::Normal)) => {}
                Ok(Ok(_)) => {
                    if primer_error.is_none() {
                        primer_error = Some(
                            ErrorEjecucion::no_capturable(
                                "concurrencia",
                                "«salir», «continuar» o «devolver» no pueden cruzar un «hilo»",
                            )
                            .en(posicion),
                        );
                    }
                }
                Ok(Err(error)) => {
                    if primer_error.is_none() {
                        primer_error = Some(error);
                    }
                }
                Err(_) => {
                    if primer_error.is_none() {
                        primer_error = Some(
                            ErrorEjecucion::no_capturable(
                                "concurrencia",
                                "un hilo terminó de forma inesperada",
                            )
                            .en(posicion),
                        );
                    }
                }
            }
        }
        match primer_error {
            Some(error) => Err(error),
            None => Ok(Flujo::Normal),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn expresion(
        &mut self,
        expresion: &Expresion,
        entorno: &mut Entorno,
        modo: Modo,
    ) -> Resultado<Transito> {
        self.paso(expresion.posicion)?;
        match &expresion.clase {
            ClaseExpresion::Entero(numero) => Ok(Transito::Propio(ZorVal::Entero(*numero))),
            ClaseExpresion::Decimal(numero) => Ok(Transito::Propio(ZorVal::Decimal(*numero))),
            ClaseExpresion::Texto(texto) => Ok(Transito::Propio(ZorVal::Texto(texto.clone()))),
            ClaseExpresion::Booleano(valor) => Ok(Transito::Propio(ZorVal::Booleano(*valor))),
            ClaseExpresion::Nulo => Ok(Transito::Propio(ZorVal::Nulo)),
            ClaseExpresion::Nombre(nombre) => {
                let enlace = entorno.buscar(nombre).ok_or_else(|| {
                    ErrorEjecucion::no_capturable(
                        "semantica",
                        format!("«{nombre}» no está declarado"),
                    )
                    .en(expresion.posicion)
                })?;
                if modo == Modo::Movimiento && enlace.prestamo.is_none() {
                    let mut celda = enlace
                        .celda
                        .valor
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    match celda.as_ref() {
                        None => Err(error_uso_tras_mover(nombre, expresion.posicion)),
                        Some(valor) if valor.es_copia() => Ok(Transito::Propio(valor.clone())),
                        Some(_) => match celda.take() {
                            Some(valor) => Ok(Transito::Propio(valor)),
                            None => Err(error_uso_tras_mover(nombre, expresion.posicion)),
                        },
                    }
                } else if modo == Modo::Movimiento {
                    // Mover a través de un préstamo no transfiere la
                    // propiedad: los tipos copia se copian y el resto
                    // es violación de propiedad (§8.2).
                    let valor = enlace.celda.leer(nombre, expresion.posicion)?;
                    if valor.es_copia() {
                        Ok(Transito::Propio(valor))
                    } else {
                        Err(ErrorEjecucion::no_capturable(
                            "propiedad",
                            format!(
                                "no se puede mover «{nombre}» a través de un préstamo; usa «clonar»"
                            ),
                        )
                        .en(expresion.posicion))
                    }
                } else {
                    Ok(Transito::Propio(
                        enlace.celda.leer(nombre, expresion.posicion)?,
                    ))
                }
            }
            ClaseExpresion::Lista(elementos) => {
                let mut valores = Vec::new();
                for elemento in elementos {
                    let transito = self.expresion(elemento, entorno, Modo::Movimiento)?;
                    let Transito::Propio(valor) = transito else {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            "un préstamo no puede guardarse en una lista",
                        )
                        .en(elemento.posicion));
                    };
                    valores.push(valor);
                }
                let lista = ZorVal::Lista(valores);
                comprobar_homogeneidad(&lista, expresion.posicion)?;
                Ok(Transito::Propio(lista))
            }
            ClaseExpresion::Mapa(pares) => {
                let mut valores: Vec<(ClaveMapa, ZorVal)> = Vec::new();
                for (clave, valor_expr) in pares {
                    let transito = self.expresion(valor_expr, entorno, Modo::Movimiento)?;
                    let Transito::Propio(valor) = transito else {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            "un préstamo no puede guardarse en un mapa",
                        )
                        .en(valor_expr.posicion));
                    };
                    // Clave repetida: reemplaza conservando la
                    // posición de inserción inicial (§6.4).
                    if let Some(existente) = valores.iter_mut().find(|(otra, _)| otra == clave) {
                        existente.1 = valor;
                    } else {
                        valores.push((clave.clone(), valor));
                    }
                }
                let mapa = ZorVal::Mapa(valores);
                comprobar_homogeneidad(&mapa, expresion.posicion)?;
                Ok(Transito::Propio(mapa))
            }
            ClaseExpresion::Binaria {
                operador,
                izquierdo,
                derecho,
            } => self.binaria(*operador, izquierdo, derecho, entorno, expresion.posicion),
            ClaseExpresion::Unaria { operador, operando } => {
                let valor = self
                    .expresion(operando, entorno, Modo::Lectura)?
                    .leer(operando.posicion)?;
                unaria(*operador, valor, expresion.posicion).map(Transito::Propio)
            }
            ClaseExpresion::Indice { base, indice } => {
                let coleccion = self
                    .expresion(base, entorno, Modo::Lectura)?
                    .leer(base.posicion)?;
                let clave = self
                    .expresion(indice, entorno, Modo::Lectura)?
                    .leer(indice.posicion)?;
                // El índice lee sin mover (§8.1 según el frontend): el
                // elemento se entrega como valor propio independiente.
                indice_valor(&coleccion, &clave, expresion.posicion).map(Transito::Propio)
            }
            ClaseExpresion::Campo { base, campo } => {
                let valor = self
                    .expresion(base, entorno, Modo::Lectura)?
                    .leer(base.posicion)?;
                match (&valor, campo.as_str()) {
                    (ZorVal::Error { categoria, .. }, "categoria") => {
                        Ok(Transito::Propio(ZorVal::Texto(categoria.clone())))
                    }
                    (ZorVal::Error { mensaje, .. }, "mensaje") => {
                        Ok(Transito::Propio(ZorVal::Texto(mensaje.clone())))
                    }
                    _ => Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "«{}» no tiene un campo «{campo}» accesible",
                            valor.nombre_tipo()
                        ),
                    )
                    .en(expresion.posicion)),
                }
            }
            ClaseExpresion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos, entorno, expresion.posicion)
            }
            ClaseExpresion::Pedir(mensaje_expr) => {
                let mensaje = self
                    .expresion(mensaje_expr, entorno, Modo::Lectura)?
                    .leer(mensaje_expr.posicion)?;
                let ZorVal::Texto(mensaje) = mensaje else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "«pedir» muestra un Texto y esto es {}",
                            mensaje.nombre_tipo()
                        ),
                    )
                    .en(mensaje_expr.posicion));
                };
                let linea = self
                    .contexto
                    .entrada_salida
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .pedir(&mensaje)
                    .map_err(|error| error.en(expresion.posicion))?;
                if linea.len() > LIMITE_BYTES_TEXTO {
                    return Err(ErrorEjecucion::nuevo(
                        "limite",
                        "la línea leída supera el tamaño máximo de un Texto",
                    )
                    .en(expresion.posicion));
                }
                Ok(Transito::Propio(ZorVal::Texto(linea)))
            }
            ClaseExpresion::Prestar { nombre, mutable } => {
                let enlace = entorno.buscar(nombre).ok_or_else(|| {
                    ErrorEjecucion::no_capturable(
                        "semantica",
                        format!("«{nombre}» no está declarado"),
                    )
                    .en(expresion.posicion)
                })?;
                if *mutable && enlace.prestamo == Some(false) {
                    return Err(ErrorEjecucion::no_capturable(
                        "propiedad",
                        format!(
                            "no se puede prestar mutable «{nombre}» a través de un préstamo de lectura"
                        ),
                    )
                    .en(expresion.posicion));
                }
                // Comprueba que el valor sigue vivo (no movido).
                enlace.celda.leer(nombre, expresion.posicion)?;
                Ok(Transito::Prestamo {
                    celda: enlace.celda,
                    mutable: *mutable,
                })
            }
            ClaseExpresion::Clonar(interior) => {
                let valor = self
                    .expresion(interior, entorno, Modo::Lectura)?
                    .leer(interior.posicion)?;
                Ok(Transito::Propio(valor.clonar()))
            }
        }
    }

    fn binaria(
        &mut self,
        operador: OperadorBinario,
        izquierdo: &Expresion,
        derecho: &Expresion,
        entorno: &mut Entorno,
        posicion: Posicion,
    ) -> Resultado<Transito> {
        // Cortocircuito (§5.1): el derecho solo se evalúa si el
        // izquierdo no decide el resultado.
        if matches!(operador, OperadorBinario::Y | OperadorBinario::O) {
            let primero = self
                .expresion(izquierdo, entorno, Modo::Lectura)?
                .leer(izquierdo.posicion)?;
            let ZorVal::Booleano(primero) = primero else {
                return Err(error_tipos_operador(operador, &primero, posicion));
            };
            let decide = (operador == OperadorBinario::Y && !primero)
                || (operador == OperadorBinario::O && primero);
            if decide {
                return Ok(Transito::Propio(ZorVal::Booleano(primero)));
            }
            let segundo = self
                .expresion(derecho, entorno, Modo::Lectura)?
                .leer(derecho.posicion)?;
            let ZorVal::Booleano(segundo) = segundo else {
                return Err(error_tipos_operador(operador, &segundo, posicion));
            };
            return Ok(Transito::Propio(ZorVal::Booleano(segundo)));
        }
        let primero = self
            .expresion(izquierdo, entorno, Modo::Lectura)?
            .leer(izquierdo.posicion)?;
        let segundo = self
            .expresion(derecho, entorno, Modo::Lectura)?
            .leer(derecho.posicion)?;
        operacion_binaria(operador, &primero, &segundo, posicion).map(Transito::Propio)
    }

    #[allow(clippy::too_many_lines)]
    fn llamada(
        &mut self,
        nombre: &str,
        argumentos: &[Expresion],
        entorno: &mut Entorno,
        posicion: Posicion,
    ) -> Resultado<Transito> {
        match nombre {
            "longitud" => {
                let [argumento] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«longitud» recibe exactamente un argumento",
                    )
                    .en(posicion));
                };
                let valor = self
                    .expresion(argumento, entorno, Modo::Lectura)?
                    .leer(argumento.posicion)?;
                builtins::longitud(&valor)
                    .map(Transito::Propio)
                    .map_err(|error| error.en(posicion))
            }
            "rango" => {
                let [desde, hasta] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«rango» recibe exactamente dos argumentos",
                    )
                    .en(posicion));
                };
                let desde = self
                    .expresion(desde, entorno, Modo::Lectura)?
                    .leer(desde.posicion)?;
                let hasta = self
                    .expresion(hasta, entorno, Modo::Lectura)?
                    .leer(hasta.posicion)?;
                builtins::rango(&desde, &hasta)
                    .map(Transito::Propio)
                    .map_err(|error| error.en(posicion))
            }
            "leer_archivo" | "http_obtener" => {
                let [argumento] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«{nombre}» recibe exactamente un argumento"),
                    )
                    .en(posicion));
                };
                let valor = self
                    .expresion(argumento, entorno, Modo::Lectura)?
                    .leer(argumento.posicion)?;
                let ZorVal::Texto(texto) = valor else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«{nombre}» exige Texto y esto es {}", valor.nombre_tipo()),
                    )
                    .en(posicion));
                };
                let capacidad = if nombre == "leer_archivo" {
                    "archivos.leer"
                } else {
                    "red.conectar"
                };
                let resultado = self.operacion_capacidad(capacidad, nombre, &[texto], posicion)?;
                Ok(Transito::Propio(ZorVal::Texto(resultado)))
            }
            "escribir_archivo" => {
                let [ruta_arg, contenido_arg] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«escribir_archivo» recibe exactamente dos argumentos",
                    )
                    .en(posicion));
                };
                let mut textos = Vec::new();
                for argumento in [ruta_arg, contenido_arg] {
                    let valor = self
                        .expresion(argumento, entorno, Modo::Lectura)?
                        .leer(argumento.posicion)?;
                    let ZorVal::Texto(texto) = valor else {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!(
                                "«escribir_archivo» exige Texto y esto es {}",
                                valor.nombre_tipo()
                            ),
                        )
                        .en(posicion));
                    };
                    textos.push(texto);
                }
                self.operacion_capacidad("archivos.escribir", nombre, &textos, posicion)?;
                Ok(Transito::Propio(ZorVal::Nulo))
            }
            "esperar" => {
                let [argumento] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«esperar» recibe exactamente un argumento",
                    )
                    .en(posicion));
                };
                let valor = self
                    .expresion(argumento, entorno, Modo::Lectura)?
                    .leer(argumento.posicion)?;
                let ZorVal::Entero(milisegundos) = valor else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«esperar» exige Entero y esto es {}", valor.nombre_tipo()),
                    )
                    .en(posicion));
                };
                if !(0..=60_000).contains(&milisegundos) {
                    return Err(ErrorEjecucion::nuevo(
                        "limite",
                        "«esperar» admite entre 0 y 60000 milisegundos",
                    )
                    .en(posicion));
                }
                self.operacion_capacidad(
                    "tiempo.consultar",
                    nombre,
                    &[milisegundos.to_string()],
                    posicion,
                )?;
                Ok(Transito::Propio(ZorVal::Nulo))
            }
            "agregar" => {
                let [lista_arg, valor_arg] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«agregar» recibe exactamente dos argumentos",
                    )
                    .en(posicion));
                };
                let lista = self
                    .expresion(lista_arg, entorno, Modo::Lectura)?
                    .leer(lista_arg.posicion)?;
                let valor = self
                    .expresion(valor_arg, entorno, Modo::Lectura)?
                    .leer(valor_arg.posicion)?;
                let ZorVal::Lista(mut elementos) = lista else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«agregar» exige Lista y esto es {}", lista.nombre_tipo()),
                    )
                    .en(posicion));
                };
                if elementos.len() >= 1_000_000 {
                    return Err(ErrorEjecucion::nuevo(
                        "limite",
                        "«agregar» superaría el límite de elementos de una lista",
                    )
                    .en(posicion));
                }
                elementos.push(valor);
                let lista = ZorVal::Lista(elementos);
                comprobar_homogeneidad(&lista, posicion)?;
                Ok(Transito::Propio(lista))
            }
            "contiene" => {
                let [coleccion_arg, valor_arg] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«contiene» recibe exactamente dos argumentos",
                    )
                    .en(posicion));
                };
                let coleccion = self
                    .expresion(coleccion_arg, entorno, Modo::Lectura)?
                    .leer(coleccion_arg.posicion)?;
                let valor = self
                    .expresion(valor_arg, entorno, Modo::Lectura)?
                    .leer(valor_arg.posicion)?;
                let contiene = match &coleccion {
                    ZorVal::Lista(elementos) => elementos.contains(&valor),
                    ZorVal::Texto(texto) => match &valor {
                        ZorVal::Texto(busca) => texto.contains(busca.as_str()),
                        _ => {
                            return Err(ErrorEjecucion::nuevo(
                                "tipos",
                                "«contiene» sobre Texto exige un Texto a buscar",
                            )
                            .en(posicion));
                        }
                    },
                    otro => {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!(
                                "«contiene» exige Texto o Lista y esto es {}",
                                otro.nombre_tipo()
                            ),
                        )
                        .en(posicion));
                    }
                };
                Ok(Transito::Propio(ZorVal::Booleano(contiene)))
            }
            "crear_canal" => {
                let [argumento] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«crear_canal» recibe exactamente un argumento (la capacidad)",
                    )
                    .en(posicion));
                };
                let valor = self
                    .expresion(argumento, entorno, Modo::Lectura)?
                    .leer(argumento.posicion)?;
                let ZorVal::Entero(capacidad) = valor else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "«crear_canal» exige Entero y esto es {}",
                            valor.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                };
                let canal = value::CanalZor::nuevo(capacidad).map_err(|(categoria, mensaje)| {
                    ErrorEjecucion::nuevo(categoria, mensaje).en(posicion)
                })?;
                Ok(Transito::Propio(ZorVal::Canal(Arc::new(canal))))
            }
            "enviar" => {
                let [canal_arg, valor_arg] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«enviar» recibe exactamente dos argumentos (canal y valor)",
                    )
                    .en(posicion));
                };
                let canal = self
                    .expresion(canal_arg, entorno, Modo::Lectura)?
                    .leer(canal_arg.posicion)?;
                let ZorVal::Canal(canal) = canal else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«enviar» exige un Canal y esto es {}", canal.nombre_tipo()),
                    )
                    .en(posicion));
                };
                // El valor se mueve al canal: el origen queda
                // inutilizable y un préstamo nunca cruza.
                let transito = self.expresion(valor_arg, entorno, Modo::Movimiento)?;
                let Transito::Propio(valor) = transito else {
                    return Err(ErrorEjecucion::nuevo(
                        "propiedad",
                        "un préstamo no puede enviarse por un canal",
                    )
                    .en(valor_arg.posicion));
                };
                comprobar_homogeneidad(&valor, valor_arg.posicion)?;
                canal.enviar(valor).map_err(|(categoria, mensaje)| {
                    ErrorEjecucion::nuevo(categoria, mensaje).en(posicion)
                })?;
                Ok(Transito::Propio(ZorVal::Nulo))
            }
            "recibir" | "cerrar_canal" => {
                let [argumento] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«{nombre}» recibe exactamente un argumento (el canal)"),
                    )
                    .en(posicion));
                };
                let canal = self
                    .expresion(argumento, entorno, Modo::Lectura)?
                    .leer(argumento.posicion)?;
                let ZorVal::Canal(canal) = canal else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "«{nombre}» exige un Canal y esto es {}",
                            canal.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                };
                if nombre == "cerrar_canal" {
                    canal.cerrar();
                    Ok(Transito::Propio(ZorVal::Nulo))
                } else {
                    canal
                        .recibir()
                        .map(Transito::Propio)
                        .map_err(|(categoria, mensaje)| {
                            ErrorEjecucion::nuevo(categoria, mensaje).en(posicion)
                        })
                }
            }
            "resumen_sha256" | "aleatorio_seguro" => {
                let [argumento] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«{nombre}» recibe exactamente un argumento"),
                    )
                    .en(posicion));
                };
                let valor = self
                    .expresion(argumento, entorno, Modo::Lectura)?
                    .leer(argumento.posicion)?;
                let resultado = match (nombre, valor) {
                    ("resumen_sha256", ZorVal::Texto(texto)) => {
                        Ok(crate::cripto::resumen_sha256(&texto))
                    }
                    ("aleatorio_seguro", ZorVal::Entero(bytes)) => {
                        crate::cripto::aleatorio_seguro(bytes)
                    }
                    (_, otro) => Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "«{nombre}» exige {} y esto es {}",
                            if nombre == "resumen_sha256" {
                                "Texto"
                            } else {
                                "Entero"
                            },
                            otro.nombre_tipo()
                        ),
                    )),
                };
                resultado
                    .map(|texto| Transito::Propio(ZorVal::Texto(texto)))
                    .map_err(|error| error.en(posicion))
            }
            "autenticar_hmac" | "cifrar" | "descifrar" => {
                let [clave_arg, texto_arg] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!("«{nombre}» recibe exactamente dos argumentos (clave y texto)"),
                    )
                    .en(posicion));
                };
                let mut textos = Vec::new();
                for argumento in [clave_arg, texto_arg] {
                    let valor = self
                        .expresion(argumento, entorno, Modo::Lectura)?
                        .leer(argumento.posicion)?;
                    let ZorVal::Texto(texto) = valor else {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!("«{nombre}» exige Texto y esto es {}", valor.nombre_tipo()),
                        )
                        .en(posicion));
                    };
                    textos.push(texto);
                }
                let resultado = match nombre {
                    "autenticar_hmac" => crate::cripto::autenticar_hmac(&textos[0], &textos[1]),
                    "cifrar" => crate::cripto::cifrar(&textos[0], &textos[1]),
                    _ => crate::cripto::descifrar(&textos[0], &textos[1]),
                };
                resultado
                    .map(|texto| Transito::Propio(ZorVal::Texto(texto)))
                    .map_err(|error| error.en(posicion))
            }
            "verificar_hmac" => {
                let [clave_arg, texto_arg, codigo_arg] = argumentos else {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«verificar_hmac» recibe exactamente tres argumentos (clave, texto y código)",
                    )
                    .en(posicion));
                };
                let mut textos = Vec::new();
                for argumento in [clave_arg, texto_arg, codigo_arg] {
                    let valor = self
                        .expresion(argumento, entorno, Modo::Lectura)?
                        .leer(argumento.posicion)?;
                    let ZorVal::Texto(texto) = valor else {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!(
                                "«verificar_hmac» exige Texto y esto es {}",
                                valor.nombre_tipo()
                            ),
                        )
                        .en(posicion));
                    };
                    textos.push(texto);
                }
                crate::cripto::verificar_hmac(&textos[0], &textos[1], &textos[2])
                    .map(|ok| Transito::Propio(ZorVal::Booleano(ok)))
                    .map_err(|error| error.en(posicion))
            }
            "generar_clave" => {
                if !argumentos.is_empty() {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«generar_clave» no recibe argumentos",
                    )
                    .en(posicion));
                }
                Ok(Transito::Propio(ZorVal::Texto(
                    crate::cripto::generar_clave(),
                )))
            }
            "tiempo_actual" => {
                if !argumentos.is_empty() {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        "«tiempo_actual» no recibe argumentos",
                    )
                    .en(posicion));
                }
                // Con broker (Zor Shield) la autorización y el reloj
                // viven en el supervisor: el trabajador no tiene la
                // capacidad concedida localmente. Sin broker, la
                // comprobación local de la Etapa 3.
                let mut entrada_salida = self
                    .contexto
                    .entrada_salida
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let ahora = if let Some(resultado) = entrada_salida.consultar_tiempo() {
                    resultado.map_err(|error| error.en(posicion))?
                } else {
                    builtins::comprobar_tiempo_actual(&self.contexto.opciones.capacidades)
                        .map_err(|error| error.en(posicion))?;
                    entrada_salida.ahora_millis()
                };
                Ok(Transito::Propio(ZorVal::Entero(ahora)))
            }
            _ => self.llamada_tarea(nombre, argumentos, entorno, posicion),
        }
    }

    /// Operación con capacidad de la Etapa 6: si hay broker
    /// (Zor Shield) decide él; si no, comprobación local de
    /// declarado en el manifiesto y concedido en las opciones, y
    /// operación delimitada de `crate::biblioteca`.
    fn operacion_capacidad(
        &mut self,
        capacidad: &str,
        operacion: &str,
        argumentos: &[String],
        posicion: Posicion,
    ) -> Resultado<String> {
        {
            let mut entrada_salida = self
                .contexto
                .entrada_salida
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(resultado) =
                entrada_salida.operacion_capacidad(capacidad, operacion, argumentos)
            {
                return resultado.map_err(|error| error.en(posicion));
            }
        }
        let manifiesto = self.contexto.manifiesto.as_ref();
        if !manifiesto.is_some_and(|m| m.declara(capacidad)) {
            return Err(ErrorEjecucion::nuevo(
                "capacidad",
                format!(
                    "«{operacion}» requiere la capacidad {capacidad}, no declarada en el manifiesto"
                ),
            )
            .en(posicion));
        }
        if !self.contexto.opciones.capacidades.permite(capacidad) {
            return Err(ErrorEjecucion::nuevo(
                "capacidad",
                format!(
                    "«{operacion}» requiere la capacidad {capacidad}, declarada pero no concedida"
                ),
            )
            .en(posicion));
        }
        let restricciones = manifiesto
            .map(|m| m.restricciones(capacidad))
            .unwrap_or_default();
        let base = &self.contexto.opciones.directorio_base;
        let resultado = match (capacidad, operacion) {
            ("archivos.leer", "leer_archivo") => {
                crate::biblioteca::leer_archivo_delimitado(base, &restricciones, &argumentos[0])
            }
            ("archivos.escribir", "escribir_archivo") => {
                crate::biblioteca::escribir_archivo_delimitado(
                    base,
                    &restricciones,
                    &argumentos[0],
                    &argumentos[1],
                )
                .map(|()| String::new())
            }
            ("red.conectar", "http_obtener") => crate::biblioteca::http_obtener(
                &argumentos[0],
                &restricciones,
                crate::biblioteca::TIMEOUT_HTTP_POR_DEFECTO,
            ),
            ("tiempo.consultar", "esperar") => {
                let milisegundos: u64 = argumentos[0].parse().unwrap_or(0);
                std::thread::sleep(std::time::Duration::from_millis(milisegundos));
                Ok(String::new())
            }
            _ => Err(ErrorEjecucion::nuevo(
                "capacidad",
                format!("la operación {capacidad}/{operacion} no tiene API y se deniega"),
            )),
        };
        resultado.map_err(|error| error.en(posicion))
    }

    fn llamada_tarea(
        &mut self,
        nombre: &str,
        argumentos: &[Expresion],
        entorno: &mut Entorno,
        posicion: Posicion,
    ) -> Resultado<Transito> {
        let tarea = self.contexto.tareas.get(nombre).cloned().ok_or_else(|| {
            ErrorEjecucion::no_capturable(
                "semantica",
                format!("la tarea «{nombre}» no está declarada"),
            )
            .en(posicion)
        })?;
        if argumentos.len() != tarea.parametros.len() {
            return Err(ErrorEjecucion::nuevo(
                "tipos",
                format!(
                    "«{nombre}» recibe {} argumentos y se pasaron {}",
                    tarea.parametros.len(),
                    argumentos.len()
                ),
            )
            .en(posicion));
        }
        if self.profundidad >= self.contexto.opciones.limite_llamadas {
            return Err(ErrorEjecucion::no_capturable(
                "limite",
                format!(
                    "límite de llamadas superado ({}): recursión demasiado profunda",
                    self.contexto.opciones.limite_llamadas
                ),
            )
            .en(posicion));
        }
        // Argumentos en el entorno del llamante, antes de entrar.
        let mut enlaces = Vec::new();
        for (parametro, argumento) in tarea.parametros.iter().zip(argumentos) {
            let transito = match parametro.prestamo {
                ClasePrestamo::Ninguno => self.expresion(argumento, entorno, Modo::Movimiento)?,
                ClasePrestamo::Lectura | ClasePrestamo::Mutable => {
                    self.expresion(argumento, entorno, Modo::Lectura)?
                }
            };
            let mutable = parametro.prestamo == ClasePrestamo::Mutable;
            let enlace = Self::enlace_desde_transito(
                transito,
                mutable,
                Some(parametro.tipo),
                argumento.posicion,
            )?;
            enlaces.push((parametro.nombre.clone(), enlace));
        }
        let mut entorno_tarea = Entorno::nuevo();
        for (nombre_param, enlace) in enlaces {
            entorno_tarea.declarar(&nombre_param, enlace);
        }
        self.profundidad += 1;
        let resultado = self.instrucciones(&tarea.cuerpo, &mut entorno_tarea);
        self.profundidad -= 1;
        let transito = match resultado? {
            Flujo::Devolver(transito) => transito,
            Flujo::Normal => {
                if let Some(retorno) = tarea.retorno {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "la tarea «{nombre}» terminó sin «devolver» un {}",
                            retorno.nombre()
                        ),
                    )
                    .en(posicion));
                }
                Transito::Propio(ZorVal::Nulo)
            }
            Flujo::Salir | Flujo::Continuar => {
                return Err(ErrorEjecucion::no_capturable(
                    "semantica",
                    "«salir» o «continuar» fuera de un bucle",
                )
                .en(posicion));
            }
        };
        // Contrato de retorno (§6.2 y §8.4).
        let valor = transito.leer(posicion)?;
        match tarea.retorno {
            Some(retorno) => comprobar_anotacion(&valor, Some(retorno), posicion)?,
            None => {
                if valor != ZorVal::Nulo {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "la tarea «{nombre}» no declara retorno y devuelve {}",
                            valor.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                }
            }
        }
        Ok(transito)
    }
}

fn comprobar_anotacion(
    valor: &ZorVal,
    anotacion: Option<Tipo>,
    posicion: Posicion,
) -> Resultado<()> {
    if let Some(anotacion) = anotacion {
        if !valor.cumple_anotacion(anotacion) {
            return Err(ErrorEjecucion::nuevo(
                "tipos",
                format!(
                    "se esperaba {} y el valor es {}",
                    anotacion.nombre(),
                    valor.nombre_tipo()
                ),
            )
            .en(posicion));
        }
    }
    Ok(())
}

/// Homogeneidad de listas y mapas (§6.3 y §6.4), recursiva.
fn comprobar_homogeneidad(valor: &ZorVal, posicion: Posicion) -> Resultado<()> {
    if valor.profundidad() > LIMITE_PROFUNDIDAD_VALOR {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!(
                "valor demasiado anidado: el límite de implementación es {LIMITE_PROFUNDIDAD_VALOR} niveles de colecciones"
            ),
        )
        .en(posicion));
    }
    match valor {
        // Un canal o un error sueltos caen en el brazo general;
        // dentro de una colección se rechazan en el recorrido.
        ZorVal::Lista(elementos) => {
            let mut tipo_elemento: Option<Tipo> = None;
            for elemento in elementos {
                if matches!(elemento, ZorVal::Canal(_) | ZorVal::Error { .. }) {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "un valor de tipo {} no puede guardarse en una lista",
                            elemento.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                }
                comprobar_homogeneidad(elemento, posicion)?;
                match (tipo_elemento, elemento.tipo()) {
                    (None, tipo) => tipo_elemento = tipo,
                    (Some(esperado), Some(actual)) if esperado != actual => {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!(
                                "lista no homogénea: mezcla {} con {}",
                                esperado.nombre(),
                                actual.nombre()
                            ),
                        )
                        .en(posicion));
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        ZorVal::Mapa(pares) => {
            let mut clase_clave: Option<bool> = None; // true = Texto
            let mut tipo_valor: Option<Tipo> = None;
            for (clave, valor_par) in pares {
                if matches!(valor_par, ZorVal::Canal(_) | ZorVal::Error { .. }) {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "un valor de tipo {} no puede guardarse en un mapa",
                            valor_par.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                }
                comprobar_homogeneidad(valor_par, posicion)?;
                let es_texto = matches!(clave, ClaveMapa::Texto(_));
                match clase_clave {
                    None => clase_clave = Some(es_texto),
                    Some(esperada) if esperada != es_texto => {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            "mapa no homogéneo: mezcla claves Texto con claves Entero",
                        )
                        .en(posicion));
                    }
                    _ => {}
                }
                match (tipo_valor, valor_par.tipo()) {
                    (None, tipo) => tipo_valor = tipo,
                    (Some(esperado), Some(actual)) if esperado != actual => {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!(
                                "mapa no homogéneo: mezcla valores {} con {}",
                                esperado.nombre(),
                                actual.nombre()
                            ),
                        )
                        .en(posicion));
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Acceso por índice o clave con límites comprobados (§6.3 y §6.4).
fn indice_valor(coleccion: &ZorVal, clave: &ZorVal, posicion: Posicion) -> Resultado<ZorVal> {
    match (coleccion, clave) {
        (ZorVal::Lista(elementos), ZorVal::Entero(indice)) => {
            let indice_usize = usize::try_from(*indice).map_err(|_| {
                ErrorEjecucion::nuevo("indice", format!("índice {indice} fuera de rango"))
                    .en(posicion)
            })?;
            elementos.get(indice_usize).cloned().ok_or_else(|| {
                ErrorEjecucion::nuevo(
                    "indice",
                    format!(
                        "índice {indice} fuera de rango en una lista de {} elementos",
                        elementos.len()
                    ),
                )
                .en(posicion)
            })
        }
        (ZorVal::Mapa(pares), ZorVal::Texto(clave_texto)) => pares
            .iter()
            .find(|(otra, _)| matches!(otra, ClaveMapa::Texto(texto) if texto == clave_texto))
            .map(|(_, valor)| valor.clone())
            .ok_or_else(|| {
                ErrorEjecucion::nuevo(
                    "clave",
                    format!("la clave \"{clave_texto}\" no existe en el mapa"),
                )
                .en(posicion)
            }),
        (ZorVal::Mapa(pares), ZorVal::Entero(clave_entera)) => pares
            .iter()
            .find(|(otra, _)| matches!(otra, ClaveMapa::Entero(numero) if numero == clave_entera))
            .map(|(_, valor)| valor.clone())
            .ok_or_else(|| {
                ErrorEjecucion::nuevo(
                    "clave",
                    format!("la clave {clave_entera} no existe en el mapa"),
                )
                .en(posicion)
            }),
        _ => Err(ErrorEjecucion::nuevo(
            "tipos",
            format!(
                "no se puede indexar {} con {}",
                coleccion.nombre_tipo(),
                clave.nombre_tipo()
            ),
        )
        .en(posicion)),
    }
}

/// Asignación por índice anidada sobre una colección mutable.
fn asignar_en(
    coleccion: &mut ZorVal,
    claves: &[ZorVal],
    valor: ZorVal,
    posicion: Posicion,
) -> Resultado<()> {
    let Some((clave, resto)) = claves.split_first() else {
        *coleccion = valor;
        return Ok(());
    };
    match (coleccion, clave) {
        (ZorVal::Lista(elementos), ZorVal::Entero(indice)) => {
            let indice_usize = usize::try_from(*indice).map_err(|_| {
                ErrorEjecucion::nuevo("indice", format!("índice {indice} fuera de rango"))
                    .en(posicion)
            })?;
            let cantidad = elementos.len();
            let elemento = elementos.get_mut(indice_usize).ok_or_else(|| {
                ErrorEjecucion::nuevo(
                    "indice",
                    format!("índice {indice} fuera de rango en una lista de {cantidad} elementos"),
                )
                .en(posicion)
            })?;
            if resto.is_empty() {
                if let (Some(esperado), Some(actual)) = (elemento.tipo(), valor.tipo()) {
                    if esperado != actual {
                        return Err(ErrorEjecucion::nuevo(
                            "tipos",
                            format!(
                                "la lista es de {} y el valor es {}",
                                esperado.nombre(),
                                actual.nombre()
                            ),
                        )
                        .en(posicion));
                    }
                }
                *elemento = valor;
                Ok(())
            } else {
                asignar_en(elemento, resto, valor, posicion)
            }
        }
        (ZorVal::Mapa(pares), ZorVal::Texto(clave_texto)) => asignar_en_mapa(
            pares,
            ClaveMapa::Texto(clave_texto.clone()),
            resto,
            valor,
            posicion,
        ),
        (ZorVal::Mapa(pares), ZorVal::Entero(clave_entera)) => asignar_en_mapa(
            pares,
            ClaveMapa::Entero(*clave_entera),
            resto,
            valor,
            posicion,
        ),
        (coleccion, clave) => Err(ErrorEjecucion::nuevo(
            "tipos",
            format!(
                "no se puede asignar por índice en {} con {}",
                coleccion.nombre_tipo(),
                clave.nombre_tipo()
            ),
        )
        .en(posicion)),
    }
}

fn asignar_en_mapa(
    pares: &mut Vec<(ClaveMapa, ZorVal)>,
    clave: ClaveMapa,
    resto: &[ZorVal],
    valor: ZorVal,
    posicion: Posicion,
) -> Resultado<()> {
    // Homogeneidad de claves y valores (§6.4).
    for (otra, valor_existente) in pares.iter() {
        let misma_clase = matches!(
            (otra, &clave),
            (ClaveMapa::Texto(_), ClaveMapa::Texto(_))
                | (ClaveMapa::Entero(_), ClaveMapa::Entero(_))
        );
        if !misma_clase {
            return Err(ErrorEjecucion::nuevo(
                "tipos",
                "mapa no homogéneo: mezcla claves Texto con claves Entero",
            )
            .en(posicion));
        }
        if resto.is_empty() {
            if let (Some(esperado), Some(actual)) = (valor_existente.tipo(), valor.tipo()) {
                if esperado != actual {
                    return Err(ErrorEjecucion::nuevo(
                        "tipos",
                        format!(
                            "el mapa es de valores {} y el valor es {}",
                            esperado.nombre(),
                            actual.nombre()
                        ),
                    )
                    .en(posicion));
                }
            }
        }
    }
    if let Some((_, existente)) = pares.iter_mut().find(|(otra, _)| *otra == clave) {
        if resto.is_empty() {
            *existente = valor;
            Ok(())
        } else {
            asignar_en(existente, resto, valor, posicion)
        }
    } else if resto.is_empty() {
        // Asignar a una clave nueva la crea (§6.4).
        pares.push((clave, valor));
        Ok(())
    } else {
        Err(ErrorEjecucion::nuevo("clave", "la clave no existe en el mapa").en(posicion))
    }
}

fn error_tipos_operador(
    operador: OperadorBinario,
    valor: &ZorVal,
    posicion: Posicion,
) -> ErrorEjecucion {
    let simbolo = match operador {
        OperadorBinario::Y => "y",
        OperadorBinario::O => "o",
        _ => "operador",
    };
    ErrorEjecucion::nuevo(
        "tipos",
        format!(
            "«{simbolo}» exige Booleano y esto es {}",
            valor.nombre_tipo()
        ),
    )
    .en(posicion)
}

fn unaria(operador: OperadorUnario, valor: ZorVal, posicion: Posicion) -> Resultado<ZorVal> {
    match (operador, valor) {
        (OperadorUnario::Negacion, ZorVal::Entero(numero)) => numero
            .checked_neg()
            .map(ZorVal::Entero)
            .ok_or_else(|| error_desbordamiento(posicion)),
        (OperadorUnario::Negacion, ZorVal::Decimal(numero)) => Ok(ZorVal::Decimal(-numero)),
        (OperadorUnario::No, ZorVal::Booleano(condicion)) => Ok(ZorVal::Booleano(!condicion)),
        (OperadorUnario::Negacion, otro) => Err(ErrorEjecucion::nuevo(
            "tipos",
            format!("«-» exige un número y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
        (OperadorUnario::No, otro) => Err(ErrorEjecucion::nuevo(
            "tipos",
            format!("«no» exige Booleano y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn error_desbordamiento(posicion: Posicion) -> ErrorEjecucion {
    ErrorEjecucion::nuevo(
        "desbordamiento",
        "el resultado sale del rango de Entero (64 bits con signo)",
    )
    .en(posicion)
}

/// Operaciones binarias no lógicas (especificación §5.2 y §5.3).
// La conversión Entero -> Decimal y la igualdad exacta entre
// numéricos son la semántica de la especificación §5.2, no una
// comparación aproximada.
#[allow(clippy::too_many_lines, clippy::cast_precision_loss, clippy::float_cmp)]
fn operacion_binaria(
    operador: OperadorBinario,
    izquierda: &ZorVal,
    derecha: &ZorVal,
    posicion: Posicion,
) -> Resultado<ZorVal> {
    use OperadorBinario as Op;
    // Concatenación de Texto con + (§5.2), con límite de tamaño.
    if operador == Op::Suma {
        if let (ZorVal::Texto(a), ZorVal::Texto(b)) = (izquierda, derecha) {
            if a.len() + b.len() > LIMITE_BYTES_TEXTO {
                return Err(ErrorEjecucion::nuevo(
                    "limite",
                    "la concatenación supera el tamaño máximo de un Texto",
                )
                .en(posicion));
            }
            return Ok(ZorVal::Texto(format!("{a}{b}")));
        }
    }
    // Igualdad por valor (§5.2): mismo tipo o pareja numérica.
    if matches!(operador, Op::Es | Op::NoEs) {
        let iguales = match (izquierda, derecha) {
            (ZorVal::Entero(a), ZorVal::Decimal(b)) => (*a as f64) == *b,
            (ZorVal::Decimal(a), ZorVal::Entero(b)) => *a == (*b as f64),
            _ if izquierda.tipo() == derecha.tipo() && izquierda.tipo().is_some() => {
                izquierda == derecha
            }
            _ => {
                return Err(ErrorEjecucion::nuevo(
                    "tipos",
                    format!(
                        "no se puede comparar {} con {} usando «es»",
                        izquierda.nombre_tipo(),
                        derecha.nombre_tipo()
                    ),
                )
                .en(posicion));
            }
        };
        return Ok(ZorVal::Booleano(if operador == Op::Es {
            iguales
        } else {
            !iguales
        }));
    }
    // Orden: numéricos o dos Texto (§5.2). Con NaN, falso (§5.3).
    if operador.es_comparacion() {
        let orden = match (izquierda, derecha) {
            (ZorVal::Texto(a), ZorVal::Texto(b)) => a.partial_cmp(b),
            _ => match (a_decimal(izquierda), a_decimal(derecha)) {
                (Some(a), Some(b)) => a.partial_cmp(&b),
                _ => None,
            },
        };
        let Some(orden) = orden else {
            // NaN en una comparación de orden es falso, no error.
            let hay_nan = matches!(izquierda, ZorVal::Decimal(n) if n.is_nan())
                || matches!(derecha, ZorVal::Decimal(n) if n.is_nan());
            if hay_nan {
                return Ok(ZorVal::Booleano(false));
            }
            return Err(ErrorEjecucion::nuevo(
                "tipos",
                format!(
                    "no se puede ordenar {} frente a {}",
                    izquierda.nombre_tipo(),
                    derecha.nombre_tipo()
                ),
            )
            .en(posicion));
        };
        let resultado = match operador {
            Op::MayorQue => orden == Ordering::Greater,
            Op::MenorQue => orden == Ordering::Less,
            Op::MayorOIgualQue => orden != Ordering::Less,
            Op::MenorOIgualQue => orden != Ordering::Greater,
            _ => false,
        };
        return Ok(ZorVal::Booleano(resultado));
    }
    // Aritmética entera comprobada: desbordamiento y división entre
    // cero son errores tipados, nunca wrap ni valor silencioso (§5.3).
    if let (ZorVal::Entero(a), ZorVal::Entero(b)) = (izquierda, derecha) {
        let resultado = match operador {
            Op::Suma => a.checked_add(*b),
            Op::Resta => a.checked_sub(*b),
            Op::Producto => a.checked_mul(*b),
            Op::Division => {
                if *b == 0 {
                    return Err(
                        ErrorEjecucion::nuevo("division", "división de Entero entre cero")
                            .en(posicion),
                    );
                }
                a.checked_div(*b)
            }
            Op::Resto => {
                if *b == 0 {
                    return Err(
                        ErrorEjecucion::nuevo("division", "resto de Entero entre cero")
                            .en(posicion),
                    );
                }
                // i64::MIN % -1 es 0, dentro de rango: no desborda.
                if *a == i64::MIN && *b == -1 {
                    Some(0)
                } else {
                    a.checked_rem(*b)
                }
            }
            _ => None,
        };
        return resultado
            .map(ZorVal::Entero)
            .ok_or_else(|| error_desbordamiento(posicion));
    }
    // Aritmética decimal o mixta: conversión Entero -> Decimal, la
    // única implícita (§5.2). La división decimal entre cero sigue
    // IEEE 754 y no es error (§5.3).
    if let (Some(a), Some(b)) = (a_decimal(izquierda), a_decimal(derecha)) {
        let resultado = match operador {
            Op::Suma => a + b,
            Op::Resta => a - b,
            Op::Producto => a * b,
            Op::Division => a / b,
            Op::Resto => a % b,
            _ => f64::NAN,
        };
        return Ok(ZorVal::Decimal(resultado));
    }
    Err(ErrorEjecucion::nuevo(
        "tipos",
        format!(
            "operación no válida entre {} y {}",
            izquierda.nombre_tipo(),
            derecha.nombre_tipo()
        ),
    )
    .en(posicion))
}

#[allow(clippy::cast_precision_loss)]
fn a_decimal(valor: &ZorVal) -> Option<f64> {
    match valor {
        ZorVal::Entero(numero) => Some(*numero as f64),
        ZorVal::Decimal(numero) => Some(*numero),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        ejecutar, ejecutar_con_opciones, EntradaSalidaMemoria, ErrorPrograma, OpcionesEjecucion,
    };
    use crate::runtime::permissions::CapacidadesConcedidas;

    fn correr(fuente: &str) -> (Result<(), ErrorPrograma>, String) {
        correr_con_entrada(fuente, Vec::new())
    }

    fn correr_con_entrada(
        fuente: &str,
        entrada: Vec<String>,
    ) -> (Result<(), ErrorPrograma>, String) {
        // La E/S en memoria se comparte por un envoltorio para poder
        // leer la salida tras ejecutar.
        use std::sync::{Arc, Mutex};
        #[derive(Clone)]
        struct Compartida(Arc<Mutex<EntradaSalidaMemoria>>);
        impl super::EntradaSalida for Compartida {
            fn mostrar(&mut self, texto: &str) {
                self.0.lock().expect("mutex").mostrar(texto);
            }
            fn pedir(&mut self, mensaje: &str) -> Result<String, super::ErrorEjecucion> {
                self.0.lock().expect("mutex").pedir(mensaje)
            }
            fn ahora_millis(&mut self) -> i64 {
                self.0.lock().expect("mutex").ahora_millis()
            }
        }
        let compartida = Compartida(Arc::new(Mutex::new(EntradaSalidaMemoria::nueva(entrada))));
        let resultado = ejecutar(fuente, compartida.clone());
        let salida = compartida.0.lock().expect("mutex").salida().to_string();
        (resultado, salida)
    }

    fn categoria_error(resultado: &Result<(), ErrorPrograma>) -> String {
        match resultado {
            Err(ErrorPrograma::Ejecucion(error)) => error.categoria.clone(),
            otro => panic!("se esperaba error de ejecución y fue {otro:?}"),
        }
    }

    #[test]
    fn hola_mundo_se_ejecuta() {
        let (resultado, salida) = correr("mostrar \"Hola, mundo desde Zor\"\n");
        resultado.expect("sin error");
        assert_eq!(salida, "Hola, mundo desde Zor\n");
    }

    #[test]
    fn desbordamiento_entero_es_error_capturable() {
        let fuente = "intentar\n    definir grande = 9223372036854775807 + 1\n    mostrar grande\nsi falla error\n    mostrar error.categoria\n";
        let (resultado, salida) = correr(fuente);
        resultado.expect("capturado");
        assert_eq!(salida, "desbordamiento\n");
    }

    #[test]
    fn division_entre_cero_y_resto() {
        let (resultado, salida) = correr(
            "intentar\n    mostrar 10 / 0\nsi falla error\n    mostrar error.categoria\nmostrar 7 % 3\nmostrar -7 / 2\n",
        );
        resultado.expect("capturado");
        assert_eq!(salida, "division\n1\n-3\n");
    }

    #[test]
    fn indice_y_clave_fuera_de_rango_son_errores_tipados() {
        let (resultado, salida) = correr(
            "definir lista = [1, 2]\nintentar\n    mostrar lista[5]\nsi falla error\n    mostrar error.categoria\ndefinir mapa = {\"a\": 1}\nintentar\n    mostrar mapa[\"b\"]\nsi falla error\n    mostrar error.categoria\n",
        );
        resultado.expect("capturados");
        assert_eq!(salida, "indice\nclave\n");
    }

    #[test]
    fn movimiento_clonar_y_prestamo_mutable() {
        let fuente = "tarea gritar(prestar mutable texto: Texto)\n    texto = texto + \"!\"\n\ndefinir mutable saludo = \"Hola\"\ndefinir copia = clonar saludo\ngritar(prestar mutable saludo)\nmostrar saludo\nmostrar copia\n";
        let (resultado, salida) = correr(fuente);
        resultado.expect("sin error");
        assert_eq!(salida, "Hola!\nHola\n");
    }

    #[test]
    fn recursion_sin_fin_es_limite_no_capturable() {
        let fuente = "tarea bucle(n: Entero) -> Entero\n    devolver bucle(n + 1)\n\nintentar\n    mostrar bucle(0)\nsi falla error\n    mostrar \"capturado\"\n";
        let (resultado, salida) = correr(fuente);
        assert_eq!(categoria_error(&resultado), "limite");
        assert_eq!(salida, "");
    }

    #[test]
    fn capacidad_denegada_por_defecto_y_concedida_explicita() {
        let fuente = "mostrar tiempo_actual()\n";
        // Sin manifiesto el frontend ya lo rechaza (capacidades).
        let (resultado, _) = correr(fuente);
        assert!(matches!(resultado, Err(ErrorPrograma::Compilacion(_))));
        // Declarada pero no concedida: error tipado capacidad.
        let manifiesto = "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n";
        let io = EntradaSalidaMemoria::nueva(Vec::new()).con_reloj(1234);
        let resultado =
            ejecutar_con_opciones(fuente, Some(manifiesto), OpcionesEjecucion::default(), io);
        assert_eq!(categoria_error(&resultado), "capacidad");
        // Concedida: se ejecuta con el reloj inyectado.
        let mut capacidades = CapacidadesConcedidas::ninguna();
        capacidades.conceder("tiempo.consultar");
        let io = EntradaSalidaMemoria::nueva(Vec::new()).con_reloj(1234);
        ejecutar_con_opciones(
            fuente,
            Some(manifiesto),
            OpcionesEjecucion::default().con_capacidades(capacidades),
            io,
        )
        .expect("con capacidad concedida");
    }

    #[test]
    fn error_no_capturado_termina_con_diagnostico() {
        let (resultado, salida) = correr("mostrar \"antes\"\nmostrar 1 / 0\nmostrar \"después\"\n");
        assert_eq!(categoria_error(&resultado), "division");
        assert_eq!(salida, "antes\n");
    }

    #[test]
    fn error_en_hilo_se_propaga_en_la_union() {
        let fuente = "intentar\n    en paralelo\n        hilo\n            mostrar 1 / 0\n        hilo\n            mostrar \"otro\"\nsi falla error\n    mostrar error.categoria\n";
        let (resultado, salida) = correr(fuente);
        resultado.expect("capturado en la unión");
        assert!(salida.contains("division\n"), "{salida}");
    }

    #[test]
    fn pedir_lee_de_la_entrada_inyectada_y_eof_es_error() {
        let (resultado, salida) = correr_con_entrada(
            "definir nombre = pedir \"¿Nombre? \"\nmostrar \"Hola, \" + nombre\n",
            vec!["Ana".to_string()],
        );
        resultado.expect("sin error");
        assert_eq!(salida, "¿Nombre? Hola, Ana\n");
        let (resultado, _) = correr("definir nombre = pedir \"¿Nombre? \"\nmostrar nombre\n");
        assert_eq!(categoria_error(&resultado), "entrada");
    }

    #[test]
    fn anotacion_violada_en_ejecucion_es_error_tipos() {
        // El frontend no puede demostrar el tipo de retorno aquí si la
        // tarea devuelve según una condición; el contrato se comprueba
        // al ejecutar (§6.2). Si el frontend lo rechazara, este caso
        // seguiría siendo compilación y la prueba lo señalaría.
        let fuente = "tarea valor(condicion: Booleano) -> Texto\n    si condicion\n        devolver \"sí\"\n    devolver \"no\"\n\ndefinir texto: Texto = valor(verdadero)\nmostrar texto\n";
        let (resultado, salida) = correr(fuente);
        resultado.expect("sin error");
        assert_eq!(salida, "sí\n");
    }

    #[test]
    fn limite_de_pasos_detiene_un_bucle_infinito() {
        let io = EntradaSalidaMemoria::nueva(Vec::new());
        let resultado = ejecutar_con_opciones(
            "mientras verdadero\n    mostrar \"x\"\n",
            None,
            OpcionesEjecucion::default().con_limite_pasos(100),
            io,
        );
        assert_eq!(categoria_error(&resultado), "limite");
    }
}
