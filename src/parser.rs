//! Parser de Zor: gramática y construcción del AST (Etapa 2).
//!
//! Descenso recursivo sobre los tokens del lexer, siguiendo la EBNF de
//! `docs/ESPECIFICACION.md` §4, la precedencia de §5.1 (comparaciones no
//! asociativas, `y`/`o` con cortocircuito semántico) y las reglas que la
//! EBNF no expresa: tareas solo en el nivel superior, `devolver` solo en
//! tareas, `salir`/`continuar` solo en bucles, `hilo` solo dentro de
//! `en paralelo`, `si falla` pegado a su `intentar` y asignación que no
//! es expresión.

use crate::ast::{
    CategoriaError, ClaseExpresion, ClaseInstruccion, ClasePrestamo, ClaveMapa, Destino,
    Diagnostico, Elemento, Expresion, Instruccion, OperadorBinario, OperadorUnario, Parametro,
    Posicion, Programa, Tarea, Tipo,
};
use crate::lexer::{tokenizar, ClaseToken, Token};

/// Profundidad máxima de anidamiento (bloques y expresiones) y de
/// cadena de operadores que acepta el parser (Etapa 7).
///
/// Sin este límite, una entrada hostil con decenas de miles de
/// paréntesis, operadores unarios, bloques indentados o una cadena
/// `1 + 1 + ...` muy larga desbordaba la pila del proceso (abort)
/// en el descenso recursivo o al recorrer/soltar un AST demasiado
/// profundo. Superarlo es un diagnóstico `sintaxis` normal, nunca un
/// cuelgue ni un aborto. Es un límite de implementación, no de la
/// gramática: los programas ordinarios están muy por debajo.
pub const LIMITE_PROFUNDIDAD: usize = 200;

/// Contexto sintáctico para las reglas que la EBNF no expresa.
#[derive(Clone, Copy)]
struct Contexto {
    en_tarea: bool,
    profundidad_bucle: usize,
}

/// Analiza el fuente y construye el AST.
///
/// # Errores
///
/// Devuelve diagnósticos de categoría `lexico`, `indentacion` o
/// `sintaxis` con línea y columna.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_sintaxis(fuente: &str) -> Result<Programa, Vec<Diagnostico>> {
    let tokens = tokenizar(fuente)?;
    let mut parser = Parser {
        tokens,
        indice: 0,
        profundidad: 0,
    };
    parser.programa()
}

struct Parser {
    tokens: Vec<Token>,
    indice: usize,
    profundidad: usize,
}

type Resultado<T> = Result<T, Vec<Diagnostico>>;

impl Parser {
    fn actual(&self) -> &Token {
        &self.tokens[self.indice.min(self.tokens.len() - 1)]
    }

    fn avanzar(&mut self) -> Token {
        let token = self.actual().clone();
        if self.indice < self.tokens.len() - 1 {
            self.indice += 1;
        }
        token
    }

    fn es_palabra(&self, palabra: &str) -> bool {
        matches!(&self.actual().clase, ClaseToken::PalabraClave(p) if *p == palabra)
    }

    fn es_simbolo(&self, simbolo: &str) -> bool {
        matches!(&self.actual().clase, ClaseToken::Simbolo(s) if *s == simbolo)
    }

    fn error<T>(&self, mensaje: String) -> Resultado<T> {
        Err(vec![Diagnostico::nuevo(
            CategoriaError::Sintaxis,
            mensaje,
            self.actual().posicion,
        )])
    }

    /// Entra en un nivel de anidamiento; falla cerrado si se supera
    /// [`LIMITE_PROFUNDIDAD`]. Cada `entrar` exitoso exige su `salir`.
    fn entrar(&mut self) -> Resultado<()> {
        if self.profundidad >= LIMITE_PROFUNDIDAD {
            return self.error(format!(
                "anidamiento demasiado profundo: el límite de implementación es {LIMITE_PROFUNDIDAD} niveles de bloques o expresiones"
            ));
        }
        self.profundidad += 1;
        Ok(())
    }

    /// Las cadenas de operadores del mismo nivel se construyen en un
    /// bucle, pero el AST resultante es profundo hacia la izquierda:
    /// sin tope, recorrerlo o soltarlo desborda la pila (Etapa 7).
    fn comprobar_cadena(&self, eslabones: usize) -> Resultado<()> {
        if eslabones > LIMITE_PROFUNDIDAD {
            self.error(format!(
                "expresión demasiado larga: el límite de implementación es {LIMITE_PROFUNDIDAD} operadores encadenados del mismo nivel; divide el cálculo en pasos con «definir»"
            ))
        } else {
            Ok(())
        }
    }

    fn salir(&mut self) {
        self.profundidad = self.profundidad.saturating_sub(1);
    }

    fn esperar_palabra(&mut self, palabra: &str) -> Resultado<Posicion> {
        if self.es_palabra(palabra) {
            Ok(self.avanzar().posicion)
        } else {
            self.error(format!(
                "se esperaba «{palabra}» y se encontró {}",
                self.actual().clase.descripcion()
            ))
        }
    }

    fn esperar_simbolo(&mut self, simbolo: &str) -> Resultado<Posicion> {
        if self.es_simbolo(simbolo) {
            Ok(self.avanzar().posicion)
        } else {
            self.error(format!(
                "se esperaba «{simbolo}» y se encontró {}",
                self.actual().clase.descripcion()
            ))
        }
    }

    fn esperar_identificador(&mut self) -> Resultado<(String, Posicion)> {
        if let ClaseToken::Identificador(nombre) = &self.actual().clase {
            let nombre = nombre.clone();
            let posicion = self.avanzar().posicion;
            Ok((nombre, posicion))
        } else {
            self.error(format!(
                "se esperaba un nombre y se encontró {}",
                self.actual().clase.descripcion()
            ))
        }
    }

    fn esperar_fin_de_linea(&mut self) -> Resultado<()> {
        if matches!(self.actual().clase, ClaseToken::FinDeLinea) {
            self.avanzar();
            Ok(())
        } else {
            self.error(format!(
                "se esperaba el fin de la línea y se encontró {}",
                self.actual().clase.descripcion()
            ))
        }
    }

    fn programa(&mut self) -> Resultado<Programa> {
        let mut elementos = Vec::new();
        while !matches!(self.actual().clase, ClaseToken::FinDeArchivo) {
            if self.es_palabra("tarea") {
                elementos.push(Elemento::Tarea(self.tarea()?));
            } else if self.es_palabra("usar") {
                let posicion = self.avanzar().posicion;
                let (paquete, _) = self.esperar_identificador()?;
                self.esperar_fin_de_linea()?;
                elementos.push(Elemento::Usar { paquete, posicion });
            } else {
                let contexto = Contexto {
                    en_tarea: false,
                    profundidad_bucle: 0,
                };
                elementos.push(Elemento::Instruccion(self.instruccion(contexto)?));
            }
        }
        Ok(Programa { elementos })
    }

    fn tarea(&mut self) -> Resultado<Tarea> {
        let posicion = self.esperar_palabra("tarea")?;
        let (nombre, _) = self.esperar_identificador()?;
        self.esperar_simbolo("(")?;
        let mut parametros = Vec::new();
        if !self.es_simbolo(")") {
            loop {
                parametros.push(self.parametro()?);
                if self.es_simbolo(",") {
                    self.avanzar();
                } else {
                    break;
                }
            }
        }
        self.esperar_simbolo(")")?;
        let retorno = if self.es_simbolo("->") {
            self.avanzar();
            Some(self.tipo()?)
        } else {
            None
        };
        self.esperar_fin_de_linea()?;
        let contexto = Contexto {
            en_tarea: true,
            profundidad_bucle: 0,
        };
        let cuerpo = self.bloque(contexto)?;
        Ok(Tarea {
            nombre,
            parametros,
            retorno,
            cuerpo,
            posicion,
        })
    }

    fn parametro(&mut self) -> Resultado<Parametro> {
        let mut prestamo = ClasePrestamo::Ninguno;
        let mut posicion = self.actual().posicion;
        if self.es_palabra("prestar") {
            posicion = self.avanzar().posicion;
            prestamo = if self.es_palabra("mutable") {
                self.avanzar();
                ClasePrestamo::Mutable
            } else {
                ClasePrestamo::Lectura
            };
        }
        let (nombre, pos_nombre) = self.esperar_identificador()?;
        if prestamo == ClasePrestamo::Ninguno {
            posicion = pos_nombre;
        }
        self.esperar_simbolo(":")?;
        let tipo = self.tipo()?;
        Ok(Parametro {
            nombre,
            tipo,
            prestamo,
            posicion,
        })
    }

    fn tipo(&mut self) -> Resultado<Tipo> {
        if let ClaseToken::Tipo(tipo) = self.actual().clase {
            self.avanzar();
            Ok(tipo)
        } else {
            self.error(format!(
                "se esperaba un tipo (Entero, Decimal, Texto, Booleano, Lista, Mapa, Nulo o Canal) y se encontró {}",
                self.actual().clase.descripcion()
            ))
        }
    }

    /// Bloque indentado: `Indentacion`, una o más instrucciones,
    /// `Desindentacion`.
    fn bloque(&mut self, contexto: Contexto) -> Resultado<Vec<Instruccion>> {
        self.entrar()?;
        let resultado = self.bloque_interno(contexto);
        self.salir();
        resultado
    }

    fn bloque_interno(&mut self, contexto: Contexto) -> Resultado<Vec<Instruccion>> {
        if !matches!(self.actual().clase, ClaseToken::Indentacion) {
            return self.error("se esperaba un bloque indentado con cuatro espacios".to_string());
        }
        self.avanzar();
        let mut instrucciones = Vec::new();
        while !matches!(
            self.actual().clase,
            ClaseToken::Desindentacion | ClaseToken::FinDeArchivo
        ) {
            instrucciones.push(self.instruccion(contexto)?);
        }
        if instrucciones.is_empty() {
            return self.error("el bloque no puede estar vacío".to_string());
        }
        if matches!(self.actual().clase, ClaseToken::Desindentacion) {
            self.avanzar();
        }
        Ok(instrucciones)
    }

    fn instruccion(&mut self, contexto: Contexto) -> Resultado<Instruccion> {
        let posicion = self.actual().posicion;
        let clase = if self.es_palabra("definir") {
            self.definicion()?
        } else if self.es_palabra("mostrar") {
            self.avanzar();
            let valor = self.expresion()?;
            self.esperar_fin_de_linea()?;
            ClaseInstruccion::Mostrar(valor)
        } else if self.es_palabra("devolver") {
            if !contexto.en_tarea {
                return self
                    .error("«devolver» solo puede aparecer dentro de una tarea".to_string());
            }
            self.avanzar();
            let valor = if matches!(self.actual().clase, ClaseToken::FinDeLinea) {
                None
            } else {
                Some(self.expresion()?)
            };
            self.esperar_fin_de_linea()?;
            ClaseInstruccion::Devolver(valor)
        } else if self.es_palabra("si") {
            self.condicional(contexto)?
        } else if self.es_palabra("mientras") {
            self.avanzar();
            let condicion = self.expresion()?;
            self.esperar_fin_de_linea()?;
            let cuerpo = self.bloque(Contexto {
                profundidad_bucle: contexto.profundidad_bucle + 1,
                ..contexto
            })?;
            ClaseInstruccion::Mientras { condicion, cuerpo }
        } else if self.es_palabra("por cada") {
            self.avanzar();
            let (variable, _) = self.esperar_identificador()?;
            self.esperar_palabra("en")?;
            let coleccion = self.expresion()?;
            self.esperar_fin_de_linea()?;
            let cuerpo = self.bloque(Contexto {
                profundidad_bucle: contexto.profundidad_bucle + 1,
                ..contexto
            })?;
            ClaseInstruccion::PorCada {
                variable,
                coleccion,
                cuerpo,
            }
        } else if self.es_palabra("salir") || self.es_palabra("continuar") {
            let es_salir = self.es_palabra("salir");
            if contexto.profundidad_bucle == 0 {
                return self.error(format!(
                    "«{}» solo puede aparecer dentro de un bucle",
                    if es_salir { "salir" } else { "continuar" }
                ));
            }
            self.avanzar();
            self.esperar_fin_de_linea()?;
            if es_salir {
                ClaseInstruccion::Salir
            } else {
                ClaseInstruccion::Continuar
            }
        } else if self.es_palabra("intentar") {
            self.intentar(contexto)?
        } else if self.es_palabra("en paralelo") {
            self.en_paralelo(contexto)?
        } else if self.es_palabra("tarea") {
            return self.error(
                "una tarea solo puede definirse en el nivel superior del archivo".to_string(),
            );
        } else if self.es_palabra("hilo") {
            return self.error("«hilo» solo puede aparecer dentro de «en paralelo»".to_string());
        } else {
            self.asignacion_o_llamada()?
        };
        Ok(Instruccion { clase, posicion })
    }

    fn definicion(&mut self) -> Resultado<ClaseInstruccion> {
        self.esperar_palabra("definir")?;
        let mutable = if self.es_palabra("mutable") {
            self.avanzar();
            true
        } else {
            false
        };
        let (nombre, _) = self.esperar_identificador()?;
        let anotacion = if self.es_simbolo(":") {
            self.avanzar();
            Some(self.tipo()?)
        } else {
            None
        };
        self.esperar_simbolo("=")?;
        let valor = self.expresion()?;
        self.esperar_fin_de_linea()?;
        Ok(ClaseInstruccion::Definicion {
            nombre,
            mutable,
            anotacion,
            valor,
        })
    }

    fn condicional(&mut self, contexto: Contexto) -> Resultado<ClaseInstruccion> {
        let mut ramas = Vec::new();
        self.esperar_palabra("si")?;
        let condicion = self.expresion()?;
        self.esperar_fin_de_linea()?;
        ramas.push((condicion, self.bloque(contexto)?));
        while self.es_palabra("si no si") {
            self.avanzar();
            let condicion = self.expresion()?;
            self.esperar_fin_de_linea()?;
            ramas.push((condicion, self.bloque(contexto)?));
        }
        let si_no = if self.es_palabra("si no") {
            self.avanzar();
            self.esperar_fin_de_linea()?;
            Some(self.bloque(contexto)?)
        } else {
            None
        };
        Ok(ClaseInstruccion::Condicional { ramas, si_no })
    }

    fn intentar(&mut self, contexto: Contexto) -> Resultado<ClaseInstruccion> {
        self.esperar_palabra("intentar")?;
        self.esperar_fin_de_linea()?;
        let cuerpo = self.bloque(contexto)?;
        if !self.es_palabra("si falla") {
            return self.error(
                "«intentar» debe seguirse de «si falla nombre» con la misma indentación"
                    .to_string(),
            );
        }
        self.avanzar();
        let (nombre_error, _) = self.esperar_identificador()?;
        self.esperar_fin_de_linea()?;
        let al_fallar = self.bloque(contexto)?;
        Ok(ClaseInstruccion::Intentar {
            cuerpo,
            nombre_error,
            al_fallar,
        })
    }

    fn en_paralelo(&mut self, contexto: Contexto) -> Resultado<ClaseInstruccion> {
        self.esperar_palabra("en paralelo")?;
        self.esperar_fin_de_linea()?;
        if !matches!(self.actual().clase, ClaseToken::Indentacion) {
            return self.error("«en paralelo» debe contener bloques «hilo» indentados".to_string());
        }
        self.avanzar();
        let mut hilos = Vec::new();
        while !matches!(
            self.actual().clase,
            ClaseToken::Desindentacion | ClaseToken::FinDeArchivo
        ) {
            if !self.es_palabra("hilo") {
                return self.error(
                    "dentro de «en paralelo» solo pueden aparecer bloques «hilo»".to_string(),
                );
            }
            self.avanzar();
            self.esperar_fin_de_linea()?;
            hilos.push(self.bloque(contexto)?);
        }
        if hilos.is_empty() {
            return self.error("«en paralelo» necesita al menos un «hilo»".to_string());
        }
        if matches!(self.actual().clase, ClaseToken::Desindentacion) {
            self.avanzar();
        }
        Ok(ClaseInstruccion::EnParalelo { hilos })
    }

    /// Asignación o llamada como instrucción. La asignación no es una
    /// expresión (§4): `a = b = 1` es error de sintaxis.
    fn asignacion_o_llamada(&mut self) -> Resultado<ClaseInstruccion> {
        let expresion = self.expresion()?;
        if self.es_simbolo("=") {
            let destino = match expresion.clase {
                ClaseExpresion::Nombre(nombre) => Destino::Nombre(nombre),
                ClaseExpresion::Indice { base, indice } => Destino::Indice { base, indice },
                _ => {
                    return self.error(
                        "solo se puede asignar a un nombre o a un elemento de colección"
                            .to_string(),
                    )
                }
            };
            self.avanzar();
            let valor = self.expresion()?;
            self.esperar_fin_de_linea()?;
            return Ok(ClaseInstruccion::Asignacion { destino, valor });
        }
        self.esperar_fin_de_linea()?;
        match expresion.clase {
            ClaseExpresion::Llamada { nombre, argumentos } => {
                Ok(ClaseInstruccion::Llamada { nombre, argumentos })
            }
            _ => self.error(
                "una instrucción debe ser una definición, asignación, llamada o construcción del lenguaje"
                    .to_string(),
            ),
        }
    }

    fn expresion(&mut self) -> Resultado<Expresion> {
        self.entrar()?;
        let resultado = self.expresion_o();
        self.salir();
        resultado
    }

    fn expresion_o(&mut self) -> Resultado<Expresion> {
        let mut izquierdo = self.expresion_y()?;
        let mut eslabones = 0;
        while self.es_palabra("o") {
            eslabones += 1;
            self.comprobar_cadena(eslabones)?;
            let posicion = self.avanzar().posicion;
            let derecho = self.expresion_y()?;
            izquierdo = Expresion {
                clase: ClaseExpresion::Binaria {
                    operador: OperadorBinario::O,
                    izquierdo: Box::new(izquierdo),
                    derecho: Box::new(derecho),
                },
                posicion,
            };
        }
        Ok(izquierdo)
    }

    fn expresion_y(&mut self) -> Resultado<Expresion> {
        let mut izquierdo = self.expresion_comparacion()?;
        let mut eslabones = 0;
        while self.es_palabra("y") {
            eslabones += 1;
            self.comprobar_cadena(eslabones)?;
            let posicion = self.avanzar().posicion;
            let derecho = self.expresion_comparacion()?;
            izquierdo = Expresion {
                clase: ClaseExpresion::Binaria {
                    operador: OperadorBinario::Y,
                    izquierdo: Box::new(izquierdo),
                    derecho: Box::new(derecho),
                },
                posicion,
            };
        }
        Ok(izquierdo)
    }

    fn expresion_comparacion(&mut self) -> Resultado<Expresion> {
        let izquierdo = self.expresion_suma()?;
        let Some(operador) = self.operador_comparacion() else {
            return Ok(izquierdo);
        };
        let posicion = self.avanzar().posicion;
        let derecho = self.expresion_suma()?;
        if self.operador_comparacion().is_some() {
            return self.error(
                "las comparaciones no se encadenan; usa «y» entre dos comparaciones".to_string(),
            );
        }
        Ok(Expresion {
            clase: ClaseExpresion::Binaria {
                operador,
                izquierdo: Box::new(izquierdo),
                derecho: Box::new(derecho),
            },
            posicion,
        })
    }

    fn operador_comparacion(&self) -> Option<OperadorBinario> {
        let ClaseToken::PalabraClave(palabra) = self.actual().clase else {
            return None;
        };
        match palabra {
            "es" => Some(OperadorBinario::Es),
            "no es" => Some(OperadorBinario::NoEs),
            "mayor que" => Some(OperadorBinario::MayorQue),
            "menor que" => Some(OperadorBinario::MenorQue),
            "mayor o igual que" => Some(OperadorBinario::MayorOIgualQue),
            "menor o igual que" => Some(OperadorBinario::MenorOIgualQue),
            _ => None,
        }
    }

    fn expresion_suma(&mut self) -> Resultado<Expresion> {
        let mut izquierdo = self.expresion_producto()?;
        let mut eslabones = 0;
        loop {
            eslabones += 1;
            self.comprobar_cadena(eslabones)?;
            let operador = if self.es_simbolo("+") {
                OperadorBinario::Suma
            } else if self.es_simbolo("-") {
                OperadorBinario::Resta
            } else {
                break;
            };
            let posicion = self.avanzar().posicion;
            let derecho = self.expresion_producto()?;
            izquierdo = Expresion {
                clase: ClaseExpresion::Binaria {
                    operador,
                    izquierdo: Box::new(izquierdo),
                    derecho: Box::new(derecho),
                },
                posicion,
            };
        }
        Ok(izquierdo)
    }

    fn expresion_producto(&mut self) -> Resultado<Expresion> {
        let mut izquierdo = self.expresion_unaria()?;
        let mut eslabones = 0;
        loop {
            eslabones += 1;
            self.comprobar_cadena(eslabones)?;
            let operador = if self.es_simbolo("*") {
                OperadorBinario::Producto
            } else if self.es_simbolo("/") {
                OperadorBinario::Division
            } else if self.es_simbolo("%") {
                OperadorBinario::Resto
            } else {
                break;
            };
            let posicion = self.avanzar().posicion;
            let derecho = self.expresion_unaria()?;
            izquierdo = Expresion {
                clase: ClaseExpresion::Binaria {
                    operador,
                    izquierdo: Box::new(izquierdo),
                    derecho: Box::new(derecho),
                },
                posicion,
            };
        }
        Ok(izquierdo)
    }

    fn expresion_unaria(&mut self) -> Resultado<Expresion> {
        self.entrar()?;
        let resultado = self.expresion_unaria_interna();
        self.salir();
        resultado
    }

    fn expresion_unaria_interna(&mut self) -> Resultado<Expresion> {
        if self.es_simbolo("-") || self.es_palabra("no") {
            let token = self.avanzar();
            let operador = if matches!(token.clase, ClaseToken::Simbolo("-")) {
                OperadorUnario::Negacion
            } else {
                OperadorUnario::No
            };
            let operando = self.expresion_unaria()?;
            return Ok(Expresion {
                clase: ClaseExpresion::Unaria {
                    operador,
                    operando: Box::new(operando),
                },
                posicion: token.posicion,
            });
        }
        self.expresion_postfija()
    }

    fn expresion_postfija(&mut self) -> Resultado<Expresion> {
        let mut expresion = self.expresion_primaria()?;
        let mut eslabones = 0;
        loop {
            eslabones += 1;
            self.comprobar_cadena(eslabones)?;
            if self.es_simbolo("[") {
                let posicion = self.avanzar().posicion;
                let indice = self.expresion()?;
                self.esperar_simbolo("]")?;
                expresion = Expresion {
                    clase: ClaseExpresion::Indice {
                        base: Box::new(expresion),
                        indice: Box::new(indice),
                    },
                    posicion,
                };
            } else if self.es_simbolo(".") {
                let posicion = self.avanzar().posicion;
                let (campo, _) = self.esperar_identificador()?;
                expresion = Expresion {
                    clase: ClaseExpresion::Campo {
                        base: Box::new(expresion),
                        campo,
                    },
                    posicion,
                };
            } else if self.es_simbolo("(") {
                // Llamada sobre un nombre: `nombre(argumentos)`. La
                // gramática solo llama tareas por nombre (§4).
                let ClaseExpresion::Nombre(nombre) = expresion.clase else {
                    return self
                        .error("solo se puede llamar a una tarea por su nombre".to_string());
                };
                let posicion = expresion.posicion;
                self.avanzar();
                let argumentos = self.argumentos()?;
                expresion = Expresion {
                    clase: ClaseExpresion::Llamada { nombre, argumentos },
                    posicion,
                };
            } else {
                break;
            }
        }
        Ok(expresion)
    }

    /// Argumentos tras el `(` ya consumido, incluido el `)` final.
    fn argumentos(&mut self) -> Resultado<Vec<Expresion>> {
        let mut argumentos = Vec::new();
        if !self.es_simbolo(")") {
            loop {
                argumentos.push(self.expresion()?);
                if self.es_simbolo(",") {
                    self.avanzar();
                    if self.es_simbolo(")") {
                        return self.error("no hay coma final en los argumentos".to_string());
                    }
                } else {
                    break;
                }
            }
        }
        self.esperar_simbolo(")")?;
        Ok(argumentos)
    }

    #[allow(clippy::too_many_lines)]
    fn expresion_primaria(&mut self) -> Resultado<Expresion> {
        let token = self.actual().clone();
        let posicion = token.posicion;
        let clase = match token.clase {
            ClaseToken::Entero(valor) => {
                self.avanzar();
                ClaseExpresion::Entero(valor)
            }
            ClaseToken::Decimal(valor) => {
                self.avanzar();
                ClaseExpresion::Decimal(valor)
            }
            ClaseToken::Cadena(valor) => {
                self.avanzar();
                ClaseExpresion::Texto(valor)
            }
            ClaseToken::Identificador(nombre) => {
                self.avanzar();
                ClaseExpresion::Nombre(nombre)
            }
            ClaseToken::PalabraClave("verdadero") => {
                self.avanzar();
                ClaseExpresion::Booleano(true)
            }
            ClaseToken::PalabraClave("falso") => {
                self.avanzar();
                ClaseExpresion::Booleano(false)
            }
            ClaseToken::PalabraClave("nulo") => {
                self.avanzar();
                ClaseExpresion::Nulo
            }
            ClaseToken::PalabraClave("pedir") => {
                self.avanzar();
                // La gramática define `pedir expresion` (§4).
                ClaseExpresion::Pedir(Box::new(self.expresion()?))
            }
            ClaseToken::PalabraClave("prestar") => {
                self.avanzar();
                let mutable = if self.es_palabra("mutable") {
                    self.avanzar();
                    true
                } else {
                    false
                };
                let (nombre, _) = self.esperar_identificador()?;
                ClaseExpresion::Prestar { nombre, mutable }
            }
            ClaseToken::PalabraClave("clonar") => {
                self.avanzar();
                ClaseExpresion::Clonar(Box::new(self.expresion_primaria()?))
            }
            ClaseToken::Simbolo("(") => {
                self.avanzar();
                let interior = self.expresion()?;
                self.esperar_simbolo(")")?;
                return Ok(interior);
            }
            ClaseToken::Simbolo("[") => {
                self.avanzar();
                let mut elementos = Vec::new();
                if !self.es_simbolo("]") {
                    loop {
                        elementos.push(self.expresion()?);
                        if self.es_simbolo(",") {
                            self.avanzar();
                            if self.es_simbolo("]") {
                                return self.error("no hay coma final en las listas".to_string());
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.esperar_simbolo("]")?;
                ClaseExpresion::Lista(elementos)
            }
            ClaseToken::Simbolo("{") => {
                self.avanzar();
                let mut pares = Vec::new();
                if !self.es_simbolo("}") {
                    loop {
                        let clave = match self.actual().clase.clone() {
                            ClaseToken::Cadena(texto) => {
                                self.avanzar();
                                ClaveMapa::Texto(texto)
                            }
                            ClaseToken::Entero(valor) => {
                                self.avanzar();
                                ClaveMapa::Entero(valor)
                            }
                            _ => {
                                return self.error(
                                    "la clave de un mapa debe ser un literal Texto o Entero"
                                        .to_string(),
                                )
                            }
                        };
                        self.esperar_simbolo(":")?;
                        let valor = self.expresion()?;
                        pares.push((clave, valor));
                        if self.es_simbolo(",") {
                            self.avanzar();
                            if self.es_simbolo("}") {
                                return self.error("no hay coma final en los mapas".to_string());
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.esperar_simbolo("}")?;
                ClaseExpresion::Mapa(pares)
            }
            _ => {
                return self.error(format!(
                    "se esperaba una expresión y se encontró {}",
                    token.clase.descripcion()
                ))
            }
        };
        Ok(Expresion { clase, posicion })
    }
}

#[cfg(test)]
mod pruebas {
    use super::analizar_sintaxis;
    use crate::ast::{CategoriaError, ClaseExpresion, ClaseInstruccion, Elemento};

    #[test]
    fn hola_mundo_parsea() {
        let programa = analizar_sintaxis("mostrar \"Hola, mundo desde Zor\"\n").expect("parsea");
        assert_eq!(programa.elementos.len(), 1);
    }

    #[test]
    fn precedencia_suma_antes_que_comparacion() {
        let programa = analizar_sintaxis("definir x = 1 + 2 mayor que 2\n").expect("parsea");
        let Elemento::Instruccion(instruccion) = &programa.elementos[0] else {
            panic!("instrucción");
        };
        let ClaseInstruccion::Definicion { valor, .. } = &instruccion.clase else {
            panic!("definición");
        };
        assert!(matches!(
            valor.clase,
            ClaseExpresion::Binaria {
                operador: crate::ast::OperadorBinario::MayorQue,
                ..
            }
        ));
    }

    #[test]
    fn comparacion_encadenada_es_error_de_sintaxis() {
        let error = analizar_sintaxis("si 1 menor que 2 menor que 3\n    mostrar 1\n")
            .expect_err("debe fallar");
        assert_eq!(error[0].categoria, CategoriaError::Sintaxis);
    }

    #[test]
    fn devolver_fuera_de_tarea_es_error() {
        let error = analizar_sintaxis("devolver 1\n").expect_err("debe fallar");
        assert_eq!(error[0].categoria, CategoriaError::Sintaxis);
    }

    #[test]
    fn asignacion_no_es_expresion() {
        let error = analizar_sintaxis("definir mutable a = 0\ndefinir mutable b = 0\na = b = 1\n")
            .expect_err("debe fallar");
        assert_eq!(error[0].categoria, CategoriaError::Sintaxis);
    }

    #[test]
    fn tarea_y_condicional_completo() {
        let fuente = "tarea saludar(nombre: Texto) -> Texto\n    devolver \"Hola, \" + nombre\n\ndefinir n = 5\nsi n mayor que 3\n    mostrar saludar(\"Zor\")\nsi no\n    mostrar \"poco\"\n";
        let programa = analizar_sintaxis(fuente).expect("parsea");
        assert_eq!(programa.elementos.len(), 3);
    }
}
