//! Adaptadores de plataforma para Zor Shield (Etapa 5).
//!
//! Cada adaptador declara qué controles aplica de verdad en su
//! sistema operativo y cuáles no. En esta etapa ningún adaptador
//! aplica aislamiento fuerte del sistema operativo (namespaces,
//! seccomp, Landlock, `AppContainer`, sandbox de macOS): hacerlo sin
//! `unsafe` ni dependencias revisadas no es viable desde la
//! biblioteca estándar, y simularlo sería exactamente lo que la
//! especificación §12.2 y `docs/SEGURIDAD.md` prohíben. Lo que sí
//! hay en todas las plataformas es separación de proceso con
//! entorno limpio, directorio controlado, broker por IPC validado y
//! límites del supervisor. Si una ejecución exige aislamiento
//! fuerte, el supervisor falla de forma cerrada antes de ejecutar
//! nada (degradación segura).

pub mod linux;
pub mod macos;
pub mod windows;

use std::path::Path;
use std::process::Command;

/// Qué aislamiento puede aplicar de verdad el adaptador de esta
/// plataforma en esta etapa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapacidadesPlataforma {
    /// Nombre de la plataforma: `linux`, `windows`, `macos` u otra.
    pub plataforma: &'static str,
    /// Si el trabajador corre en un proceso separado del supervisor.
    pub proceso_separado: bool,
    /// Si se aplica aislamiento fuerte del sistema operativo. En
    /// esta etapa es `false` en todas las plataformas.
    pub aislamiento_fuerte: bool,
    /// Controles realmente aplicados.
    pub controles: Vec<&'static str>,
    /// Qué no está implementado, dicho sin exagerar.
    pub no_implementado: &'static str,
}

/// Capacidades del adaptador de la plataforma actual.
#[must_use]
pub fn capacidades() -> CapacidadesPlataforma {
    #[cfg(target_os = "linux")]
    {
        linux::capacidades()
    }
    #[cfg(target_os = "windows")]
    {
        windows::capacidades()
    }
    #[cfg(target_os = "macos")]
    {
        macos::capacidades()
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        CapacidadesPlataforma {
            plataforma: "otra",
            proceso_separado: true,
            aislamiento_fuerte: false,
            controles: vec![
                "proceso separado",
                "entorno limpio",
                "directorio de trabajo controlado",
                "broker de capacidades por IPC validado",
                "límites de tiempo, salida y mensajes del supervisor",
            ],
            no_implementado: "sin adaptador de sandbox para esta plataforma en esta etapa",
        }
    }
}

/// Prepara el comando del trabajador: entorno limpio (solo el nonce
/// de sesión), directorio de trabajo controlado y tuberías. Sin
/// variables heredadas: el trabajador no recibe `HOME`, credenciales
/// ni rutas del supervisor por el entorno.
pub fn preparar_comando(comando: &mut Command, directorio: &Path, nonce: &str) {
    comando
        .current_dir(directorio)
        .env_clear()
        .env(crate::shield::VARIABLE_NONCE, nonce)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
}

/// Memoria residente del hijo en bytes si la plataforma la expone
/// (hoy solo Linux, vía `/proc`); `None` en el resto.
#[must_use]
pub fn memoria_residente_bytes(pid: u32) -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        linux::memoria_residente_bytes(pid)
    }
    #[cfg(target_os = "windows")]
    {
        windows::memoria_residente_bytes(pid)
    }
    #[cfg(target_os = "macos")]
    {
        macos::memoria_residente_bytes(pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = pid;
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::capacidades;

    #[test]
    fn ningun_adaptador_finge_aislamiento_fuerte() {
        let capacidades = capacidades();
        assert!(capacidades.proceso_separado);
        assert!(
            !capacidades.aislamiento_fuerte,
            "en la Etapa 5 ningún adaptador aplica sandbox del SO"
        );
        assert_ne!(capacidades.no_implementado, "");
    }
}
