//! Análisis semántico y de tipos de Zor (Etapa 2).
//!
//! Implementa la especificación §5.2, §6, §7 y §13: ámbitos por bloque
//! con ocultación interior y redeclaración prohibida en el mismo ámbito,
//! inmutabilidad por defecto, anotaciones como contrato con comprobación
//! estática cuando el tipo es demostrable, listas y mapas homogéneos,
//! firmas de tareas y de las funciones incorporadas, y el valor de error
//! de `si falla` con sus campos de solo lectura.
//!
//! Lo que no puede demostrarse estáticamente (índices fuera de rango,
//! desbordamiento, anotaciones sobre valores de tipo desconocido) queda
//! como error tipado de ejecución, como manda la especificación §6.2;
//! eso es trabajo del runtime (Etapa 3), no de este comprobador.

use std::collections::HashMap;

use crate::ast::{
    CategoriaError, ClaseExpresion, ClaseInstruccion, ClasePrestamo, ClaveMapa, Destino,
    Diagnostico, Elemento, Expresion, Instruccion, OperadorBinario, OperadorUnario, Posicion,
    Programa, Tipo,
};

/// Tipo inferido de un valor durante el análisis.
///
/// A diferencia de [`Tipo`] (lo que se puede anotar), conserva el tipo de
/// elemento de listas y mapas, los préstamos y el valor de error.
#[derive(Debug, Clone, PartialEq)]
pub enum TipoValor {
    /// Tipo simple anotable.
    Simple(Tipo),
    /// Lista con tipo de elemento conocido, si se conoce.
    Lista(Option<Box<TipoValor>>),
    /// Mapa con tipo de clave y de valor conocidos, si se conocen.
    Mapa(Option<Tipo>, Option<Box<TipoValor>>),
    /// Préstamo de lectura o mutable sobre un valor base.
    Prestamo {
        /// Si es préstamo mutable exclusivo.
        mutable: bool,
        /// Tipo del valor prestado.
        base: Box<TipoValor>,
    },
    /// Valor de error de un bloque `si falla` (§9.1).
    Error,
    /// Tipo que el análisis estático no puede demostrar.
    Desconocido,
}

impl TipoValor {
    /// Tipo valor correspondiente a una anotación.
    #[must_use]
    pub fn desde_anotacion(tipo: Tipo) -> Self {
        match tipo {
            Tipo::Lista => Self::Lista(None),
            Tipo::Mapa => Self::Mapa(None, None),
            otro => Self::Simple(otro),
        }
    }

    /// Nombre legible para diagnósticos.
    #[must_use]
    pub fn nombre(&self) -> String {
        match self {
            Self::Simple(tipo) => tipo.nombre().to_string(),
            Self::Lista(_) => "Lista".to_string(),
            Self::Mapa(_, _) => "Mapa".to_string(),
            Self::Prestamo { mutable, base } => {
                if *mutable {
                    format!("prestar mutable {}", base.nombre())
                } else {
                    format!("prestar {}", base.nombre())
                }
            }
            Self::Error => "error".to_string(),
            Self::Desconocido => "desconocido".to_string(),
        }
    }

    /// Si el valor se copia al asignar/pasar/devolver (§6.1). Los
    /// préstamos y lo desconocido se tratan como movimiento a efectos
    /// del comprobador de propiedad.
    #[must_use]
    pub fn es_copia(&self) -> bool {
        matches!(self, Self::Simple(tipo) if tipo.es_copia())
    }

    /// Tipo simple subyacente, atravesando préstamos.
    #[must_use]
    pub fn simple(&self) -> Option<Tipo> {
        match self {
            Self::Simple(tipo) => Some(*tipo),
            Self::Lista(_) => Some(Tipo::Lista),
            Self::Mapa(_, _) => Some(Tipo::Mapa),
            Self::Prestamo { base, .. } => base.simple(),
            Self::Error | Self::Desconocido => None,
        }
    }

    /// Si un valor de este tipo puede asignarse a una anotación dada.
    /// Lo desconocido no se rechaza: se comprobará en ejecución (§6.2).
    #[must_use]
    pub fn compatible_con_anotacion(&self, anotacion: Tipo) -> bool {
        match self {
            Self::Desconocido => true,
            Self::Prestamo { base, .. } => base.compatible_con_anotacion(anotacion),
            _ => self.simple() == Some(anotacion),
        }
    }

    fn es_numerico(&self) -> bool {
        matches!(self.simple(), Some(Tipo::Entero | Tipo::Decimal))
    }
}

/// Firma de una tarea declarada.
#[derive(Clone)]
struct Firma {
    parametros: Vec<(Tipo, ClasePrestamo)>,
    retorno: Option<Tipo>,
}

/// Variable en un ámbito.
#[derive(Clone)]
struct Variable {
    tipo: TipoValor,
    mutable: bool,
    anotacion: Option<Tipo>,
}

/// Analiza nombres, ámbitos y tipos de un programa ya parseado.
///
/// # Errores
///
/// Devuelve todos los diagnósticos de categoría `semantica` o `tipos`
/// encontrados, con línea y columna.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_semantica(programa: &Programa) -> Result<(), Vec<Diagnostico>> {
    let mut comprobador = Comprobador {
        tareas: HashMap::new(),
        ambitos: vec![HashMap::new()],
        errores: Vec::new(),
        retorno_actual: ContextoRetorno::Principal,
    };
    comprobador.programa(programa);
    if comprobador.errores.is_empty() {
        Ok(())
    } else {
        Err(comprobador.errores)
    }
}

/// Si el análisis está en el programa principal o dentro de una tarea,
/// y con qué tipo de retorno declarado.
#[derive(Clone, Copy)]
enum ContextoRetorno {
    Principal,
    Tarea(Option<Tipo>),
}

struct Comprobador {
    tareas: HashMap<String, Firma>,
    ambitos: Vec<HashMap<String, Variable>>,
    errores: Vec<Diagnostico>,
    /// Retorno declarado de la tarea en curso, si estamos en una.
    retorno_actual: ContextoRetorno,
}

impl Comprobador {
    fn error(&mut self, categoria: CategoriaError, mensaje: String, posicion: Posicion) {
        self.errores
            .push(Diagnostico::nuevo(categoria, mensaje, posicion));
    }

    fn programa(&mut self, programa: &Programa) {
        // Las tareas son visibles en todo el archivo (§7).
        for elemento in &programa.elementos {
            if let Elemento::Tarea(tarea) = elemento {
                let firma = Firma {
                    parametros: tarea
                        .parametros
                        .iter()
                        .map(|p| (p.tipo, p.prestamo))
                        .collect(),
                    retorno: tarea.retorno,
                };
                if self.tareas.insert(tarea.nombre.clone(), firma).is_some() {
                    self.error(
                        CategoriaError::Semantica,
                        format!("la tarea «{}» ya está definida", tarea.nombre),
                        tarea.posicion,
                    );
                }
            }
        }
        for elemento in &programa.elementos {
            match elemento {
                Elemento::Instruccion(instruccion) => self.instruccion(instruccion),
                Elemento::Usar { paquete, posicion } => {
                    self.error(
                        CategoriaError::Semantica,
                        format!(
                            "«usar {paquete}» no está resuelto: la importación de paquetes se resuelve contra el manifiesto y zor.lock del proyecto al ejecutar o compilar con zorc"
                        ),
                        *posicion,
                    );
                }
                Elemento::Tarea(tarea) => {
                    self.ambitos.push(HashMap::new());
                    for parametro in &tarea.parametros {
                        let base = TipoValor::desde_anotacion(parametro.tipo);
                        let tipo = match parametro.prestamo {
                            ClasePrestamo::Ninguno => base,
                            ClasePrestamo::Lectura => TipoValor::Prestamo {
                                mutable: false,
                                base: Box::new(base),
                            },
                            ClasePrestamo::Mutable => TipoValor::Prestamo {
                                mutable: true,
                                base: Box::new(base),
                            },
                        };
                        self.declarar(
                            &parametro.nombre,
                            Variable {
                                tipo,
                                mutable: false,
                                anotacion: Some(parametro.tipo),
                            },
                            parametro.posicion,
                        );
                    }
                    let anterior = std::mem::replace(
                        &mut self.retorno_actual,
                        ContextoRetorno::Tarea(tarea.retorno),
                    );
                    for instruccion in &tarea.cuerpo {
                        self.instruccion(instruccion);
                    }
                    self.retorno_actual = anterior;
                    self.ambitos.pop();
                }
            }
        }
    }

    fn declarar(&mut self, nombre: &str, variable: Variable, posicion: Posicion) {
        // Sin ámbito (no debería ocurrir: siempre hay raíz) se
        // registra el diagnóstico en vez de abortar (Etapa 7).
        let Some(ambito) = self.ambitos.last_mut() else {
            self.error(
                CategoriaError::Semantica,
                "error interno: declaración fuera de todo ámbito".to_string(),
                posicion,
            );
            return;
        };
        if ambito.insert(nombre.to_string(), variable).is_some() {
            self.error(
                CategoriaError::Semantica,
                format!("«{nombre}» ya está declarado en este ámbito"),
                posicion,
            );
        }
    }

    fn buscar(&self, nombre: &str) -> Option<&Variable> {
        self.ambitos
            .iter()
            .rev()
            .find_map(|ambito| ambito.get(nombre))
    }

    fn bloque(&mut self, instrucciones: &[Instruccion]) {
        self.ambitos.push(HashMap::new());
        for instruccion in instrucciones {
            self.instruccion(instruccion);
        }
        self.ambitos.pop();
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
                let esperado = anotacion.map(TipoValor::desde_anotacion);
                let tipo = self.expresion(valor, esperado.as_ref());
                if matches!(tipo, TipoValor::Error) {
                    self.error(
                        CategoriaError::Semantica,
                        "el valor de error no puede guardarse en una variable".to_string(),
                        posicion,
                    );
                }
                if let Some(anotacion) = anotacion {
                    if !tipo.compatible_con_anotacion(*anotacion) {
                        self.error(
                            CategoriaError::Tipos,
                            format!(
                                "«{nombre}» se anotó como {} pero el valor es {}",
                                anotacion.nombre(),
                                tipo.nombre()
                            ),
                            posicion,
                        );
                    }
                }
                let tipo_variable = match (anotacion, &tipo) {
                    (Some(anotacion), TipoValor::Desconocido) => {
                        TipoValor::desde_anotacion(*anotacion)
                    }
                    _ => tipo,
                };
                self.declarar(
                    nombre,
                    Variable {
                        tipo: tipo_variable,
                        mutable: *mutable,
                        anotacion: *anotacion,
                    },
                    posicion,
                );
            }
            ClaseInstruccion::Asignacion { destino, valor } => {
                self.asignacion(destino, valor, posicion);
            }
            ClaseInstruccion::Mostrar(valor) => {
                self.expresion(valor, None);
            }
            ClaseInstruccion::Devolver(valor) => self.devolver(valor.as_ref(), posicion),
            ClaseInstruccion::Condicional { ramas, si_no } => {
                for (condicion, cuerpo) in ramas {
                    self.condicion(condicion);
                    self.bloque(cuerpo);
                }
                if let Some(cuerpo) = si_no {
                    self.bloque(cuerpo);
                }
            }
            ClaseInstruccion::Mientras { condicion, cuerpo } => {
                self.condicion(condicion);
                self.bloque(cuerpo);
            }
            ClaseInstruccion::PorCada {
                variable,
                coleccion,
                cuerpo,
            } => {
                let tipo_coleccion = self.expresion(coleccion, None);
                let tipo_elemento = match &tipo_coleccion {
                    TipoValor::Lista(elemento) => elemento
                        .as_deref()
                        .cloned()
                        .unwrap_or(TipoValor::Desconocido),
                    TipoValor::Desconocido => TipoValor::Desconocido,
                    otro => {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«por cada» recorre una Lista y esto es {}", otro.nombre()),
                            coleccion.posicion,
                        );
                        TipoValor::Desconocido
                    }
                };
                self.ambitos.push(HashMap::new());
                self.declarar(
                    variable,
                    Variable {
                        tipo: tipo_elemento,
                        mutable: false,
                        anotacion: None,
                    },
                    posicion,
                );
                for instruccion in cuerpo {
                    self.instruccion(instruccion);
                }
                self.ambitos.pop();
            }
            ClaseInstruccion::Salir | ClaseInstruccion::Continuar => {}
            ClaseInstruccion::Intentar {
                cuerpo,
                nombre_error,
                al_fallar,
            } => {
                self.bloque(cuerpo);
                self.ambitos.push(HashMap::new());
                self.declarar(
                    nombre_error,
                    Variable {
                        tipo: TipoValor::Error,
                        mutable: false,
                        anotacion: None,
                    },
                    posicion,
                );
                for instruccion in al_fallar {
                    self.instruccion(instruccion);
                }
                self.ambitos.pop();
            }
            ClaseInstruccion::EnParalelo { hilos } => {
                for hilo in hilos {
                    self.bloque(hilo);
                }
            }
            ClaseInstruccion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos, posicion);
            }
        }
    }

    fn condicion(&mut self, condicion: &Expresion) {
        let tipo = self.expresion(condicion, None);
        if !matches!(
            tipo,
            TipoValor::Simple(Tipo::Booleano) | TipoValor::Desconocido
        ) {
            self.error(
                CategoriaError::Tipos,
                format!("la condición debe ser Booleano y esto es {}", tipo.nombre()),
                condicion.posicion,
            );
        }
    }

    fn devolver(&mut self, valor: Option<&Expresion>, posicion: Posicion) {
        let ContextoRetorno::Tarea(retorno) = self.retorno_actual else {
            return; // El parser ya rechaza `devolver` fuera de tarea.
        };
        match (retorno, valor) {
            (None, Some(valor)) => {
                self.expresion(valor, None);
                self.error(
                    CategoriaError::Tipos,
                    "esta tarea no declara tipo de retorno y devuelve un valor".to_string(),
                    posicion,
                );
            }
            (Some(esperado), Some(valor)) => {
                let esperado_valor = TipoValor::desde_anotacion(esperado);
                let tipo = self.expresion(valor, Some(&esperado_valor));
                if matches!(tipo, TipoValor::Error) {
                    self.error(
                        CategoriaError::Semantica,
                        "el valor de error no puede devolverse".to_string(),
                        posicion,
                    );
                } else if !tipo.compatible_con_anotacion(esperado) {
                    self.error(
                        CategoriaError::Tipos,
                        format!(
                            "la tarea devuelve {} pero el valor es {}",
                            esperado.nombre(),
                            tipo.nombre()
                        ),
                        posicion,
                    );
                }
            }
            (Some(esperado), None) => {
                if esperado != Tipo::Nulo {
                    self.error(
                        CategoriaError::Tipos,
                        format!(
                            "la tarea debe devolver {} y «devolver» no lleva valor",
                            esperado.nombre()
                        ),
                        posicion,
                    );
                }
            }
            (None, None) => {}
        }
    }

    fn asignacion(&mut self, destino: &Destino, valor: &Expresion, posicion: Posicion) {
        match destino {
            Destino::Nombre(nombre) => {
                let Some(variable) = self.buscar(nombre).cloned() else {
                    self.expresion(valor, None);
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» no está declarado"),
                        posicion,
                    );
                    return;
                };
                let es_prestamo_mutable =
                    matches!(variable.tipo, TipoValor::Prestamo { mutable: true, .. });
                if !variable.mutable && !es_prestamo_mutable {
                    self.error(
                        CategoriaError::Semantica,
                        format!(
                            "«{nombre}» es inmutable; decláralo con «definir mutable» para reasignarlo"
                        ),
                        posicion,
                    );
                }
                let esperado = variable
                    .anotacion
                    .map(TipoValor::desde_anotacion)
                    .or_else(|| match &variable.tipo {
                        TipoValor::Prestamo { base, .. } => Some((**base).clone()),
                        _ => None,
                    });
                let tipo = self.expresion(valor, esperado.as_ref());
                if let Some(anotacion) = variable.anotacion {
                    if !tipo.compatible_con_anotacion(anotacion) {
                        self.error(
                            CategoriaError::Tipos,
                            format!(
                                "«{nombre}» se anotó como {} pero el valor es {}",
                                anotacion.nombre(),
                                tipo.nombre()
                            ),
                            posicion,
                        );
                    }
                }
                if es_prestamo_mutable {
                    if let TipoValor::Prestamo { base, .. } = &variable.tipo {
                        if let Some(esperado_simple) = base.simple() {
                            if !tipo.compatible_con_anotacion(esperado_simple) {
                                self.error(
                                    CategoriaError::Tipos,
                                    format!(
                                        "a través del préstamo mutable solo puede asignarse {} y el valor es {}",
                                        esperado_simple.nombre(),
                                        tipo.nombre()
                                    ),
                                    posicion,
                                );
                            }
                        }
                    }
                }
                // Sin anotación, el tipo puede cambiar al reasignar (§6.2).
                if variable.anotacion.is_none() && !es_prestamo_mutable {
                    for ambito in self.ambitos.iter_mut().rev() {
                        if let Some(variable) = ambito.get_mut(nombre) {
                            variable.tipo = tipo;
                            break;
                        }
                    }
                }
            }
            Destino::Indice { base, indice } => {
                // La base debe ser un nombre mutable (o préstamo mutable).
                if let ClaseExpresion::Nombre(nombre) = &base.clase {
                    match self.buscar(nombre).cloned() {
                        None => self.error(
                            CategoriaError::Semantica,
                            format!("«{nombre}» no está declarado"),
                            base.posicion,
                        ),
                        Some(variable) => {
                            let prestamo_mutable =
                                matches!(variable.tipo, TipoValor::Prestamo { mutable: true, .. });
                            if !variable.mutable && !prestamo_mutable {
                                self.error(
                                    CategoriaError::Semantica,
                                    format!(
                                        "«{nombre}» es inmutable y no puede modificarse por índice"
                                    ),
                                    posicion,
                                );
                            }
                        }
                    }
                }
                let tipo_base = self.expresion(base, None);
                let tipo_indice = self.expresion(indice, None);
                let tipo_valor = self.expresion(valor, None);
                self.comprobar_indice(&tipo_base, &tipo_indice, Some(&tipo_valor), posicion);
            }
        }
    }

    /// Comprueba un acceso por índice y devuelve el tipo del elemento.
    fn comprobar_indice(
        &mut self,
        base: &TipoValor,
        indice: &TipoValor,
        valor_asignado: Option<&TipoValor>,
        posicion: Posicion,
    ) -> TipoValor {
        let base = match base {
            TipoValor::Prestamo { base, .. } => base.as_ref(),
            otro => otro,
        };
        match base {
            TipoValor::Lista(elemento) => {
                if !matches!(
                    indice,
                    TipoValor::Simple(Tipo::Entero) | TipoValor::Desconocido
                ) {
                    self.error(
                        CategoriaError::Tipos,
                        format!(
                            "el índice de una Lista debe ser Entero y esto es {}",
                            indice.nombre()
                        ),
                        posicion,
                    );
                }
                let elemento = elemento
                    .as_deref()
                    .cloned()
                    .unwrap_or(TipoValor::Desconocido);
                if let Some(valor) = valor_asignado {
                    self.comprobar_mismo_tipo(&elemento, valor, posicion);
                }
                elemento
            }
            TipoValor::Mapa(clave, valor_tipo) => {
                if let (Some(clave), Some(indice_simple)) = (clave, indice.simple()) {
                    if *clave != indice_simple {
                        self.error(
                            CategoriaError::Tipos,
                            format!(
                                "la clave del Mapa es {} y esto es {}",
                                clave.nombre(),
                                indice.nombre()
                            ),
                            posicion,
                        );
                    }
                }
                let valor_tipo = valor_tipo
                    .as_deref()
                    .cloned()
                    .unwrap_or(TipoValor::Desconocido);
                if let Some(valor) = valor_asignado {
                    self.comprobar_mismo_tipo(&valor_tipo, valor, posicion);
                }
                valor_tipo
            }
            TipoValor::Desconocido => TipoValor::Desconocido,
            otro => {
                self.error(
                    CategoriaError::Tipos,
                    format!("{} no se puede indexar", otro.nombre()),
                    posicion,
                );
                TipoValor::Desconocido
            }
        }
    }

    fn comprobar_mismo_tipo(
        &mut self,
        esperado: &TipoValor,
        recibido: &TipoValor,
        posicion: Posicion,
    ) {
        if matches!(esperado, TipoValor::Desconocido) || matches!(recibido, TipoValor::Desconocido)
        {
            return;
        }
        let compatible = match (esperado.simple(), recibido.simple()) {
            (Some(a), Some(b)) => a == b,
            _ => esperado == recibido,
        };
        if !compatible {
            self.error(
                CategoriaError::Tipos,
                format!(
                    "se esperaba {} y el valor es {}",
                    esperado.nombre(),
                    recibido.nombre()
                ),
                posicion,
            );
        }
    }

    #[allow(clippy::too_many_lines)]
    fn expresion(&mut self, expresion: &Expresion, esperado: Option<&TipoValor>) -> TipoValor {
        let posicion = expresion.posicion;
        match &expresion.clase {
            ClaseExpresion::Entero(_) => TipoValor::Simple(Tipo::Entero),
            ClaseExpresion::Decimal(_) => TipoValor::Simple(Tipo::Decimal),
            ClaseExpresion::Texto(_) => TipoValor::Simple(Tipo::Texto),
            ClaseExpresion::Booleano(_) => TipoValor::Simple(Tipo::Booleano),
            ClaseExpresion::Nulo => TipoValor::Simple(Tipo::Nulo),
            ClaseExpresion::Nombre(nombre) => {
                if let Some(variable) = self.buscar(nombre) {
                    variable.tipo.clone()
                } else {
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» no está declarado"),
                        posicion,
                    );
                    TipoValor::Desconocido
                }
            }
            ClaseExpresion::Lista(elementos) => {
                if elementos.is_empty() {
                    return match esperado {
                        Some(TipoValor::Lista(elemento)) => TipoValor::Lista(elemento.clone()),
                        Some(otro) => {
                            self.error(
                                CategoriaError::Tipos,
                                format!("se esperaba {} y el valor es Lista", otro.nombre()),
                                posicion,
                            );
                            TipoValor::Lista(None)
                        }
                        None => {
                            self.error(
                                CategoriaError::Tipos,
                                "una lista vacía necesita contexto que fije su tipo".to_string(),
                                posicion,
                            );
                            TipoValor::Lista(None)
                        }
                    };
                }
                let mut tipo_elemento: Option<TipoValor> = None;
                for elemento in elementos {
                    let tipo = self.expresion(elemento, None);
                    if matches!(tipo, TipoValor::Error) {
                        self.error(
                            CategoriaError::Semantica,
                            "el valor de error no puede guardarse en una lista".to_string(),
                            elemento.posicion,
                        );
                    }
                    if matches!(tipo, TipoValor::Prestamo { .. }) {
                        self.error(
                            CategoriaError::Propiedad,
                            "un préstamo no puede guardarse en una lista".to_string(),
                            elemento.posicion,
                        );
                    }
                    if tipo.simple() == Some(Tipo::Canal) {
                        self.error(
                            CategoriaError::Semantica,
                            "un canal no puede guardarse en una lista".to_string(),
                            elemento.posicion,
                        );
                    }
                    match &tipo_elemento {
                        None => tipo_elemento = Some(tipo),
                        Some(previo) => {
                            self.comprobar_mismo_tipo(previo, &tipo, elemento.posicion);
                        }
                    }
                }
                TipoValor::Lista(tipo_elemento.map(Box::new))
            }
            ClaseExpresion::Mapa(pares) => {
                if pares.is_empty() {
                    return match esperado {
                        Some(TipoValor::Mapa(clave, valor)) => {
                            TipoValor::Mapa(*clave, valor.clone())
                        }
                        Some(otro) => {
                            self.error(
                                CategoriaError::Tipos,
                                format!("se esperaba {} y el valor es Mapa", otro.nombre()),
                                posicion,
                            );
                            TipoValor::Mapa(None, None)
                        }
                        None => {
                            self.error(
                                CategoriaError::Tipos,
                                "un mapa vacío necesita contexto que fije su tipo".to_string(),
                                posicion,
                            );
                            TipoValor::Mapa(None, None)
                        }
                    };
                }
                let mut tipo_clave: Option<Tipo> = None;
                let mut tipo_valor: Option<TipoValor> = None;
                for (clave, valor) in pares {
                    let clave_tipo = match clave {
                        ClaveMapa::Texto(_) => Tipo::Texto,
                        ClaveMapa::Entero(_) => Tipo::Entero,
                    };
                    match tipo_clave {
                        None => tipo_clave = Some(clave_tipo),
                        Some(previa) if previa != clave_tipo => {
                            self.error(
                                CategoriaError::Tipos,
                                "las claves de un mapa deben compartir tipo".to_string(),
                                valor.posicion,
                            );
                        }
                        Some(_) => {}
                    }
                    let tipo = self.expresion(valor, None);
                    if matches!(tipo, TipoValor::Error) {
                        self.error(
                            CategoriaError::Semantica,
                            "el valor de error no puede guardarse en un mapa".to_string(),
                            valor.posicion,
                        );
                    }
                    if matches!(tipo, TipoValor::Prestamo { .. }) {
                        self.error(
                            CategoriaError::Propiedad,
                            "un préstamo no puede guardarse en un mapa".to_string(),
                            valor.posicion,
                        );
                    }
                    match &tipo_valor {
                        None => tipo_valor = Some(tipo),
                        Some(previo) => {
                            self.comprobar_mismo_tipo(previo, &tipo, valor.posicion);
                        }
                    }
                }
                TipoValor::Mapa(tipo_clave, tipo_valor.map(Box::new))
            }
            ClaseExpresion::Binaria {
                operador,
                izquierdo,
                derecho,
            } => {
                let tipo_izq = self.expresion(izquierdo, None);
                let tipo_der = self.expresion(derecho, None);
                self.binaria(*operador, &tipo_izq, &tipo_der, posicion)
            }
            ClaseExpresion::Unaria { operador, operando } => {
                let tipo = self.expresion(operando, None);
                match operador {
                    OperadorUnario::Negacion => {
                        if tipo.es_numerico() || matches!(tipo, TipoValor::Desconocido) {
                            tipo
                        } else {
                            self.error(
                                CategoriaError::Tipos,
                                format!(
                                    "el «-» unario exige un número y esto es {}",
                                    tipo.nombre()
                                ),
                                posicion,
                            );
                            TipoValor::Desconocido
                        }
                    }
                    OperadorUnario::No => {
                        if matches!(
                            tipo,
                            TipoValor::Simple(Tipo::Booleano) | TipoValor::Desconocido
                        ) {
                            TipoValor::Simple(Tipo::Booleano)
                        } else {
                            self.error(
                                CategoriaError::Tipos,
                                format!("«no» exige Booleano y esto es {}", tipo.nombre()),
                                posicion,
                            );
                            TipoValor::Desconocido
                        }
                    }
                }
            }
            ClaseExpresion::Indice { base, indice } => {
                let tipo_base = self.expresion(base, None);
                let tipo_indice = self.expresion(indice, None);
                self.comprobar_indice(&tipo_base, &tipo_indice, None, posicion)
            }
            ClaseExpresion::Campo { base, campo } => {
                let tipo_base = self.expresion(base, None);
                if matches!(tipo_base, TipoValor::Error) {
                    if campo == "categoria" || campo == "mensaje" {
                        TipoValor::Simple(Tipo::Texto)
                    } else {
                        self.error(
                            CategoriaError::Semantica,
                            format!(
                                "el valor de error solo tiene los campos «categoria» y «mensaje», no «{campo}»"
                            ),
                            posicion,
                        );
                        TipoValor::Desconocido
                    }
                } else {
                    self.error(
                        CategoriaError::Tipos,
                        format!(
                            "solo el valor de error tiene campos y esto es {}",
                            tipo_base.nombre()
                        ),
                        posicion,
                    );
                    TipoValor::Desconocido
                }
            }
            ClaseExpresion::Llamada { nombre, argumentos } => {
                self.llamada(nombre, argumentos, posicion)
            }
            ClaseExpresion::Pedir(mensaje) => {
                let tipo = self.expresion(mensaje, None);
                if !matches!(
                    tipo,
                    TipoValor::Simple(Tipo::Texto) | TipoValor::Desconocido
                ) {
                    self.error(
                        CategoriaError::Tipos,
                        format!("«pedir» muestra un Texto y esto es {}", tipo.nombre()),
                        posicion,
                    );
                }
                TipoValor::Simple(Tipo::Texto)
            }
            ClaseExpresion::Prestar { nombre, mutable } => match self.buscar(nombre).cloned() {
                None => {
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» no está declarado"),
                        posicion,
                    );
                    TipoValor::Desconocido
                }
                Some(variable) => {
                    if matches!(variable.tipo, TipoValor::Prestamo { .. }) {
                        self.error(
                            CategoriaError::Propiedad,
                            format!("«{nombre}» ya es un préstamo y no puede prestarse"),
                            posicion,
                        );
                    }
                    TipoValor::Prestamo {
                        mutable: *mutable,
                        base: Box::new(variable.tipo),
                    }
                }
            },
            ClaseExpresion::Clonar(interior) => {
                let tipo = self.expresion(interior, None);
                match tipo {
                    TipoValor::Prestamo { base, .. } => *base,
                    otro => otro,
                }
            }
        }
    }

    fn binaria(
        &mut self,
        operador: OperadorBinario,
        izquierdo: &TipoValor,
        derecho: &TipoValor,
        posicion: Posicion,
    ) -> TipoValor {
        let desconocido = matches!(izquierdo, TipoValor::Desconocido)
            || matches!(derecho, TipoValor::Desconocido);
        match operador {
            OperadorBinario::Y | OperadorBinario::O => {
                let valido = |t: &TipoValor| {
                    matches!(
                        t,
                        TipoValor::Simple(Tipo::Booleano) | TipoValor::Desconocido
                    )
                };
                if valido(izquierdo) && valido(derecho) {
                    TipoValor::Simple(Tipo::Booleano)
                } else {
                    self.error(
                        CategoriaError::Tipos,
                        "«y» y «o» solo aceptan Booleano".to_string(),
                        posicion,
                    );
                    TipoValor::Desconocido
                }
            }
            OperadorBinario::Es | OperadorBinario::NoEs => {
                let compatibles = desconocido
                    || (izquierdo.es_numerico() && derecho.es_numerico())
                    || izquierdo.simple() == derecho.simple() && izquierdo.simple().is_some();
                if compatibles {
                    TipoValor::Simple(Tipo::Booleano)
                } else {
                    self.error(
                        CategoriaError::Tipos,
                        format!(
                            "no se puede comparar {} con {} usando «es»",
                            izquierdo.nombre(),
                            derecho.nombre()
                        ),
                        posicion,
                    );
                    TipoValor::Desconocido
                }
            }
            OperadorBinario::MayorQue
            | OperadorBinario::MenorQue
            | OperadorBinario::MayorOIgualQue
            | OperadorBinario::MenorOIgualQue => {
                let valido = desconocido
                    || (izquierdo.es_numerico() && derecho.es_numerico())
                    || (izquierdo.simple() == Some(Tipo::Texto)
                        && derecho.simple() == Some(Tipo::Texto));
                if valido {
                    TipoValor::Simple(Tipo::Booleano)
                } else {
                    self.error(
                        CategoriaError::Tipos,
                        format!(
                            "la comparación de orden exige números o dos Texto, no {} y {}",
                            izquierdo.nombre(),
                            derecho.nombre()
                        ),
                        posicion,
                    );
                    TipoValor::Desconocido
                }
            }
            OperadorBinario::Suma => {
                if izquierdo.simple() == Some(Tipo::Texto) && derecho.simple() == Some(Tipo::Texto)
                {
                    return TipoValor::Simple(Tipo::Texto);
                }
                self.aritmetica(izquierdo, derecho, posicion)
            }
            OperadorBinario::Resta
            | OperadorBinario::Producto
            | OperadorBinario::Division
            | OperadorBinario::Resto => self.aritmetica(izquierdo, derecho, posicion),
        }
    }

    fn aritmetica(
        &mut self,
        izquierdo: &TipoValor,
        derecho: &TipoValor,
        posicion: Posicion,
    ) -> TipoValor {
        if matches!(izquierdo, TipoValor::Desconocido) || matches!(derecho, TipoValor::Desconocido)
        {
            return TipoValor::Desconocido;
        }
        if izquierdo.es_numerico() && derecho.es_numerico() {
            if izquierdo.simple() == Some(Tipo::Decimal) || derecho.simple() == Some(Tipo::Decimal)
            {
                TipoValor::Simple(Tipo::Decimal)
            } else {
                TipoValor::Simple(Tipo::Entero)
            }
        } else {
            self.error(
                CategoriaError::Tipos,
                format!(
                    "la operación exige números y recibió {} y {}",
                    izquierdo.nombre(),
                    derecho.nombre()
                ),
                posicion,
            );
            TipoValor::Desconocido
        }
    }

    /// Comprueba una llamada y devuelve el tipo de retorno.
    #[allow(clippy::too_many_lines)]
    fn llamada(&mut self, nombre: &str, argumentos: &[Expresion], posicion: Posicion) -> TipoValor {
        // Funciones incorporadas de la especificación §13.
        match nombre {
            "longitud" => {
                if argumentos.len() != 1 {
                    self.error(
                        CategoriaError::Semantica,
                        "«longitud» recibe exactamente un argumento".to_string(),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if !matches!(tipo.simple(), Some(Tipo::Texto | Tipo::Lista | Tipo::Mapa))
                        && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!(
                                "«longitud» exige Texto, Lista o Mapa y esto es {}",
                                tipo.nombre()
                            ),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Entero);
            }
            "rango" => {
                if argumentos.len() != 2 {
                    self.error(
                        CategoriaError::Semantica,
                        "«rango» recibe exactamente dos argumentos".to_string(),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if !matches!(
                        tipo,
                        TipoValor::Simple(Tipo::Entero) | TipoValor::Desconocido
                    ) {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«rango» exige Entero y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Lista(Some(Box::new(TipoValor::Simple(Tipo::Entero))));
            }
            "leer_archivo" | "http_obtener" => {
                if argumentos.len() != 1 {
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» recibe exactamente un argumento"),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if !matches!(tipo.simple(), Some(Tipo::Texto))
                        && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«{nombre}» exige Texto y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Texto);
            }
            "escribir_archivo" => {
                if argumentos.len() != 2 {
                    self.error(
                        CategoriaError::Semantica,
                        "«escribir_archivo» recibe exactamente dos argumentos".to_string(),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if !matches!(tipo.simple(), Some(Tipo::Texto))
                        && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«escribir_archivo» exige Texto y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Nulo);
            }
            "esperar" => {
                if argumentos.len() != 1 {
                    self.error(
                        CategoriaError::Semantica,
                        "«esperar» recibe exactamente un argumento".to_string(),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if !matches!(
                        tipo,
                        TipoValor::Simple(Tipo::Entero) | TipoValor::Desconocido
                    ) {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«esperar» exige Entero y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Nulo);
            }
            "agregar" => {
                if argumentos.len() != 2 {
                    self.error(
                        CategoriaError::Semantica,
                        "«agregar» recibe exactamente dos argumentos".to_string(),
                        posicion,
                    );
                }
                let mut tipo_lista = TipoValor::Desconocido;
                for (indice, argumento) in argumentos.iter().enumerate() {
                    let tipo = self.expresion(argumento, None);
                    if indice == 0 {
                        if !matches!(tipo, TipoValor::Lista(_))
                            && !matches!(tipo, TipoValor::Desconocido)
                        {
                            self.error(
                                CategoriaError::Tipos,
                                format!("«agregar» exige Lista y esto es {}", tipo.nombre()),
                                argumento.posicion,
                            );
                        }
                        tipo_lista = tipo;
                    }
                }
                return tipo_lista;
            }
            "contiene" => {
                if argumentos.len() != 2 {
                    self.error(
                        CategoriaError::Semantica,
                        "«contiene» recibe exactamente dos argumentos".to_string(),
                        posicion,
                    );
                }
                for (indice, argumento) in argumentos.iter().enumerate() {
                    let tipo = self.expresion(argumento, None);
                    if indice == 0
                        && !matches!(tipo.simple(), Some(Tipo::Texto | Tipo::Lista))
                        && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«contiene» exige Texto o Lista y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Booleano);
            }
            "crear_canal" => {
                if argumentos.len() != 1 {
                    self.error(
                        CategoriaError::Semantica,
                        "«crear_canal» recibe exactamente un argumento (la capacidad)".to_string(),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if !matches!(
                        tipo,
                        TipoValor::Simple(Tipo::Entero) | TipoValor::Desconocido
                    ) {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«crear_canal» exige Entero y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Canal);
            }
            "enviar" => {
                if argumentos.len() != 2 {
                    self.error(
                        CategoriaError::Semantica,
                        "«enviar» recibe exactamente dos argumentos (canal y valor)".to_string(),
                        posicion,
                    );
                }
                for (indice, argumento) in argumentos.iter().enumerate() {
                    let tipo = self.expresion(argumento, None);
                    if indice == 0
                        && tipo.simple() != Some(Tipo::Canal)
                        && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«enviar» exige un Canal y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                    if indice == 1 {
                        if matches!(tipo, TipoValor::Prestamo { .. }) {
                            self.error(CategoriaError::Propiedad, "un préstamo no puede enviarse por un canal: envía el valor o un «clonar»".to_string(), argumento.posicion);
                        }
                        if matches!(tipo, TipoValor::Error) || tipo.simple() == Some(Tipo::Canal) {
                            self.error(
                                CategoriaError::Semantica,
                                format!(
                                    "un valor de tipo {} no puede enviarse por un canal",
                                    tipo.nombre()
                                ),
                                argumento.posicion,
                            );
                        }
                    }
                }
                return TipoValor::Simple(Tipo::Nulo);
            }
            "recibir" | "cerrar_canal" => {
                if argumentos.len() != 1 {
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» recibe exactamente un argumento (el canal)"),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if tipo.simple() != Some(Tipo::Canal) && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«{nombre}» exige un Canal y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                // El tipo de elemento lo fija el primer envío y se
                // comprueba en ejecución (§6.2): aquí es desconocido y
                // una anotación se verifica al recibir.
                return if nombre == "recibir" {
                    TipoValor::Desconocido
                } else {
                    TipoValor::Simple(Tipo::Nulo)
                };
            }
            "resumen_sha256" | "aleatorio_seguro" => {
                if argumentos.len() != 1 {
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» recibe exactamente un argumento"),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    let esperado = if nombre == "resumen_sha256" {
                        Tipo::Texto
                    } else {
                        Tipo::Entero
                    };
                    if tipo.simple() != Some(esperado) && !matches!(tipo, TipoValor::Desconocido) {
                        self.error(
                            CategoriaError::Tipos,
                            format!(
                                "«{nombre}» exige {} y esto es {}",
                                esperado.nombre(),
                                tipo.nombre()
                            ),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Texto);
            }
            "autenticar_hmac" | "cifrar" | "descifrar" => {
                if argumentos.len() != 2 {
                    self.error(
                        CategoriaError::Semantica,
                        format!("«{nombre}» recibe exactamente dos argumentos (clave y texto)"),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if tipo.simple() != Some(Tipo::Texto) && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«{nombre}» exige Texto y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Texto);
            }
            "verificar_hmac" => {
                if argumentos.len() != 3 {
                    self.error(
                        CategoriaError::Semantica,
                        "«verificar_hmac» recibe exactamente tres argumentos (clave, texto y código)"
                            .to_string(),
                        posicion,
                    );
                }
                for argumento in argumentos {
                    let tipo = self.expresion(argumento, None);
                    if tipo.simple() != Some(Tipo::Texto) && !matches!(tipo, TipoValor::Desconocido)
                    {
                        self.error(
                            CategoriaError::Tipos,
                            format!("«verificar_hmac» exige Texto y esto es {}", tipo.nombre()),
                            argumento.posicion,
                        );
                    }
                }
                return TipoValor::Simple(Tipo::Booleano);
            }
            "generar_clave" => {
                if !argumentos.is_empty() {
                    self.error(
                        CategoriaError::Semantica,
                        "«generar_clave» no recibe argumentos".to_string(),
                        posicion,
                    );
                    for argumento in argumentos {
                        self.expresion(argumento, None);
                    }
                }
                return TipoValor::Simple(Tipo::Texto);
            }
            "tiempo_actual" => {
                if !argumentos.is_empty() {
                    self.error(
                        CategoriaError::Semantica,
                        "«tiempo_actual» no recibe argumentos".to_string(),
                        posicion,
                    );
                    for argumento in argumentos {
                        self.expresion(argumento, None);
                    }
                }
                return TipoValor::Simple(Tipo::Entero);
            }
            _ => {}
        }

        let Some(firma) = self.tareas.get(nombre).cloned() else {
            for argumento in argumentos {
                self.expresion(argumento, None);
            }
            self.error(
                CategoriaError::Semantica,
                format!("la tarea «{nombre}» no está definida"),
                posicion,
            );
            return TipoValor::Desconocido;
        };
        if argumentos.len() != firma.parametros.len() {
            self.error(
                CategoriaError::Semantica,
                format!(
                    "«{nombre}» recibe {} argumentos y se pasaron {}",
                    firma.parametros.len(),
                    argumentos.len()
                ),
                posicion,
            );
        }
        for (argumento, (tipo_param, prestamo_param)) in
            argumentos.iter().zip(firma.parametros.iter())
        {
            let esperado = TipoValor::desde_anotacion(*tipo_param);
            let tipo = self.expresion(argumento, Some(&esperado));
            match prestamo_param {
                ClasePrestamo::Ninguno => {
                    if matches!(tipo, TipoValor::Prestamo { .. }) {
                        self.error(
                            CategoriaError::Propiedad,
                            format!(
                                "el parámetro de «{nombre}» recibe por valor y se pasó un préstamo"
                            ),
                            argumento.posicion,
                        );
                    } else if !tipo.compatible_con_anotacion(*tipo_param) {
                        self.error(
                            CategoriaError::Tipos,
                            format!(
                                "«{nombre}» espera {} y el argumento es {}",
                                tipo_param.nombre(),
                                tipo.nombre()
                            ),
                            argumento.posicion,
                        );
                    }
                }
                ClasePrestamo::Lectura | ClasePrestamo::Mutable => {
                    let mutable_esperado = *prestamo_param == ClasePrestamo::Mutable;
                    match &tipo {
                        TipoValor::Prestamo { mutable, base } => {
                            if *mutable != mutable_esperado {
                                self.error(
                                    CategoriaError::Propiedad,
                                    format!(
                                        "«{nombre}» espera {} y se pasó {}",
                                        if mutable_esperado {
                                            "prestar mutable"
                                        } else {
                                            "prestar"
                                        },
                                        if *mutable {
                                            "prestar mutable"
                                        } else {
                                            "prestar"
                                        }
                                    ),
                                    argumento.posicion,
                                );
                            }
                            if !base.compatible_con_anotacion(*tipo_param) {
                                self.error(
                                    CategoriaError::Tipos,
                                    format!(
                                        "«{nombre}» espera prestar {} y el argumento es {}",
                                        tipo_param.nombre(),
                                        tipo.nombre()
                                    ),
                                    argumento.posicion,
                                );
                            }
                        }
                        TipoValor::Desconocido => {}
                        otro => {
                            self.error(
                                CategoriaError::Propiedad,
                                format!(
                                    "«{nombre}» espera {} explícito y el argumento es {}",
                                    if mutable_esperado {
                                        "prestar mutable"
                                    } else {
                                        "prestar"
                                    },
                                    otro.nombre()
                                ),
                                argumento.posicion,
                            );
                        }
                    }
                }
            }
        }
        // Argumentos de más ya contaron como error de aridad; se analizan
        // para no perder diagnósticos internos.
        for argumento in argumentos.iter().skip(firma.parametros.len()) {
            self.expresion(argumento, None);
        }
        firma
            .retorno
            .map_or(TipoValor::Simple(Tipo::Nulo), TipoValor::desde_anotacion)
    }
}

#[cfg(test)]
mod pruebas {
    use super::analizar_semantica;
    use crate::ast::CategoriaError;
    use crate::parser::analizar_sintaxis;

    fn analizar(fuente: &str) -> Result<(), Vec<crate::ast::Diagnostico>> {
        let programa = analizar_sintaxis(fuente)?;
        analizar_semantica(&programa)
    }

    #[test]
    fn reasignar_inmutable_es_semantica() {
        let error = analizar("definir edad = 30\nedad = 31\n").expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Semantica);
    }

    #[test]
    fn suma_texto_numero_es_tipos() {
        let error = analizar("definir t = \"edad: \" + 30\n").expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Tipos);
    }

    #[test]
    fn condicion_no_booleana_es_tipos() {
        let error = analizar("si 1\n    mostrar 1\n").expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Tipos);
    }

    #[test]
    fn shadowing_interior_permitido_y_redeclarar_no() {
        analizar("definir x = 1\nsi verdadero\n    definir x = 2\n    mostrar x\n")
            .expect("shadowing válido");
        let error = analizar("definir x = 1\ndefinir x = 2\n").expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Semantica);
    }

    #[test]
    fn anotacion_incompatible_es_tipos() {
        let error = analizar("definir edad: Entero = \"treinta\"\n").expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Tipos);
    }

    #[test]
    fn lista_mezclada_es_tipos() {
        let error = analizar("definir xs = [1, \"dos\"]\n").expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Tipos);
    }
}
