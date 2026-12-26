//! Broker de capacidades de mínimo privilegio (Etapa 5, Zor Shield).
//!
//! El broker vive en el proceso supervisor. El trabajador no recibe
//! ninguna capacidad implícita: cada operación con capacidad llega
//! como petición IPC y el broker la autoriza una a una contra la
//! política efectiva, que es la intersección de lo **declarado** en
//! el manifiesto y lo **concedido** por el entorno (especificación
//! §11.1: declarar no es conceder).
//!
//! Hoy la única API de lenguaje con capacidad es `tiempo_actual`
//! (`tiempo.consultar`, §13), y es la única operación que el broker
//! atiende. Cualquier otra capacidad —conocida o no, declarada o no,
//! concedida o no— se deniega: archivos, red, cámara, micrófono,
//! pantalla y procesos no tienen API en el lenguaje hasta la Etapa
//! 6, y el broker no inventa endpoints. No hay handles de
//! dispositivos que conservar todavía; cuando existan APIs, vivirán
//! aquí, en el supervisor, nunca en el trabajador.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::capabilities::{Manifiesto, CAPACIDADES_CONOCIDAS};

/// Capacidades que exigen aislamiento fuerte del sistema operativo
/// (especificación §12.2). Si la política efectiva las incluye y la
/// plataforma no puede aplicar ese aislamiento, el supervisor falla
/// de forma cerrada antes de ejecutar nada.
pub const EXIGEN_AISLAMIENTO_FUERTE: &[&str] = &[
    "camara.capturar",
    "microfono.capturar",
    "red.conectar",
    "proceso.crear",
];

/// Política efectiva de una ejecución aislada: declarado ∩ concedido,
/// con las restricciones declaradas y los límites del manifiesto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Politica {
    declaradas: BTreeSet<String>,
    concedidas: BTreeSet<String>,
    efectivas: BTreeSet<String>,
    restricciones: BTreeMap<String, String>,
    limite_tiempo_ms: Option<u64>,
    limite_memoria_bytes: Option<u64>,
}

impl Politica {
    /// Construye la política desde el manifiesto analizado (o
    /// ninguno: sin manifiesto no se declara nada) y el conjunto de
    /// capacidades que el entorno concede explícitamente.
    #[must_use]
    pub fn nueva(manifiesto: Option<&Manifiesto>, concedidas: BTreeSet<String>) -> Self {
        let mut declaradas = BTreeSet::new();
        let mut restricciones = BTreeMap::new();
        let mut limite_tiempo_ms: Option<u64> = None;
        let mut limite_memoria_bytes: Option<u64> = None;
        if let Some(manifiesto) = manifiesto {
            for modulo in &manifiesto.modulos {
                for permiso in &modulo.permisos {
                    declaradas.insert(permiso.capacidad.clone());
                    if let Some(restriccion) = &permiso.restriccion {
                        restricciones.insert(permiso.capacidad.clone(), restriccion.clone());
                    }
                }
                for limite in &modulo.limites {
                    // Los límites son techos (§11.3): manda el menor
                    // declarado entre módulos.
                    match (limite.clase.as_str(), limite.unidad.as_str()) {
                        ("tiempo", "s") => {
                            let ms = u64::try_from(limite.valor).unwrap_or(u64::MAX) * 1000;
                            limite_tiempo_ms =
                                Some(limite_tiempo_ms.map_or(ms, |actual| actual.min(ms)));
                        }
                        ("tiempo", "ms") => {
                            let ms = u64::try_from(limite.valor).unwrap_or(u64::MAX);
                            limite_tiempo_ms =
                                Some(limite_tiempo_ms.map_or(ms, |actual| actual.min(ms)));
                        }
                        ("memoria", "MB") => {
                            let bytes =
                                u64::try_from(limite.valor).unwrap_or(u64::MAX) * 1024 * 1024;
                            limite_memoria_bytes = Some(
                                limite_memoria_bytes.map_or(bytes, |actual| actual.min(bytes)),
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
        let efectivas = declaradas.intersection(&concedidas).cloned().collect();
        Self {
            declaradas,
            concedidas,
            efectivas,
            restricciones,
            limite_tiempo_ms,
            limite_memoria_bytes,
        }
    }

    /// Si la capacidad está declarada en el manifiesto.
    #[must_use]
    pub fn declarada(&self, capacidad: &str) -> bool {
        self.declaradas.contains(capacidad)
    }

    /// Si el entorno concedió la capacidad.
    #[must_use]
    pub fn concedida(&self, capacidad: &str) -> bool {
        self.concedidas.contains(capacidad)
    }

    /// Si la capacidad es efectiva: declarada **y** concedida.
    #[must_use]
    pub fn efectiva(&self, capacidad: &str) -> bool {
        self.efectivas.contains(capacidad)
    }

    /// Capacidades efectivas de la política.
    #[must_use]
    pub fn efectivas(&self) -> &BTreeSet<String> {
        &self.efectivas
    }

    /// Restricción declarada para una capacidad (`en`/`a`), si la hay.
    #[must_use]
    pub fn restriccion(&self, capacidad: &str) -> Option<&str> {
        self.restricciones.get(capacidad).map(String::as_str)
    }

    /// Techo de tiempo del manifiesto, en milisegundos, si se declaró.
    #[must_use]
    pub const fn limite_tiempo_ms(&self) -> Option<u64> {
        self.limite_tiempo_ms
    }

    /// Techo de memoria del manifiesto, en bytes, si se declaró.
    #[must_use]
    pub const fn limite_memoria_bytes(&self) -> Option<u64> {
        self.limite_memoria_bytes
    }

    /// Capacidades efectivas que exigen aislamiento fuerte (§12.2).
    #[must_use]
    pub fn efectivas_que_exigen_aislamiento_fuerte(&self) -> Vec<&str> {
        EXIGEN_AISLAMIENTO_FUERTE
            .iter()
            .copied()
            .filter(|capacidad| self.efectiva(capacidad))
            .collect()
    }
}

/// Broker que atiende peticiones de capacidad del trabajador.
///
/// Solo atiende `tiempo.consultar` / `tiempo_actual` cuando es
/// efectiva. Todo lo demás se deniega con error tipado de categoría
/// `capacidad`, sin efectos laterales.
#[derive(Debug, Clone)]
pub struct Broker {
    politica: Politica,
    reloj_fijo_millis: Option<i64>,
    atendidas: u64,
    denegadas: u64,
}

impl Broker {
    /// Broker con la política efectiva dada y el reloj real.
    #[must_use]
    pub fn nuevo(politica: Politica) -> Self {
        Self {
            politica,
            reloj_fijo_millis: None,
            atendidas: 0,
            denegadas: 0,
        }
    }

    /// Broker con reloj fijo, para pruebas deterministas.
    #[must_use]
    pub fn con_reloj_fijo(mut self, ahora_millis: i64) -> Self {
        self.reloj_fijo_millis = Some(ahora_millis);
        self
    }

    /// Política efectiva que aplica este broker.
    #[must_use]
    pub const fn politica(&self) -> &Politica {
        &self.politica
    }

    /// Peticiones atendidas con éxito.
    #[must_use]
    pub const fn atendidas(&self) -> u64 {
        self.atendidas
    }

    /// Peticiones denegadas.
    #[must_use]
    pub const fn denegadas(&self) -> u64 {
        self.denegadas
    }

    /// Atiende una operación de capacidad pedida por el trabajador.
    ///
    /// Devuelve el valor de la operación o un error tipado
    /// `(categoría, mensaje)` que el trabajador convierte en el
    /// error de ejecución del programa. Denegar nunca tiene efectos:
    /// no se abre ningún archivo, conexión ni dispositivo.
    ///
    /// # Errors
    ///
    /// Error tipado `(categoría, mensaje)` si la operación no es la
    /// única atendida en esta etapa o la capacidad no es efectiva.
    pub fn atender(&mut self, capacidad: &str, operacion: &str) -> Result<i64, (String, String)> {
        let resultado = self.atender_inner(capacidad, operacion);
        if resultado.is_ok() {
            self.atendidas += 1;
        } else {
            self.denegadas += 1;
        }
        resultado
    }

    fn atender_inner(&self, capacidad: &str, operacion: &str) -> Result<i64, (String, String)> {
        let denegar = |mensaje: String| Err(("capacidad".to_string(), mensaje));
        if !CAPACIDADES_CONOCIDAS.contains(&capacidad) {
            return denegar(format!("capacidad desconocida: «{capacidad}»"));
        }
        if capacidad != "tiempo.consultar" || operacion != "tiempo_actual" {
            return denegar(format!(
                "la operación {capacidad}/{operacion} no tiene API en esta etapa y el broker la deniega"
            ));
        }
        if !self.politica.declarada(capacidad) {
            return denegar(format!(
                "«tiempo_actual» requiere la capacidad {capacidad}, no declarada en el manifiesto"
            ));
        }
        if !self.politica.concedida(capacidad) {
            return denegar(format!(
                "«tiempo_actual» requiere la capacidad {capacidad}, declarada pero no concedida"
            ));
        }
        Ok(self.ahora_millis())
    }

    fn ahora_millis(&self) -> i64 {
        if let Some(fijo) = self.reloj_fijo_millis {
            return fijo;
        }
        let ahora = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(ahora.as_millis()).unwrap_or(i64::MAX)
    }
}

#[cfg(test)]
mod pruebas {
    use super::{Broker, Politica};
    use crate::capabilities::analizar_manifiesto;
    use std::collections::BTreeSet;

    fn conjunto(capacidades: &[&str]) -> BTreeSet<String> {
        capacidades.iter().map(|c| (*c).to_string()).collect()
    }

    fn manifiesto_tiempo() -> crate::capabilities::Manifiesto {
        analizar_manifiesto(
            "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n        limite tiempo 5 s\n        limite memoria 128 MB\n",
        )
        .expect("manifiesto válido")
    }

    #[test]
    fn efectiva_es_declarada_interseccion_concedida() {
        let manifiesto = manifiesto_tiempo();
        let sin_conceder = Politica::nueva(Some(&manifiesto), conjunto(&[]));
        assert!(sin_conceder.declarada("tiempo.consultar"));
        assert!(!sin_conceder.efectiva("tiempo.consultar"));
        let concedida_sin_declarar = Politica::nueva(None, conjunto(&["tiempo.consultar"]));
        assert!(!concedida_sin_declarar.efectiva("tiempo.consultar"));
        let efectiva = Politica::nueva(Some(&manifiesto), conjunto(&["tiempo.consultar"]));
        assert!(efectiva.efectiva("tiempo.consultar"));
        assert_eq!(efectiva.limite_tiempo_ms(), Some(5000));
        assert_eq!(efectiva.limite_memoria_bytes(), Some(128 * 1024 * 1024));
    }

    #[test]
    fn broker_solo_atiende_tiempo_efectiva() {
        let manifiesto = manifiesto_tiempo();
        let mut broker = Broker::nuevo(Politica::nueva(
            Some(&manifiesto),
            conjunto(&["tiempo.consultar"]),
        ))
        .con_reloj_fijo(1_700_000_000_000);
        assert_eq!(
            broker.atender("tiempo.consultar", "tiempo_actual"),
            Ok(1_700_000_000_000)
        );
        // Operación distinta de la única API: denegada.
        assert_eq!(
            broker
                .atender("tiempo.consultar", "otra")
                .expect_err("deniega")
                .0,
            "capacidad"
        );
        assert_eq!(broker.atendidas(), 1);
        assert_eq!(broker.denegadas(), 1);
    }

    #[test]
    fn broker_deniega_sin_declarar_sin_conceder_y_otras_capacidades() {
        let manifiesto = manifiesto_tiempo();
        // Declarada pero no concedida.
        let mut broker = Broker::nuevo(Politica::nueva(Some(&manifiesto), conjunto(&[])));
        assert!(broker.atender("tiempo.consultar", "tiempo_actual").is_err());
        // Concedida pero no declarada.
        let mut broker = Broker::nuevo(Politica::nueva(None, conjunto(&["tiempo.consultar"])));
        assert!(broker.atender("tiempo.consultar", "tiempo_actual").is_err());
        // Archivos/red/proceso/cámara: denegados aunque se declaren y
        // se concedan, porque no hay API en esta etapa.
        let manifiesto_amplio = analizar_manifiesto(
            "aplicacion \"X\"\n    modulo M\n        proceso aislado\n        permitir archivos.leer en \"datos\"\n        permitir red.conectar a \"api.ejemplo.com\"\n        permitir proceso.crear\n        permitir camara.capturar\n",
        )
        .expect("manifiesto válido");
        let mut broker = Broker::nuevo(Politica::nueva(
            Some(&manifiesto_amplio),
            conjunto(&[
                "archivos.leer",
                "red.conectar",
                "proceso.crear",
                "camara.capturar",
            ]),
        ));
        for (capacidad, operacion) in [
            ("archivos.leer", "leer"),
            ("red.conectar", "conectar"),
            ("proceso.crear", "crear"),
            ("camara.capturar", "capturar"),
            ("inventada.total", "hacer"),
        ] {
            let error = broker.atender(capacidad, operacion).expect_err("deniega");
            assert_eq!(error.0, "capacidad", "{capacidad}");
        }
        assert_eq!(broker.atendidas(), 0);
        // Y la política marca las que exigen aislamiento fuerte.
        assert_eq!(
            broker
                .politica()
                .efectivas_que_exigen_aislamiento_fuerte()
                .len(),
            3,
            "red, proceso y cámara; archivos no está en §12.2"
        );
    }
}
