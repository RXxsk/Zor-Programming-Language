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

use std::fmt;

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
#[derive(Debug, Clone, PartialEq)]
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
            Self::Entero(_) | Self::Decimal(_) | Self::Booleano(_) | Self::Nulo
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
