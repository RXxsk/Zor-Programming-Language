//! Comprobador de propiedad, préstamos y duración de referencias
//! (Etapa 2).
//!
//! Implementa la especificación §8 y §10: categorías copia y movimiento,
//! `clonar` explícito, préstamo de lectura compartido y préstamo mutable
//! exclusivo, préstamos que no escapan ni se almacenan en colecciones,
//! retorno de préstamo solo derivado de un parámetro prestado, ningún
//! préstamo cruzando la frontera de un `intentar` y captura regulada en
//! `en paralelo`/`hilo` sin memoria compartida mutable.
//!
//! La duración de un préstamo se aproxima por su ámbito: un préstamo
//! guardado con `definir` vive hasta salir de su bloque. Es una
//! aproximación conservadora de la regla «hasta su último uso» (§8.3):
//! puede rechazar algún programa que una inferencia más fina aceptaría,
//! pero nunca acepta un préstamo que escape. Queda documentado en
//! `docs/ETAPA_2.md`.
//!
//! El análisis de flujo es secuencial y conservador entre ramas: un
//! movimiento dentro de una rama se considera efectivo al salir de ella.

use std::collections::{HashMap, HashSet};

use crate::ast::{
    CategoriaError, ClaseExpresion, ClaseInstruccion, ClasePrestamo, Destino, Diagnostico,
    Elemento, Expresion, Instruccion, OperadorBinario, Posicion, Programa, Tipo,
};
use crate::semantic::TipoValor;

/// Información de un préstamo guardado en una variable.
#[derive(Clone)]
struct InfoPrestamo {
    mutable: bool,
    origen: String,
    /// El préstamo deriva de un parámetro prestado de la tarea actual.
    origen_es_parametro: bool,
    /// Profundidad de `intentar` al crearlo.
    profundidad_intentar: usize,
}

/// Estado de propiedad de una variable.
#[derive(Clone)]
struct Variable {
    tipo: TipoValor,
    mutable: bool,
    movida: bool,
    prestamos_lectura: usize,
    prestamo_mutable: bool,
    es_prestamo: Option<InfoPrestamo>,
}

impl Variable {
    fn nueva(tipo: TipoValor, mutable: bool) -> Self {
        Self {
            tipo,
            mutable,
            movida: false,
            prestamos_lectura: 0,
            prestamo_mutable: false,
            es_prestamo: None,
        }
    }
}

/// Firma mínima de tarea para saber qué argumentos se mueven o prestan.
#[derive(Clone)]
struct Firma {
    parametros: Vec<(Tipo, ClasePrestamo)>,
    retorno: Option<Tipo>,
}

/// Registro de captura de un `hilo` en curso.
struct Captura {
    /// Profundidad de ámbitos al entrar al `hilo`: lo declarado por
    /// debajo es del ámbito envolvente.
    profundidad_base: usize,
    /// Nombres del ámbito envolvente usados en este hilo.
    nombres: HashSet<String>,
}

/// Comprueba propiedad, movimientos y préstamos de un programa que ya
/// pasó el análisis semántico.
///
/// # Errores
///
/// Devuelve los diagnósticos de categoría `propiedad` encontrados.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_propiedad(programa: &Programa) -> Result<(), Vec<Diagnostico>> {
    let mut comprobador = Comprobador {
        tareas: HashMap::new(),
        ambitos: vec![HashMap::new()],
        errores: Vec::new(),
        profundidad_intentar: 0,
        capturas: Vec::new(),
    };
    comprobador.programa(programa);
    if comprobador.errores.is_empty() {
        Ok(())
    } else {
        Err(comprobador.errores)
    }
}

struct Comprobador {
    tareas: HashMap<String, Firma>,
    ambitos: Vec<HashMap<String, Variable>>,
    errores: Vec<Diagnostico>,
    profundidad_intentar: usize,
    capturas: Vec<Captura>,
}

impl Comprobador {
    fn error(&mut self, mensaje: String, posicion: Posicion) {
        self.errores.push(Diagnostico::nuevo(
            CategoriaError::Propiedad,
            mensaje,
            posicion,
        ));
    }

    fn programa(&mut self, programa: &Programa) {
        for elemento in &programa.elementos {
            if let Elemento::Tarea(tarea) = elemento {
                self.tareas.insert(
                    tarea.nombre.clone(),
                    Firma {
                        parametros: tarea
                            .parametros
                            .iter()
                            .map(|p| (p.tipo, p.prestamo))
                            .collect(),
                        retorno: tarea.retorno,
                    },
                );
            }
        }
        for elemento in &programa.elementos {
            match elemento {
                Elemento::Instruccion(instruccion) => self.instruccion(instruccion),
                // Sin resolver lo rechaza el análisis semántico.
                Elemento::Usar { .. } => {}
                Elemento::Tarea(tarea) => {
                    self.ambitos.push(HashMap::new());
                    for parametro in &tarea.parametros {
                        let base = TipoValor::desde_anotacion(parametro.tipo);
                        let (tipo, es_prestamo) = match parametro.prestamo {
                            ClasePrestamo::Ninguno => (base, None),
                            ClasePrestamo::Lectura | ClasePrestamo::Mutable => {
                                let mutable = parametro.prestamo == ClasePrestamo::Mutable;
                                (
                                    TipoValor::Prestamo {
                                        mutable,
                                        base: Box::new(base),
                                    },
                                    Some(InfoPrestamo {
                                        mutable,
                                        origen: parametro.nombre.clone(),
                                        origen_es_parametro: true,
                                        profundidad_intentar: 0,
                                    }),
                                )
                            }
                        };
                        let mut variable = Variable::nueva(tipo, false);
                        variable.es_prestamo = es_prestamo;
                        self.declarar(&parametro.nombre, variable);
                    }
                    for instruccion in &tarea.cuerpo {
                        self.instruccion(instruccion);
                    }
                    self.salir_ambito();
                }
            }
        }
    }

    fn declarar(&mut self, nombre: &str, variable: Variable) {
        if let Some(ambito) = self.ambitos.last_mut() {
            ambito.insert(nombre.to_string(), variable);
        }
    }

    /// Profundidad del ámbito donde vive `nombre`, si existe.
    fn profundidad_de(&self, nombre: &str) -> Option<usize> {
        self.ambitos
            .iter()
            .enumerate()
            .rev()
            .find(|(_, ambito)| ambito.contains_key(nombre))
            .map(|(profundidad, _)| profundidad)
    }

    fn variable(&self, nombre: &str) -> Option<&Variable> {
        self.ambitos
            .iter()
            .rev()
            .find_map(|ambito| ambito.get(nombre))
    }

    fn variable_mut(&mut self, nombre: &str) -> Option<&mut Variable> {
        self.ambitos
            .iter_mut()
            .rev()
            .find_map(|ambito| ambito.get_mut(nombre))
    }

    /// Registra el uso de un nombre del ámbito envolvente dentro de un
    /// `hilo`, si estamos en uno.
    fn registrar_captura(&mut self, nombre: &str) {
        let Some(profundidad) = self.profundidad_de(nombre) else {
            return;
        };
        if let Some(captura) = self.capturas.last_mut() {
            if profundidad < captura.profundidad_base {
                captura.nombres.insert(nombre.to_string());
            }
        }
    }

    fn en_hilo_externo(&self, nombre: &str) -> bool {
        let Some(profundidad) = self.profundidad_de(nombre) else {
            return false;
        };
        self.capturas
            .last()
            .is_some_and(|captura| profundidad < captura.profundidad_base)
    }

    /// Sale del ámbito actual liberando los préstamos guardados en él.
    fn salir_ambito(&mut self) {
        let Some(ambito) = self.ambitos.pop() else {
            return;
        };
        for variable in ambito.values() {
            if let Some(prestamo) = &variable.es_prestamo {
                if prestamo.origen_es_parametro {
                    continue;
                }
                if let Some(propietario) = self.variable_mut(&prestamo.origen.clone()) {
                    if prestamo.mutable {
                        propietario.prestamo_mutable = false;
                    } else {
                        propietario.prestamos_lectura =
                            propietario.prestamos_lectura.saturating_sub(1);
                    }
                }
            }
        }
    }

    fn bloque(&mut self, instrucciones: &[Instruccion]) {
        self.ambitos.push(HashMap::new());
        for instruccion in instrucciones {
            self.instruccion(instruccion);
        }
        self.salir_ambito();
    }

    /// Uso de lectura de un nombre.
    fn leer(&mut self, nombre: &str, posicion: Posicion) {
        self.registrar_captura(nombre);
        let Some(variable) = self.variable(nombre).cloned() else {
            return; // El análisis semántico ya reportó el nombre.
        };
        if variable.movida {
            self.error(
                format!("«{nombre}» se usa después de mover su valor"),
                posicion,
            );
            return;
        }
        if let Some(prestamo) = &variable.es_prestamo {
            if self.en_hilo_externo(nombre) {
                self.error(
                    format!("el préstamo «{nombre}» no puede capturarse en un «hilo»"),
                    posicion,
                );
            }
            if prestamo.profundidad_intentar != self.profundidad_intentar
                && !prestamo.origen_es_parametro
            {
                self.error(
                    format!("el préstamo «{nombre}» no puede cruzar la frontera de un «intentar»"),
                    posicion,
                );
            }
        } else if variable.prestamo_mutable {
            self.error(
                format!("«{nombre}» no puede usarse mientras vive su préstamo mutable"),
                posicion,
            );
        }
    }

    /// Uso que transfiere la propiedad si el tipo es de movimiento.
    fn mover(&mut self, nombre: &str, posicion: Posicion) {
        self.registrar_captura(nombre);
        let externo = self.en_hilo_externo(nombre);
        let Some(variable) = self.variable(nombre).cloned() else {
            return;
        };
        if variable.movida {
            self.error(
                format!("«{nombre}» se usa después de mover su valor"),
                posicion,
            );
            return;
        }
        if variable.es_prestamo.is_some() {
            // Mover una variable préstamo lo transfiere; lo gestiona
            // quien define o asigna. Aquí solo se valida la captura.
            if externo {
                self.error(
                    format!("el préstamo «{nombre}» no puede capturarse en un «hilo»"),
                    posicion,
                );
            }
            return;
        }
        if variable.prestamo_mutable || variable.prestamos_lectura > 0 {
            self.error(
                format!("«{nombre}» no puede moverse mientras vive un préstamo suyo"),
                posicion,
            );
            return;
        }
        if externo && !variable.mutable && !variable.tipo.es_copia() {
            self.error(
                format!(
                    "«{nombre}» es inmutable y en un «hilo» solo puede compartirse por lectura, no moverse"
                ),
                posicion,
            );
            return;
        }
        if !variable.tipo.es_copia() {
            if let Some(variable) = self.variable_mut(nombre) {
                variable.movida = true;
            }
        }
    }

    /// Mutación de un nombre (asignación o asignación por índice).
    fn mutar(&mut self, nombre: &str, posicion: Posicion) {
        self.registrar_captura(nombre);
        let Some(variable) = self.variable(nombre).cloned() else {
            return;
        };
        if variable.movida {
            // Reasignar una mutable movida la revive; el análisis
            // semántico ya exige que sea mutable.
            if let Some(variable) = self.variable_mut(nombre) {
                variable.movida = false;
            }
            return;
        }
        if let Some(prestamo) = &variable.es_prestamo {
            if !prestamo.mutable {
                self.error(
                    format!("no se puede asignar a través del préstamo de lectura «{nombre}»"),
                    posicion,
                );
            }
            return;
        }
        if variable.prestamo_mutable || variable.prestamos_lectura > 0 {
            self.error(
                format!("«{nombre}» no puede mutarse mientras vive un préstamo suyo"),
                posicion,
            );
        }
    }

    /// Comprueba que se puede crear un préstamo de `nombre` y, si
    /// `registrar` es cierto, lo deja contado en el propietario.
    fn crear_prestamo(
        &mut self,
        nombre: &str,
        mutable: bool,
        registrar: bool,
        posicion: Posicion,
    ) -> bool {
        self.registrar_captura(nombre);
        let Some(variable) = self.variable(nombre).cloned() else {
            return false;
        };
        if variable.movida {
            self.error(
                format!("«{nombre}» se presta después de mover su valor"),
                posicion,
            );
            return false;
        }
        if variable.es_prestamo.is_some() {
            self.error(
                format!("«{nombre}» ya es un préstamo y no puede prestarse"),
                posicion,
            );
            return false;
        }
        if mutable && !variable.mutable {
            self.error(
                format!(
                    "solo puede prestarse mutablemente una variable «definir mutable» y «{nombre}» no lo es"
                ),
                posicion,
            );
            return false;
        }
        if variable.prestamo_mutable {
            self.error(
                format!("«{nombre}» ya tiene un préstamo mutable exclusivo vivo"),
                posicion,
            );
            return false;
        }
        if mutable && variable.prestamos_lectura > 0 {
            self.error(
                format!(
                    "«{nombre}» tiene préstamos de lectura vivos y no puede prestarse mutablemente"
                ),
                posicion,
            );
            return false;
        }
        if registrar {
            if let Some(propietario) = self.variable_mut(nombre) {
                if mutable {
                    propietario.prestamo_mutable = true;
                } else {
                    propietario.prestamos_lectura += 1;
                }
            }
        }
        true
    }

    #[allow(clippy::too_many_lines)]
    fn instruccion(&mut self, instruccion: &Instruccion) {
        let posicion = instruccion.posicion;
        match &instruccion.clase {
            ClaseInstruccion::Definicion {
                nombre,
                mutable,
                anotacion,
                valor,
            } => {
                let tipo = self.definir_valor(valor, posicion);
                let tipo = match (anotacion, &tipo) {
                    (Some(anotacion), TipoValor::Desconocido) => {
                        TipoValor::desde_anotacion(*anotacion)
                    }
                    _ => tipo,
                };
                // Si el valor es un préstamo recién creado, la variable
                // queda registrada como su guardiana.
                let es_prestamo = match &valor.clase {
                    ClaseExpresion::Prestar {
                        nombre: origen,
                        mutable: prestamo_mutable,
                    } => Some(InfoPrestamo {
                        mutable: *prestamo_mutable,
                        origen: origen.clone(),
                        origen_es_parametro: false,
                        profundidad_intentar: self.profundidad_intentar,
                    }),
                    ClaseExpresion::Nombre(origen) => {
                        // Transferencia de un préstamo guardado.
                        let info = self.variable(origen).and_then(|v| v.es_prestamo.clone());
                        if info.is_some() {
                            if let Some(anterior) = self.variable_mut(origen) {
                                anterior.es_prestamo = None;
                                anterior.movida = true;
                            }
                        }
                        info
                    }
                    _ => None,
                };
                let mut variable = Variable::nueva(tipo, *mutable);
                variable.es_prestamo = es_prestamo;
                self.declarar(nombre, variable);
            }
            ClaseInstruccion::Asignacion { destino, valor } => {
                // Asignar un préstamo a una variable existente la convierte
                // en guardiana del préstamo.
                if let (
                    Destino::Nombre(nombre),
                    ClaseExpresion::Prestar {
                        nombre: origen,
                        mutable: prestamo_mutable,
                    },
                ) = (destino, &valor.clase)
                {
                    let origen = origen.clone();
                    let prestamo_mutable = *prestamo_mutable;
                    if self.crear_prestamo(&origen, prestamo_mutable, true, posicion) {
                        let tipo_base = self
                            .variable(&origen)
                            .map_or(TipoValor::Desconocido, |v| v.tipo.clone());
                        let profundidad = self.profundidad_intentar;
                        if let Some(variable) = self.variable_mut(nombre) {
                            variable.tipo = TipoValor::Prestamo {
                                mutable: prestamo_mutable,
                                base: Box::new(tipo_base),
                            };
                            variable.es_prestamo = Some(InfoPrestamo {
                                mutable: prestamo_mutable,
                                origen,
                                origen_es_parametro: false,
                                profundidad_intentar: profundidad,
                            });
                            variable.movida = false;
                        }
                    }
                    return;
                }
                self.valor_en_movimiento(valor);
                match destino {
                    Destino::Nombre(nombre) => self.mutar(nombre, posicion),
                    Destino::Indice { base, indice } => {
                        if let ClaseExpresion::Nombre(nombre) = &base.clase {
                            self.mutar(nombre, posicion);
                        } else {
                            self.expresion(base);
                        }
                        self.expresion(indice);
                    }
                }
            }
            ClaseInstruccion::Mostrar(valor) => self.expresion(valor),
            ClaseInstruccion::Devolver(valor) => {
                if let Some(valor) = valor {
                    self.devolver(valor, posicion);
                }
            }
            ClaseInstruccion::Condicional { ramas, si_no } => {
                for (condicion, cuerpo) in ramas {
                    self.expresion(condicion);
                    self.bloque(cuerpo);
                }
                if let Some(cuerpo) = si_no {
                    self.bloque(cuerpo);
                }
            }
            ClaseInstruccion::Mientras { condicion, cuerpo } => {
                self.expresion(condicion);
                self.bloque(cuerpo);
            }
            ClaseInstruccion::PorCada {
                variable,
                coleccion,
                cuerpo,
            } => {
                let tipo_coleccion = self.tipo_de(coleccion);
                self.expresion(coleccion);
                // La colección queda prestada en lectura durante el bucle:
                // no puede mutarse ni moverse dentro (§8.3).
                let nombre_coleccion = match &coleccion.clase {
                    ClaseExpresion::Nombre(nombre) => Some(nombre.clone()),
                    _ => None,
                };
                if let Some(nombre) = &nombre_coleccion {
                    if let Some(propietario) = self.variable_mut(nombre) {
                        if propietario.es_prestamo.is_none() {
                            propietario.prestamos_lectura += 1;
                        }
                    }
                }
                let tipo_elemento = match tipo_coleccion {
                    TipoValor::Lista(elemento) => elemento.map_or(TipoValor::Desconocido, |e| *e),
                    _ => TipoValor::Desconocido,
                };
                self.ambitos.push(HashMap::new());
                self.declarar(variable, Variable::nueva(tipo_elemento, false));
                for instruccion in cuerpo {
                    self.instruccion(instruccion);
                }
                self.salir_ambito();
                if let Some(nombre) = &nombre_coleccion {
                    if let Some(propietario) = self.variable_mut(nombre) {
                        propietario.prestamos_lectura =
                            propietario.prestamos_lectura.saturating_sub(1);
                    }
                }
            }
            ClaseInstruccion::Salir | ClaseInstruccion::Continuar => {}
            ClaseInstruccion::Intentar {
                cuerpo,
                nombre_error,
                al_fallar,
            } => {
                self.profundidad_intentar += 1;
                self.bloque(cuerpo);
                self.ambitos.push(HashMap::new());
                self.declarar(nombre_error, Variable::nueva(TipoValor::Error, false));
                for instruccion in al_fallar {
                    self.instruccion(instruccion);
                }
                self.salir_ambito();
                self.profundidad_intentar -= 1;
            }
            ClaseInstruccion::EnParalelo { hilos } => self.en_paralelo(hilos, posicion),
            ClaseInstruccion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos);
            }
        }
    }

    fn en_paralelo(&mut self, hilos: &[Vec<Instruccion>], posicion: Posicion) {
        let mut capturas_por_hilo: Vec<HashSet<String>> = Vec::new();
        for hilo in hilos {
            self.capturas.push(Captura {
                profundidad_base: self.ambitos.len(),
                nombres: HashSet::new(),
            });
            self.bloque(hilo);
            if let Some(captura) = self.capturas.pop() {
                capturas_por_hilo.push(captura.nombres);
            }
        }
        // Una variable mutable del ámbito envolvente solo puede moverse
        // a un único hilo; tras el `en paralelo` ya no es usable (§10).
        let mut nombres: HashSet<&String> = HashSet::new();
        for captura in &capturas_por_hilo {
            nombres.extend(captura.iter());
        }
        for nombre in nombres {
            let hilos_que_lo_usan = capturas_por_hilo
                .iter()
                .filter(|captura| captura.contains(nombre))
                .count();
            let Some(variable) = self.variable(nombre).cloned() else {
                continue;
            };
            if variable.mutable {
                if hilos_que_lo_usan > 1 {
                    self.error(
                        format!(
                            "la variable mutable «{nombre}» se comparte entre {hilos_que_lo_usan} hilos: sería un data race"
                        ),
                        posicion,
                    );
                }
                if let Some(variable) = self.variable_mut(nombre) {
                    variable.movida = true;
                }
            }
        }
    }

    fn devolver(&mut self, valor: &Expresion, posicion: Posicion) {
        match &valor.clase {
            ClaseExpresion::Prestar { nombre, .. } => {
                self.error(
                    format!(
                        "el préstamo de «{nombre}» escaparía de la tarea: solo puede devolverse un préstamo derivado de un parámetro prestado"
                    ),
                    posicion,
                );
            }
            ClaseExpresion::Nombre(nombre) => {
                let es_prestamo_de_parametro = self
                    .variable(nombre)
                    .and_then(|v| v.es_prestamo.as_ref())
                    .is_some_and(|p| p.origen_es_parametro);
                let es_prestamo_local = self
                    .variable(nombre)
                    .is_some_and(|v| v.es_prestamo.is_some())
                    && !es_prestamo_de_parametro;
                if es_prestamo_local {
                    self.error(
                        format!("el préstamo «{nombre}» escaparía de su ámbito al devolverlo"),
                        posicion,
                    );
                } else if es_prestamo_de_parametro {
                    self.leer(nombre, posicion);
                } else {
                    self.mover(nombre, posicion);
                }
            }
            _ => self.expresion(valor),
        }
    }

    /// Valor inicial de una definición: un nombre se mueve, un préstamo
    /// se registra y el resto se lee. Devuelve el tipo inferido.
    fn definir_valor(&mut self, valor: &Expresion, posicion: Posicion) -> TipoValor {
        match &valor.clase {
            ClaseExpresion::Prestar { nombre, mutable } => {
                let tipo_base = self
                    .variable(nombre)
                    .map_or(TipoValor::Desconocido, |v| v.tipo.clone());
                self.crear_prestamo(nombre, *mutable, true, posicion);
                TipoValor::Prestamo {
                    mutable: *mutable,
                    base: Box::new(tipo_base),
                }
            }
            ClaseExpresion::Nombre(nombre) => {
                let tipo = self.tipo_de(valor);
                if self
                    .variable(nombre)
                    .is_some_and(|v| v.es_prestamo.is_some())
                {
                    self.leer(nombre, posicion);
                } else {
                    self.mover(nombre, posicion);
                }
                tipo
            }
            _ => {
                let tipo = self.tipo_de(valor);
                self.expresion(valor);
                tipo
            }
        }
    }

    /// Valor en contexto de movimiento (asignación, argumento por valor,
    /// elemento de colección): un nombre se mueve; el resto se lee.
    fn valor_en_movimiento(&mut self, valor: &Expresion) {
        match &valor.clase {
            ClaseExpresion::Nombre(nombre) => {
                if self
                    .variable(nombre)
                    .is_some_and(|v| v.es_prestamo.is_some())
                {
                    self.leer(nombre, valor.posicion);
                } else {
                    self.mover(nombre, valor.posicion);
                }
            }
            ClaseExpresion::Prestar { nombre, mutable } => {
                // Préstamo temporal fuera de definición o llamada.
                self.crear_prestamo(nombre, *mutable, false, valor.posicion);
            }
            _ => self.expresion(valor),
        }
    }

    /// Recorre una expresión en contexto de lectura.
    fn expresion(&mut self, expresion: &Expresion) {
        match &expresion.clase {
            ClaseExpresion::Nombre(nombre) => self.leer(nombre, expresion.posicion),
            ClaseExpresion::Lista(elementos) => {
                for elemento in elementos {
                    self.valor_en_movimiento(elemento);
                }
            }
            ClaseExpresion::Mapa(pares) => {
                for (_, valor) in pares {
                    self.valor_en_movimiento(valor);
                }
            }
            ClaseExpresion::Binaria {
                izquierdo, derecho, ..
            } => {
                self.expresion(izquierdo);
                self.expresion(derecho);
            }
            ClaseExpresion::Unaria { operando, .. } => self.expresion(operando),
            ClaseExpresion::Indice { base, indice } => {
                self.expresion(base);
                self.expresion(indice);
            }
            ClaseExpresion::Campo { base, .. } => self.expresion(base),
            ClaseExpresion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos);
            }
            ClaseExpresion::Pedir(mensaje) => self.expresion(mensaje),
            ClaseExpresion::Prestar { nombre, mutable } => {
                self.crear_prestamo(nombre, *mutable, false, expresion.posicion);
            }
            ClaseExpresion::Clonar(interior) => self.expresion(interior),
            ClaseExpresion::Entero(_)
            | ClaseExpresion::Decimal(_)
            | ClaseExpresion::Texto(_)
            | ClaseExpresion::Booleano(_)
            | ClaseExpresion::Nulo => {}
        }
    }

    fn llamada(&mut self, nombre: &str, argumentos: &[Expresion]) {
        // Canales: el manejador se lee (es copia) y el valor enviado
        // se mueve al canal; un préstamo enviado lo rechaza también
        // el análisis semántico, y aquí no se mueve su origen.
        if nombre == "enviar" {
            for (indice, argumento) in argumentos.iter().enumerate() {
                if indice == 1 {
                    self.valor_en_movimiento(argumento);
                } else {
                    self.expresion(argumento);
                }
            }
            return;
        }
        // Incorporadas: préstamo de lectura implícito, nunca mueven (§8.4).
        if matches!(
            nombre,
            "longitud"
                | "rango"
                | "tiempo_actual"
                | "leer_archivo"
                | "escribir_archivo"
                | "http_obtener"
                | "esperar"
                | "agregar"
                | "contiene"
                | "crear_canal"
                | "recibir"
                | "cerrar_canal"
                | "resumen_sha256"
                | "autenticar_hmac"
                | "verificar_hmac"
                | "cifrar"
                | "descifrar"
                | "generar_clave"
                | "aleatorio_seguro"
        ) {
            for argumento in argumentos {
                self.expresion(argumento);
            }
            return;
        }
        let firma = self.tareas.get(nombre).cloned();
        // Préstamos temporales de esta llamada, para detectar conflictos
        // entre argumentos (p. ej. prestar mutable x y prestar x).
        let mut prestamos_temporales: Vec<(String, bool)> = Vec::new();
        for (indice, argumento) in argumentos.iter().enumerate() {
            let prestamo_param = firma
                .as_ref()
                .and_then(|f| f.parametros.get(indice))
                .map(|(_, prestamo)| *prestamo);
            match prestamo_param {
                Some(ClasePrestamo::Lectura | ClasePrestamo::Mutable) => {
                    if let ClaseExpresion::Prestar {
                        nombre: origen,
                        mutable,
                    } = &argumento.clase
                    {
                        let conflicto = prestamos_temporales
                            .iter()
                            .any(|(otro, otro_mut)| otro == origen && (*mutable || *otro_mut));
                        if conflicto {
                            self.error(
                                format!(
                                    "«{origen}» se presta dos veces en la misma llamada con un préstamo mutable de por medio"
                                ),
                                argumento.posicion,
                            );
                        }
                        self.crear_prestamo(origen, *mutable, false, argumento.posicion);
                        prestamos_temporales.push((origen.clone(), *mutable));
                    } else {
                        self.expresion(argumento);
                    }
                }
                _ => self.valor_en_movimiento(argumento),
            }
        }
    }

    /// Inferencia ligera de tipos para las categorías copia/movimiento.
    /// El análisis semántico ya validó los tipos; aquí solo importa la
    /// categoría y el tipo de elemento de las colecciones.
    fn tipo_de(&self, expresion: &Expresion) -> TipoValor {
        match &expresion.clase {
            ClaseExpresion::Entero(_) => TipoValor::Simple(Tipo::Entero),
            ClaseExpresion::Decimal(_) => TipoValor::Simple(Tipo::Decimal),
            ClaseExpresion::Texto(_) | ClaseExpresion::Campo { .. } | ClaseExpresion::Pedir(_) => {
                TipoValor::Simple(Tipo::Texto)
            }
            ClaseExpresion::Booleano(_) => TipoValor::Simple(Tipo::Booleano),
            ClaseExpresion::Nulo => TipoValor::Simple(Tipo::Nulo),
            ClaseExpresion::Nombre(nombre) => self
                .variable(nombre)
                .map_or(TipoValor::Desconocido, |v| v.tipo.clone()),
            ClaseExpresion::Lista(elementos) => {
                TipoValor::Lista(elementos.first().map(|e| Box::new(self.tipo_de(e))))
            }
            ClaseExpresion::Mapa(pares) => {
                let clave = pares.first().map(|(clave, _)| match clave {
                    crate::ast::ClaveMapa::Texto(_) => Tipo::Texto,
                    crate::ast::ClaveMapa::Entero(_) => Tipo::Entero,
                });
                TipoValor::Mapa(clave, pares.first().map(|(_, v)| Box::new(self.tipo_de(v))))
            }
            ClaseExpresion::Binaria {
                operador,
                izquierdo,
                derecho,
            } => match operador {
                OperadorBinario::Y
                | OperadorBinario::O
                | OperadorBinario::Es
                | OperadorBinario::NoEs
                | OperadorBinario::MayorQue
                | OperadorBinario::MenorQue
                | OperadorBinario::MayorOIgualQue
                | OperadorBinario::MenorOIgualQue => TipoValor::Simple(Tipo::Booleano),
                OperadorBinario::Suma if self.tipo_de(izquierdo).simple() == Some(Tipo::Texto) => {
                    TipoValor::Simple(Tipo::Texto)
                }
                _ => {
                    if self.tipo_de(izquierdo).simple() == Some(Tipo::Decimal)
                        || self.tipo_de(derecho).simple() == Some(Tipo::Decimal)
                    {
                        TipoValor::Simple(Tipo::Decimal)
                    } else {
                        TipoValor::Simple(Tipo::Entero)
                    }
                }
            },
            ClaseExpresion::Unaria { operador, operando } => match operador {
                crate::ast::OperadorUnario::No => TipoValor::Simple(Tipo::Booleano),
                crate::ast::OperadorUnario::Negacion => self.tipo_de(operando),
            },
            ClaseExpresion::Indice { base, .. } => match self.tipo_de(base) {
                TipoValor::Lista(elemento) | TipoValor::Mapa(_, elemento) => {
                    elemento.map_or(TipoValor::Desconocido, |e| *e)
                }
                TipoValor::Prestamo { base, .. } => match *base {
                    TipoValor::Lista(elemento) | TipoValor::Mapa(_, elemento) => {
                        elemento.map_or(TipoValor::Desconocido, |e| *e)
                    }
                    _ => TipoValor::Desconocido,
                },
                _ => TipoValor::Desconocido,
            },
            ClaseExpresion::Llamada { nombre, .. } => match nombre.as_str() {
                "longitud" | "tiempo_actual" => TipoValor::Simple(Tipo::Entero),
                "leer_archivo" | "http_obtener" | "resumen_sha256" | "autenticar_hmac"
                | "cifrar" | "descifrar" | "generar_clave" | "aleatorio_seguro" => {
                    TipoValor::Simple(Tipo::Texto)
                }
                "escribir_archivo" | "esperar" | "enviar" | "cerrar_canal" => {
                    TipoValor::Simple(Tipo::Nulo)
                }
                "crear_canal" => TipoValor::Simple(Tipo::Canal),
                "recibir" => TipoValor::Desconocido,
                "contiene" | "verificar_hmac" => TipoValor::Simple(Tipo::Booleano),
                "agregar" => TipoValor::Lista(None),
                "rango" => TipoValor::Lista(Some(Box::new(TipoValor::Simple(Tipo::Entero)))),
                _ => self
                    .tareas
                    .get(nombre)
                    .and_then(|f| f.retorno)
                    .map_or(TipoValor::Simple(Tipo::Nulo), TipoValor::desde_anotacion),
            },
            ClaseExpresion::Prestar { nombre, mutable } => TipoValor::Prestamo {
                mutable: *mutable,
                base: Box::new(
                    self.variable(nombre)
                        .map_or(TipoValor::Desconocido, |v| v.tipo.clone()),
                ),
            },
            ClaseExpresion::Clonar(interior) => match self.tipo_de(interior) {
                TipoValor::Prestamo { base, .. } => *base,
                otro => otro,
            },
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::analizar_propiedad;
    use crate::ast::CategoriaError;
    use crate::parser::analizar_sintaxis;
    use crate::semantic::analizar_semantica;

    fn analizar(fuente: &str) -> Result<(), Vec<crate::ast::Diagnostico>> {
        let programa = analizar_sintaxis(fuente)?;
        analizar_semantica(&programa)?;
        analizar_propiedad(&programa)
    }

    #[test]
    fn uso_despues_de_mover_es_propiedad() {
        let fuente = "tarea consumir(texto: Texto)\n    mostrar texto\n\ndefinir mensaje = \"Hola\"\nconsumir(mensaje)\nmostrar mensaje\n";
        let error = analizar(fuente).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Propiedad);
    }

    #[test]
    fn prestamo_mutable_duplicado_es_propiedad() {
        let fuente = "definir mutable saludo = \"Hola\"\ndefinir uno = prestar mutable saludo\ndefinir dos = prestar mutable saludo\nmostrar uno\nmostrar dos\n";
        let error = analizar(fuente).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Propiedad);
    }

    #[test]
    fn prestamo_que_escapa_es_propiedad() {
        let fuente =
            "tarea crear() -> Texto\n    definir local = \"Hola\"\n    devolver prestar local\n";
        let error = analizar(fuente).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Propiedad);
    }

    #[test]
    fn mutable_compartido_en_paralelo_es_propiedad() {
        let fuente = "definir mutable contador = 0\nen paralelo\n    hilo\n        contador = contador + 1\n    hilo\n        contador = contador + 1\n";
        let error = analizar(fuente).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Propiedad);
    }

    #[test]
    fn clonar_y_prestar_lectura_son_validos() {
        let fuente = "definir saludo = \"Hola\"\ndefinir copia = clonar saludo\ndefinir vista = prestar saludo\nmostrar vista\nmostrar saludo\nmostrar copia\n";
        analizar(fuente).expect("válido");
    }

    #[test]
    fn propietario_no_se_usa_con_prestamo_mutable_vivo() {
        let fuente = "definir mutable saludo = \"Hola\"\ndefinir uno = prestar mutable saludo\nmostrar saludo\nmostrar uno\n";
        let error = analizar(fuente).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Propiedad);
    }
}
