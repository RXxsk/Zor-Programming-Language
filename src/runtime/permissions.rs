//! Permisos del runtime: capacidades concedidas explícitamente
//! (Etapa 3).
//!
//! Implementa la denegación por defecto de la especificación §11.1 en
//! tiempo de ejecución: declarar una capacidad en el manifiesto no la
//! concede. El entorno que ejecuta el programa decide qué capacidades
//! concede, pasándolas de forma explícita en
//! [`CapacidadesConcedidas`]; por defecto no se concede ninguna. La
//! única entrada/salida sin capacidad es la consola del módulo
//! principal (`mostrar` y `pedir`, §11.1).
//!
//! Esto por sí solo no es Zor Shield (Etapa 5, `crate::shield`): es
//! la comprobación en proceso, sin broker, IPC ni sandbox del
//! sistema operativo, de que una API
//! con capacidad solo se ejecuta si fue declarada (frontend, Etapa 2)
//! y además concedida aquí.

use std::collections::BTreeSet;

use crate::capabilities::Manifiesto;

/// Conjunto de capacidades que el entorno concede a la ejecución.
///
/// Se construye vacío (denegación por defecto) y se concede capacidad
/// a capacidad, o de una vez desde un manifiesto cuando el entorno
/// decide conceder todo lo declarado con
/// [`CapacidadesConcedidas::desde_manifiesto`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CapacidadesConcedidas {
    concedidas: BTreeSet<String>,
}

impl CapacidadesConcedidas {
    /// Ninguna capacidad concedida: el estado por defecto (§11.1).
    #[must_use]
    pub fn ninguna() -> Self {
        Self::default()
    }

    /// Concede una capacidad, p. ej. `tiempo.consultar`.
    pub fn conceder(&mut self, capacidad: &str) {
        self.concedidas.insert(capacidad.to_string());
    }

    /// Concede todas las capacidades declaradas en el manifiesto.
    ///
    /// Es la decisión explícita del entorno de ejecución, no una
    /// consecuencia automática de declararlas: sin esta llamada, una
    /// capacidad declarada pero no concedida falla en ejecución con
    /// un error tipado de categoría `capacidad` (§11.1).
    #[must_use]
    pub fn desde_manifiesto(manifiesto: &Manifiesto) -> Self {
        let mut capacidades = Self::ninguna();
        for modulo in &manifiesto.modulos {
            for permiso in &modulo.permisos {
                capacidades.conceder(&permiso.capacidad);
            }
        }
        capacidades
    }

    /// Si la capacidad está concedida para esta ejecución.
    #[must_use]
    pub fn permite(&self, capacidad: &str) -> bool {
        self.concedidas.contains(capacidad)
    }
}

#[cfg(test)]
mod pruebas {
    use super::CapacidadesConcedidas;
    use crate::capabilities::analizar_manifiesto;

    #[test]
    fn por_defecto_no_se_concede_nada() {
        let capacidades = CapacidadesConcedidas::ninguna();
        assert!(!capacidades.permite("tiempo.consultar"));
        assert!(!capacidades.permite("archivos.leer"));
    }

    #[test]
    fn conceder_es_explicito_y_por_capacidad() {
        let mut capacidades = CapacidadesConcedidas::ninguna();
        capacidades.conceder("tiempo.consultar");
        assert!(capacidades.permite("tiempo.consultar"));
        assert!(!capacidades.permite("red.conectar"));
    }

    #[test]
    fn desde_manifiesto_concede_lo_declarado() {
        let manifiesto = analizar_manifiesto(
            "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n",
        )
        .expect("manifiesto válido");
        let capacidades = CapacidadesConcedidas::desde_manifiesto(&manifiesto);
        assert!(capacidades.permite("tiempo.consultar"));
        assert!(!capacidades.permite("camara.capturar"));
    }
}
