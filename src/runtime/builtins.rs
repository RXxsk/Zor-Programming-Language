//! Funciones incorporadas del runtime de Zor (Etapa 3).
//!
//! Implementa las piezas de biblioteca que la especificación §13 ya
//! fija: `longitud` y `rango`, sin capacidad, y la comprobación de
//! capacidad de `tiempo_actual` (`tiempo.consultar`). `mostrar` y
//! `pedir` son consola del módulo principal y viven en el intérprete,
//! con la entrada/salida inyectable. Archivos, HTTP, temporizadores y
//! criptografía son de la Etapa 6 y no se inventan aquí.
//!
//! Las incorporadas reciben préstamo de lectura implícito y nunca
//! mueven su argumento (especificación §8.4).

use super::permissions::CapacidadesConcedidas;
use super::value::ZorVal;
use super::ErrorEjecucion;

/// Máximo de elementos que `rango` puede producir en una llamada.
///
/// Es un límite de recursos de la implementación (la especificación
/// deja los límites concretos a la implementación y al manifiesto,
/// §10 y §11.3): superarlo es un error tipado de categoría `limite`,
/// nunca una asignación sin control.
pub const LIMITE_ELEMENTOS_RANGO: i64 = 1_000_000;

/// `longitud(prestar Texto o Lista o Mapa) -> Entero` (§13).
///
/// En `Texto` cuenta caracteres Unicode, no bytes; en colecciones,
/// elementos o pares.
///
/// # Errores
///
/// Error tipado de categoría `tipos` si el argumento no es `Texto`,
/// `Lista` ni `Mapa` (el frontend ya lo rechaza cuando es
/// demostrable; esto cubre el resto).
#[allow(clippy::missing_errors_doc)]
pub fn longitud(valor: &ZorVal) -> Result<ZorVal, ErrorEjecucion> {
    let cantidad = match valor {
        ZorVal::Texto(texto) => texto.chars().count(),
        ZorVal::Lista(elementos) => elementos.len(),
        ZorVal::Mapa(pares) => pares.len(),
        otro => {
            return Err(ErrorEjecucion::nuevo(
                "tipos",
                format!(
                    "«longitud» exige Texto, Lista o Mapa y esto es {}",
                    otro.nombre_tipo()
                ),
            ));
        }
    };
    let cantidad = i64::try_from(cantidad).unwrap_or(i64::MAX);
    Ok(ZorVal::Entero(cantidad))
}

/// `rango(Entero, Entero) -> Lista` de `Entero` (§13): desde el
/// primero, sin incluir el segundo; vacío si el primero no es menor.
///
/// # Errores
///
/// Error tipado de categoría `tipos` si algún argumento no es
/// `Entero`, y de categoría `limite` si el rango produciría más de
/// [`LIMITE_ELEMENTOS_RANGO`] elementos.
#[allow(clippy::missing_errors_doc)]
pub fn rango(desde: &ZorVal, hasta: &ZorVal) -> Result<ZorVal, ErrorEjecucion> {
    let (ZorVal::Entero(desde), ZorVal::Entero(hasta)) = (desde, hasta) else {
        return Err(ErrorEjecucion::nuevo(
            "tipos",
            format!(
                "«rango» exige dos Entero y esto es {} y {}",
                desde.nombre_tipo(),
                hasta.nombre_tipo()
            ),
        ));
    };
    if desde >= hasta {
        return Ok(ZorVal::Lista(Vec::new()));
    }
    let cantidad = hasta.checked_sub(*desde).ok_or_else(|| {
        ErrorEjecucion::nuevo("limite", "«rango» produciría demasiados elementos")
    })?;
    if cantidad > LIMITE_ELEMENTOS_RANGO {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!(
                "«rango» produciría {cantidad} elementos y el límite es {LIMITE_ELEMENTOS_RANGO}"
            ),
        ));
    }
    let elementos = (*desde..*hasta).map(ZorVal::Entero).collect();
    Ok(ZorVal::Lista(elementos))
}

/// Comprueba que `tiempo_actual` puede ejecutarse: exige la capacidad
/// `tiempo.consultar` declarada (frontend) y concedida (aquí, §11.1).
///
/// # Errores
///
/// Error tipado de categoría `capacidad` si no está concedida.
#[allow(clippy::missing_errors_doc)]
pub fn comprobar_tiempo_actual(capacidades: &CapacidadesConcedidas) -> Result<(), ErrorEjecucion> {
    if capacidades.permite("tiempo.consultar") {
        Ok(())
    } else {
        Err(ErrorEjecucion::nuevo(
            "capacidad",
            "«tiempo_actual» requiere la capacidad tiempo.consultar, no concedida",
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::{comprobar_tiempo_actual, longitud, rango};
    use crate::runtime::permissions::CapacidadesConcedidas;
    use crate::runtime::value::ZorVal;

    #[test]
    fn longitud_cuenta_caracteres_unicode_y_elementos() {
        assert_eq!(
            longitud(&ZorVal::Texto("año".to_string())).expect("válido"),
            ZorVal::Entero(3)
        );
        assert_eq!(
            longitud(&ZorVal::Lista(vec![ZorVal::Entero(1)])).expect("válido"),
            ZorVal::Entero(1)
        );
        assert_eq!(longitud(&ZorVal::Entero(1)).unwrap_err().categoria, "tipos");
    }

    #[test]
    fn rango_es_semiabierto_y_vacio_si_no_crece() {
        assert_eq!(
            rango(&ZorVal::Entero(0), &ZorVal::Entero(3)).expect("válido"),
            ZorVal::Lista(vec![
                ZorVal::Entero(0),
                ZorVal::Entero(1),
                ZorVal::Entero(2)
            ])
        );
        assert_eq!(
            rango(&ZorVal::Entero(3), &ZorVal::Entero(3)).expect("válido"),
            ZorVal::Lista(vec![])
        );
        assert_eq!(
            rango(&ZorVal::Entero(5), &ZorVal::Entero(1)).expect("válido"),
            ZorVal::Lista(vec![])
        );
    }

    #[test]
    fn rango_enorme_es_error_de_limite() {
        let error = rango(&ZorVal::Entero(0), &ZorVal::Entero(i64::MAX)).unwrap_err();
        assert_eq!(error.categoria, "limite");
        assert!(error.capturable);
    }

    #[test]
    fn tiempo_actual_exige_capacidad_concedida() {
        let ninguna = CapacidadesConcedidas::ninguna();
        assert_eq!(
            comprobar_tiempo_actual(&ninguna).unwrap_err().categoria,
            "capacidad"
        );
        let mut concedidas = CapacidadesConcedidas::ninguna();
        concedidas.conceder("tiempo.consultar");
        comprobar_tiempo_actual(&concedidas).expect("concedida");
    }
}
