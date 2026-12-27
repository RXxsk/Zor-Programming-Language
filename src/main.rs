//! Punto de entrada de la CLI `zorc` (Etapas 4–7).
//!
//! Comandos: `nuevo`, `compilar`, `ejecutar`, `paquetes`, `sbom`,
//! `--version` y `--help`. `compilar` analiza con el frontend, genera Rust seguro
//! ([`zorc::codegen`]) y lo compila invocando `rustc` con argumentos
//! separados, nunca con concatenación de shell. `ejecutar`
//! interpreta el programa con el runtime de la Etapa 3, sin
//! compilarlo a ejecutable; con `--aislado` lo ejecuta Zor Shield
//! ([`zorc::shield`]) en un proceso hijo separado con broker de
//! capacidades y límites del supervisor. La salida y los errores
//! coinciden con la especificación en ambos caminos.
//!
//! Capacidades: junto al archivo se busca `manifiesto.zor` (o el
//! indicado con `--manifiesto`) para declararlas; ninguna se concede
//! por defecto y `--conceder <capacidad>` la concede de forma
//! explícita. Un ejecutable generado corre con los permisos del
//! usuario, sin Zor Shield; y `--aislado` es separación de proceso
//! con broker y límites, no un sandbox fuerte del sistema
//! operativo.
//!
//! Códigos de salida: 0 éxito; 1 error de análisis, compilación o
//! ejecución; 2 error de uso.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use zorc::codegen::{generar_desde_fuente, OpcionesGeneracion};
use zorc::runtime::{
    ejecutar_con_opciones, CapacidadesConcedidas, Consola, ErrorPrograma, OpcionesEjecucion,
};
use zorc::shield::{ejecutar_aislado, ejecutar_trabajador, ErrorShield, OpcionesAislado};
use zorc::{ayuda, version};

/// Capacidades conocidas (especificación §11.2).
const CAPACIDADES_CONOCIDAS: [&str; 8] = [
    "camara.capturar",
    "microfono.capturar",
    "pantalla.mostrar",
    "archivos.leer",
    "archivos.escribir",
    "red.conectar",
    "tiempo.consultar",
    "proceso.crear",
];

/// Límites de lectura de la CLI (Etapa 7): una entrada hostil no
/// debe agotar la memoria antes de llegar al análisis.
const LIMITE_BYTES_FUENTE: u64 = 4 * 1024 * 1024;
const LIMITE_BYTES_MANIFIESTO: u64 = 1024 * 1024;
const LIMITE_BYTES_BLOQUEO: u64 = 1024 * 1024;

/// Lee un archivo de texto UTF-8 con tope de tamaño: se lee como
/// máximo `limite + 1` bytes y superar el tope es un error claro,
/// sin cargar el archivo entero en memoria.
fn leer_texto_limitado(ruta: &Path, limite: u64) -> Result<String, String> {
    let archivo = fs::File::open(ruta)
        .map_err(|fallo| format!("no se pudo leer {}: {fallo}", ruta.display()))?;
    let mut bytes = Vec::new();
    archivo
        .take(limite + 1)
        .read_to_end(&mut bytes)
        .map_err(|fallo| format!("no se pudo leer {}: {fallo}", ruta.display()))?;
    if bytes.len() as u64 > limite {
        return Err(format!(
            "{} supera el límite de {limite} bytes de lectura de zorc",
            ruta.display()
        ));
    }
    String::from_utf8(bytes)
        .map_err(|_| format!("{} no contiene texto UTF-8 válido", ruta.display()))
}

fn main() -> ExitCode {
    let argumentos: Vec<String> = env::args().skip(1).collect();
    let Some(comando) = argumentos.first().map(String::as_str) else {
        eprintln!("{}", ayuda());
        return ExitCode::from(2);
    };
    let resto = &argumentos[1..];
    // Modo trabajador interno de Zor Shield: no es un comando
    // público, no aparece en la ayuda y sin la sesión del supervisor
    // (nonce en el entorno e inicio IPC válido) no ejecuta nada.
    if comando == zorc::shield::ARGUMENTO_TRABAJADOR {
        if resto.is_empty() {
            return ExitCode::from(u8::try_from(ejecutar_trabajador()).unwrap_or(2));
        }
        return error_uso("modo trabajador interno: no admite argumentos");
    }
    match comando {
        "--version" | "-V" if resto.is_empty() => {
            println!("{}", version());
            ExitCode::SUCCESS
        }
        "--help" | "-h" | "ayuda" if resto.is_empty() => {
            println!("{}", ayuda());
            ExitCode::SUCCESS
        }
        "nuevo" => comando_nuevo(resto),
        "paquetes" => comando_paquetes(resto),
        "claves" => comando_claves(resto),
        "sbom" if resto.is_empty() => {
            println!("{}", zorc::paquetes::sbom_zorc());
            ExitCode::SUCCESS
        }
        "sbom" => error_uso("sbom no admite argumentos"),
        "compilar" => comando_compilar(resto),
        "ejecutar" => comando_ejecutar(resto),
        "formatear" => comando_formatear(resto),
        "studio" => comando_studio(resto),
        "distribuir" => comando_distribuir(resto),
        "--version" | "-V" | "--help" | "-h" | "ayuda" => {
            error_uso("ese comando no admite argumentos")
        }
        otro => error_uso(&format!("comando desconocido: {otro}")),
    }
}

fn error_uso(mensaje: &str) -> ExitCode {
    eprintln!("error de uso: {mensaje}\n\n{}", ayuda());
    ExitCode::from(2)
}

fn error(mensaje: &str) -> ExitCode {
    eprintln!("error: {mensaje}");
    ExitCode::from(1)
}

/// Opciones compartidas de `compilar` y `ejecutar`.
#[derive(Default)]
struct OpcionesCli {
    archivo: Option<PathBuf>,
    salida: Option<PathBuf>,
    emitir_rust: Option<PathBuf>,
    manifiesto: Option<PathBuf>,
    concedidas: BTreeSet<String>,
    aislado: bool,
    exigir_aislamiento_fuerte: bool,
    limite_tiempo_ms: Option<u64>,
}

fn analizar_opciones(
    argumentos: &[String],
    permitir_salida: bool,
) -> Result<OpcionesCli, ExitCode> {
    let mut opciones = OpcionesCli::default();
    let mut indice = 0;
    while indice < argumentos.len() {
        let argumento = &argumentos[indice];
        let mut valor = |nombre: &str| -> Result<PathBuf, ExitCode> {
            indice += 1;
            argumentos
                .get(indice)
                .map(PathBuf::from)
                .ok_or_else(|| error_uso(&format!("{nombre} exige un valor")))
        };
        match argumento.as_str() {
            "-o" if permitir_salida => opciones.salida = Some(valor("-o")?),
            "--emitir-rust" if permitir_salida => {
                opciones.emitir_rust = Some(valor("--emitir-rust")?);
            }
            "--manifiesto" => opciones.manifiesto = Some(valor("--manifiesto")?),
            "--aislado" if !permitir_salida => opciones.aislado = true,
            "--exigir-aislamiento-fuerte" if !permitir_salida => {
                opciones.exigir_aislamiento_fuerte = true;
            }
            "--limite-tiempo-ms" if !permitir_salida => {
                let texto = valor("--limite-tiempo-ms")?;
                let texto = texto.to_string_lossy().into_owned();
                let ms: u64 = texto.parse().map_err(|_| {
                    error_uso(&format!(
                        "--limite-tiempo-ms exige milisegundos enteros positivos: {texto}"
                    ))
                })?;
                if ms == 0 {
                    return Err(error_uso("--limite-tiempo-ms debe ser mayor que cero"));
                }
                opciones.limite_tiempo_ms = Some(ms);
            }
            "--conceder" => {
                let capacidad = valor("--conceder")?;
                let capacidad = capacidad.to_string_lossy().into_owned();
                if !CAPACIDADES_CONOCIDAS.contains(&capacidad.as_str()) {
                    return Err(error_uso(&format!(
                        "capacidad desconocida: {capacidad} (conocidas: {})",
                        CAPACIDADES_CONOCIDAS.join(", ")
                    )));
                }
                opciones.concedidas.insert(capacidad);
            }
            otro if otro.starts_with('-') => {
                return Err(error_uso(&format!("opción desconocida: {otro}")));
            }
            _ => {
                if opciones.archivo.is_some() {
                    return Err(error_uso("solo se admite un archivo .zor"));
                }
                opciones.archivo = Some(PathBuf::from(argumento));
            }
        }
        indice += 1;
    }
    if opciones.archivo.is_none() {
        return Err(error_uso("falta el archivo .zor"));
    }
    Ok(opciones)
}

/// Lee el programa y su manifiesto: el indicado con `--manifiesto`
/// o, si existe, el `manifiesto.zor` junto al archivo.
fn leer_programa(
    opciones: &OpcionesCli,
) -> Result<(PathBuf, String, Option<String>, Option<PathBuf>), ExitCode> {
    let Some(archivo) = opciones.archivo.clone() else {
        return Err(error_uso("falta el archivo .zor"));
    };
    if archivo.extension() != Some(std::ffi::OsStr::new("zor")) {
        return Err(error_uso(&format!(
            "el archivo debe tener extensión .zor: {}",
            archivo.display()
        )));
    }
    let fuente = leer_texto_limitado(&archivo, LIMITE_BYTES_FUENTE).map_err(|m| error(&m))?;
    let ruta_manifiesto = if let Some(ruta) = &opciones.manifiesto {
        Some(ruta.clone())
    } else {
        let junto = archivo.with_file_name("manifiesto.zor");
        if junto != archivo && junto.is_file() {
            Some(junto)
        } else {
            None
        }
    };
    let manifiesto = match &ruta_manifiesto {
        Some(ruta) => {
            Some(leer_texto_limitado(ruta, LIMITE_BYTES_MANIFIESTO).map_err(|m| error(&m))?)
        }
        None => None,
    };
    Ok((archivo, fuente, manifiesto, ruta_manifiesto))
}

fn mostrar_diagnosticos(archivo: &Path, diagnosticos: &[zorc::ast::Diagnostico]) {
    for diagnostico in diagnosticos {
        eprintln!(
            "{}:{}: [{}] {}",
            archivo.display(),
            diagnostico.posicion,
            diagnostico.categoria,
            diagnostico.mensaje
        );
    }
}

/// `zorc formatear <archivo.zor> [--verificar]`: aplica el
/// formateador oficial de Studio en el sitio, o con `--verificar`
/// solo comprueba (código 1 si el archivo no está formateado).
fn comando_formatear(argumentos: &[String]) -> ExitCode {
    let mut verificar = false;
    let mut archivo: Option<PathBuf> = None;
    for argumento in argumentos {
        match argumento.as_str() {
            "--verificar" => verificar = true,
            otro if otro.starts_with('-') => {
                return error_uso(&format!("opción desconocida: {otro}"));
            }
            _ => {
                if archivo.is_some() {
                    return error_uso("solo se admite un archivo .zor");
                }
                archivo = Some(PathBuf::from(argumento));
            }
        }
    }
    let Some(archivo) = archivo else {
        return error_uso("uso: zorc formatear <archivo.zor> [--verificar]");
    };
    if archivo.extension() != Some(std::ffi::OsStr::new("zor")) {
        return error_uso(&format!(
            "el archivo debe tener extensión .zor: {}",
            archivo.display()
        ));
    }
    let fuente = match leer_texto_limitado(&archivo, LIMITE_BYTES_FUENTE) {
        Ok(fuente) => fuente,
        Err(mensaje) => return error(&mensaje),
    };
    let formateado = zorc::studio::formatear(&fuente);
    if verificar {
        if formateado == fuente {
            println!("{} ya está formateado.", archivo.display());
            ExitCode::SUCCESS
        } else {
            eprintln!(
                "{} no está formateado (zorc formatear lo corrige).",
                archivo.display()
            );
            ExitCode::from(1)
        }
    } else if formateado == fuente {
        println!("{} ya estaba formateado.", archivo.display());
        ExitCode::SUCCESS
    } else {
        match fs::write(&archivo, formateado) {
            Ok(()) => {
                println!("Formateado {}.", archivo.display());
                ExitCode::SUCCESS
            }
            Err(fallo) => error(&format!(
                "no se pudo escribir {}: {fallo}",
                archivo.display()
            )),
        }
    }
}

/// `zorc studio --lsp` sirve LSP por stdio para editores;
/// `zorc studio <archivo.zor>` abre el editor de terminal con
/// consola, diagnósticos y permisos integrados.
fn comando_studio(argumentos: &[String]) -> ExitCode {
    match argumentos {
        [opcion] if opcion == "--lsp" => {
            let entrada = std::io::stdin().lock();
            let salida = std::io::stdout();
            match zorc::studio::servir_lsp(entrada, salida.lock()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(fallo) => error(&format!("servidor LSP: {fallo}")),
            }
        }
        [archivo] if !archivo.starts_with('-') => {
            let ruta = PathBuf::from(archivo);
            if ruta.extension() != Some(std::ffi::OsStr::new("zor")) {
                return error_uso(&format!(
                    "el archivo debe tener extensión .zor: {}",
                    ruta.display()
                ));
            }
            let entrada = std::io::stdin().lock();
            let salida = std::io::stdout();
            match zorc::studio::editor_terminal(&ruta, entrada, salida.lock()) {
                Ok(_) => ExitCode::SUCCESS,
                Err(fallo) => error(&format!("Zor Studio: {fallo}")),
            }
        }
        _ => error_uso("uso: zorc studio --lsp | zorc studio <archivo.zor>"),
    }
}

fn comando_nuevo(argumentos: &[String]) -> ExitCode {
    let [nombre] = argumentos else {
        return error_uso("uso: zorc nuevo <nombre>");
    };
    if !nombre_valido(nombre) {
        return error_uso(&format!(
            "nombre de proyecto inválido: {nombre} (letras, dígitos, «_» y «-», empezando por letra o «_»)"
        ));
    }
    let directorio = PathBuf::from(nombre);
    if directorio.exists() || directorio.is_symlink() {
        return error(&format!("ya existe «{nombre}»: no se sobrescribe nada"));
    }
    if let Err(fallo) = fs::create_dir(&directorio) {
        return error(&format!("no se pudo crear «{nombre}»: {fallo}"));
    }
    let principal = directorio.join("principal.zor");
    let manifiesto = directorio.join("manifiesto.zor");
    let contenido_principal = "# Programa principal de Zor\nmostrar \"Hola, mundo desde Zor\"\n";
    let contenido_manifiesto =
        format!("aplicacion \"{nombre}\"\n    modulo Principal\n        proceso principal\n");
    for (ruta, contenido) in [
        (&principal, contenido_principal),
        (&manifiesto, contenido_manifiesto.as_str()),
    ] {
        if let Err(fallo) = escribir_sin_sobrescribir(ruta, contenido) {
            return error(&format!("no se pudo crear {}: {fallo}", ruta.display()));
        }
    }
    println!("Proyecto Zor creado en {nombre}/");
    println!("  {}", principal.display());
    println!("  {}", manifiesto.display());
    println!("Ejecútalo con: zorc ejecutar {}", principal.display());
    ExitCode::SUCCESS
}

fn nombre_valido(nombre: &str) -> bool {
    let mut caracteres = nombre.chars();
    match caracteres.next() {
        Some(primero) if primero.is_alphabetic() || primero == '_' => {}
        _ => return false,
    }
    nombre
        .chars()
        .all(|caracter| caracter.is_alphanumeric() || caracter == '_' || caracter == '-')
}

fn escribir_sin_sobrescribir(ruta: &Path, contenido: &str) -> std::io::Result<()> {
    let mut archivo = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ruta)?;
    archivo.write_all(contenido.as_bytes())
}

/// Directorio base del proyecto: el del manifiesto si lo hay, si no
/// el del archivo. Las raíces `en "..."` y las dependencias locales
/// se resuelven relativas a él.
fn directorio_base(archivo: &Path, ruta_manifiesto: Option<&Path>) -> PathBuf {
    let referencia = ruta_manifiesto.unwrap_or(archivo);
    match referencia.parent() {
        Some(padre) if !padre.as_os_str().is_empty() => padre.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Verificación de integridad al usar (Etapa 6): si el manifiesto
/// declara dependencias locales, debe existir un `zor.lock` junto
/// al manifiesto y su contenido debe coincidir; si no, no se
/// ejecuta ni se compila nada.
fn verificar_bloqueo_si_aplica(base: &Path, manifiesto: Option<&str>) -> Result<(), ExitCode> {
    let Some(texto) = manifiesto else {
        return Ok(());
    };
    let analizado = zorc::capabilities::analizar_manifiesto(texto).map_err(|diagnosticos| {
        for diagnostico in &diagnosticos {
            eprintln!(
                "manifiesto.zor:{}: [{}] {}",
                diagnostico.posicion, diagnostico.categoria, diagnostico.mensaje
            );
        }
        ExitCode::from(1)
    })?;
    if analizado.dependencias.is_empty() {
        return Ok(());
    }
    let ruta_bloqueo = base.join("zor.lock");
    let bloqueo = leer_texto_limitado(&ruta_bloqueo, LIMITE_BYTES_BLOQUEO).map_err(|_| {
        error(&format!(
            "el manifiesto declara dependencias locales y falta {}: genera el bloqueo con «zorc paquetes bloquear»",
            ruta_bloqueo.display()
        ))
    })?;
    zorc::paquetes::verificar_bloqueo(base, &analizado, &bloqueo)
        .map(|_| ())
        .map_err(|mensaje| error(&mensaje))
}

/// Resuelve `usar <paquete>` contra el proyecto (tras verificar el
/// bloqueo): devuelve la fuente única con las tareas importadas. Sin
/// importaciones devuelve la fuente tal cual. El modo aislado recibe
/// la fuente ya resuelta: el hijo nunca lee paquetes del disco.
fn resolver_importaciones_si_aplica(
    base: &Path,
    fuente: &str,
    manifiesto: Option<&str>,
) -> Result<String, ExitCode> {
    let analizado = match manifiesto {
        Some(texto) => Some(zorc::capabilities::analizar_manifiesto(texto).map_err(
            |diagnosticos| {
                for diagnostico in &diagnosticos {
                    eprintln!(
                        "manifiesto.zor:{}: [{}] {}",
                        diagnostico.posicion, diagnostico.categoria, diagnostico.mensaje
                    );
                }
                ExitCode::from(1)
            },
        )?),
        None => None,
    };
    zorc::paquetes::resolver_importaciones(base, fuente, analizado.as_ref())
        .map_err(|mensaje| error(&mensaje))
}

fn comando_ejecutar(argumentos: &[String]) -> ExitCode {
    let opciones = match analizar_opciones(argumentos, false) {
        Ok(opciones) => opciones,
        Err(codigo) => return codigo,
    };
    let (archivo, fuente, manifiesto, ruta_manifiesto) = match leer_programa(&opciones) {
        Ok(datos) => datos,
        Err(codigo) => return codigo,
    };
    let base = directorio_base(&archivo, ruta_manifiesto.as_deref());
    if let Err(codigo) = verificar_bloqueo_si_aplica(&base, manifiesto.as_deref()) {
        return codigo;
    }
    let fuente = match resolver_importaciones_si_aplica(&base, &fuente, manifiesto.as_deref()) {
        Ok(fuente) => fuente,
        Err(codigo) => return codigo,
    };
    if opciones.aislado || opciones.exigir_aislamiento_fuerte || opciones.limite_tiempo_ms.is_some()
    {
        return comando_ejecutar_aislado(
            &opciones,
            &archivo,
            &fuente,
            manifiesto.as_deref(),
            &base,
        );
    }
    let mut concedidas = CapacidadesConcedidas::ninguna();
    for capacidad in &opciones.concedidas {
        concedidas.conceder(capacidad);
    }
    let opciones_ejecucion = OpcionesEjecucion::default()
        .con_capacidades(concedidas)
        .con_directorio_base(base);
    match ejecutar_con_opciones(&fuente, manifiesto.as_deref(), opciones_ejecucion, Consola) {
        Ok(()) => ExitCode::SUCCESS,
        Err(ErrorPrograma::Compilacion(diagnosticos)) => {
            mostrar_diagnosticos(&archivo, &diagnosticos);
            ExitCode::from(1)
        }
        Err(ErrorPrograma::Ejecucion(fallo)) => {
            match fallo.posicion {
                Some(posicion) => eprintln!(
                    "{}:{posicion}: [{}] {}",
                    archivo.display(),
                    fallo.categoria,
                    fallo.mensaje
                ),
                None => eprintln!("[{}] {}", fallo.categoria, fallo.mensaje),
            }
            ExitCode::from(1)
        }
    }
}

/// `ejecutar --aislado`: Zor Shield en proceso hijo separado. La
/// salida llega por el supervisor (con tope) y `pedir` lee de la
/// entrada estándar real tras mostrar su mensaje.
fn comando_ejecutar_aislado(
    opciones: &OpcionesCli,
    archivo: &Path,
    fuente: &str,
    manifiesto: Option<&str>,
    base: &Path,
) -> ExitCode {
    let mut opciones_aislado =
        OpcionesAislado::default().con_concedidas(opciones.concedidas.clone());
    opciones_aislado.directorio_base = base.to_path_buf();
    opciones_aislado.exigir_aislamiento_fuerte = opciones.exigir_aislamiento_fuerte;
    if let Some(ms) = opciones.limite_tiempo_ms {
        opciones_aislado = opciones_aislado.con_tiempo_maximo(std::time::Duration::from_millis(ms));
    }
    let mut entrada = || {
        let mut linea = String::new();
        match std::io::stdin().read_line(&mut linea) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(linea.trim_end_matches(['\n', '\r']).to_string()),
        }
    };
    let mut salida = |texto: &str| {
        print!("{texto}");
        let _ = std::io::stdout().flush();
    };
    match ejecutar_aislado(
        fuente,
        manifiesto,
        opciones_aislado,
        &mut entrada,
        &mut salida,
    ) {
        Ok(_) => ExitCode::SUCCESS,
        Err(ErrorShield::Compilacion(diagnosticos)) => {
            mostrar_diagnosticos(archivo, &diagnosticos);
            ExitCode::from(1)
        }
        Err(ErrorShield::Ejecucion(fallo)) => {
            match fallo.posicion {
                Some(posicion) => eprintln!(
                    "{}:{posicion}: [{}] {}",
                    archivo.display(),
                    fallo.categoria,
                    fallo.mensaje
                ),
                None => eprintln!("[{}] {}", fallo.categoria, fallo.mensaje),
            }
            ExitCode::from(1)
        }
        Err(otro) => error(&otro.to_string()),
    }
}

/// `claves generar <ruta>`: genera un par Ed25519 para firmar
/// `zor.lock`. La semilla privada se escribe solo en `<ruta>` con
/// permisos 0600 (Unix), sin sobrescribir, y nunca se imprime; la
/// clave pública se imprime para fijarla en el manifiesto con
/// `clave_firma "..."`.
fn comando_claves(argumentos: &[String]) -> ExitCode {
    let [accion, ruta] = argumentos else {
        return error_uso("uso: zorc claves generar <ruta-clave-privada>");
    };
    if accion != "generar" {
        return error_uso(&format!(
            "acción de claves desconocida: {accion} (solo generar)"
        ));
    }
    let ruta = Path::new(ruta);
    if ruta.exists() {
        return error(&format!(
            "ya existe {}: no se sobrescribe una clave",
            ruta.display()
        ));
    }
    let (privada, publica) = zorc::cripto::generar_par_firma();
    let mut opciones = fs::OpenOptions::new();
    opciones.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        opciones.mode(0o600);
    }
    let escritura = opciones.open(ruta).and_then(|mut archivo| {
        use std::io::Write as _;
        writeln!(archivo, "{privada}")
    });
    match escritura {
        Ok(()) => {
            println!(
                "Clave privada guardada en {} (permisos 0600; no la subas al repositorio)",
                ruta.display()
            );
            println!("Clave pública: {publica}");
            println!("Fíjala en manifiesto.zor con: clave_firma \"{publica}\"");
            ExitCode::SUCCESS
        }
        Err(fallo) => error(&format!(
            "no se pudo crear la clave en {}: {fallo}",
            ruta.display()
        )),
    }
}

/// `paquetes bloquear|verificar|sbom [directorio]`: gestor local de
/// la Etapa 6. Solo dependencias locales por ruta declaradas en el
/// manifiesto; sin registro remoto ni descargas.
#[allow(clippy::too_many_lines)]
fn comando_paquetes(argumentos: &[String]) -> ExitCode {
    // firmar admite --clave <ruta> en cualquier posición tras la acción.
    let mut clave_firma_ruta: Option<PathBuf> = None;
    let mut limpios: Vec<String> = Vec::new();
    let mut iterador = argumentos.iter();
    while let Some(argumento) = iterador.next() {
        if argumento == "--clave" {
            match iterador.next() {
                Some(ruta) => clave_firma_ruta = Some(PathBuf::from(ruta)),
                None => return error_uso("--clave exige la ruta de la clave privada"),
            }
        } else {
            limpios.push(argumento.clone());
        }
    }
    let (accion, directorio) = match limpios.as_slice() {
        [accion] => (accion.as_str(), PathBuf::from(".")),
        [accion, directorio] => (accion.as_str(), PathBuf::from(directorio)),
        _ => {
            return error_uso(
                "uso: zorc paquetes bloquear|verificar|firmar|sbom [directorio] [--clave <ruta>]",
            );
        }
    };
    if !matches!(accion, "bloquear" | "verificar" | "firmar" | "sbom") {
        return error_uso(&format!(
            "acción de paquetes desconocida: {accion} (bloquear, verificar, firmar o sbom)"
        ));
    }
    if accion != "firmar" && clave_firma_ruta.is_some() {
        return error_uso("--clave solo se usa con «paquetes firmar»");
    }
    let ruta_manifiesto = directorio.join("manifiesto.zor");
    let texto = match leer_texto_limitado(&ruta_manifiesto, LIMITE_BYTES_MANIFIESTO) {
        Ok(texto) => texto,
        Err(mensaje) => return error(&mensaje),
    };
    let manifiesto = match zorc::capabilities::analizar_manifiesto(&texto) {
        Ok(manifiesto) => manifiesto,
        Err(diagnosticos) => {
            mostrar_diagnosticos(&ruta_manifiesto, &diagnosticos);
            return ExitCode::from(1);
        }
    };
    let ruta_bloqueo = directorio.join("zor.lock");
    match accion {
        "bloquear" => match zorc::paquetes::generar_bloqueo(&directorio, &manifiesto) {
            Ok(bloqueo) => match fs::write(&ruta_bloqueo, bloqueo) {
                Ok(()) => {
                    println!(
                        "Bloqueo generado: {} ({} dependencias locales)",
                        ruta_bloqueo.display(),
                        manifiesto.dependencias.len()
                    );
                    ExitCode::SUCCESS
                }
                Err(fallo) => error(&format!(
                    "no se pudo escribir {}: {fallo}",
                    ruta_bloqueo.display()
                )),
            },
            Err(mensaje) => error(&mensaje),
        },
        "verificar" => {
            let Ok(bloqueo) = leer_texto_limitado(&ruta_bloqueo, LIMITE_BYTES_BLOQUEO) else {
                return error(&format!(
                    "falta {}: genera el bloqueo con «zorc paquetes bloquear»",
                    ruta_bloqueo.display()
                ));
            };
            match zorc::paquetes::verificar_bloqueo(&directorio, &manifiesto, &bloqueo) {
                Ok(entradas) => {
                    let firma = zorc::paquetes::analizar_bloqueo_firmado(&bloqueo)
                        .ok()
                        .and_then(|(_, firma)| firma);
                    match firma {
                        Some(firma) => println!(
                            "Bloqueo íntegro y firmado (Ed25519, clave {}): {} dependencias verificadas",
                            firma.clave_publica,
                            entradas.len()
                        ),
                        None => println!(
                            "Bloqueo íntegro: {} dependencias verificadas",
                            entradas.len()
                        ),
                    }
                    ExitCode::SUCCESS
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        "firmar" => {
            let Some(ruta_clave) = clave_firma_ruta else {
                return error_uso(
                    "uso: zorc paquetes firmar [directorio] --clave <ruta-clave-privada>",
                );
            };
            let semilla = match leer_texto_limitado(&ruta_clave, 4096) {
                Ok(texto) => texto.trim().to_string(),
                Err(mensaje) => return error(&mensaje),
            };
            let publica = match zorc::cripto::clave_publica_de_semilla(&semilla) {
                Ok(publica) => publica,
                Err(fallo) => return error(&fallo.mensaje),
            };
            if let Some(fijada) = &manifiesto.clave_firma {
                if fijada != &publica {
                    return error(&format!(
                        "la clave {publica} no es la fijada en el manifiesto ({fijada}): no se firma"
                    ));
                }
            }
            let Ok(bloqueo) = leer_texto_limitado(&ruta_bloqueo, LIMITE_BYTES_BLOQUEO) else {
                return error(&format!(
                    "falta {}: genera el bloqueo con «zorc paquetes bloquear»",
                    ruta_bloqueo.display()
                ));
            };
            // Solo se firma un bloqueo íntegro respecto al contenido
            // actual (sin exigir la firma que aún no lleva).
            let mut sin_fijar = manifiesto.clone();
            sin_fijar.clave_firma = None;
            if let Err(mensaje) =
                zorc::paquetes::verificar_bloqueo(&directorio, &sin_fijar, &bloqueo)
            {
                return error(&format!("no se firma un bloqueo no íntegro: {mensaje}"));
            }
            match zorc::paquetes::firmar_bloqueo(&bloqueo, &semilla) {
                Ok(firmado) => match fs::write(&ruta_bloqueo, firmado) {
                    Ok(()) => {
                        println!(
                            "Bloqueo firmado con Ed25519: {} (clave pública {publica})",
                            ruta_bloqueo.display()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(fallo) => error(&format!(
                        "no se pudo escribir {}: {fallo}",
                        ruta_bloqueo.display()
                    )),
                },
                Err(mensaje) => error(&mensaje),
            }
        }
        _ => {
            // sbom: componentes desde el bloqueo verificado si
            // existe; si no, desde el contenido actual declarado.
            let entradas = if ruta_bloqueo.is_file() {
                let bloqueo = match leer_texto_limitado(&ruta_bloqueo, LIMITE_BYTES_BLOQUEO) {
                    Ok(bloqueo) => bloqueo,
                    Err(mensaje) => return error(&mensaje),
                };
                match zorc::paquetes::verificar_bloqueo(&directorio, &manifiesto, &bloqueo) {
                    Ok(entradas) => entradas,
                    Err(mensaje) => return error(&mensaje),
                }
            } else {
                match zorc::paquetes::generar_bloqueo(&directorio, &manifiesto)
                    .and_then(|bloqueo| zorc::paquetes::analizar_bloqueo(&bloqueo))
                {
                    Ok(entradas) => entradas,
                    Err(mensaje) => return error(&mensaje),
                }
            };
            println!(
                "{}",
                zorc::paquetes::sbom_json(&manifiesto.aplicacion, "0.0.0", &entradas)
            );
            ExitCode::SUCCESS
        }
    }
}

fn comando_compilar(argumentos: &[String]) -> ExitCode {
    let opciones = match analizar_opciones(argumentos, true) {
        Ok(opciones) => opciones,
        Err(codigo) => return codigo,
    };
    let (archivo, fuente, manifiesto, ruta_manifiesto) = match leer_programa(&opciones) {
        Ok(datos) => datos,
        Err(codigo) => return codigo,
    };
    let salida = if let Some(salida) = &opciones.salida {
        salida.clone()
    } else {
        let nombre = archivo.file_stem().map_or_else(
            || "programa".to_string(),
            |nombre| nombre.to_string_lossy().into_owned(),
        );
        PathBuf::from(if cfg!(windows) {
            format!("{nombre}.exe")
        } else {
            nombre
        })
    };
    if salida
        .extension()
        .is_some_and(|extension| extension == "zor")
    {
        return error_uso("la salida no puede ser un archivo .zor");
    }
    if let Some(padre) = salida.parent() {
        if !padre.as_os_str().is_empty() && !padre.is_dir() {
            return error(&format!(
                "el directorio de salida no existe: {}",
                padre.display()
            ));
        }
    }
    let base = directorio_base(&archivo, ruta_manifiesto.as_deref());
    if let Err(codigo) = verificar_bloqueo_si_aplica(&base, manifiesto.as_deref()) {
        return codigo;
    }
    let fuente = match resolver_importaciones_si_aplica(&base, &fuente, manifiesto.as_deref()) {
        Ok(fuente) => fuente,
        Err(codigo) => return codigo,
    };
    // Análisis primero: si el frontend rechaza el programa no se
    // genera Rust ni ejecutable.
    let opciones_generacion =
        OpcionesGeneracion::default().con_capacidades(opciones.concedidas.clone());
    let rust = match generar_desde_fuente(&fuente, manifiesto.as_deref(), &opciones_generacion) {
        Ok(rust) => rust,
        Err(diagnosticos) => {
            mostrar_diagnosticos(&archivo, &diagnosticos);
            return ExitCode::from(1);
        }
    };
    if let Some(ruta_rust) = &opciones.emitir_rust {
        if let Err(fallo) = fs::write(ruta_rust, &rust) {
            return error(&format!(
                "no se pudo escribir el Rust generado en {}: {fallo}",
                ruta_rust.display()
            ));
        }
        println!("Rust generado: {}", ruta_rust.display());
    }
    match compilar_con_rustc(&rust, &salida) {
        Ok(()) => {
            println!("Ejecutable creado: {}", salida.display());
            ExitCode::SUCCESS
        }
        Err(mensaje) => error(&mensaje),
    }
}

/// Compila el Rust generado invocando `rustc` con argumentos
/// separados (nunca concatenación de shell), en un directorio
/// temporal que se limpia al terminar. Las rutas temporales se
/// remapean para no filtrarlas en el binario ni en los diagnósticos.
fn compilar_con_rustc(rust: &str, salida: &Path) -> Result<(), String> {
    let temporal = directorio_temporal()?;
    let resultado = compilar_en(&temporal, rust, salida);
    let _ = fs::remove_dir_all(&temporal);
    resultado
}

fn directorio_temporal() -> Result<PathBuf, String> {
    let base = env::temp_dir();
    for intento in 0..100 {
        let ruta = base.join(format!("zorc-compilar-{}-{intento}", std::process::id()));
        match fs::create_dir(&ruta) {
            Ok(()) => return Ok(ruta),
            Err(fallo) if fallo.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(fallo) => {
                return Err(format!(
                    "no se pudo crear el directorio temporal de compilación: {fallo}"
                ));
            }
        }
    }
    Err("no se pudo crear el directorio temporal de compilación".to_string())
}

fn compilar_en(temporal: &Path, rust: &str, salida: &Path) -> Result<(), String> {
    let fuente_rust = temporal.join("programa.rs");
    fs::write(&fuente_rust, rust)
        .map_err(|fallo| format!("no se pudo escribir el Rust generado: {fallo}"))?;
    let salida_absoluta = if salida.is_absolute() {
        salida.to_path_buf()
    } else {
        env::current_dir()
            .map_err(|fallo| format!("no se pudo resolver el directorio actual: {fallo}"))?
            .join(salida)
    };
    let rustc = env::var_os("ZORC_RUSTC").unwrap_or_else(|| "rustc".into());
    let remapeo = format!("--remap-path-prefix={}=.", temporal.display());
    let resultado = Command::new(&rustc)
        .arg("--edition=2021")
        .arg("-C")
        .arg("opt-level=2")
        .arg("-C")
        .arg("debuginfo=0")
        .arg(&remapeo)
        .arg("-o")
        .arg(&salida_absoluta)
        .arg(&fuente_rust)
        .output();
    let salida_comando = match resultado {
        Ok(salida_comando) => salida_comando,
        Err(fallo) if fallo.kind() == std::io::ErrorKind::NotFound => {
            return Err(
                "no se encontró rustc: instala Rust (https://rustup.rs) o define ZORC_RUSTC con su ruta"
                    .to_string(),
            );
        }
        Err(fallo) => return Err(format!("no se pudo ejecutar rustc: {fallo}")),
    };
    if salida_comando.status.success() {
        Ok(())
    } else {
        let detalle = String::from_utf8_lossy(&salida_comando.stderr)
            .replace(&temporal.display().to_string(), ".");
        Err(format!(
            "rustc rechazó el código generado (esto es un fallo de zorc, no de tu programa):\n{}",
            detalle.trim_end()
        ))
    }
}

/// `distribuir …`: distribución local de la Etapa 9. Empaqueta,
/// verifica, instala y comprueba actualizaciones firmadas sin
/// publicar nada ni descargar nada.
#[allow(clippy::too_many_lines)]
fn comando_distribuir(argumentos: &[String]) -> ExitCode {
    let Some((accion, resto)) = argumentos.split_first() else {
        return error_uso(
            "uso: zorc distribuir empaquetar|verificar|instalar|desinstalar|manifiesto-actualizacion|verificar-actualizacion …",
        );
    };
    // Opciones con valor admitidas por las acciones de distribución.
    let mut valores: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    let mut posicionales: Vec<String> = Vec::new();
    let mut indice = 0;
    while indice < resto.len() {
        let argumento = &resto[indice];
        if matches!(
            argumento.as_str(),
            "--fuente"
                | "--salida"
                | "--clave"
                | "--commit"
                | "--fecha-epoch"
                | "--binario"
                | "--clave-publica"
                | "--version-actual"
        ) {
            indice += 1;
            let Some(valor) = resto.get(indice) else {
                return error_uso(&format!("{argumento} exige un valor"));
            };
            valores.insert(argumento.clone(), valor.clone());
        } else if argumento.starts_with('-') {
            return error_uso(&format!("opción desconocida: {argumento}"));
        } else {
            posicionales.push(argumento.clone());
        }
        indice += 1;
    }
    let valor = |nombre: &str| valores.get(nombre).cloned();
    let semilla_de = |ruta: &str| -> Result<String, ExitCode> {
        leer_texto_limitado(Path::new(ruta), 4096)
            .map(|texto| texto.trim().to_string())
            .map_err(|mensaje| error(&mensaje))
    };

    match accion.as_str() {
        "empaquetar" => {
            if !posicionales.is_empty() {
                return error_uso("distribuir empaquetar no admite argumentos posicionales");
            }
            let fuente = PathBuf::from(valor("--fuente").unwrap_or_else(|| ".".to_string()));
            let salida = PathBuf::from(valor("--salida").unwrap_or_else(|| "dist".to_string()));
            let fecha_epoch = match valor("--fecha-epoch") {
                Some(texto) => match texto.parse::<u64>() {
                    Ok(fecha) => fecha,
                    Err(_) => {
                        return error_uso(
                            "--fecha-epoch exige segundos Unix enteros no negativos",
                        );
                    }
                },
                None => env::var("SOURCE_DATE_EPOCH")
                    .ok()
                    .and_then(|texto| texto.parse::<u64>().ok())
                    .unwrap_or(0),
            };
            let binario = match valor("--binario") {
                Some(ruta) => PathBuf::from(ruta),
                None => match compilar_release(&fuente, fecha_epoch) {
                    Ok(ruta) => ruta,
                    Err(mensaje) => return error(&mensaje),
                },
            };
            let semilla = match valor("--clave") {
                Some(ruta) => match semilla_de(&ruta) {
                    Ok(semilla) => Some(semilla),
                    Err(codigo) => return codigo,
                },
                None => None,
            };
            let opciones = zorc::distribucion::OpcionesEmpaquetado {
                directorio_fuente: fuente,
                ruta_binario: binario,
                directorio_salida: salida,
                semilla_firma: semilla,
                commit: valor("--commit").unwrap_or_else(|| "desconocido".to_string()),
                fecha_epoch,
            };
            match zorc::distribucion::empaquetar(&opciones) {
                Ok(paquete) => {
                    println!("Paquete creado: {}", paquete.ruta.display());
                    println!("  versión {} · {}", paquete.version, paquete.plataforma);
                    println!("  sha256 {}", paquete.sha256);
                    match &paquete.clave_publica {
                        Some(publica) => println!("  firmado con Ed25519 (clave pública {publica})"),
                        None => println!(
                            "  SIN FIRMAR: usa --clave <ruta> para firmar la release"
                        ),
                    }
                    ExitCode::SUCCESS
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        "verificar" => {
            let [paquete] = posicionales.as_slice() else {
                return error_uso("uso: zorc distribuir verificar <paquete.tar> [--clave-publica <hex>]");
            };
            match zorc::distribucion::verificar_paquete(
                Path::new(paquete),
                valor("--clave-publica").as_deref(),
            ) {
                Ok(verificado) => {
                    println!(
                        "Paquete válido: zor {} ({}, especificación {})",
                        verificado.manifiesto.version,
                        verificado.manifiesto.plataforma,
                        verificado.manifiesto.especificacion
                    );
                    println!("  commit {} · {} archivos", verificado.manifiesto.commit, verificado.archivos.len());
                    println!("  sha256 {}", verificado.sha256_paquete);
                    if verificado.firmado {
                        println!(
                            "  firma Ed25519 válida (clave pública {})",
                            verificado.clave_publica.as_deref().unwrap_or_default()
                        );
                        if valor("--clave-publica").is_none() {
                            println!(
                                "  aviso: sin --clave-publica la firma prueba integridad, no el origen"
                            );
                        }
                    } else {
                        println!("  SIN FIRMAR: solo checksums de integridad");
                    }
                    ExitCode::SUCCESS
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        "instalar" => {
            let [paquete, destino] = posicionales.as_slice() else {
                return error_uso(
                    "uso: zorc distribuir instalar <paquete.tar> <destino> [--clave-publica <hex>]",
                );
            };
            match zorc::distribucion::instalar_paquete(
                Path::new(paquete),
                Path::new(destino),
                valor("--clave-publica").as_deref(),
            ) {
                Ok(verificado) => {
                    println!(
                        "Zor {} instalado en {}",
                        verificado.manifiesto.version, destino
                    );
                    let nombre_binario = if cfg!(windows) { "zorc.exe" } else { "zorc" };
                    let binario_instalado = Path::new(destino).join("bin").join(nombre_binario);
                    let ejemplo = Path::new(destino).join("ejemplos").join("hola_mundo.zor");
                    println!(
                        "  pruébalo con: {} ejecutar {}",
                        binario_instalado.display(),
                        ejemplo.display()
                    );
                    println!("  desinstala con: zorc distribuir desinstalar {destino}");
                    ExitCode::SUCCESS
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        "desinstalar" => {
            let [destino] = posicionales.as_slice() else {
                return error_uso("uso: zorc distribuir desinstalar <destino>");
            };
            match zorc::distribucion::desinstalar(Path::new(destino)) {
                Ok(()) => {
                    println!("Instalación retirada: {destino}");
                    ExitCode::SUCCESS
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        "manifiesto-actualizacion" => {
            let [paquete] = posicionales.as_slice() else {
                return error_uso(
                    "uso: zorc distribuir manifiesto-actualizacion <paquete.tar> --clave <ruta> [--salida <ruta>]",
                );
            };
            let Some(ruta_clave) = valor("--clave") else {
                return error_uso("manifiesto-actualizacion exige --clave <ruta>");
            };
            let semilla = match semilla_de(&ruta_clave) {
                Ok(semilla) => semilla,
                Err(codigo) => return codigo,
            };
            match zorc::distribucion::generar_manifiesto_actualizacion(
                Path::new(paquete),
                &semilla,
            ) {
                Ok(texto) => {
                    if let Some(salida) = valor("--salida") {
                        if Path::new(&salida).exists() {
                            return error(&format!(
                                "ya existe {salida}: no se sobrescribe el manifiesto"
                            ));
                        }
                        match fs::write(&salida, texto) {
                            Ok(()) => {
                                println!("Manifiesto de actualización firmado: {salida}");
                                ExitCode::SUCCESS
                            }
                            Err(fallo) => {
                                error(&format!("no se pudo escribir {salida}: {fallo}"))
                            }
                        }
                    } else {
                        print!("{texto}");
                        ExitCode::SUCCESS
                    }
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        "verificar-actualizacion" => {
            let [manifiesto] = posicionales.as_slice() else {
                return error_uso(
                    "uso: zorc distribuir verificar-actualizacion <manifiesto> [--clave-publica <hex>] [--version-actual <x.y.z>]",
                );
            };
            let texto = match leer_texto_limitado(Path::new(manifiesto), LIMITE_BYTES_MANIFIESTO)
            {
                Ok(texto) => texto,
                Err(mensaje) => return error(&mensaje),
            };
            let actual = valor("--version-actual")
                .unwrap_or_else(|| zorc::VERSION_IMPLEMENTACION.to_string());
            match zorc::distribucion::verificar_manifiesto_actualizacion(
                &texto,
                &actual,
                valor("--clave-publica").as_deref(),
            ) {
                Ok(actualizacion) => {
                    println!(
                        "Actualización aceptable: zor {} (desde {actual}, {})",
                        actualizacion.version, actualizacion.plataforma
                    );
                    println!("  paquete {} · sha256 {}", actualizacion.paquete, actualizacion.sha256);
                    println!(
                        "  firmada con Ed25519 (clave pública {})",
                        actualizacion.clave_publica
                    );
                    ExitCode::SUCCESS
                }
                Err(mensaje) => error(&mensaje),
            }
        }
        otra => error_uso(&format!(
            "acción de distribuir desconocida: {otra} (empaquetar, verificar, instalar, desinstalar, manifiesto-actualizacion o verificar-actualizacion)"
        )),
    }
}

/// Compila `zorc` en release con medidas de reproducibilidad:
/// `--locked`, sin incremental, fecha fijada y rutas remapeadas.
/// No promete binarios bit a bit entre máquinas o toolchains.
fn compilar_release(fuente: &Path, fecha_epoch: u64) -> Result<PathBuf, String> {
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let fuente_absoluta = fs::canonicalize(fuente)
        .map_err(|fallo| format!("no se pudo resolver {}: {fallo}", fuente.display()))?;
    let rustflags = format!(
        "-D warnings --remap-path-prefix={}=/zor -C debuginfo=0",
        fuente_absoluta.display()
    );
    let estado = Command::new(&cargo)
        .args(["build", "--release", "--locked", "--bin", "zorc"])
        .current_dir(&fuente_absoluta)
        .env("SOURCE_DATE_EPOCH", fecha_epoch.to_string())
        .env("CARGO_INCREMENTAL", "0")
        .env("RUSTFLAGS", rustflags)
        .status()
        .map_err(|fallo| format!("no se pudo ejecutar cargo: {fallo}"))?;
    if !estado.success() {
        return Err("cargo build --release falló: no se empaqueta nada".to_string());
    }
    let nombre = if cfg!(windows) { "zorc.exe" } else { "zorc" };
    let binario = fuente_absoluta.join("target").join("release").join(nombre);
    if binario.is_file() {
        Ok(binario)
    } else {
        Err(format!(
            "cargo no dejó el binario esperado en {}",
            binario.display()
        ))
    }
}
