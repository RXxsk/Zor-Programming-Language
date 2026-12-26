//! Adaptador Windows para Zor Shield (Etapa 5).
//!
//! Estado honesto: **no implementado ni probado** en esta etapa. El
//! supervisor usa solo la biblioteca estándar, así que la separación
//! de proceso, el entorno limpio, el directorio controlado, el IPC
//! validado y los límites de tiempo/salida/mensajes son portables a
//! Windows por construcción, pero `AppContainer`, ACL y Job Objects
//! no se aplican y nadie ha ejecutado esta etapa en Windows. Si se
//! exige aislamiento fuerte, el supervisor falla de forma cerrada
//! también aquí: nunca se finge un sandbox.

use super::CapacidadesPlataforma;

/// Capacidades del adaptador Windows: detección y degradación
/// segura, sin controles nativos aplicados.
#[must_use]
pub fn capacidades() -> CapacidadesPlataforma {
    CapacidadesPlataforma {
        plataforma: "windows",
        proceso_separado: true,
        aislamiento_fuerte: false,
        controles: vec![
            "proceso separado",
            "entorno limpio",
            "directorio de trabajo controlado",
            "broker de capacidades por IPC validado",
            "límites de tiempo, salida y mensajes del supervisor",
        ],
        no_implementado:
            "AppContainer, ACL y Job Objects no implementados ni probados en Windows en esta etapa",
    }
}

/// Sin lectura de memoria residente en esta etapa: el límite de
/// memoria del manifiesto no se aplica en Windows todavía.
#[must_use]
pub const fn memoria_residente_bytes(_pid: u32) -> Option<u64> {
    None
}
