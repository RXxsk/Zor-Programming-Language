//! `ZorVal`: representación de valores dinámicos de Zor (Etapa 3).
//!
//! Implementa la semántica de tipos de la especificación §6 y la
//! política Move/Clone de §8.1: `Entero`, `Decimal`, `Booleano` y
//! `Nulo` son tipos copia; `Texto`, `Lista` y `Mapa` son tipos
//! movimiento y solo se duplican con `clonar` explícito, que produce
//! una copia profunda e independiente. No hay estado compartido entre
//! valores: cada `ZorVal` es propietario único de su contenido, así
//! que no existen ciclos ni aliasing mutable dentro de un valor. Los
//! préstamos no son `ZorVal`: son referencias de ámbito que el
//! intérprete maneja aparte y que nunca se almacenan en colecciones
//! (especificación §8.2).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};

use crate::ast::{ClaveMapa, Tipo};

/// Profundidad máxima de anidamiento de un valor colección
/// (Etapa 7). Sin tope, un bucle `x = [x]` construía valores cada
/// vez más profundos hasta agotar tiempo/memoria o desbordar la pila
/// al clonar, formatear, comparar o soltar el valor. Superarlo es un
/// error tipado `limite`, capturable con `intentar`.
pub const LIMITE_PROFUNDIDAD_VALOR: usize = 200;

/// Valor dinámico de Zor en ejecución.
///
/// La igualdad es por valor (especificación §5.2): dos listas o mapas
/// son iguales si sus elementos lo son, en orden de inserción para el
/// mapa. `Decimal` sigue IEEE 754: `NaN` no es igual a sí mismo.
#[derive(Debug, Clone)]
pub enum ZorVal {
    /// Entero con signo de 64 bits. Tipo copia.
    Entero(i64),
    /// Decimal IEEE 754 de 64 bits. Tipo copia.
    Decimal(f64),
    /// Cadena UTF-8. Tipo movimiento.
    Texto(String),
    /// `verdadero` o `falso`. Tipo copia.
    Booleano(bool),
    /// Lista homogénea ordenada. Tipo movimiento.
    Lista(Vec<ZorVal>),
    /// Mapa homogéneo con orden de inserción. Tipo movimiento.
    Mapa(Vec<(ClaveMapa, ZorVal)>),
    /// Ausencia de valor. Tipo copia.
    Nulo,
    /// Valor de error de un bloque `si falla` (especificación §9.1).
    ///
    /// No es un tipo anotable ni almacenable: el frontend impide
    /// guardarlo en colecciones o devolverlo; en ejecución solo vive
    /// en la variable del bloque `si falla`.
    Error {
        /// Categoría del error, p. ej. `indice` o `division`.
        categoria: String,
        /// Mensaje en español, pensado para quien escribe el programa.
        mensaje: String,
    },
    /// Canal de concurrencia acotado y homogéneo. El manejador es
    /// categoría copia (comparte el mismo canal); los valores que
    /// viajan se mueven y nunca son préstamos ni canales.
    Canal(Arc<CanalZor>),
}

/// Capacidad máxima de un canal, en mensajes en espera.
pub const LIMITE_CAPACIDAD_CANAL: usize = 1024;
/// Tamaño aproximado máximo de un mensaje de canal, en bytes.
pub const LIMITE_BYTES_MENSAJE_CANAL: usize = 1_000_000;

struct EstadoCanal {
    cola: VecDeque<ZorVal>,
    capacidad: usize,
    cerrado: bool,
    tipo_elemento: Option<Tipo>,
}

/// Canal acotado entre hilos de un mismo programa: cola FIFO con
/// contrapresión (`enviar` espera si está lleno, `recibir` espera si
/// está vacío y abierto). Cerrar despierta a los bloqueados: quien
/// enviaba recibe error `canal` y quien recibía drena lo que quede
/// antes del error. El primer envío fija el tipo de elemento; otro
/// tipo es error `tipos`. Sin memoria mutable compartida: cada
/// mensaje se mueve de un hilo a otro.
pub struct CanalZor {
    estado: Mutex<EstadoCanal>,
    cambio: Condvar,
}

impl fmt::Debug for CanalZor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CanalZor")
    }
}

impl CanalZor {
    /// Crea un canal con la capacidad dada (1..=1024).
    ///
    /// # Errores
    /// `(categoría, mensaje)` si la capacidad está fuera de rango.
    #[allow(clippy::missing_errors_doc)]
    pub fn nuevo(capacidad: i64) -> Result<Self, (&'static str, String)> {
        if !(1..=i64::try_from(LIMITE_CAPACIDAD_CANAL).unwrap_or(1024)).contains(&capacidad) {
            return Err((
                "limite",
                format!(
                    "«crear_canal» admite una capacidad entre 1 y {LIMITE_CAPACIDAD_CANAL} mensajes"
                ),
            ));
        }
        Ok(Self {
            estado: Mutex::new(EstadoCanal {
                cola: VecDeque::new(),
                capacidad: usize::try_from(capacidad).unwrap_or(1),
                cerrado: false,
                tipo_elemento: None,
            }),
            cambio: Condvar::new(),
        })
    }

    fn bloquear(&self) -> std::sync::MutexGuard<'_, EstadoCanal> {
        self.estado
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Envía un valor movido, esperando si el canal está lleno.
    ///
    /// # Errores
    /// `canal` si está cerrado, `tipos` si el valor no es del tipo
    /// fijado por el primer envío o es un canal/error, `limite` si
    /// el mensaje es demasiado grande.
    #[allow(clippy::missing_errors_doc)]
    pub fn enviar(&self, valor: ZorVal) -> Result<(), (&'static str, String)> {
        let Some(tipo) = valor.tipo() else {
            return Err((
                "tipos",
                "el valor de error no puede enviarse por un canal".to_string(),
            ));
        };
        if tipo == Tipo::Canal {
            return Err((
                "tipos",
                "un canal no puede enviarse por otro canal".to_string(),
            ));
        }
        if valor.tamano_aproximado() > LIMITE_BYTES_MENSAJE_CANAL {
            return Err((
                "limite",
                "el mensaje supera el tamaño máximo de un canal".to_string(),
            ));
        }
        let mut estado = self.bloquear();
        loop {
            if estado.cerrado {
                return Err(("canal", "no se puede enviar a un canal cerrado".to_string()));
            }
            match estado.tipo_elemento {
                None => estado.tipo_elemento = Some(tipo),
                Some(esperado) if esperado != tipo => {
                    return Err((
                        "tipos",
                        format!(
                            "el canal es de {} y se intentó enviar {}",
                            esperado.nombre(),
                            tipo.nombre()
                        ),
                    ));
                }
                Some(_) => {}
            }
            if estado.cola.len() < estado.capacidad {
                estado.cola.push_back(valor);
                self.cambio.notify_all();
                return Ok(());
            }
            estado = self
                .cambio
                .wait(estado)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// Recibe el mensaje más antiguo, esperando si está vacío y
    /// abierto. Tras cerrar, drena lo que quede.
    ///
    /// # Errores
    /// `canal` si está cerrado y vacío.
    #[allow(clippy::missing_errors_doc)]
    pub fn recibir(&self) -> Result<ZorVal, (&'static str, String)> {
        let mut estado = self.bloquear();
        loop {
            if let Some(valor) = estado.cola.pop_front() {
                self.cambio.notify_all();
                return Ok(valor);
            }
            if estado.cerrado {
                return Err((
                    "canal",
                    "no se puede recibir de un canal cerrado y vacío".to_string(),
                ));
            }
            estado = self
                .cambio
                .wait(estado)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// Cierra el canal (idempotente) y despierta a los bloqueados.
    pub fn cerrar(&self) {
        let mut estado = self.bloquear();
        estado.cerrado = true;
        self.cambio.notify_all();
    }
}

impl PartialEq for ZorVal {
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
                Self::Error {
                    categoria: ca,
                    mensaje: ma,
                },
                Self::Error {
                    categoria: cb,
                    mensaje: mb,
                },
            ) => ca == cb && ma == mb,
            // Dos manejadores son iguales solo si son el mismo canal.
            (Self::Canal(a), Self::Canal(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl ZorVal {
    /// Tipo anotable del valor, o `None` para el valor de error.
    #[must_use]
    pub const fn tipo(&self) -> Option<Tipo> {
        match self {
            Self::Entero(_) => Some(Tipo::Entero),
            Self::Decimal(_) => Some(Tipo::Decimal),
            Self::Texto(_) => Some(Tipo::Texto),
            Self::Booleano(_) => Some(Tipo::Booleano),
            Self::Lista(_) => Some(Tipo::Lista),
            Self::Mapa(_) => Some(Tipo::Mapa),
            Self::Nulo => Some(Tipo::Nulo),
            Self::Canal(_) => Some(Tipo::Canal),
            Self::Error { .. } => None,
        }
    }

    /// Nombre del tipo para diagnósticos de ejecución.
    #[must_use]
    pub fn nombre_tipo(&self) -> &'static str {
        match self.tipo() {
            Some(tipo) => tipo.nombre(),
            None => "error",
        }
    }

    /// Si el valor se copia al asignar, pasar o devolver (§6.1).
    /// Los demás se mueven y el origen queda inutilizable.
    #[must_use]
    pub const fn es_copia(&self) -> bool {
        matches!(
            self,
            Self::Entero(_) | Self::Decimal(_) | Self::Booleano(_) | Self::Nulo | Self::Canal(_)
        )
    }

    /// Copia profunda e independiente (`clonar`, §8.1).
    ///
    /// Para tipos copia equivale a copiar; para `Texto`, `Lista` y
    /// `Mapa` duplica todo el contenido anidado, de modo que mutar el
    /// clon nunca afecta al original ni al revés.
    #[must_use]
    pub fn clonar(&self) -> Self {
        self.clone()
    }

    /// Tamaño aproximado en bytes, para límites de mensaje.
    #[must_use]
    pub fn tamano_aproximado(&self) -> usize {
        let mut total = 0_usize;
        let mut pila: Vec<&Self> = vec![self];
        while let Some(valor) = pila.pop() {
            total = total.saturating_add(16);
            match valor {
                Self::Texto(texto) => total = total.saturating_add(texto.len()),
                Self::Lista(elementos) => pila.extend(elementos.iter()),
                Self::Mapa(pares) => {
                    for (clave, valor_par) in pares {
                        if let ClaveMapa::Texto(texto) = clave {
                            total = total.saturating_add(texto.len());
                        }
                        pila.push(valor_par);
                    }
                }
                _ => {}
            }
            if total > LIMITE_BYTES_MENSAJE_CANAL {
                return total;
            }
        }
        total
    }

    /// Profundidad de anidamiento: 0 para escalares, 1 + la mayor de
    /// los elementos para listas y mapas. Iterativa, con pila
    /// explícita, para no desbordar con valores muy anidados.
    #[must_use]
    pub fn profundidad(&self) -> usize {
        let mut mayor = 0_usize;
        let mut pila: Vec<(&Self, usize)> = vec![(self, 0)];
        while let Some((valor, nivel)) = pila.pop() {
            mayor = mayor.max(nivel);
            match valor {
                Self::Lista(elementos) => {
                    pila.extend(elementos.iter().map(|e| (e, nivel + 1)));
                }
                Self::Mapa(pares) => {
                    pila.extend(pares.iter().map(|(_, v)| (v, nivel + 1)));
                }
                _ => {}
            }
        }
        mayor
    }

    /// Si el valor cumple una anotación de tipo (contrato de §6.2).
    #[must_use]
    pub fn cumple_anotacion(&self, anotacion: Tipo) -> bool {
        self.tipo() == Some(anotacion)
    }

    /// Texto que produce `mostrar` para este valor.
    ///
    /// `Texto` se muestra tal cual, sin comillas; dentro de una lista
    /// o un mapa se muestra entre comillas para que la estructura se
    /// lea sin ambigüedad. `Booleano` y `Nulo` usan su literal de Zor.
    /// Un `Decimal` entero se muestra con `.0` para no confundirlo con
    /// un `Entero`.
    #[must_use]
    pub fn a_texto_mostrar(&self) -> String {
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
                    .map(|(clave_mapa, valor_mapa)| {
                        let texto_clave = match clave_mapa {
                            ClaveMapa::Texto(texto) => format!("{texto:?}"),
                            ClaveMapa::Entero(numero) => numero.to_string(),
                        };
                        format!("{texto_clave}: {}", valor_mapa.formatear(true))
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

impl fmt::Display for ZorVal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.a_texto_mostrar())
    }
}

/// Formato de `Decimal` para `mostrar`: IEEE 754 con nombres en
/// español para los valores especiales y `.0` en los enteros exactos.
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

#[cfg(test)]
mod pruebas {
    use super::ZorVal;
    use crate::ast::{ClaveMapa, Tipo};

    #[test]
    fn categorias_copia_y_movimiento_segun_la_especificacion() {
        assert!(ZorVal::Entero(1).es_copia());
        assert!(ZorVal::Decimal(1.5).es_copia());
        assert!(ZorVal::Booleano(true).es_copia());
        assert!(ZorVal::Nulo.es_copia());
        assert!(!ZorVal::Texto("a".to_string()).es_copia());
        assert!(!ZorVal::Lista(vec![]).es_copia());
        assert!(!ZorVal::Mapa(vec![]).es_copia());
    }

    #[test]
    fn clonar_es_copia_profunda_independiente() {
        let original = ZorVal::Lista(vec![ZorVal::Lista(vec![ZorVal::Entero(1)])]);
        let mut clon = original.clonar();
        if let ZorVal::Lista(exterior) = &mut clon {
            if let ZorVal::Lista(interior) = &mut exterior[0] {
                interior[0] = ZorVal::Entero(99);
            }
        }
        assert_eq!(
            original,
            ZorVal::Lista(vec![ZorVal::Lista(vec![ZorVal::Entero(1)])])
        );
        assert_ne!(original, clon);
    }

    #[test]
    fn mostrar_usa_los_literales_de_zor() {
        assert_eq!(ZorVal::Texto("Hola".to_string()).a_texto_mostrar(), "Hola");
        assert_eq!(ZorVal::Booleano(true).a_texto_mostrar(), "verdadero");
        assert_eq!(ZorVal::Booleano(false).a_texto_mostrar(), "falso");
        assert_eq!(ZorVal::Nulo.a_texto_mostrar(), "nulo");
        assert_eq!(ZorVal::Decimal(1.68).a_texto_mostrar(), "1.68");
        assert_eq!(ZorVal::Decimal(2.0).a_texto_mostrar(), "2.0");
        assert_eq!(
            ZorVal::Lista(vec![ZorVal::Entero(1), ZorVal::Texto("a".to_string())])
                .a_texto_mostrar(),
            "[1, \"a\"]"
        );
        assert_eq!(
            ZorVal::Mapa(vec![(
                ClaveMapa::Texto("nombre".to_string()),
                ZorVal::Texto("Ana".to_string())
            )])
            .a_texto_mostrar(),
            "{\"nombre\": \"Ana\"}"
        );
    }

    #[test]
    fn anotaciones_se_comprueban_por_tipo() {
        assert!(ZorVal::Entero(3).cumple_anotacion(Tipo::Entero));
        assert!(!ZorVal::Entero(3).cumple_anotacion(Tipo::Texto));
        assert!(ZorVal::Lista(vec![]).cumple_anotacion(Tipo::Lista));
    }

    #[test]
    fn nan_no_es_igual_a_si_mismo() {
        assert_ne!(ZorVal::Decimal(f64::NAN), ZorVal::Decimal(f64::NAN));
    }
}
