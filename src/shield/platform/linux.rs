//! Adaptador Linux para Zor Shield: sandbox del SO con Landlock y
//! seccomp (cierre de parciales, `zorc` 0.9.0).
//!
//! Antes de ejecutar código Zor, el trabajador se restringe a sí
//! mismo con bibliotecas revisadas (`landlock` y `seccompiler`, ver
//! `docs/DEPENDENCIAS.md`):
//!
//! - **Landlock**: sistema de archivos restringido al directorio de
//!   trabajo controlado y vacío del trabajador. Leer o escribir
//!   fuera (p. ej. `/etc/passwd` o el proyecto) lo deniega el
//!   kernel, aunque el broker también lo deniegue: el hijo nunca
//!   necesita tocar el disco, las operaciones con capacidad las hace
//!   el supervisor.
//! - **seccomp**: lista blanca mínima de llamadas al sistema para
//!   ejecutar el intérprete (hilos, memoria, tuberías IPC, reloj y
//!   aleatorio). Abrir archivos, crear sockets, conectar, ejecutar
//!   procesos o trazar quedan fuera y devuelven `EPERM`.
//!
//! Solo se declara aislamiento fuerte cuando ambas capas se aplican
//! y Landlock queda `FullyEnforced`; en kernels sin Landlock el
//! trabajador lo reporta como `ninguno` y, si la ejecución exige
//! aislamiento fuerte, falla de forma cerrada antes de ejecutar
//! nada. Esto no es una auditoría ni protege contra fallos del
//! kernel; Windows y macOS siguen sin sandbox.

use std::path::Path;

use super::CapacidadesPlataforma;

/// Si el kernel ofrece Landlock utilizable (se puede crear un
/// ruleset sin restringir aún este proceso).
fn landlock_disponible() -> bool {
    use landlock::{Access as _, AccessFs, RulesetAttr as _};
    landlock::Ruleset::default()
        .handle_access(AccessFs::from_all(landlock::ABI::V1))
        .and_then(landlock::Ruleset::create)
        .is_ok()
}

/// Capacidades reales del adaptador Linux en este host.
#[must_use]
pub fn capacidades() -> CapacidadesPlataforma {
    let fuerte = landlock_disponible();
    let mut controles = vec![
        "proceso separado",
        "entorno limpio",
        "directorio de trabajo controlado",
        "broker de capacidades por IPC validado",
        "límites de tiempo, salida y mensajes del supervisor",
        "memoria residente observada vía /proc",
    ];
    if fuerte {
        controles.push("Landlock: sistema de archivos restringido al directorio controlado");
        controles.push("seccomp: lista blanca mínima de llamadas al sistema");
    }
    CapacidadesPlataforma {
        plataforma: "linux",
        proceso_separado: true,
        aislamiento_fuerte: fuerte,
        controles,
        no_implementado: if fuerte {
            "sin namespaces de red/usuario ni cgroups; el sandbox es Landlock+seccomp sobre el trabajador"
        } else {
            "el kernel no ofrece Landlock utilizable: sin sandbox del SO en este host"
        },
    }
}

/// Aplica Landlock y seccomp al proceso trabajador actual, antes de
/// ejecutar código Zor. Devuelve el nombre del sandbox aplicado
/// (`landlock+seccomp`) o el motivo si no se pudo aplicar entero;
/// en ese caso el llamante decide entre degradar (reportando
/// `ninguno`) o fallar cerrado si se exigía aislamiento fuerte.
///
/// # Errores
///
/// Mensaje en español si Landlock no queda totalmente aplicado o si
/// seccomp no se puede instalar.
#[allow(clippy::missing_errors_doc)]
pub fn aplicar_sandbox(directorio_controlado: &Path) -> Result<&'static str, String> {
    aplicar_landlock(directorio_controlado)?;
    aplicar_seccomp()?;
    Ok("landlock+seccomp")
}

fn aplicar_landlock(directorio_controlado: &Path) -> Result<(), String> {
    use landlock::{
        path_beneath_rules, Access as _, AccessFs, RulesetAttr as _, RulesetCreatedAttr as _,
        RulesetStatus,
    };
    let abi = landlock::ABI::V1;
    let estado = landlock::Ruleset::default()
        .handle_access(AccessFs::from_all(abi))
        .map_err(|fallo| format!("Landlock no disponible: {fallo}"))?
        .create()
        .map_err(|fallo| format!("Landlock no disponible: {fallo}"))?
        // Solo el directorio controlado y vacío del trabajador; ni
        // siquiera /dev: el aleatorio y el reloj no abren archivos.
        .add_rules(path_beneath_rules(
            [directorio_controlado],
            AccessFs::from_all(abi),
        ))
        .map_err(|fallo| format!("Landlock no pudo crear la regla del directorio: {fallo}"))?
        .restrict_self()
        .map_err(|fallo| format!("Landlock no se pudo aplicar: {fallo}"))?;
    if estado.ruleset != RulesetStatus::FullyEnforced {
        return Err(format!(
            "Landlock no quedó totalmente aplicado ({:?}); kernel sin soporte completo",
            estado.ruleset
        ));
    }
    Ok(())
}

fn aplicar_seccomp() -> Result<(), String> {
    use seccompiler::{SeccompAction, SeccompFilter};
    // Lista blanca mínima para el intérprete: tuberías IPC, hilos y
    // canales (futex/clone), memoria del asignador, reloj, aleatorio
    // seguro y salida. Fuera quedan open/openat, socket/connect,
    // execve, fork, ptrace, mount y todo lo demás: EPERM.
    let permitidas: &[i64] = &[
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_close,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_futex,
        libc::SYS_mmap,
        libc::SYS_munmap,
        libc::SYS_mprotect,
        libc::SYS_brk,
        libc::SYS_madvise,
        libc::SYS_mremap,
        libc::SYS_clone,
        libc::SYS_clone3,
        libc::SYS_set_tid_address,
        libc::SYS_set_robust_list,
        libc::SYS_rseq,
        libc::SYS_sched_yield,
        libc::SYS_clock_gettime,
        libc::SYS_getrandom,
        libc::SYS_sigaltstack,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_restart_syscall,
        libc::SYS_nanosleep,
        libc::SYS_clock_nanosleep,
        libc::SYS_gettid,
        libc::SYS_getpid,
        libc::SYS_tgkill,
        libc::SYS_ioctl,
        libc::SYS_fcntl,
        libc::SYS_dup,
        libc::SYS_prctl,
        libc::SYS_seccomp,
    ];
    let reglas = permitidas
        .iter()
        .map(|syscall| (*syscall, Vec::new()))
        .collect();
    // SeccompFilter::new(reglas, acción_si_no_coincide,
    // acción_si_coincide, arquitectura): la lista es blanca, así
    // que coincidir permite y no coincidir devuelve EPERM (1), sin
    // matar el proceso, para que el intento falle con error.
    let filtro: seccompiler::BpfProgram = SeccompFilter::new(
        reglas,
        SeccompAction::Errno(1),
        SeccompAction::Allow,
        std::env::consts::ARCH
            .try_into()
            .map_err(|_| "arquitectura no admitida por seccomp".to_string())?,
    )
    .map_err(|fallo| format!("seccomp no se pudo construir: {fallo}"))?
    .try_into()
    .map_err(|fallo| format!("seccomp no se pudo compilar: {fallo}"))?;
    seccompiler::apply_filter(&filtro)
        .map_err(|fallo| format!("seccomp no se pudo aplicar: {fallo}"))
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
