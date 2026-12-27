//! Generación de Rust seguro a partir del AST (Etapa 4).
//!
//! Traduce un programa Zor ya analizado por el frontend (Etapa 2) a
//! un único archivo Rust autocontenido, solo con la biblioteca
//! estándar: el código generado lleva `#![forbid(unsafe_code)]`,
//! nunca contiene `unsafe` y embebe un runtime mínimo con la misma
//! semántica que el intérprete de la Etapa 3 (`ZorVal` Move/Clone,
//! operaciones con límites, errores tipados, capacidades denegadas
//! por defecto y concurrencia con unión implícita). Si el análisis
//! falla no se genera nada: no hay degradación silenciosa a un modo
//! inseguro.
//!
//! Compilar ese Rust a ejecutable es trabajo de la CLI
//! (`zorc compilar`, que invoca `rustc` con argumentos separados).
//! Un ejecutable generado corre con los permisos del usuario: no
//! lleva Zor Shield (Etapa 5, solo `ejecutar --aislado`) ni sandbox.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use crate::ast::{
    ClaseExpresion, ClaseInstruccion, ClasePrestamo, ClaveMapa, Destino, Diagnostico, Elemento,
    Expresion, Instruccion, OperadorBinario, OperadorUnario, Posicion, Programa, Tarea, Tipo,
};

/// Opciones de generación de código.
#[derive(Debug, Clone, Default)]
pub struct OpcionesGeneracion {
    /// Capacidades que el entorno concede al ejecutable generado.
    ///
    /// Declarar una capacidad en el manifiesto no la concede
    /// (especificación §11.1): por defecto no se concede ninguna y
    /// `tiempo_actual` falla en ejecución con error `capacidad`. La
    /// CLI concede solo lo que se le pide con `--conceder`.
    pub capacidades_concedidas: BTreeSet<String>,
    /// Manifiesto analizado: de él salen las raíces `en "..."` y
    /// destinos `a "..."` que el ejecutable embebe (Etapa 6). Sin
    /// manifiesto no hay raíces ni destinos: archivos y red se
    /// deniegan aunque se concedan.
    pub manifiesto: Option<crate::capabilities::Manifiesto>,
}

impl OpcionesGeneracion {
    /// Opciones con las capacidades concedidas indicadas.
    #[must_use]
    pub fn con_capacidades(mut self, capacidades: BTreeSet<String>) -> Self {
        self.capacidades_concedidas = capacidades;
        self
    }

    /// Opciones con el manifiesto analizado del proyecto.
    #[must_use]
    pub fn con_manifiesto(mut self, manifiesto: crate::capabilities::Manifiesto) -> Self {
        self.manifiesto = Some(manifiesto);
        self
    }
}

/// Genera el Rust seguro de un programa ya analizado por el frontend.
///
/// El llamante debe haber pasado el análisis completo
/// ([`crate::analizar_con_manifiesto`]); para hacerlo en un paso usa
/// [`generar_desde_fuente`]. El resultado es un archivo Rust
/// autocontenido (solo `std`) con `#![forbid(unsafe_code)]`.
#[must_use]
pub fn generar(programa: &Programa, opciones: &OpcionesGeneracion) -> String {
    let mut generador = Generador {
        tareas: HashMap::new(),
        modos: HashMap::new(),
        siguiente_variable: 0,
    };
    let mut indice_tarea = 0_usize;
    for elemento in &programa.elementos {
        if let Elemento::Tarea(tarea) = elemento {
            generador
                .tareas
                .insert(tarea.nombre.clone(), format!("tarea_{indice_tarea}"));
            generador.modos.insert(
                tarea.nombre.clone(),
                tarea
                    .parametros
                    .iter()
                    .map(|parametro| parametro.prestamo == ClasePrestamo::Ninguno)
                    .collect(),
            );
            indice_tarea += 1;
        }
    }
    let mut salida = String::new();
    salida.push_str(PLANTILLA_RUNTIME);
    let cap_tiempo = opciones.capacidades_concedidas.contains("tiempo.consultar");
    let _ = writeln!(salida, "const CAP_TIEMPO_CONSULTAR: bool = {cap_tiempo};");
    // Política de biblioteca Etapa 6 embebida: efectivo =
    // declarado en el manifiesto ∩ concedido al compilar. Las
    // raíces relativas se resuelven contra el directorio de
    // trabajo del ejecutable al correr.
    for (capacidad, nombre_cap, nombre_lista) in [
        ("archivos.leer", "CAP_ARCHIVOS_LEER", "RAICES_LEER"),
        (
            "archivos.escribir",
            "CAP_ARCHIVOS_ESCRIBIR",
            "RAICES_ESCRIBIR",
        ),
        ("red.conectar", "CAP_RED_CONECTAR", "DESTINOS_RED"),
    ] {
        let declarado = opciones
            .manifiesto
            .as_ref()
            .is_some_and(|manifiesto| manifiesto.declara(capacidad));
        let efectiva = declarado && opciones.capacidades_concedidas.contains(capacidad);
        let restricciones = opciones
            .manifiesto
            .as_ref()
            .map(|manifiesto| manifiesto.restricciones(capacidad))
            .unwrap_or_default();
        let lista = restricciones
            .iter()
            .map(|restriccion| format!("{restriccion:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(salida, "const {nombre_cap}: bool = {efectiva};");
        let _ = writeln!(salida, "const {nombre_lista}: &[&str] = &[{lista}];");
    }
    salida.push('\n');
    for elemento in &programa.elementos {
        if let Elemento::Tarea(tarea) = elemento {
            salida.push_str(&generador.tarea(tarea));
            salida.push('\n');
        }
    }
    salida.push_str(&generador.principal(programa));
    salida
}

/// Analiza la fuente con el frontend completo y, solo si es válida,
/// genera su Rust seguro. Si el análisis falla no se genera nada.
///
/// # Errores
///
/// Los diagnósticos del manifiesto o de la primera fase del frontend
/// que falle, con categoría, mensaje, línea y columna.
#[allow(clippy::missing_errors_doc)]
pub fn generar_desde_fuente(
    fuente: &str,
    manifiesto: Option<&str>,
    opciones: &OpcionesGeneracion,
) -> Result<String, Vec<Diagnostico>> {
    let programa = crate::analizar_con_manifiesto(fuente, manifiesto)?;
    if opciones.manifiesto.is_none() {
        if let Some(texto) = manifiesto {
            let analizado = crate::capabilities::analizar_manifiesto(texto)?;
            let opciones = opciones.clone().con_manifiesto(analizado);
            return Ok(generar(&programa, &opciones));
        }
    }
    Ok(generar(&programa, opciones))
}

/// Información de una variable visible durante la generación.
#[derive(Clone)]
struct Variable {
    /// Nombre único en el Rust generado (`v0`, `v1`, …).
    rust: String,
    /// Si se declaró `mutable`.
    mutable: bool,
    /// Anotación de tipo, si la hay.
    anotacion: Option<Tipo>,
}

/// Ámbitos anidados de nombres visibles.
struct Entorno {
    ambitos: Vec<HashMap<String, Variable>>,
}

impl Entorno {
    fn nuevo() -> Self {
        Self {
            ambitos: vec![HashMap::new()],
        }
    }

    fn declarar(&mut self, nombre: &str, variable: Variable) {
        if let Some(ambito) = self.ambitos.last_mut() {
            ambito.insert(nombre.to_string(), variable);
        }
    }

    fn buscar(&self, nombre: &str) -> Option<Variable> {
        self.ambitos
            .iter()
            .rev()
            .find_map(|ambito| ambito.get(nombre).cloned())
    }

    /// Variables visibles (para capturarlas en un `hilo`), con el
    /// enlace interior ganando sobre el exterior ocultado.
    fn visibles(&self) -> Vec<Variable> {
        let mut mapa: HashMap<String, Variable> = HashMap::new();
        for ambito in &self.ambitos {
            for (nombre, variable) in ambito {
                mapa.insert(nombre.clone(), variable.clone());
            }
        }
        let mut variables: Vec<Variable> = mapa.into_values().collect();
        variables.sort_by(|a, b| a.rust.cmp(&b.rust));
        variables
    }
}

struct Generador {
    /// Nombre de tarea Zor → nombre de función Rust.
    tareas: HashMap<String, String>,
    /// Nombre de tarea → modo de cada argumento (`true` = mover).
    modos: HashMap<String, Vec<bool>>,
    siguiente_variable: usize,
}

fn posicion(posicion: Posicion) -> String {
    format!("({}, {})", posicion.linea, posicion.columna)
}

fn anotacion(tipo: Option<Tipo>) -> String {
    match tipo {
        Some(tipo) => format!("Some(\"{}\")", tipo.nombre()),
        None => "None::<&str>".to_string(),
    }
}

fn decimal_literal(numero: f64) -> String {
    if numero.is_nan() {
        "f64::NAN".to_string()
    } else if numero.is_infinite() {
        if numero > 0.0 {
            "f64::INFINITY".to_string()
        } else {
            "f64::NEG_INFINITY".to_string()
        }
    } else {
        format!("{numero:?}")
    }
}

impl Generador {
    fn variable_nueva(&mut self) -> String {
        let nombre = format!("v{}", self.siguiente_variable);
        self.siguiente_variable += 1;
        nombre
    }

    fn principal(&mut self, programa: &Programa) -> String {
        let instrucciones: Vec<Instruccion> = programa
            .elementos
            .iter()
            .filter_map(|elemento| match elemento {
                Elemento::Instruccion(instruccion) => Some(instruccion.clone()),
                Elemento::Tarea(_) | Elemento::Usar { .. } => None,
            })
            .collect();
        let mut entorno = Entorno::nuevo();
        let bloque = self.bloque(&instrucciones, &mut entorno);
        format!(
            "fn principal() -> Resultado<()> {{\n    \
             let flujo = {bloque}?;\n    \
             match flujo {{\n        \
             Flujo::Normal => Ok(()),\n        \
             Flujo::Devolver(_) => Err(Error::no_capturable(\n            \
             \"semantica\",\n            \
             \"«devolver» fuera de una tarea\",\n        \
             )),\n        \
             Flujo::Salir | Flujo::Continuar => Err(Error::no_capturable(\n            \
             \"semantica\",\n            \
             \"«salir» o «continuar» fuera de un bucle\",\n        \
             )),\n    \
             }}\n}}\n"
        )
    }

    fn tarea(&mut self, tarea: &Tarea) -> String {
        let nombre_rust = self
            .tareas
            .get(&tarea.nombre)
            .cloned()
            .unwrap_or_else(|| "tarea_desconocida".to_string());
        let mut entorno = Entorno::nuevo();
        let mut parametros_rust = Vec::new();
        let mut declaraciones = String::new();
        for parametro in &tarea.parametros {
            let rust = self.variable_nueva();
            let entrada_rust = format!("p_{rust}");
            parametros_rust.push(format!("{entrada_rust}: Transito"));
            let mutable = parametro.prestamo == ClasePrestamo::Mutable;
            let _ = writeln!(
                declaraciones,
                "    let {rust} = Celda::desde_transito({entrada_rust}, {}, {})?;",
                anotacion(Some(parametro.tipo)),
                posicion(parametro.posicion)
            );
            entorno.declarar(
                &parametro.nombre,
                Variable {
                    rust,
                    mutable,
                    anotacion: Some(parametro.tipo),
                },
            );
        }
        let bloque = self.bloque(&tarea.cuerpo, &mut entorno);
        let retorno = anotacion(tarea.retorno);
        let nombre = &tarea.nombre;
        let pos = posicion(tarea.posicion);
        format!(
            "fn {nombre_rust}({}) -> Resultado<Transito> {{\n\
             {declaraciones}    \
             entrar_llamada({pos})?;\n    \
             let resultado = {bloque};\n    \
             salir_llamada();\n    \
             let transito = match resultado? {{\n        \
             Flujo::Devolver(transito) => transito,\n        \
             Flujo::Normal => {{\n            \
             if let Some(retorno) = {retorno} {{\n                \
             return Err(Error::nuevo(\n                    \
             \"tipos\",\n                    \
             format!(\"la tarea «{nombre}» terminó sin «devolver» un {{retorno}}\"),\n                \
             )\n                \
             .en({pos}));\n            \
             }}\n            \
             Transito::Propio(Val::Nulo)\n        \
             }}\n        \
             Flujo::Salir | Flujo::Continuar => {{\n            \
             return Err(Error::no_capturable(\n                \
             \"semantica\",\n                \
             \"«salir» o «continuar» fuera de un bucle\",\n            \
             )\n            \
             .en({pos}));\n        \
             }}\n    \
             }};\n    \
             comprobar_retorno(&transito, {retorno}, {nombre:?}, {pos})?;\n    \
             Ok(transito)\n}}\n",
            parametros_rust.join(", "),
        )
    }

    /// Bloque como expresión `Resultado<Flujo>`: una clausura que
    /// contiene las instrucciones en orden, de modo que `devolver`,
    /// `salir` y `continuar` salen de la clausura con su flujo y los
    /// errores tipados se propagan con `?`.
    fn bloque(&mut self, instrucciones: &[Instruccion], entorno: &mut Entorno) -> String {
        entorno.ambitos.push(HashMap::new());
        let mut cuerpo = String::new();
        for instruccion in instrucciones {
            cuerpo.push_str(&self.instruccion(instruccion, entorno));
        }
        entorno.ambitos.pop();
        format!("(|| -> Resultado<Flujo> {{\n{cuerpo}Ok(Flujo::Normal)\n}})()")
    }

    /// Sentencia que propaga un flujo no normal o un error.
    fn propagar(expresion_bloque: &str) -> String {
        format!(
            "match {expresion_bloque} {{\n\
             Ok(Flujo::Normal) => {{}}\n\
             Ok(flujo) => return Ok(flujo),\n\
             Err(error) => return Err(error),\n\
             }}\n"
        )
    }

    #[allow(clippy::too_many_lines)]
    fn instruccion(&mut self, instruccion: &Instruccion, entorno: &mut Entorno) -> String {
        let pos = posicion(instruccion.posicion);
        let mut salida = format!("paso({pos})?;\n");
        match &instruccion.clase {
            ClaseInstruccion::Definicion {
                nombre,
                mutable,
                anotacion: anot,
                valor,
            } => {
                let rust = self.variable_nueva();
                let valor_rust = self.expresion(valor, entorno, true);
                let _ = writeln!(
                    salida,
                    "let {rust} = Celda::desde_transito({valor_rust}, {}, {pos})?;",
                    anotacion(*anot)
                );
                entorno.declarar(
                    nombre,
                    Variable {
                        rust,
                        mutable: *mutable,
                        anotacion: *anot,
                    },
                );
            }
            ClaseInstruccion::Asignacion { destino, valor } => {
                salida.push_str(&self.asignacion(destino, valor, entorno, instruccion.posicion));
            }
            ClaseInstruccion::Mostrar(expresion) => {
                let valor = self.lectura(expresion, entorno);
                let _ = writeln!(salida, "mostrar_val(&{valor});");
            }
            ClaseInstruccion::Devolver(expresion) => match expresion {
                Some(expresion) => {
                    let valor = self.expresion(expresion, entorno, true);
                    let _ = writeln!(salida, "return Ok(Flujo::Devolver({valor}));");
                }
                None => {
                    salida.push_str("return Ok(Flujo::Devolver(Transito::Propio(Val::Nulo)));\n");
                }
            },
            ClaseInstruccion::Condicional { ramas, si_no } => {
                let mut expresion = match si_no {
                    Some(cuerpo) => self.bloque(cuerpo, entorno),
                    None => "Ok(Flujo::Normal)".to_string(),
                };
                for (condicion, cuerpo) in ramas.iter().rev() {
                    let condicion_rust = self.condicion(condicion, entorno);
                    let bloque = self.bloque(cuerpo, entorno);
                    expresion =
                        format!("if {condicion_rust} {{ {bloque} }} else {{ {expresion} }}");
                }
                salida.push_str(&Self::propagar(&expresion));
            }
            ClaseInstruccion::Mientras { condicion, cuerpo } => {
                let condicion_rust = self.condicion(condicion, entorno);
                let bloque = self.bloque(cuerpo, entorno);
                let _ = write!(
                    salida,
                    "loop {{\n\
                     paso({pos})?;\n\
                     if !{condicion_rust} {{ break; }}\n\
                     match {bloque} {{\n\
                     Ok(Flujo::Normal | Flujo::Continuar) => {{}}\n\
                     Ok(Flujo::Salir) => break,\n\
                     Ok(flujo) => return Ok(flujo),\n\
                     Err(error) => return Err(error),\n\
                     }}\n\
                     }}\n"
                );
            }
            ClaseInstruccion::PorCada {
                variable,
                coleccion,
                cuerpo,
            } => {
                let coleccion_rust = self.lectura(coleccion, entorno);
                let rust = self.variable_nueva();
                entorno.ambitos.push(HashMap::new());
                entorno.declarar(
                    variable,
                    Variable {
                        rust: rust.clone(),
                        mutable: false,
                        anotacion: None,
                    },
                );
                let bloque = self.bloque(cuerpo, entorno);
                entorno.ambitos.pop();
                let _ = write!(
                    salida,
                    "{{\n\
                     let elementos = elementos_lista({coleccion_rust}, {})?;\n\
                     for elemento in elementos {{\n\
                     let {rust} = Celda::nueva(elemento);\n\
                     match {bloque} {{\n\
                     Ok(Flujo::Normal | Flujo::Continuar) => {{}}\n\
                     Ok(Flujo::Salir) => break,\n\
                     Ok(flujo) => return Ok(flujo),\n\
                     Err(error) => return Err(error),\n\
                     }}\n\
                     }}\n\
                     }}\n",
                    posicion(coleccion.posicion)
                );
            }
            ClaseInstruccion::Salir => salida.push_str("return Ok(Flujo::Salir);\n"),
            ClaseInstruccion::Continuar => salida.push_str("return Ok(Flujo::Continuar);\n"),
            ClaseInstruccion::Intentar {
                cuerpo,
                nombre_error,
                al_fallar,
            } => {
                let bloque = self.bloque(cuerpo, entorno);
                let rust = self.variable_nueva();
                entorno.ambitos.push(HashMap::new());
                entorno.declarar(
                    nombre_error,
                    Variable {
                        rust: rust.clone(),
                        mutable: false,
                        anotacion: None,
                    },
                );
                let bloque_fallo = self.bloque(al_fallar, entorno);
                entorno.ambitos.pop();
                let expresion = format!(
                    "{{ match {bloque} {{\n\
                     Ok(flujo) => Ok(flujo),\n\
                     Err(error) if error.capturable => {{\n\
                     let {rust} = Celda::nueva(Val::Error {{\n\
                     categoria: error.categoria,\n\
                     mensaje: error.mensaje,\n\
                     }});\n\
                     {bloque_fallo}\n\
                     }}\n\
                     Err(error) => Err(error),\n\
                     }} }}"
                );
                salida.push_str(&Self::propagar(&expresion));
            }
            ClaseInstruccion::EnParalelo { hilos } => {
                let visibles = entorno.visibles();
                let mut spawns = String::new();
                for cuerpo in hilos {
                    let mut clones = String::new();
                    for variable in &visibles {
                        let _ = writeln!(clones, "let {0} = {0}.clone();", variable.rust);
                    }
                    let bloque = self.bloque(cuerpo, entorno);
                    let _ = write!(
                        spawns,
                        "{{\n{clones}\
                         manejadores.push(\n\
                         std::thread::Builder::new()\n\
                         .stack_size(32 * 1024 * 1024)\n\
                         .spawn(move || {bloque})\n\
                         .map_err(|error| {{\n\
                         Error::no_capturable(\n\
                         \"concurrencia\",\n\
                         format!(\"no se pudo crear un hilo: {{error}}\"),\n\
                         )\n\
                         .en({pos})\n\
                         }})?,\n\
                         );\n\
                         }}\n"
                    );
                }
                let expresion = format!(
                    "{{ let mut manejadores = Vec::new();\n{spawns}unir_hilos(manejadores, {pos}) }}"
                );
                salida.push_str(&Self::propagar(&expresion));
            }
            ClaseInstruccion::Llamada { nombre, argumentos } => {
                let llamada = self.llamada(nombre, argumentos, entorno, instruccion.posicion);
                let _ = writeln!(salida, "let _ = {llamada};");
            }
        }
        salida
    }

    fn asignacion(
        &mut self,
        destino: &Destino,
        valor: &Expresion,
        entorno: &mut Entorno,
        pos_instruccion: Posicion,
    ) -> String {
        let pos = posicion(pos_instruccion);
        match destino {
            Destino::Nombre(nombre) => {
                let (rust, mutable, anot) = match entorno.buscar(nombre) {
                    Some(variable) => (variable.rust, variable.mutable, variable.anotacion),
                    None => (format!("v_inexistente_{nombre}"), false, None),
                };
                let valor_rust = self.expresion(valor, entorno, true);
                format!(
                    "asignar_nombre(&{rust}, {valor_rust}, {mutable}, {}, {nombre:?}, {pos})?;\n",
                    anotacion(anot)
                )
            }
            Destino::Indice { base, indice } => {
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
                let (rust, mutable, nombre) = match &raiz.clase {
                    ClaseExpresion::Nombre(nombre) => match entorno.buscar(nombre) {
                        Some(variable) => (variable.rust, variable.mutable, nombre.clone()),
                        None => (format!("v_inexistente_{nombre}"), false, nombre.clone()),
                    },
                    _ => ("v_inexistente".to_string(), false, String::new()),
                };
                let mut claves = String::new();
                for indice in indices {
                    let clave = self.lectura(indice, entorno);
                    let _ = writeln!(claves, "claves.push({clave});");
                }
                let valor_rust = self.expresion(valor, entorno, true);
                format!(
                    "{{\n\
                     let mut claves: Vec<Val> = Vec::new();\n\
                     {claves}\
                     asignar_indice(&{rust}, &claves, {valor_rust}, {mutable}, {nombre:?}, {pos})?;\n\
                     }}\n"
                )
            }
        }
    }

    fn condicion(&mut self, expresion: &Expresion, entorno: &mut Entorno) -> String {
        let valor = self.lectura(expresion, entorno);
        format!(
            "a_booleano_condicion(&{valor}, {})?",
            posicion(expresion.posicion)
        )
    }

    /// Expresión evaluada en modo lectura, ya como `Val`.
    fn lectura(&mut self, expresion: &Expresion, entorno: &mut Entorno) -> String {
        let transito = self.expresion(expresion, entorno, false);
        format!("{transito}.leer({})?", posicion(expresion.posicion))
    }

    /// Expresión como `Transito`. `mover` es el modo movimiento
    /// (definir, asignar, argumento por valor, devolver, elemento de
    /// colección literal); en lectura nada se mueve.
    #[allow(clippy::too_many_lines)]
    fn expresion(&mut self, expresion: &Expresion, entorno: &mut Entorno, mover: bool) -> String {
        let pos = posicion(expresion.posicion);
        let cuerpo = match &expresion.clase {
            ClaseExpresion::Entero(numero) => {
                if *numero == i64::MIN {
                    "Transito::Propio(Val::Entero(i64::MIN))".to_string()
                } else {
                    format!("Transito::Propio(Val::Entero({numero}))")
                }
            }
            ClaseExpresion::Decimal(numero) => {
                format!("Transito::Propio(Val::Decimal({}))", decimal_literal(*numero))
            }
            ClaseExpresion::Texto(texto) => {
                format!("Transito::Propio(Val::Texto({texto:?}.to_string()))")
            }
            ClaseExpresion::Booleano(valor) => {
                format!("Transito::Propio(Val::Booleano({valor}))")
            }
            ClaseExpresion::Nulo => "Transito::Propio(Val::Nulo)".to_string(),
            ClaseExpresion::Nombre(nombre) => match entorno.buscar(nombre) {
                Some(variable) => {
                    if mover {
                        format!("{}.mover({nombre:?}, {pos})?", variable.rust)
                    } else {
                        format!("Transito::Propio({}.leer({nombre:?}, {pos})?)", variable.rust)
                    }
                }
                None => format!(
                    "return Err(Error::no_capturable(\"semantica\", \"«{nombre}» no está declarado\").en({pos}))"
                ),
            },
            ClaseExpresion::Lista(elementos) => {
                let mut sentencias = String::new();
                for elemento in elementos {
                    let valor = self.expresion(elemento, entorno, true);
                    let _ = writeln!(
                        sentencias,
                        "valores.push(propio({valor}, {}, \"un préstamo no puede guardarse en una lista\")?);",
                        posicion(elemento.posicion)
                    );
                }
                format!(
                    "{{\n\
                     let mut valores: Vec<Val> = Vec::new();\n\
                     {sentencias}\
                     let lista = Val::Lista(valores);\n\
                     comprobar_homogeneidad(&lista, {pos})?;\n\
                     Transito::Propio(lista)\n\
                     }}"
                )
            }
            ClaseExpresion::Mapa(pares) => {
                let mut sentencias = String::new();
                for (clave, valor_expr) in pares {
                    let clave_rust = match clave {
                        ClaveMapa::Texto(texto) => format!("Clave::Texto({texto:?}.to_string())"),
                        ClaveMapa::Entero(numero) => {
                            if *numero == i64::MIN {
                                "Clave::Entero(i64::MIN)".to_string()
                            } else {
                                format!("Clave::Entero({numero})")
                            }
                        }
                    };
                    let valor = self.expresion(valor_expr, entorno, true);
                    let _ = writeln!(
                        sentencias,
                        "insertar_mapa(&mut valores, {clave_rust}, propio({valor}, {}, \"un préstamo no puede guardarse en un mapa\")?);",
                        posicion(valor_expr.posicion)
                    );
                }
                format!(
                    "{{\n\
                     let mut valores: Vec<(Clave, Val)> = Vec::new();\n\
                     {sentencias}\
                     let mapa = Val::Mapa(valores);\n\
                     comprobar_homogeneidad(&mapa, {pos})?;\n\
                     Transito::Propio(mapa)\n\
                     }}"
                )
            }
            ClaseExpresion::Binaria {
                operador,
                izquierdo,
                derecho,
            } => self.binaria(*operador, izquierdo, derecho, entorno, expresion.posicion),
            ClaseExpresion::Unaria { operador, operando } => {
                let valor = self.lectura(operando, entorno);
                let nombre = match operador {
                    OperadorUnario::Negacion => "negacion",
                    OperadorUnario::No => "no",
                };
                format!("Transito::Propio(unaria(\"{nombre}\", {valor}, {pos})?)")
            }
            ClaseExpresion::Indice { base, indice } => {
                let base_rust = self.lectura(base, entorno);
                let indice_rust = self.lectura(indice, entorno);
                format!(
                    "{{\n\
                     let coleccion = {base_rust};\n\
                     let clave = {indice_rust};\n\
                     Transito::Propio(indice_valor(&coleccion, &clave, {pos})?)\n\
                     }}"
                )
            }
            ClaseExpresion::Campo { base, campo } => {
                let base_rust = self.lectura(base, entorno);
                format!("Transito::Propio(campo_valor(&{base_rust}, {campo:?}, {pos})?)")
            }
            ClaseExpresion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos, entorno, expresion.posicion)
            }
            ClaseExpresion::Pedir(mensaje) => {
                let mensaje_rust = self.lectura(mensaje, entorno);
                format!("Transito::Propio(pedir_val({mensaje_rust}, {pos})?)")
            }
            ClaseExpresion::Prestar { nombre, mutable } => match entorno.buscar(nombre) {
                Some(variable) => {
                    format!("{}.prestar({mutable}, {nombre:?}, {pos})?", variable.rust)
                }
                None => format!(
                    "return Err(Error::no_capturable(\"semantica\", \"«{nombre}» no está declarado\").en({pos}))"
                ),
            },
            ClaseExpresion::Clonar(interior) => {
                let valor = self.lectura(interior, entorno);
                format!("Transito::Propio({valor}.clonar())")
            }
        };
        format!("{{ paso({pos})?; {cuerpo} }}")
    }

    fn binaria(
        &mut self,
        operador: OperadorBinario,
        izquierdo: &Expresion,
        derecho: &Expresion,
        entorno: &mut Entorno,
        pos_expresion: Posicion,
    ) -> String {
        let pos = posicion(pos_expresion);
        if matches!(operador, OperadorBinario::Y | OperadorBinario::O) {
            let simbolo = if operador == OperadorBinario::Y {
                "y"
            } else {
                "o"
            };
            let primero = self.lectura(izquierdo, entorno);
            let segundo = self.lectura(derecho, entorno);
            let decide = if operador == OperadorBinario::Y {
                "!primero"
            } else {
                "primero"
            };
            return format!(
                "{{\n\
                 let primero = a_booleano_operador(&{primero}, \"{simbolo}\", {pos})?;\n\
                 if {decide} {{\n\
                 Transito::Propio(Val::Booleano(primero))\n\
                 }} else {{\n\
                 let segundo = a_booleano_operador(&{segundo}, \"{simbolo}\", {pos})?;\n\
                 Transito::Propio(Val::Booleano(segundo))\n\
                 }}\n\
                 }}"
            );
        }
        let nombre = match operador {
            OperadorBinario::Es => "es",
            OperadorBinario::NoEs => "no_es",
            OperadorBinario::MayorQue => "mayor_que",
            OperadorBinario::MenorQue => "menor_que",
            OperadorBinario::MayorOIgualQue => "mayor_o_igual_que",
            OperadorBinario::MenorOIgualQue => "menor_o_igual_que",
            OperadorBinario::Suma => "suma",
            OperadorBinario::Resta => "resta",
            OperadorBinario::Producto => "producto",
            OperadorBinario::Division => "division",
            OperadorBinario::Resto => "resto",
            // Y/O se resolvieron arriba con cortocircuito; este brazo
            // es inalcanzable y mapea a un nombre que binaria rechaza
            // con error tipado en vez de abortar (Etapa 7).
            OperadorBinario::Y | OperadorBinario::O => "operador_no_valido",
        };
        let primero = self.lectura(izquierdo, entorno);
        let segundo = self.lectura(derecho, entorno);
        format!(
            "{{\n\
             let primero = {primero};\n\
             let segundo = {segundo};\n\
             Transito::Propio(binaria(\"{nombre}\", &primero, &segundo, {pos})?)\n\
             }}"
        )
    }

    #[allow(clippy::too_many_lines)]
    fn llamada(
        &mut self,
        nombre: &str,
        argumentos: &[Expresion],
        entorno: &mut Entorno,
        pos_expresion: Posicion,
    ) -> String {
        let pos = posicion(pos_expresion);
        match nombre {
            "longitud" => match argumentos {
                [argumento] => {
                    let valor = self.lectura(argumento, entorno);
                    format!("Transito::Propio(longitud_val(&{valor}, {pos})?)")
                }
                _ => format!(
                    "return Err(Error::nuevo(\"tipos\", \"«longitud» recibe exactamente un argumento\").en({pos}))"
                ),
            },
            "rango" => match argumentos {
                [desde, hasta] => {
                    let desde_rust = self.lectura(desde, entorno);
                    let hasta_rust = self.lectura(hasta, entorno);
                    format!(
                        "{{\n\
                         let desde = {desde_rust};\n\
                         let hasta = {hasta_rust};\n\
                         Transito::Propio(rango_val(&desde, &hasta, {pos})?)\n\
                         }}"
                    )
                }
                _ => format!(
                    "return Err(Error::nuevo(\"tipos\", \"«rango» recibe exactamente dos argumentos\").en({pos}))"
                ),
            },
            "leer_archivo" | "http_obtener" | "esperar" | "crear_canal" | "recibir"
            | "cerrar_canal" => match argumentos {
                [argumento] => {
                    let valor = self.lectura(argumento, entorno);
                    format!("Transito::Propio({nombre}_val(&{valor}, {pos})?)")
                }
                _ => format!(
                    "return Err(Error::nuevo(\"tipos\", \"«{nombre}» recibe exactamente un argumento\").en({pos}))"
                ),
            },
            "escribir_archivo" | "agregar" | "contiene" => match argumentos {
                [primero, segundo] => {
                    let uno = self.lectura(primero, entorno);
                    let dos = self.lectura(segundo, entorno);
                    format!(
                        "{{ let uno = {uno}; let dos = {dos}; Transito::Propio({nombre}_val(&uno, &dos, {pos})?) }}"
                    )
                }
                _ => format!(
                    "return Err(Error::nuevo(\"tipos\", \"«{nombre}» recibe exactamente dos argumentos\").en({pos}))"
                ),
            },
            "enviar" => match argumentos {
                [canal_arg, valor_arg] => {
                    let canal = self.lectura(canal_arg, entorno);
                    // El valor se mueve al canal, como en el runtime.
                    let valor = self.expresion(valor_arg, entorno, true);
                    let pos_valor = posicion(valor_arg.posicion);
                    format!(
                        "{{ let canal = {canal}; let valor = propio({valor}, {pos_valor}, \"un préstamo no puede enviarse por un canal\")?; Transito::Propio(enviar_val(&canal, valor, {pos})?) }}"
                    )
                }
                _ => format!(
                    "return Err(Error::nuevo(\"tipos\", \"«enviar» recibe exactamente dos argumentos (canal y valor)\").en({pos}))"
                ),
            },
            // Criptografía (§13, 0.9.0): el ejecutable generado es
            // Rust autocontenido solo con std y no enlaza las
            // bibliotecas revisadas de zorc; en vez de implementar
            // cripto a mano en la plantilla, falla de forma cerrada
            // con error tipado `cripto`. La paridad completa vive en
            // `ejecutar` y `ejecutar --aislado` (documentado en
            // docs/ETAPA_6.md y la especificación §13).
            "resumen_sha256" | "autenticar_hmac" | "verificar_hmac" | "cifrar" | "descifrar"
            | "generar_clave" | "aleatorio_seguro" => {
                let lecturas: Vec<String> = argumentos
                    .iter()
                    .map(|argumento| self.lectura(argumento, entorno))
                    .collect();
                let evaluados = lecturas
                    .iter()
                    .enumerate()
                    .map(|(indice, lectura)| format!("let _arg{indice} = {lectura};"))
                    .collect::<Vec<_>>()
                    .join(" ");
                format!(
                    "{{ {evaluados} Transito::Propio(cripto_no_disponible_val(\"{nombre}\", {pos})?) }}"
                )
            }
            "tiempo_actual" => {
                if argumentos.is_empty() {
                    format!("Transito::Propio(tiempo_actual_val({pos})?)")
                } else {
                    format!(
                        "return Err(Error::nuevo(\"tipos\", \"«tiempo_actual» no recibe argumentos\").en({pos}))"
                    )
                }
            }
            _ => {
                let Some(nombre_rust) = self.tareas.get(nombre).cloned() else {
                    return format!(
                        "return Err(Error::no_capturable(\"semantica\", \"la tarea «{nombre}» no está declarada\").en({pos}))"
                    );
                };
                let modos = self.modos.get(nombre).cloned().unwrap_or_default();
                if argumentos.len() != modos.len() {
                    return format!(
                        "return Err(Error::nuevo(\"tipos\", \"«{nombre}» recibe {} argumentos y se pasaron {}\").en({pos}))",
                        modos.len(),
                        argumentos.len()
                    );
                }
                let mut sentencias = String::new();
                let mut nombres = Vec::new();
                for (indice, argumento) in argumentos.iter().enumerate() {
                    let mover = modos.get(indice).copied().unwrap_or(true);
                    let valor = self.expresion(argumento, entorno, mover);
                    let temporal = format!("arg{indice}");
                    let _ = writeln!(sentencias, "let {temporal} = {valor};");
                    nombres.push(temporal);
                }
                format!("{{\n{sentencias}{nombre_rust}({})?\n}}", nombres.join(", "))
            }
        }
    }
}

/// Runtime mínimo embebido en cada programa generado: misma
/// semántica que el intérprete de la Etapa 3, solo con `std`.
const PLANTILLA_RUNTIME: &str = r#"// Generado por zorc (Etapa 4) desde un programa Zor analizado.
// Rust seguro autocontenido: solo biblioteca estándar, sin código
// inseguro. Corre con los permisos del usuario; no es un sandbox.
#![forbid(unsafe_code)]
#![allow(dead_code, unused_variables, unused_mut)]

use std::cell::Cell;
use std::cmp::Ordering;
use std::fmt;
use std::io::Write as _;
use std::sync::atomic::{AtomicU64, Ordering as OrdenAtomico};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const LIMITE_LLAMADAS: usize = 256;
const LIMITE_PASOS: u64 = 10_000_000;
const LIMITE_BYTES_TEXTO: usize = 1_000_000;
const LIMITE_ELEMENTOS_RANGO: i64 = 1_000_000;

static PASOS: AtomicU64 = AtomicU64::new(0);
static SALIDA: Mutex<()> = Mutex::new(());

thread_local! {
    static PROFUNDIDAD: Cell<usize> = const { Cell::new(0) };
}

fn paso(posicion: (usize, usize)) -> Resultado<()> {
    let pasos = PASOS.fetch_add(1, OrdenAtomico::Relaxed) + 1;
    if pasos > LIMITE_PASOS {
        return Err(Error::no_capturable(
            "limite",
            format!("límite de pasos de ejecución superado ({LIMITE_PASOS})"),
        )
        .en(posicion));
    }
    Ok(())
}

fn entrar_llamada(posicion: (usize, usize)) -> Resultado<()> {
    PROFUNDIDAD.with(|profundidad| {
        if profundidad.get() >= LIMITE_LLAMADAS {
            Err(Error::no_capturable(
                "limite",
                format!(
                    "límite de llamadas superado ({LIMITE_LLAMADAS}): recursión demasiado profunda"
                ),
            )
            .en(posicion))
        } else {
            profundidad.set(profundidad.get() + 1);
            Ok(())
        }
    })
}

fn salir_llamada() {
    PROFUNDIDAD.with(|profundidad| {
        profundidad.set(profundidad.get().saturating_sub(1));
    });
}

#[derive(Debug, Clone)]
struct Error {
    categoria: String,
    mensaje: String,
    posicion: Option<(usize, usize)>,
    capturable: bool,
}

impl Error {
    fn nuevo(categoria: &str, mensaje: impl Into<String>) -> Self {
        Self {
            categoria: categoria.to_string(),
            mensaje: mensaje.into(),
            posicion: None,
            capturable: true,
        }
    }

    fn no_capturable(categoria: &str, mensaje: impl Into<String>) -> Self {
        Self {
            capturable: false,
            ..Self::nuevo(categoria, mensaje)
        }
    }

    fn en(mut self, posicion: (usize, usize)) -> Self {
        if self.posicion.is_none() {
            self.posicion = Some(posicion);
        }
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.posicion {
            Some((linea, columna)) => {
                write!(f, "{linea}:{columna}: [{}] {}", self.categoria, self.mensaje)
            }
            None => write!(f, "[{}] {}", self.categoria, self.mensaje),
        }
    }
}

type Resultado<T> = Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Clave {
    Texto(String),
    Entero(i64),
}

#[derive(Debug, Clone)]
enum Val {
    Entero(i64),
    Decimal(f64),
    Texto(String),
    Booleano(bool),
    Lista(Vec<Val>),
    Mapa(Vec<(Clave, Val)>),
    Nulo,
    Error { categoria: String, mensaje: String },
    Canal(Arc<Canal>),
}

struct EstadoCanal {
    cola: VecDeque<Val>,
    capacidad: usize,
    cerrado: bool,
    tipo_elemento: Option<&'static str>,
}

struct Canal {
    estado: Mutex<EstadoCanal>,
    cambio: Condvar,
}

impl fmt::Debug for Canal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Canal")
    }
}

impl PartialEq for Val {
    fn eq(&self, otro: &Self) -> bool {
        match (self, otro) {
            (Self::Entero(a), Self::Entero(b)) => a == b,
            (Self::Decimal(a), Self::Decimal(b)) => a == b,
            (Self::Texto(a), Self::Texto(b)) => a == b,
            (Self::Booleano(a), Self::Booleano(b)) => a == b,
            (Self::Lista(a), Self::Lista(b)) => a == b,
            (Self::Mapa(a), Self::Mapa(b)) => a == b,
            (Self::Nulo, Self::Nulo) => true,
            (
                Self::Error { categoria: ca, mensaje: ma },
                Self::Error { categoria: cb, mensaje: mb },
            ) => ca == cb && ma == mb,
            (Self::Canal(a), Self::Canal(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Val {
    fn nombre_tipo(&self) -> &'static str {
        match self {
            Self::Entero(_) => "Entero",
            Self::Decimal(_) => "Decimal",
            Self::Texto(_) => "Texto",
            Self::Booleano(_) => "Booleano",
            Self::Lista(_) => "Lista",
            Self::Mapa(_) => "Mapa",
            Self::Nulo => "Nulo",
            Self::Error { .. } => "error",
            Self::Canal(_) => "Canal",
        }
    }

    fn es_copia(&self) -> bool {
        matches!(
            self,
            Self::Entero(_) | Self::Decimal(_) | Self::Booleano(_) | Self::Nulo | Self::Canal(_)
        )
    }

    fn clonar(&self) -> Self {
        self.clone()
    }

    fn a_texto_mostrar(&self) -> String {
        self.formatear(false)
    }

    fn formatear(&self, dentro_de_coleccion: bool) -> String {
        match self {
            Self::Entero(numero) => numero.to_string(),
            Self::Decimal(numero) => formatear_decimal(*numero),
            Self::Texto(texto) => {
                if dentro_de_coleccion {
                    format!("{texto:?}")
                } else {
                    texto.clone()
                }
            }
            Self::Booleano(true) => "verdadero".to_string(),
            Self::Booleano(false) => "falso".to_string(),
            Self::Lista(elementos) => {
                let partes: Vec<String> = elementos.iter().map(|e| e.formatear(true)).collect();
                format!("[{}]", partes.join(", "))
            }
            Self::Mapa(pares) => {
                let textos: Vec<String> = pares
                    .iter()
                    .map(|(clave, valor)| {
                        let texto_clave = match clave {
                            Clave::Texto(texto) => format!("{texto:?}"),
                            Clave::Entero(numero) => numero.to_string(),
                        };
                        format!("{texto_clave}: {}", valor.formatear(true))
                    })
                    .collect();
                format!("{{{}}}", textos.join(", "))
            }
            Self::Nulo => "nulo".to_string(),
            Self::Error { categoria, mensaje } => {
                format!("error[{categoria}]: {mensaje}")
            }
            Self::Canal(_) => "canal".to_string(),
        }
    }
}

fn formatear_decimal(numero: f64) -> String {
    if numero.is_nan() {
        "NaN".to_string()
    } else if numero.is_infinite() {
        if numero > 0.0 {
            "infinito".to_string()
        } else {
            "-infinito".to_string()
        }
    } else if numero.fract() == 0.0 {
        format!("{numero:.1}")
    } else {
        numero.to_string()
    }
}

type CeldaCompartida = Arc<Mutex<Option<Val>>>;

#[derive(Clone)]
struct Celda {
    celda: CeldaCompartida,
    prestamo: Option<bool>,
}

impl Celda {
    fn nueva(valor: Val) -> Self {
        Self {
            celda: Arc::new(Mutex::new(Some(valor))),
            prestamo: None,
        }
    }

    fn desde_transito(
        transito: Transito,
        anotacion: Option<&str>,
        posicion: (usize, usize),
    ) -> Resultado<Self> {
        match transito {
            Transito::Propio(valor) => {
                comprobar_anotacion(&valor, anotacion, posicion)?;
                comprobar_homogeneidad(&valor, posicion)?;
                Ok(Self::nueva(valor))
            }
            Transito::Prestamo(celda, mutable) => {
                let valor = leer_celda(&celda, posicion)?;
                comprobar_anotacion(&valor, anotacion, posicion)?;
                Ok(Self {
                    celda,
                    prestamo: Some(mutable),
                })
            }
        }
    }

    fn leer(&self, nombre: &str, posicion: (usize, usize)) -> Resultado<Val> {
        self.celda
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| error_uso_tras_mover(nombre, posicion))
    }

    fn mover(&self, nombre: &str, posicion: (usize, usize)) -> Resultado<Transito> {
        if self.prestamo.is_some() {
            let valor = self.leer(nombre, posicion)?;
            if valor.es_copia() {
                Ok(Transito::Propio(valor))
            } else {
                Err(Error::no_capturable(
                    "propiedad",
                    format!("no se puede mover «{nombre}» a través de un préstamo; usa «clonar»"),
                )
                .en(posicion))
            }
        } else {
            let mut celda = self.celda.lock().unwrap_or_else(|e| e.into_inner());
            match celda.as_ref() {
                None => Err(error_uso_tras_mover(nombre, posicion)),
                Some(valor) if valor.es_copia() => Ok(Transito::Propio(valor.clone())),
                Some(_) => Ok(Transito::Propio(celda.take().expect("comprobado arriba"))),
            }
        }
    }

    fn prestar(
        &self,
        mutable: bool,
        nombre: &str,
        posicion: (usize, usize),
    ) -> Resultado<Transito> {
        if mutable && self.prestamo == Some(false) {
            return Err(Error::no_capturable(
                "propiedad",
                format!(
                    "no se puede prestar mutable «{nombre}» a través de un préstamo de lectura"
                ),
            )
            .en(posicion));
        }
        self.leer(nombre, posicion)?;
        Ok(Transito::Prestamo(self.celda.clone(), mutable))
    }
}

fn leer_celda(celda: &CeldaCompartida, posicion: (usize, usize)) -> Resultado<Val> {
    celda
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| {
            Error::no_capturable("propiedad", "préstamo de un valor ya movido").en(posicion)
        })
}

fn error_uso_tras_mover(nombre: &str, posicion: (usize, usize)) -> Error {
    Error::no_capturable(
        "propiedad",
        format!("uso de «{nombre}» después de mover su valor"),
    )
    .en(posicion)
}

enum Transito {
    Propio(Val),
    Prestamo(CeldaCompartida, bool),
}

impl Transito {
    fn leer(&self, posicion: (usize, usize)) -> Resultado<Val> {
        match self {
            Self::Propio(valor) => Ok(valor.clone()),
            Self::Prestamo(celda, _) => leer_celda(celda, posicion),
        }
    }
}

enum Flujo {
    Normal,
    Salir,
    Continuar,
    Devolver(Transito),
}

fn propio(transito: Transito, posicion: (usize, usize), mensaje: &str) -> Resultado<Val> {
    match transito {
        Transito::Propio(valor) => Ok(valor),
        Transito::Prestamo(_, _) => Err(Error::nuevo("tipos", mensaje.to_string()).en(posicion)),
    }
}

fn comprobar_anotacion(
    valor: &Val,
    anotacion: Option<&str>,
    posicion: (usize, usize),
) -> Resultado<()> {
    if let Some(anotacion) = anotacion {
        if valor.nombre_tipo() != anotacion {
            return Err(Error::nuevo(
                "tipos",
                format!(
                    "se esperaba {anotacion} y el valor es {}",
                    valor.nombre_tipo()
                ),
            )
            .en(posicion));
        }
    }
    Ok(())
}

fn comprobar_retorno(
    transito: &Transito,
    retorno: Option<&str>,
    nombre: &str,
    posicion: (usize, usize),
) -> Resultado<()> {
    let valor = transito.leer(posicion)?;
    match retorno {
        Some(retorno) => comprobar_anotacion(&valor, Some(retorno), posicion),
        None => {
            if valor != Val::Nulo {
                return Err(Error::nuevo(
                    "tipos",
                    format!(
                        "la tarea «{nombre}» no declara retorno y devuelve {}",
                        valor.nombre_tipo()
                    ),
                )
                .en(posicion));
            }
            Ok(())
        }
    }
}

fn profundidad_val(valor: &Val) -> usize {
    let mut mayor = 0_usize;
    let mut pila: Vec<(&Val, usize)> = vec![(valor, 0)];
    while let Some((actual, nivel)) = pila.pop() {
        mayor = mayor.max(nivel);
        match actual {
            Val::Lista(elementos) => pila.extend(elementos.iter().map(|e| (e, nivel + 1))),
            Val::Mapa(pares) => pila.extend(pares.iter().map(|(_, v)| (v, nivel + 1))),
            _ => {}
        }
    }
    mayor
}

fn comprobar_homogeneidad(valor: &Val, posicion: (usize, usize)) -> Resultado<()> {
    if profundidad_val(valor) > 200 {
        return Err(Error::nuevo(
            "limite",
            "valor demasiado anidado: el límite de implementación es 200 niveles de colecciones",
        )
        .en(posicion));
    }
    match valor {
        Val::Lista(elementos) => {
            let mut tipo_elemento: Option<&'static str> = None;
            for elemento in elementos {
                if matches!(elemento, Val::Canal(_) | Val::Error { .. }) {
                    return Err(Error::nuevo(
                        "tipos",
                        format!(
                            "un valor de tipo {} no puede guardarse en una lista",
                            elemento.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                }
                comprobar_homogeneidad(elemento, posicion)?;
                match tipo_elemento {
                    None => tipo_elemento = Some(elemento.nombre_tipo()),
                    Some(esperado) if esperado != elemento.nombre_tipo() => {
                        return Err(Error::nuevo(
                            "tipos",
                            format!(
                                "lista no homogénea: mezcla {esperado} con {}",
                                elemento.nombre_tipo()
                            ),
                        )
                        .en(posicion));
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        Val::Mapa(pares) => {
            let mut clase_clave: Option<bool> = None;
            let mut tipo_valor: Option<&'static str> = None;
            for (clave, valor_par) in pares {
                if matches!(valor_par, Val::Canal(_) | Val::Error { .. }) {
                    return Err(Error::nuevo(
                        "tipos",
                        format!(
                            "un valor de tipo {} no puede guardarse en un mapa",
                            valor_par.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                }
                comprobar_homogeneidad(valor_par, posicion)?;
                let es_texto = matches!(clave, Clave::Texto(_));
                match clase_clave {
                    None => clase_clave = Some(es_texto),
                    Some(esperada) if esperada != es_texto => {
                        return Err(Error::nuevo(
                            "tipos",
                            "mapa no homogéneo: mezcla claves Texto con claves Entero",
                        )
                        .en(posicion));
                    }
                    _ => {}
                }
                match tipo_valor {
                    None => tipo_valor = Some(valor_par.nombre_tipo()),
                    Some(esperado) if esperado != valor_par.nombre_tipo() => {
                        return Err(Error::nuevo(
                            "tipos",
                            format!(
                                "mapa no homogéneo: mezcla valores {esperado} con {}",
                                valor_par.nombre_tipo()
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

fn insertar_mapa(valores: &mut Vec<(Clave, Val)>, clave: Clave, valor: Val) {
    if let Some(existente) = valores.iter_mut().find(|(otra, _)| *otra == clave) {
        existente.1 = valor;
    } else {
        valores.push((clave, valor));
    }
}

fn asignar_nombre(
    celda: &Celda,
    transito: Transito,
    mutable_declarada: bool,
    anotacion: Option<&str>,
    nombre: &str,
    posicion: (usize, usize),
) -> Resultado<()> {
    if celda.prestamo == Some(false) || !(mutable_declarada || celda.prestamo == Some(true)) {
        return Err(Error::no_capturable(
            "semantica",
            format!("«{nombre}» es inmutable y no puede reasignarse"),
        )
        .en(posicion));
    }
    let valor = propio(
        transito,
        posicion,
        "no se puede asignar un préstamo a una variable existente; guárdalo con «definir»",
    )?;
    comprobar_anotacion(&valor, anotacion, posicion)?;
    comprobar_homogeneidad(&valor, posicion)?;
    *celda.celda.lock().unwrap_or_else(|e| e.into_inner()) = Some(valor);
    Ok(())
}

fn asignar_indice(
    celda: &Celda,
    claves: &[Val],
    transito: Transito,
    mutable_declarada: bool,
    nombre: &str,
    posicion: (usize, usize),
) -> Resultado<()> {
    if celda.prestamo == Some(false) || !(mutable_declarada || celda.prestamo == Some(true)) {
        return Err(Error::no_capturable(
            "semantica",
            format!("«{nombre}» es inmutable y no puede modificarse por índice"),
        )
        .en(posicion));
    }
    let valor = propio(
        transito,
        posicion,
        "un préstamo no puede guardarse en una colección",
    )?;
    comprobar_homogeneidad(&valor, posicion)?;
    if claves.len() + profundidad_val(&valor) > 200 {
        return Err(Error::nuevo(
            "limite",
            "valor demasiado anidado: el límite de implementación es 200 niveles de colecciones",
        )
        .en(posicion));
    }
    let mut contenido = celda.celda.lock().unwrap_or_else(|e| e.into_inner());
    let Some(coleccion) = contenido.as_mut() else {
        return Err(error_uso_tras_mover(nombre, posicion));
    };
    asignar_en(coleccion, claves, valor, posicion)
}

fn asignar_en(
    coleccion: &mut Val,
    claves: &[Val],
    valor: Val,
    posicion: (usize, usize),
) -> Resultado<()> {
    let Some((clave, resto)) = claves.split_first() else {
        *coleccion = valor;
        return Ok(());
    };
    match (coleccion, clave) {
        (Val::Lista(elementos), Val::Entero(indice)) => {
            let indice_usize = usize::try_from(*indice).map_err(|_| {
                Error::nuevo("indice", format!("índice {indice} fuera de rango")).en(posicion)
            })?;
            let cantidad = elementos.len();
            let elemento = elementos.get_mut(indice_usize).ok_or_else(|| {
                Error::nuevo(
                    "indice",
                    format!("índice {indice} fuera de rango en una lista de {cantidad} elementos"),
                )
                .en(posicion)
            })?;
            if resto.is_empty() {
                if elemento.nombre_tipo() != valor.nombre_tipo() {
                    return Err(Error::nuevo(
                        "tipos",
                        format!(
                            "la lista es de {} y el valor es {}",
                            elemento.nombre_tipo(),
                            valor.nombre_tipo()
                        ),
                    )
                    .en(posicion));
                }
                *elemento = valor;
                Ok(())
            } else {
                asignar_en(elemento, resto, valor, posicion)
            }
        }
        (Val::Mapa(pares), Val::Texto(clave_texto)) => asignar_en_mapa(
            pares,
            Clave::Texto(clave_texto.clone()),
            resto,
            valor,
            posicion,
        ),
        (Val::Mapa(pares), Val::Entero(clave_entera)) => {
            asignar_en_mapa(pares, Clave::Entero(*clave_entera), resto, valor, posicion)
        }
        (coleccion, clave) => Err(Error::nuevo(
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
    pares: &mut Vec<(Clave, Val)>,
    clave: Clave,
    resto: &[Val],
    valor: Val,
    posicion: (usize, usize),
) -> Resultado<()> {
    for (otra, valor_existente) in pares.iter() {
        let misma_clase = matches!(
            (otra, &clave),
            (Clave::Texto(_), Clave::Texto(_)) | (Clave::Entero(_), Clave::Entero(_))
        );
        if !misma_clase {
            return Err(Error::nuevo(
                "tipos",
                "mapa no homogéneo: mezcla claves Texto con claves Entero",
            )
            .en(posicion));
        }
        if resto.is_empty() && valor_existente.nombre_tipo() != valor.nombre_tipo() {
            return Err(Error::nuevo(
                "tipos",
                format!(
                    "el mapa es de valores {} y el valor es {}",
                    valor_existente.nombre_tipo(),
                    valor.nombre_tipo()
                ),
            )
            .en(posicion));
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
        pares.push((clave, valor));
        Ok(())
    } else {
        Err(Error::nuevo("clave", "la clave no existe en el mapa").en(posicion))
    }
}

fn mostrar_val(valor: &Val) {
    let _guardia = SALIDA.lock().unwrap_or_else(|e| e.into_inner());
    print!("{}\n", valor.a_texto_mostrar());
    let _ = std::io::stdout().flush();
}

fn pedir_val(mensaje: Val, posicion: (usize, usize)) -> Resultado<Val> {
    let Val::Texto(mensaje) = mensaje else {
        return Err(Error::nuevo(
            "tipos",
            format!("«pedir» muestra un Texto y esto es {}", mensaje.nombre_tipo()),
        )
        .en(posicion));
    };
    let _guardia = SALIDA.lock().unwrap_or_else(|e| e.into_inner());
    print!("{mensaje}");
    let _ = std::io::stdout().flush();
    let mut linea = String::new();
    let leidos = std::io::stdin()
        .read_line(&mut linea)
        .map_err(|error| Error::nuevo("entrada", format!("no se pudo leer: {error}")).en(posicion))?;
    if leidos == 0 {
        return Err(
            Error::nuevo("entrada", "fin de la entrada: no hay más líneas que leer").en(posicion),
        );
    }
    if linea.ends_with('\n') {
        linea.pop();
        if linea.ends_with('\r') {
            linea.pop();
        }
    }
    if linea.len() > LIMITE_BYTES_TEXTO {
        return Err(
            Error::nuevo("limite", "la línea leída supera el tamaño máximo de un Texto")
                .en(posicion),
        );
    }
    Ok(Val::Texto(linea))
}

fn longitud_val(valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let cantidad = match valor {
        Val::Texto(texto) => texto.chars().count(),
        Val::Lista(elementos) => elementos.len(),
        Val::Mapa(pares) => pares.len(),
        otro => {
            return Err(Error::nuevo(
                "tipos",
                format!(
                    "«longitud» exige Texto, Lista o Mapa y esto es {}",
                    otro.nombre_tipo()
                ),
            )
            .en(posicion));
        }
    };
    Ok(Val::Entero(i64::try_from(cantidad).unwrap_or(i64::MAX)))
}

fn rango_val(desde: &Val, hasta: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let (Val::Entero(desde), Val::Entero(hasta)) = (desde, hasta) else {
        return Err(Error::nuevo(
            "tipos",
            format!(
                "«rango» exige dos Entero y esto es {} y {}",
                desde.nombre_tipo(),
                hasta.nombre_tipo()
            ),
        )
        .en(posicion));
    };
    if desde >= hasta {
        return Ok(Val::Lista(Vec::new()));
    }
    let cantidad = hasta
        .checked_sub(*desde)
        .ok_or_else(|| Error::nuevo("limite", "«rango» produciría demasiados elementos").en(posicion))?;
    if cantidad > LIMITE_ELEMENTOS_RANGO {
        return Err(Error::nuevo(
            "limite",
            format!("«rango» produciría {cantidad} elementos y el límite es {LIMITE_ELEMENTOS_RANGO}"),
        )
        .en(posicion));
    }
    Ok(Val::Lista((*desde..*hasta).map(Val::Entero).collect()))
}

fn cripto_no_disponible_val(nombre: &str, posicion: (usize, usize)) -> Resultado<Val> {
    Err(Error::nuevo(
        "cripto",
        format!(
            "«{nombre}» no está disponible en el ejecutable compilado (sin bibliotecas criptográficas enlazadas); usa zorc ejecutar o ejecutar --aislado"
        ),
    )
    .en(posicion))
}

fn tiempo_actual_val(posicion: (usize, usize)) -> Resultado<Val> {
    if !CAP_TIEMPO_CONSULTAR {
        return Err(Error::nuevo(
            "capacidad",
            "«tiempo_actual» requiere la capacidad tiempo.consultar, no concedida",
        )
        .en(posicion));
    }
    let ahora = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Ok(Val::Entero(
        i64::try_from(ahora.as_millis()).unwrap_or(i64::MAX),
    ))
}

fn texto_de(valor: &Val, nombre: &str, posicion: (usize, usize)) -> Resultado<String> {
    match valor {
        Val::Texto(texto) => Ok(texto.clone()),
        otro => Err(Error::nuevo(
            "tipos",
            format!("«{nombre}» exige Texto y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn esperar_val(valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    if !CAP_TIEMPO_CONSULTAR {
        return Err(Error::nuevo(
            "capacidad",
            "«esperar» requiere la capacidad tiempo.consultar, no concedida",
        )
        .en(posicion));
    }
    let Val::Entero(milisegundos) = valor else {
        return Err(Error::nuevo(
            "tipos",
            format!("«esperar» exige Entero y esto es {}", valor.nombre_tipo()),
        )
        .en(posicion));
    };
    if !(0..=60_000).contains(milisegundos) {
        return Err(Error::nuevo(
            "limite",
            "«esperar» admite entre 0 y 60000 milisegundos",
        )
        .en(posicion));
    }
    std::thread::sleep(std::time::Duration::from_millis(
        u64::try_from(*milisegundos).unwrap_or(0),
    ));
    Ok(Val::Nulo)
}

fn tamano_aproximado(valor: &Val) -> usize {
    let mut total = 0_usize;
    let mut pila: Vec<&Val> = vec![valor];
    while let Some(actual) = pila.pop() {
        total = total.saturating_add(16);
        match actual {
            Val::Texto(texto) => total = total.saturating_add(texto.len()),
            Val::Lista(elementos) => pila.extend(elementos.iter()),
            Val::Mapa(pares) => {
                for (clave, valor_par) in pares {
                    if let Clave::Texto(texto) = clave {
                        total = total.saturating_add(texto.len());
                    }
                    pila.push(valor_par);
                }
            }
            _ => {}
        }
        if total > 1_000_000 {
            return total;
        }
    }
    total
}

fn crear_canal_val(valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let Val::Entero(capacidad) = valor else {
        return Err(Error::nuevo(
            "tipos",
            format!("«crear_canal» exige Entero y esto es {}", valor.nombre_tipo()),
        )
        .en(posicion));
    };
    if !(1..=1024).contains(capacidad) {
        return Err(Error::nuevo(
            "limite",
            "«crear_canal» admite una capacidad entre 1 y 1024 mensajes",
        )
        .en(posicion));
    }
    Ok(Val::Canal(Arc::new(Canal {
        estado: Mutex::new(EstadoCanal {
            cola: VecDeque::new(),
            capacidad: usize::try_from(*capacidad).unwrap_or(1),
            cerrado: false,
            tipo_elemento: None,
        }),
        cambio: Condvar::new(),
    })))
}

fn canal_de<'a>(valor: &'a Val, nombre: &str, posicion: (usize, usize)) -> Resultado<&'a Arc<Canal>> {
    match valor {
        Val::Canal(canal) => Ok(canal),
        otro => Err(Error::nuevo(
            "tipos",
            format!("«{nombre}» exige un Canal y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn enviar_val(canal_val: &Val, valor: Val, posicion: (usize, usize)) -> Resultado<Val> {
    let canal = canal_de(canal_val, "enviar", posicion)?.clone();
    if matches!(valor, Val::Error { .. }) {
        return Err(Error::nuevo("tipos", "el valor de error no puede enviarse por un canal").en(posicion));
    }
    if matches!(valor, Val::Canal(_)) {
        return Err(Error::nuevo("tipos", "un canal no puede enviarse por otro canal").en(posicion));
    }
    if tamano_aproximado(&valor) > 1_000_000 {
        return Err(Error::nuevo("limite", "el mensaje supera el tamaño máximo de un canal").en(posicion));
    }
    comprobar_homogeneidad(&valor, posicion)?;
    let tipo = valor.nombre_tipo();
    let mut estado = canal.estado.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if estado.cerrado {
            return Err(Error::nuevo("canal", "no se puede enviar a un canal cerrado").en(posicion));
        }
        match estado.tipo_elemento {
            None => estado.tipo_elemento = Some(tipo),
            Some(esperado) if esperado != tipo => {
                return Err(Error::nuevo(
                    "tipos",
                    format!("el canal es de {esperado} y se intentó enviar {tipo}"),
                )
                .en(posicion));
            }
            Some(_) => {}
        }
        if estado.cola.len() < estado.capacidad {
            estado.cola.push_back(valor);
            canal.cambio.notify_all();
            return Ok(Val::Nulo);
        }
        estado = canal.cambio.wait(estado).unwrap_or_else(|e| e.into_inner());
    }
}

fn recibir_val(canal_val: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let canal = canal_de(canal_val, "recibir", posicion)?.clone();
    let mut estado = canal.estado.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(valor) = estado.cola.pop_front() {
            canal.cambio.notify_all();
            return Ok(valor);
        }
        if estado.cerrado {
            return Err(Error::nuevo(
                "canal",
                "no se puede recibir de un canal cerrado y vacío",
            )
            .en(posicion));
        }
        estado = canal.cambio.wait(estado).unwrap_or_else(|e| e.into_inner());
    }
}

fn cerrar_canal_val(canal_val: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let canal = canal_de(canal_val, "cerrar_canal", posicion)?.clone();
    let mut estado = canal.estado.lock().unwrap_or_else(|e| e.into_inner());
    estado.cerrado = true;
    canal.cambio.notify_all();
    Ok(Val::Nulo)
}

fn agregar_val(lista: &Val, valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let Val::Lista(elementos) = lista else {
        return Err(Error::nuevo(
            "tipos",
            format!("«agregar» exige Lista y esto es {}", lista.nombre_tipo()),
        )
        .en(posicion));
    };
    if elementos.len() >= 1_000_000 {
        return Err(Error::nuevo(
            "limite",
            "«agregar» superaría el límite de elementos de una lista",
        )
        .en(posicion));
    }
    let mut nuevos = elementos.clone();
    nuevos.push(valor.clone());
    let lista = Val::Lista(nuevos);
    comprobar_homogeneidad(&lista, posicion)?;
    Ok(lista)
}

fn contiene_val(coleccion: &Val, valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    let contiene = match coleccion {
        Val::Lista(elementos) => elementos.iter().any(|elemento| elemento == valor),
        Val::Texto(texto) => match valor {
            Val::Texto(busca) => texto.contains(busca.as_str()),
            _ => {
                return Err(Error::nuevo(
                    "tipos",
                    "«contiene» sobre Texto exige un Texto a buscar",
                )
                .en(posicion));
            }
        },
        otro => {
            return Err(Error::nuevo(
                "tipos",
                format!(
                    "«contiene» exige Texto o Lista y esto es {}",
                    otro.nombre_tipo()
                ),
            )
            .en(posicion));
        }
    };
    Ok(Val::Booleano(contiene))
}

// Archivos delimitados y HTTP de la Etapa 6: misma política que el
// intérprete y el broker. Las raíces relativas se resuelven contra
// el directorio de trabajo del ejecutable. Sin TLS: https se
// rechaza de forma cerrada.
const LIMITE_BYTES_ARCHIVO: u64 = 1_000_000;
const LIMITE_BYTES_HTTP: usize = 1_000_000;

fn ruta_delimitada(
    raices: &[&str],
    ruta: &str,
    para_escribir: bool,
    posicion: (usize, usize),
) -> Resultado<std::path::PathBuf> {
    use std::path::{Component, Path, PathBuf};
    let pedida = Path::new(ruta);
    if ruta.is_empty()
        || pedida.components().any(|componente| {
            matches!(
                componente,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(Error::nuevo(
            "archivo",
            format!("ruta no permitida fuera de la raíz declarada: «{ruta}»"),
        )
        .en(posicion));
    }
    let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut ultimo = String::from("ninguna raíz declarada contiene la ruta");
    for raiz_declarada in raices {
        let raiz = if Path::new(raiz_declarada).is_absolute() {
            PathBuf::from(raiz_declarada)
        } else {
            base.join(raiz_declarada)
        };
        let Ok(raiz_real) = raiz.canonicalize() else {
            ultimo = format!("la raíz declarada «{raiz_declarada}» no existe");
            continue;
        };
        if !raiz_real.is_dir() {
            ultimo = format!("la raíz declarada «{raiz_declarada}» no es un directorio");
            continue;
        }
        let destino = raiz_real.join(pedida);
        let real = if destino.exists() || destino.symlink_metadata().is_ok() {
            destino.canonicalize()
        } else if para_escribir {
            match destino.parent() {
                Some(padre) => padre
                    .canonicalize()
                    .map(|padre_real| padre_real.join(destino.file_name().unwrap_or_default())),
                None => destino.canonicalize(),
            }
        } else {
            destino.canonicalize()
        };
        match real {
            Ok(real) if real.starts_with(&raiz_real) => return Ok(real),
            Ok(_) => {
                return Err(Error::nuevo(
                    "archivo",
                    format!("la ruta «{ruta}» sale de la raíz declarada «{raiz_declarada}»"),
                )
                .en(posicion));
            }
            Err(fallo) => ultimo = format!("no se pudo resolver «{ruta}»: {fallo}"),
        }
    }
    Err(Error::nuevo("archivo", ultimo).en(posicion))
}

fn leer_archivo_val(valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    if !CAP_ARCHIVOS_LEER {
        return Err(Error::nuevo(
            "capacidad",
            "«leer_archivo» requiere la capacidad archivos.leer declarada y concedida",
        )
        .en(posicion));
    }
    let ruta = texto_de(valor, "leer_archivo", posicion)?;
    let real = ruta_delimitada(RAICES_LEER, &ruta, false, posicion)?;
    let metadatos = std::fs::metadata(&real).map_err(|fallo| {
        Error::nuevo("archivo", format!("no se pudo leer «{ruta}»: {fallo}")).en(posicion)
    })?;
    if !metadatos.is_file() {
        return Err(
            Error::nuevo("archivo", format!("«{ruta}» no es un archivo")).en(posicion)
        );
    }
    if metadatos.len() > LIMITE_BYTES_ARCHIVO {
        return Err(Error::nuevo(
            "limite",
            format!("«{ruta}» supera el límite de {LIMITE_BYTES_ARCHIVO} bytes"),
        )
        .en(posicion));
    }
    let contenido = std::fs::read_to_string(&real).map_err(|fallo| {
        Error::nuevo(
            "archivo",
            format!("no se pudo leer «{ruta}» como texto UTF-8: {fallo}"),
        )
        .en(posicion)
    })?;
    Ok(Val::Texto(contenido))
}

fn escribir_archivo_val(
    ruta_valor: &Val,
    contenido_valor: &Val,
    posicion: (usize, usize),
) -> Resultado<Val> {
    if !CAP_ARCHIVOS_ESCRIBIR {
        return Err(Error::nuevo(
            "capacidad",
            "«escribir_archivo» requiere la capacidad archivos.escribir declarada y concedida",
        )
        .en(posicion));
    }
    let ruta = texto_de(ruta_valor, "escribir_archivo", posicion)?;
    let contenido = texto_de(contenido_valor, "escribir_archivo", posicion)?;
    if contenido.len() as u64 > LIMITE_BYTES_ARCHIVO {
        return Err(Error::nuevo(
            "limite",
            format!("el contenido supera el límite de {LIMITE_BYTES_ARCHIVO} bytes"),
        )
        .en(posicion));
    }
    let real = ruta_delimitada(RAICES_ESCRIBIR, &ruta, true, posicion)?;
    if real.is_dir() {
        return Err(
            Error::nuevo("archivo", format!("«{ruta}» es un directorio")).en(posicion)
        );
    }
    std::fs::write(&real, contenido).map_err(|fallo| {
        Error::nuevo("archivo", format!("no se pudo escribir «{ruta}»: {fallo}")).en(posicion)
    })?;
    Ok(Val::Nulo)
}

fn http_obtener_val(valor: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    use std::io::{Read as _, Write as _};
    if !CAP_RED_CONECTAR {
        return Err(Error::nuevo(
            "capacidad",
            "«http_obtener» requiere la capacidad red.conectar declarada y concedida",
        )
        .en(posicion));
    }
    let url = texto_de(valor, "http_obtener", posicion)?;
    let error_red = |mensaje: String| Error::nuevo("red", mensaje).en(posicion);
    if url.to_ascii_lowercase().starts_with("https://") {
        return Err(error_red(
            "https no está disponible en el ejecutable compilado (sin biblioteca TLS enlazada); usa zorc ejecutar o ejecutar --aislado, donde http_obtener sí verifica TLS"
                .to_string(),
        ));
    }
    let Some(resto) = url.strip_prefix("http://") else {
        return Err(error_red(format!(
            "solo se admite http:// en esta etapa: «{url}»"
        )));
    };
    if resto.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(error_red(format!("URL no admitida: «{url}»")));
    }
    let (autoridad, camino) = match resto.find('/') {
        Some(indice) => (&resto[..indice], &resto[indice..]),
        None => (resto, "/"),
    };
    if autoridad.is_empty() || autoridad.contains('@') {
        return Err(error_red(format!("URL sin destino válido: «{url}»")));
    }
    let (destino, puerto) = if let Some(fin) = autoridad.strip_prefix('[').and_then(|r| {
        r.find(']').map(|indice| (r[..indice].to_string(), r[indice + 1..].to_string()))
    }) {
        let puerto = if fin.1.is_empty() {
            80
        } else if let Some(texto) = fin.1.strip_prefix(':') {
            texto
                .parse::<u16>()
                .map_err(|_| error_red(format!("puerto inválido en «{url}»")))?
        } else {
            return Err(error_red(format!("URL no admitida: «{url}»")));
        };
        (fin.0, puerto)
    } else if let Some((destino, texto_puerto)) = autoridad.rsplit_once(':') {
        (
            destino.to_string(),
            texto_puerto
                .parse::<u16>()
                .map_err(|_| error_red(format!("puerto inválido en «{url}»")))?,
        )
    } else {
        (autoridad.to_string(), 80)
    };
    if destino.is_empty()
        || !destino
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | ':'))
    {
        return Err(error_red(format!("URL sin destino válido: «{url}»")));
    }
    let permitido = DESTINOS_RED.iter().any(|declarado| {
        declarado.eq_ignore_ascii_case(&destino)
            || declarado.eq_ignore_ascii_case(&format!("{destino}:{puerto}"))
    });
    if !permitido {
        return Err(Error::nuevo(
            "capacidad",
            format!("destino «{destino}» no declarado en red.conectar a"),
        )
        .en(posicion));
    }
    use std::net::ToSocketAddrs as _;
    let timeout = std::time::Duration::from_secs(5);
    let direcciones: Vec<std::net::SocketAddr> = (destino.as_str(), puerto)
        .to_socket_addrs()
        .map_err(|fallo| error_red(format!("no se pudo resolver «{destino}»: {fallo}")))?
        .collect();
    let mut flujo = None;
    let mut ultimo = String::new();
    for direccion in &direcciones {
        match std::net::TcpStream::connect_timeout(direccion, timeout) {
            Ok(conexion) => {
                flujo = Some(conexion);
                break;
            }
            Err(fallo) => ultimo = fallo.to_string(),
        }
    }
    let mut flujo = flujo.ok_or_else(|| {
        error_red(format!("no se pudo conectar a «{destino}:{puerto}»: {ultimo}"))
    })?;
    let _ = flujo.set_read_timeout(Some(timeout));
    let _ = flujo.set_write_timeout(Some(timeout));
    let peticion = format!(
        "GET {camino} HTTP/1.1\r\nHost: {autoridad}\r\nAccept: text/plain, */*\r\nConnection: close\r\n\r\n"
    );
    flujo
        .write_all(peticion.as_bytes())
        .map_err(|fallo| error_red(format!("no se pudo enviar la petición: {fallo}")))?;
    let mut respuesta = Vec::new();
    let mut bufer = [0_u8; 8192];
    loop {
        match flujo.read(&mut bufer) {
            Ok(0) => break,
            Ok(leidos) => {
                respuesta.extend_from_slice(&bufer[..leidos]);
                if respuesta.len() > LIMITE_BYTES_HTTP + 64 * 1024 {
                    return Err(Error::nuevo(
                        "limite",
                        format!("la respuesta supera el límite de {LIMITE_BYTES_HTTP} bytes"),
                    )
                    .en(posicion));
                }
            }
            Err(fallo)
                if fallo.kind() == std::io::ErrorKind::TimedOut
                    || fallo.kind() == std::io::ErrorKind::WouldBlock =>
            {
                return Err(error_red("tiempo de espera HTTP agotado".to_string()));
            }
            Err(fallo) => {
                return Err(error_red(format!("no se pudo leer la respuesta: {fallo}")));
            }
        }
    }
    let texto = String::from_utf8_lossy(&respuesta).into_owned();
    let Some(fin_cabeceras) = texto.find("\r\n\r\n") else {
        return Err(error_red("respuesta HTTP sin cabeceras completas".to_string()));
    };
    let (cabeceras, cuerpo_crudo) = texto.split_at(fin_cabeceras + 4);
    let mut lineas = cabeceras.lines();
    let estado = lineas.next().unwrap_or_default();
    let codigo: u16 = estado
        .split_whitespace()
        .nth(1)
        .and_then(|texto| texto.parse().ok())
        .ok_or_else(|| error_red(format!("respuesta HTTP inválida: «{estado}»")))?;
    if (300..400).contains(&codigo) {
        return Err(error_red(format!(
            "redirección HTTP {codigo} rechazada: no se sigue a destinos no declarados"
        )));
    }
    if !(200..300).contains(&codigo) {
        return Err(error_red(format!("el servidor respondió HTTP {codigo}")));
    }
    let fragmentado = cabeceras.lines().any(|linea| {
        linea
            .to_ascii_lowercase()
            .starts_with("transfer-encoding:")
            && linea.to_ascii_lowercase().contains("chunked")
    });
    let cuerpo = if fragmentado {
        let mut salida = String::new();
        let mut resto = cuerpo_crudo;
        loop {
            let Some(fin_linea) = resto.find("\r\n") else {
                return Err(error_red("respuesta fragmentada incompleta".to_string()));
            };
            let tamano = usize::from_str_radix(
                resto[..fin_linea].trim().split(';').next().unwrap_or("").trim(),
                16,
            )
            .map_err(|_| error_red("tamaño de fragmento HTTP inválido".to_string()))?;
            resto = &resto[fin_linea + 2..];
            if tamano == 0 {
                break;
            }
            if resto.len() < tamano {
                return Err(error_red("respuesta fragmentada incompleta".to_string()));
            }
            if !resto.is_char_boundary(tamano) {
                return Err(error_red(
                    "respuesta fragmentada malformada: fragmento parte un carácter UTF-8"
                        .to_string(),
                ));
            }
            salida.push_str(&resto[..tamano]);
            resto = &resto[tamano..];
            if let Some(sin_salto) = resto.strip_prefix("\r\n") {
                resto = sin_salto;
            }
        }
        salida
    } else {
        cuerpo_crudo.to_string()
    };
    if cuerpo.len() > LIMITE_BYTES_HTTP {
        return Err(Error::nuevo(
            "limite",
            format!("la respuesta supera el límite de {LIMITE_BYTES_HTTP} bytes"),
        )
        .en(posicion));
    }
    Ok(Val::Texto(cuerpo))
}

fn elementos_lista(valor: Val, posicion: (usize, usize)) -> Resultado<Vec<Val>> {
    match valor {
        Val::Lista(elementos) => Ok(elementos),
        otro => Err(Error::nuevo(
            "tipos",
            format!("«por cada» recorre una Lista y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn a_booleano_condicion(valor: &Val, posicion: (usize, usize)) -> Resultado<bool> {
    match valor {
        Val::Booleano(condicion) => Ok(*condicion),
        otro => Err(Error::nuevo(
            "tipos",
            format!("la condición debe ser Booleano y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn a_booleano_operador(
    valor: &Val,
    simbolo: &str,
    posicion: (usize, usize),
) -> Resultado<bool> {
    match valor {
        Val::Booleano(condicion) => Ok(*condicion),
        otro => Err(Error::nuevo(
            "tipos",
            format!("«{simbolo}» exige Booleano y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn indice_valor(coleccion: &Val, clave: &Val, posicion: (usize, usize)) -> Resultado<Val> {
    match (coleccion, clave) {
        (Val::Lista(elementos), Val::Entero(indice)) => {
            let indice_usize = usize::try_from(*indice).map_err(|_| {
                Error::nuevo("indice", format!("índice {indice} fuera de rango")).en(posicion)
            })?;
            elementos.get(indice_usize).cloned().ok_or_else(|| {
                Error::nuevo(
                    "indice",
                    format!(
                        "índice {indice} fuera de rango en una lista de {} elementos",
                        elementos.len()
                    ),
                )
                .en(posicion)
            })
        }
        (Val::Mapa(pares), Val::Texto(clave_texto)) => pares
            .iter()
            .find(|(otra, _)| matches!(otra, Clave::Texto(texto) if texto == clave_texto))
            .map(|(_, valor)| valor.clone())
            .ok_or_else(|| {
                Error::nuevo("clave", format!("la clave \"{clave_texto}\" no existe en el mapa"))
                    .en(posicion)
            }),
        (Val::Mapa(pares), Val::Entero(clave_entera)) => pares
            .iter()
            .find(|(otra, _)| matches!(otra, Clave::Entero(numero) if numero == clave_entera))
            .map(|(_, valor)| valor.clone())
            .ok_or_else(|| {
                Error::nuevo("clave", format!("la clave {clave_entera} no existe en el mapa"))
                    .en(posicion)
            }),
        _ => Err(Error::nuevo(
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

fn campo_valor(base: &Val, campo: &str, posicion: (usize, usize)) -> Resultado<Val> {
    match (base, campo) {
        (Val::Error { categoria, .. }, "categoria") => Ok(Val::Texto(categoria.clone())),
        (Val::Error { mensaje, .. }, "mensaje") => Ok(Val::Texto(mensaje.clone())),
        _ => Err(Error::nuevo(
            "tipos",
            format!("«{}» no tiene un campo «{campo}» accesible", base.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn unaria(operador: &str, valor: Val, posicion: (usize, usize)) -> Resultado<Val> {
    match (operador, valor) {
        ("negacion", Val::Entero(numero)) => numero
            .checked_neg()
            .map(Val::Entero)
            .ok_or_else(|| error_desbordamiento(posicion)),
        ("negacion", Val::Decimal(numero)) => Ok(Val::Decimal(-numero)),
        ("no", Val::Booleano(condicion)) => Ok(Val::Booleano(!condicion)),
        ("negacion", otro) => Err(Error::nuevo(
            "tipos",
            format!("«-» exige un número y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
        (_, otro) => Err(Error::nuevo(
            "tipos",
            format!("«no» exige Booleano y esto es {}", otro.nombre_tipo()),
        )
        .en(posicion)),
    }
}

fn error_desbordamiento(posicion: (usize, usize)) -> Error {
    Error::nuevo(
        "desbordamiento",
        "el resultado sale del rango de Entero (64 bits con signo)",
    )
    .en(posicion)
}

fn a_decimal(valor: &Val) -> Option<f64> {
    match valor {
        Val::Entero(numero) => Some(*numero as f64),
        Val::Decimal(numero) => Some(*numero),
        _ => None,
    }
}

fn binaria(
    operador: &str,
    izquierda: &Val,
    derecha: &Val,
    posicion: (usize, usize),
) -> Resultado<Val> {
    if operador == "suma" {
        if let (Val::Texto(a), Val::Texto(b)) = (izquierda, derecha) {
            if a.len() + b.len() > LIMITE_BYTES_TEXTO {
                return Err(Error::nuevo(
                    "limite",
                    "la concatenación supera el tamaño máximo de un Texto",
                )
                .en(posicion));
            }
            return Ok(Val::Texto(format!("{a}{b}")));
        }
    }
    if operador == "es" || operador == "no_es" {
        let iguales = match (izquierda, derecha) {
            (Val::Entero(a), Val::Decimal(b)) => (*a as f64) == *b,
            (Val::Decimal(a), Val::Entero(b)) => *a == (*b as f64),
            _ if izquierda.nombre_tipo() == derecha.nombre_tipo()
                && izquierda.nombre_tipo() != "error" =>
            {
                izquierda == derecha
            }
            _ => {
                return Err(Error::nuevo(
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
        return Ok(Val::Booleano(if operador == "es" {
            iguales
        } else {
            !iguales
        }));
    }
    if matches!(
        operador,
        "mayor_que" | "menor_que" | "mayor_o_igual_que" | "menor_o_igual_que"
    ) {
        let orden = match (izquierda, derecha) {
            (Val::Texto(a), Val::Texto(b)) => a.partial_cmp(b),
            _ => match (a_decimal(izquierda), a_decimal(derecha)) {
                (Some(a), Some(b)) => a.partial_cmp(&b),
                _ => None,
            },
        };
        let Some(orden) = orden else {
            let hay_nan = matches!(izquierda, Val::Decimal(n) if n.is_nan())
                || matches!(derecha, Val::Decimal(n) if n.is_nan());
            if hay_nan {
                return Ok(Val::Booleano(false));
            }
            return Err(Error::nuevo(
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
            "mayor_que" => orden == Ordering::Greater,
            "menor_que" => orden == Ordering::Less,
            "mayor_o_igual_que" => orden != Ordering::Less,
            _ => orden != Ordering::Greater,
        };
        return Ok(Val::Booleano(resultado));
    }
    if let (Val::Entero(a), Val::Entero(b)) = (izquierda, derecha) {
        let resultado = match operador {
            "suma" => a.checked_add(*b),
            "resta" => a.checked_sub(*b),
            "producto" => a.checked_mul(*b),
            "division" => {
                if *b == 0 {
                    return Err(
                        Error::nuevo("division", "división de Entero entre cero").en(posicion)
                    );
                }
                a.checked_div(*b)
            }
            "resto" => {
                if *b == 0 {
                    return Err(
                        Error::nuevo("division", "resto de Entero entre cero").en(posicion)
                    );
                }
                if *a == i64::MIN && *b == -1 {
                    Some(0)
                } else {
                    a.checked_rem(*b)
                }
            }
            _ => None,
        };
        return resultado
            .map(Val::Entero)
            .ok_or_else(|| error_desbordamiento(posicion));
    }
    if let (Some(a), Some(b)) = (a_decimal(izquierda), a_decimal(derecha)) {
        let resultado = match operador {
            "suma" => a + b,
            "resta" => a - b,
            "producto" => a * b,
            "division" => a / b,
            _ => a % b,
        };
        return Ok(Val::Decimal(resultado));
    }
    Err(Error::nuevo(
        "tipos",
        format!(
            "operación no válida entre {} y {}",
            izquierda.nombre_tipo(),
            derecha.nombre_tipo()
        ),
    )
    .en(posicion))
}

fn unir_hilos(
    manejadores: Vec<std::thread::JoinHandle<Resultado<Flujo>>>,
    posicion: (usize, usize),
) -> Resultado<Flujo> {
    let mut primer_error: Option<Error> = None;
    for manejador in manejadores {
        match manejador.join() {
            Ok(Ok(Flujo::Normal)) => {}
            Ok(Ok(_)) => {
                if primer_error.is_none() {
                    primer_error = Some(
                        Error::no_capturable(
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
                        Error::no_capturable(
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

fn main() {
    let ejecucion = std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(principal);
    let resultado = match ejecucion {
        Ok(manejador) => match manejador.join() {
            Ok(resultado) => resultado,
            Err(_) => Err(Error::no_capturable(
                "limite",
                "la ejecución terminó de forma inesperada",
            )),
        },
        Err(error) => Err(Error::no_capturable(
            "concurrencia",
            format!("no se pudo crear el hilo de ejecución: {error}"),
        )),
    };
    if let Err(error) = resultado {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

"#;

#[cfg(test)]
mod pruebas {
    use super::{generar_desde_fuente, OpcionesGeneracion};

    #[test]
    fn el_rust_generado_prohibe_unsafe_y_no_lo_contiene() {
        let rust = generar_desde_fuente(
            "mostrar \"Hola, mundo desde Zor\"\n",
            None,
            &OpcionesGeneracion::default(),
        )
        .expect("válido");
        assert!(rust.contains("#![forbid(unsafe_code)]"));
        // La única aparición de «unsafe» es la prohibición misma.
        assert_eq!(rust.matches("unsafe").count(), 1, "{rust}");
        assert!(rust.contains("fn principal()"));
    }

    #[test]
    fn si_el_analisis_falla_no_se_genera_nada() {
        let resultado =
            generar_desde_fuente("mostrar no_existe\n", None, &OpcionesGeneracion::default());
        assert!(resultado.is_err());
    }

    #[test]
    fn tiempo_actual_sin_concesion_queda_denegado_en_el_codigo() {
        let manifiesto = "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n";
        let rust = generar_desde_fuente(
            "mostrar tiempo_actual()\n",
            Some(manifiesto),
            &OpcionesGeneracion::default(),
        )
        .expect("declarada, no concedida");
        assert!(rust.contains("const CAP_TIEMPO_CONSULTAR: bool = false;"));
        let concedidas = ["tiempo.consultar".to_string()].into_iter().collect();
        let rust = generar_desde_fuente(
            "mostrar tiempo_actual()\n",
            Some(manifiesto),
            &OpcionesGeneracion::default().con_capacidades(concedidas),
        )
        .expect("concedida");
        assert!(rust.contains("const CAP_TIEMPO_CONSULTAR: bool = true;"));
    }
}
