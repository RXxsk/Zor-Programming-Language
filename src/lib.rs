//! Zor: biblioteca del compilador `zorc`.
//!
//! Etapa 6: frontend seguro (Etapa 2), runtime intérprete
//! (Etapa 3), backend con generación de Rust seguro y CLI
//! (`nuevo`, `compilar`, `ejecutar`, `paquetes`, `sbom`,
//! `--version`, Etapa 4), Zor Shield (Etapa 5: supervisor, broker
//! de capacidades e IPC validado, en [`shield`]) y biblioteca y
//! cadena de suministro (Etapa 6: archivos delimitados y HTTP/HTTPS
//! en [`biblioteca`], paquetes locales con `zor.lock` firmado y SBOM
//! en [`paquetes`], criptografía en [`cripto`] y dependencias
//! revisadas desde 0.9.0), calidad (Etapa 7: fuzzing determinista en
//! [`fuzzing`] y auditoría interna; la externa sigue pendiente),
//! Zor Studio en la rama (Etapa 8, en [`studio`]) y distribución
//! local (Etapa 9, en [`distribucion`]: paquete determinista
//! firmado, instalación verificada y actualizaciones firmadas, sin
//! publicar nada) implementados según la especificación
//! formal de la Etapa 1 (`docs/ESPECIFICACION.md`). La API de
//! ejecución vive en [`runtime`] y la de generación en [`codegen`].
//! Zor Shield separa el programa en un proceso hijo con broker y
//! límites del supervisor; en Linux con Landlock aplica además
//! sandbox del SO (Landlock y seccomp), y en Windows/macOS no hay
//! sandbox todavía. Un ejecutable generado corre con los permisos
//! del usuario, sin sandbox.
//!
//! Principio de precisión del README: no presentar una característica
//! como implementada, probada o auditada sin evidencia en el repositorio.

#![forbid(unsafe_code)]

pub mod ast;
pub mod biblioteca;
pub mod capabilities;
pub mod codegen;
pub mod cripto;
pub mod dependencias;
pub mod distribucion;
pub mod fuzzing;
pub mod lexer;
pub mod ownership;
pub mod paquetes;
pub mod parser;
pub mod runtime;
pub mod semantic;
pub mod shield;
pub mod studio;

use ast::{Diagnostico, Programa};

/// Versión de la implementación (crate `zorc`).
pub const VERSION_IMPLEMENTACION: &str = "0.11.0";
/// Versión de referencia del diseño del lenguaje Zor.
pub const VERSION_ESPECIFICACION: &str = "3.0.0";

/// Analiza un programa Zor con el frontend completo: lexer, parser,
/// análisis semántico y de tipos, propiedad/préstamos y capacidades con
/// denegación por defecto (sin manifiesto, ninguna capacidad).
///
/// Devuelve el AST si el programa es válido según la especificación.
///
/// # Errores
///
/// Devuelve los diagnósticos de la primera fase que falle, con
/// categoría, mensaje, línea y columna.
#[allow(clippy::missing_errors_doc)]
pub fn analizar(fuente: &str) -> Result<Programa, Vec<Diagnostico>> {
    analizar_con_manifiesto(fuente, None)
}

/// Como [`analizar`], pero con el contenido de un `manifiesto.zor` que
/// declara las capacidades solicitadas (especificación §11).
///
/// # Errores
///
/// Devuelve los diagnósticos del manifiesto si es inválido, o los de la
/// primera fase del frontend que falle.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_con_manifiesto(
    fuente: &str,
    manifiesto: Option<&str>,
) -> Result<Programa, Vec<Diagnostico>> {
    let manifiesto = match manifiesto {
        Some(texto) => Some(capabilities::analizar_manifiesto(texto)?),
        None => None,
    };
    let programa = parser::analizar_sintaxis(fuente)?;
    semantic::analizar_semantica(&programa)?;
    ownership::analizar_propiedad(&programa)?;
    capabilities::comprobar_capacidades(&programa, manifiesto.as_ref())?;
    Ok(programa)
}

/// Cadena de versión que muestra `zorc --version`.
#[must_use]
pub fn version() -> String {
    format!("zorc {VERSION_IMPLEMENTACION} (especificación Zor {VERSION_ESPECIFICACION})")
}

/// Texto de ayuda de la CLI (Etapas 4–6; calidad en la Etapa 7).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn ayuda() -> &'static str {
    "zorc — compilador de Zor

Uso:
    zorc --version
    zorc --help
    zorc nuevo <nombre>
    zorc compilar <archivo.zor> [-o <salida>] [--emitir-rust <ruta>]
                 [--manifiesto <ruta>] [--conceder <capacidad>]...
    zorc ejecutar <archivo.zor> [--manifiesto <ruta>]
                 [--conceder <capacidad>]...
    zorc ejecutar --aislado <archivo.zor> [--manifiesto <ruta>]
                 [--conceder <capacidad>]...
                 [--exigir-aislamiento-fuerte]
                 [--limite-tiempo-ms <ms>]
    zorc paquetes bloquear [directorio]
    zorc paquetes verificar [directorio]
    zorc paquetes firmar [directorio] --clave <ruta>
    zorc paquetes sbom [directorio]
    zorc claves generar <ruta-clave-privada>
    zorc sbom
    zorc formatear <archivo.zor> [--verificar]
    zorc studio <archivo.zor>
    zorc studio --lsp
    zorc distribuir empaquetar [--fuente <dir>] [--salida <dir>]
                 [--clave <ruta>] [--commit <sha>]
                 [--fecha-epoch <segundos>] [--binario <ruta>]
    zorc distribuir verificar <paquete.tar>
                 [--clave-publica <hex>]
    zorc distribuir instalar <paquete.tar> <destino>
                 [--clave-publica <hex>]
    zorc distribuir desinstalar <destino>
    zorc distribuir manifiesto-actualizacion <paquete.tar>
                 --clave <ruta> [--salida <ruta>]
    zorc distribuir verificar-actualizacion <manifiesto>
                 [--clave-publica <hex>]
                 [--version-actual <x.y.z>]

Comandos:
    nuevo       Crea un proyecto nuevo (principal.zor y
                manifiesto.zor) sin sobrescribir nada.
    compilar    Analiza el programa, genera Rust seguro y lo
                compila con rustc a un ejecutable. Sin -o, la
                salida es el nombre del archivo sin extensión, en
                el directorio actual.
    ejecutar    Ejecuta el programa con el runtime intérprete,
                sin compilarlo a ejecutable. Con --aislado corre
                en un proceso hijo separado (Zor Shield): entorno
                limpio, directorio controlado, broker de
                capacidades por IPC validado y límites del
                supervisor de tiempo, salida y mensajes.
    paquetes    Gestor local de paquetes (Etapa 6): bloquear
                genera zor.lock desde las dependencias locales
                del manifiesto.zor, firmar lo firma con Ed25519,
                verificar comprueba integridad y firma, y sbom
                emite el SBOM CycloneDX del proyecto. Sin
                registro remoto ni descargas.
    claves      generar crea una clave privada Ed25519 (permisos
                0600, sin sobrescribir) e imprime la pública.
    sbom        Emite el SBOM CycloneDX de zorc con el árbol
                completo de dependencias revisadas.
    formatear   Formateador oficial (Etapa 8): indentación de 4
                espacios, idempotente. --verificar solo comprueba
                y sale con código 1 si falta formatear.
    studio      Zor Studio en la rama (Etapa 8): editor de
                terminal con consola, diagnósticos y permisos, o
                servidor LSP por stdio con --lsp para editores
                (diagnósticos, hover, completado, definición y
                formateo). No es la IDE gráfica de Main.
    distribuir  Distribución local (Etapa 9), sin publicar nada:
                empaquetar compila en release (o usa --binario) y
                genera un .tar determinista con zorc, licencia,
                ejemplos, SBOM, checksums SHA-256 y firma Ed25519
                si se da --clave; verificar comprueba checksums y
                firma; instalar verifica y extrae en un destino
                nuevo sin tocar el sistema; desinstalar retira una
                instalación local; manifiesto-actualizacion y
                verificar-actualizacion firman y comprueban una
                actualización local, rechazando alteraciones y
                degradaciones de versión. Sin --clave-publica una
                firma válida prueba integridad, no el origen.

Capacidades: si junto al archivo hay un manifiesto.zor, se usa
para declarar capacidades (o el indicado con --manifiesto).
Declarar no concede: ninguna capacidad se concede por defecto;
--conceder la concede de forma explícita (p. ej.
--conceder tiempo.consultar). En modo --aislado la política es
declarado ∩ concedido y cada operación con capacidad pasa por el
broker del supervisor; el proceso hijo no recibe ninguna
capacidad implícita. En Linux con Landlock el hijo se aplica
además sandbox del SO (Landlock y seccomp); en Windows/macOS o
sin Landlock no hay sandbox y --exigir-aislamiento-fuerte falla
de forma cerrada sin ejecutar nada. Un ejecutable generado con
compilar corre con los permisos del usuario, sin Zor Shield, y
rechaza https y la criptografía de forma cerrada.
Biblioteca (Etapa 6): leer_archivo/escribir_archivo solo dentro
de la raíz declarada (archivos.leer/escribir en «...») y
concedida; http_obtener a destinos declarados (red.conectar a
«...») y concedidos, con timeout y límites: http:// en claro y
https:// con TLS verificado (rustls). Criptografía sin capacidad:
resumen_sha256, autenticar_hmac, verificar_hmac, cifrar,
descifrar, generar_clave y aleatorio_seguro. Canales
de concurrencia acotados sin capacidad: crear_canal, enviar
(mueve el valor), recibir y cerrar_canal. Si el manifiesto declara
dependencias locales, ejecutar y compilar exigen un zor.lock
íntegro junto al manifiesto, y «usar <paquete>» importa las tareas
de su principal.zor (un paquete nunca amplía capacidades).

Códigos de salida: 0 éxito; 1 error de análisis, compilación o
ejecución; 2 error de uso."
}

#[cfg(test)]
mod pruebas {
    use super::{
        analizar, analizar_con_manifiesto, ayuda, version, VERSION_ESPECIFICACION,
        VERSION_IMPLEMENTACION,
    };

    #[test]
    fn la_version_indica_implementacion_y_especificacion() {
        assert_eq!(VERSION_IMPLEMENTACION, "0.11.0");
        assert_eq!(VERSION_ESPECIFICACION, "3.0.0");
        assert!(version().contains("zorc 0.11.0"));
        assert!(version().contains("3.0.0"));
    }

    #[test]
    fn la_ayuda_menciona_los_comandos_objetivo() {
        assert!(ayuda().contains("nuevo"));
        assert!(ayuda().contains("compilar"));
        assert!(ayuda().contains("ejecutar"));
    }

    #[test]
    fn la_ayuda_documenta_opciones_y_codigos_de_salida() {
        assert!(ayuda().contains("--conceder"));
        assert!(ayuda().contains("--aislado"));
        assert!(ayuda().contains("--exigir-aislamiento-fuerte"));
        assert!(ayuda().contains("Códigos de salida"));
    }

    #[test]
    fn analizar_acepta_hola_mundo_y_rechaza_errores() {
        analizar("mostrar \"Hola, mundo desde Zor\"\n").expect("válido");
        assert!(analizar("mostrar no_existe\n").is_err());
    }

    #[test]
    fn analizar_con_manifiesto_habilita_tiempo() {
        let fuente = "definir ahora = tiempo_actual()\nmostrar ahora\n";
        assert!(analizar(fuente).is_err());
        let manifiesto = "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n";
        analizar_con_manifiesto(fuente, Some(manifiesto)).expect("con capacidad declarada");
    }
}
