//! Adaptadores de plataforma para Zor Shield (Etapa 5).
//!
//! Cada adaptador declara qué controles aplica de verdad en su
//! sistema operativo y cuáles no. Desde 0.9.0, con dependencias
//! revisadas, el adaptador Linux aplica sandbox del SO al
//! trabajador (Landlock + seccomp) cuando el kernel lo ofrece; los
//! de Windows y macOS siguen sin sandbox (`AppContainer`/sandbox de
//! macOS no implementados ni probados aquí) y lo declaran. En todas
//! las plataformas hay separación de proceso con entorno limpio,
//! directorio controlado, broker por IPC validado y límites del
//! supervisor. Si una ejecución exige aislamiento fuerte y la
//! plataforma no lo aplica de verdad, el supervisor falla de forma
//! cerrada antes de ejecutar nada (degradación segura).

#[cfg(target_os = "linux")]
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
    /// Si se aplica aislamiento fuerte del sistema operativo:
    /// `true` solo en Linux con Landlock utilizable (el trabajador
    /// reporta además lo realmente aplicado en su saludo IPC).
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
pub fn preparar_comando(
    comando: &mut Command,
    directorio: &Path,
    nonce: &str,
    exigir_aislamiento_fuerte: bool,
) {
    comando
        .current_dir(directorio)
        .env_clear()
        .env(crate::shield::VARIABLE_NONCE, nonce)
        .env(
            crate::shield::VARIABLE_EXIGIR_FUERTE,
            if exigir_aislamiento_fuerte { "1" } else { "0" },
        )
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
}

/// Aplica el sandbox del SO al proceso trabajador actual, antes de
/// ejecutar código Zor, y devuelve su nombre (`landlock+seccomp` en
/// Linux con soporte). En plataformas sin sandbox devuelve error:
/// el llamante degrada reportando `ninguno` o falla cerrado si se
/// exigía aislamiento fuerte.
///
/// # Errores
///
/// Mensaje en español si el sandbox no se pudo aplicar entero.
#[allow(clippy::missing_errors_doc)]
pub fn aplicar_sandbox(directorio_controlado: &Path) -> Result<&'static str, String> {
    #[cfg(target_os = "linux")]
    {
        linux::aplicar_sandbox(directorio_controlado)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = directorio_controlado;
        Err("sin sandbox del SO en esta plataforma".to_string())
    }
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
    fn el_adaptador_declara_su_aislamiento_sin_fingir() {
        let capacidades = capacidades();
        assert!(capacidades.proceso_separado);
        assert_ne!(capacidades.no_implementado, "");
        // Solo Linux con Landlock utilizable declara aislamiento
        // fuerte; el resto, nunca.
        #[cfg(not(target_os = "linux"))]
        assert!(!capacidades.aislamiento_fuerte);
        #[cfg(target_os = "linux")]
        if capacidades.aislamiento_fuerte {
            assert!(
                capacidades
                    .controles
                    .iter()
                    .any(|control| control.contains("Landlock")),
                "aislamiento fuerte declarado sin Landlock: {capacidades:?}"
            );
        }
    }
}
