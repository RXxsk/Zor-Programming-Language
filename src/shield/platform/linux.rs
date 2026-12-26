//! Adaptador Linux para Zor Shield (Etapa 5).
//!
//! Lo que este adaptador aplica de verdad, sin `unsafe` y sin
//! dependencias externas: proceso hijo separado, entorno limpio,
//! directorio de trabajo controlado y vacío, tuberías IPC
//! validadas y límites del supervisor (tiempo, salida, mensajes y
//! memoria residente observada vía `/proc`).
//!
//! Lo que **no** aplica: namespaces, seccomp ni Landlock. Aplicarlos
//! exige llamadas al sistema que la biblioteca estándar de Rust no
//! expone y `unsafe` está prohibido en `zorc`; sin dependencias
//! revisadas no se simula ese aislamiento. La detección siguiente
//! solo informa de su presencia en el host; no los activa. Por
//! tanto, en Linux el aislamiento de esta etapa es separación de
//! proceso con broker, no una frontera fuerte frente a código
//! nativo comprometido dentro del trabajador (véase
//! `docs/ETAPA_5.md`).

use super::CapacidadesPlataforma;
use std::path::Path;

/// Capacidades reales del adaptador Linux en este host.
#[must_use]
pub fn capacidades() -> CapacidadesPlataforma {
    let mut controles = vec![
        "proceso separado",
        "entorno limpio",
        "directorio de trabajo controlado",
        "broker de capacidades por IPC validado",
        "límites de tiempo, salida y mensajes del supervisor",
        "memoria residente observada vía /proc",
    ];
    if Path::new("/sys/kernel/security/landlock").exists() {
        controles.push("Landlock detectado en el host, no aplicado");
    }
    if std::fs::read_to_string("/proc/sys/kernel/unprivileged_userns_clone")
        .is_ok_and(|valor| valor.trim() == "1")
    {
        controles.push("namespaces de usuario permitidos en el host, no aplicados");
    }
    CapacidadesPlataforma {
        plataforma: "linux",
        proceso_separado: true,
        aislamiento_fuerte: false,
        controles,
        no_implementado: "namespaces, seccomp y Landlock no se aplican en esta etapa (sin unsafe ni dependencias); no hay frontera fuerte frente a código nativo comprometido",
    }
}

/// Memoria residente del proceso hijo en bytes, vía
/// `/proc/<pid>/status` (`VmRSS`). `None` si no se puede leer (el
/// proceso ya terminó o el host no expone `/proc`).
#[must_use]
pub fn memoria_residente_bytes(pid: u32) -> Option<u64> {
    let estado = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    for linea in estado.lines() {
        if let Some(resto) = linea.strip_prefix("VmRSS:") {
            let kib: u64 = resto.split_whitespace().next()?.parse().ok()?;
            return Some(kib * 1024);
        }
    }
    None
}
