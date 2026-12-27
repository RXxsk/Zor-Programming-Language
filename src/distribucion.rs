//! Distribución local de Zor (Etapa 9): empaquetado determinista,
//! verificación, instalación y actualizaciones firmadas.
//!
//! Un paquete de release es un archivo `.tar` (formato ustar, sin
//! compresión y sin dependencias nuevas) con una única raíz
//! `zor-<versión>-<plataforma>/` que contiene el binario `zorc`,
//! licencia, README, ejemplos, SBOM `CycloneDX`, un manifiesto de
//! release (`MANIFIESTO.txt`), checksums SHA-256 (`SHA256SUMS`) y,
//! si se firma, una firma Ed25519 (`FIRMA.txt`) sobre el manifiesto
//! y los checksums, reutilizando las claves de la Etapa 6
//! ([`crate::cripto`]).
//!
//! El empaquetado es determinista: entradas ordenadas, uid/gid 0,
//! sin nombres de usuario/grupo y fecha fijada por el llamador
//! (`SOURCE_DATE_EPOCH` en la CLI). Mismos archivos de entrada y
//! misma fecha producen el mismo `.tar` byte a byte; eso es
//! empaquetado reproducible, no una promesa de reproducibilidad
//! bit a bit del binario entre máquinas o toolchains distintas.
//!
//! Nada de esto publica nada: no hay canal de publicación activo,
//! ni registro, ni descargas. La instalación es local, verificada
//! antes de extraer, sin sobrescribir y sin tocar el sistema; la
//! actualización se comprueba contra un manifiesto firmado local y
//! rechaza alteraciones y degradaciones de versión. Todo fallo es
//! cerrado: un paquete que no verifica no se instala.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use crate::paquetes::sha256_hex;

/// Nombre del manifiesto de release dentro del paquete.
pub const ARCHIVO_MANIFIESTO: &str = "MANIFIESTO.txt";
/// Nombre del archivo de checksums dentro del paquete.
pub const ARCHIVO_CHECKSUMS: &str = "SHA256SUMS";
/// Nombre del archivo de firma dentro del paquete.
pub const ARCHIVO_FIRMA: &str = "FIRMA.txt";
/// Nombre del SBOM dentro del paquete.
pub const ARCHIVO_SBOM: &str = "sbom.cyclonedx.json";
/// Marcador que deja la instalación para poder desinstalar.
pub const ARCHIVO_INSTALACION: &str = ".zor-instalacion.txt";

/// Límites de lectura de un paquete: una entrada hostil no debe
/// agotar la memoria del verificador.
const LIMITE_BYTES_PAQUETE: u64 = 512 * 1024 * 1024;
const LIMITE_ENTRADAS: usize = 10_000;

/// Plataforma de este binario, p. ej. `linux-x86_64`.
#[must_use]
pub fn plataforma_actual() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Nombre del binario dentro del paquete según la plataforma.
fn nombre_binario(plataforma: &str) -> &'static str {
    if plataforma.starts_with("windows") {
        "zorc.exe"
    } else {
        "zorc"
    }
}

/// Opciones de [`empaquetar`].
#[derive(Debug, Clone)]
pub struct OpcionesEmpaquetado {
    /// Raíz del repositorio (LICENSE, README.md, ejemplos, …).
    pub directorio_fuente: PathBuf,
    /// Binario `zorc` ya compilado que entra en el paquete.
    pub ruta_binario: PathBuf,
    /// Directorio donde se escribe el `.tar` (se crea si falta).
    pub directorio_salida: PathBuf,
    /// Semilla privada Ed25519 en hexadecimal para firmar; sin
    /// ella el paquete queda sin firmar y la verificación sin
    /// clave esperada lo dirá explícitamente.
    pub semilla_firma: Option<String>,
    /// Commit de origen declarado en el manifiesto (o
    /// `desconocido`); solo letras, dígitos y `._-`.
    pub commit: String,
    /// Fecha del paquete en segundos Unix (reproducibilidad:
    /// la CLI usa `SOURCE_DATE_EPOCH` o `--fecha-epoch`).
    pub fecha_epoch: u64,
}

/// Paquete de release generado por [`empaquetar`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaqueteGenerado {
    /// Ruta del `.tar` escrito.
    pub ruta: PathBuf,
    /// Nombre del archivo, p. ej. `zor-0.11.0-linux-x86_64.tar`.
    pub nombre: String,
    /// Versión de `zorc` empaquetada.
    pub version: String,
    /// Plataforma declarada, p. ej. `linux-x86_64`.
    pub plataforma: String,
    /// SHA-256 del `.tar` completo, en hexadecimal.
    pub sha256: String,
    /// Clave pública Ed25519 si el paquete se firmó.
    pub clave_publica: Option<String>,
}

/// Manifiesto de release (`MANIFIESTO.txt`) ya analizado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifiestoRelease {
    /// Nombre del producto (`zor`).
    pub nombre: String,
    /// Versión de `zorc`.
    pub version: String,
    /// Versión de la especificación.
    pub especificacion: String,
    /// Plataforma del binario.
    pub plataforma: String,
    /// Commit de origen declarado.
    pub commit: String,
    /// Fecha del paquete en segundos Unix.
    pub fecha_epoch: u64,
}

/// Resultado de verificar un paquete con [`verificar_paquete`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaqueteVerificado {
    /// Manifiesto de release del paquete.
    pub manifiesto: ManifiestoRelease,
    /// SHA-256 del `.tar` completo, en hexadecimal.
    pub sha256_paquete: String,
    /// Si el paquete llevaba firma Ed25519 válida. Sin clave
    /// pública esperada, una firma válida solo prueba integridad
    /// interna, no el origen: el origen lo fija la clave esperada.
    pub firmado: bool,
    /// Clave pública de la firma, si la hay.
    pub clave_publica: Option<String>,
    /// Archivos del paquete, relativos a su raíz y ordenados.
    pub archivos: Vec<String>,
}

/// Actualización aceptada por [`verificar_manifiesto_actualizacion`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actualizacion {
    /// Versión nueva, mayor que la actual.
    pub version: String,
    /// Nombre del archivo de paquete (sin rutas).
    pub paquete: String,
    /// SHA-256 esperado del paquete, en hexadecimal.
    pub sha256: String,
    /// Plataforma del paquete.
    pub plataforma: String,
    /// Clave pública que firmó el manifiesto.
    pub clave_publica: String,
}

#[derive(Debug, Clone)]
struct Entrada {
    ruta: String,
    datos: Vec<u8>,
    ejecutable: bool,
}

fn texto_valido(texto: &str) -> bool {
    !texto.is_empty()
        && texto
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Compara dos versiones `x.y.z` numéricas.
///
/// # Errores
///
/// Si alguna no tiene exactamente tres componentes numéricos.
#[allow(clippy::missing_errors_doc)]
pub fn comparar_versiones(a: &str, b: &str) -> Result<Ordering, String> {
    Ok(analizar_version(a)?.cmp(&analizar_version(b)?))
}

fn analizar_version(version: &str) -> Result<[u64; 3], String> {
    let partes: Vec<&str> = version.split('.').collect();
    if partes.len() != 3 {
        return Err(format!(
            "versión inválida: «{version}» (se esperaba x.y.z numérica)"
        ));
    }
    let mut salida = [0_u64; 3];
    for (indice, parte) in partes.iter().enumerate() {
        if parte.is_empty() || !parte.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!(
                "versión inválida: «{version}» (se esperaba x.y.z numérica)"
            ));
        }
        salida[indice] = parte
            .parse()
            .map_err(|_| format!("versión inválida: «{version}»"))?;
    }
    Ok(salida)
}

fn leer_archivo(ruta: &Path, descripcion: &str) -> Result<Vec<u8>, String> {
    let metadatos = fs::symlink_metadata(ruta)
        .map_err(|fallo| format!("no se pudo leer {descripcion} {}: {fallo}", ruta.display()))?;
    if metadatos.file_type().is_symlink() || !metadatos.is_file() {
        return Err(format!(
            "{descripcion} {} no es un archivo regular (sin enlaces simbólicos)",
            ruta.display()
        ));
    }
    if metadatos.len() > LIMITE_BYTES_PAQUETE {
        return Err(format!(
            "{descripcion} {} supera el límite de {LIMITE_BYTES_PAQUETE} bytes",
            ruta.display()
        ));
    }
    fs::read(ruta)
        .map_err(|fallo| format!("no se pudo leer {descripcion} {}: {fallo}", ruta.display()))
}

/// Recoge recursivamente los archivos de `directorio` (sin enlaces
/// simbólicos), con rutas relativas con `/`, ordenadas.
fn recoger_directorio(
    base: &Path,
    directorio: &Path,
    entradas: &mut Vec<Entrada>,
) -> Result<(), String> {
    let mut nombres: Vec<PathBuf> = Vec::new();
    let lectura = fs::read_dir(directorio).map_err(|fallo| {
        format!(
            "no se pudo leer el directorio {}: {fallo}",
            directorio.display()
        )
    })?;
    for elemento in lectura {
        let elemento =
            elemento.map_err(|fallo| format!("error leyendo {}: {fallo}", directorio.display()))?;
        nombres.push(elemento.path());
    }
    nombres.sort();
    for ruta in nombres {
        let metadatos = fs::symlink_metadata(&ruta)
            .map_err(|fallo| format!("no se pudo leer {}: {fallo}", ruta.display()))?;
        if metadatos.file_type().is_symlink() {
            return Err(format!(
                "enlace simbólico no admitido en el paquete: {}",
                ruta.display()
            ));
        }
        if metadatos.is_dir() {
            recoger_directorio(base, &ruta, entradas)?;
        } else if metadatos.is_file() {
            let relativa = ruta
                .strip_prefix(base)
                .map_err(|_| format!("ruta fuera de la fuente: {}", ruta.display()))?;
            let ruta_texto = relativa
                .components()
                .map(|componente| componente.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            entradas.push(Entrada {
                ruta: ruta_texto,
                datos: leer_archivo(&ruta, "archivo de la fuente")?,
                ejecutable: false,
            });
        }
    }
    Ok(())
}

fn manifiesto_texto(manifiesto: &ManifiestoRelease) -> String {
    format!(
        "formato = \"zor-release\"\nversion-formato = \"1\"\nnombre = \"{}\"\nversion = \"{}\"\nespecificacion = \"{}\"\nplataforma = \"{}\"\ncommit = \"{}\"\nfecha-epoch = \"{}\"\n",
        manifiesto.nombre,
        manifiesto.version,
        manifiesto.especificacion,
        manifiesto.plataforma,
        manifiesto.commit,
        manifiesto.fecha_epoch
    )
}

/// Bytes canónicos que cubre la firma del paquete.
fn bytes_firmados(manifiesto: &str, checksums: &str) -> Vec<u8> {
    format!("{ARCHIVO_MANIFIESTO}\n{manifiesto}{ARCHIVO_CHECKSUMS}\n{checksums}").into_bytes()
}

/// Empaqueta una release local determinista en un `.tar`.
///
/// Incluye el binario indicado, LICENSE, README.md, CHANGELOG.md,
/// SECURITY.md, ejemplos, la gramática de editores y la guía de
/// distribución si existen, el SBOM de `zorc`, el manifiesto de
/// release, `SHA256SUMS` y la firma Ed25519 si se da una semilla.
/// No sobrescribe un paquete ya existente y no publica nada.
///
/// # Errores
///
/// Si falta algún archivo requerido, hay enlaces simbólicos, el
/// commit no es válido, la clave no sirve o la salida ya existe.
#[allow(clippy::missing_errors_doc, clippy::too_many_lines)]
pub fn empaquetar(opciones: &OpcionesEmpaquetado) -> Result<PaqueteGenerado, String> {
    if !texto_valido(&opciones.commit) {
        return Err(format!(
            "commit inválido para el manifiesto: «{}» (solo letras, dígitos y ._-)",
            opciones.commit
        ));
    }
    let version = crate::VERSION_IMPLEMENTACION.to_string();
    analizar_version(&version)?;
    let plataforma = plataforma_actual();
    let raiz = format!("zor-{version}-{plataforma}");
    let fuente = &opciones.directorio_fuente;

    let mut entradas: Vec<Entrada> = Vec::new();
    entradas.push(Entrada {
        ruta: format!("bin/{}", nombre_binario(&plataforma)),
        datos: leer_archivo(&opciones.ruta_binario, "el binario zorc")?,
        ejecutable: true,
    });
    for requerido in ["LICENSE", "README.md", "CHANGELOG.md"] {
        entradas.push(Entrada {
            ruta: requerido.to_string(),
            datos: leer_archivo(&fuente.join(requerido), "archivo requerido")?,
            ejecutable: false,
        });
    }
    for opcional in [
        "SECURITY.md",
        "editores/zor.tmLanguage.json",
        "docs/DISTRIBUCION.md",
        "docs/ETAPA_9.md",
    ] {
        let ruta = fuente.join(opcional);
        if ruta.is_file() && !ruta.is_symlink() {
            entradas.push(Entrada {
                ruta: opcional.to_string(),
                datos: leer_archivo(&ruta, "archivo de la fuente")?,
                ejecutable: false,
            });
        }
    }
    let ejemplos = fuente.join("ejemplos");
    if !ejemplos.is_dir() {
        return Err(format!(
            "falta el directorio de ejemplos {}",
            ejemplos.display()
        ));
    }
    recoger_directorio(fuente, &ejemplos, &mut entradas)?;
    entradas.push(Entrada {
        ruta: ARCHIVO_SBOM.to_string(),
        datos: crate::paquetes::sbom_zorc().into_bytes(),
        ejecutable: false,
    });

    let manifiesto = ManifiestoRelease {
        nombre: "zor".to_string(),
        version: version.clone(),
        especificacion: crate::VERSION_ESPECIFICACION.to_string(),
        plataforma: plataforma.clone(),
        commit: opciones.commit.clone(),
        fecha_epoch: opciones.fecha_epoch,
    };
    let texto_manifiesto = manifiesto_texto(&manifiesto);
    entradas.push(Entrada {
        ruta: ARCHIVO_MANIFIESTO.to_string(),
        datos: texto_manifiesto.clone().into_bytes(),
        ejecutable: false,
    });

    entradas.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    let mut checksums = String::new();
    for entrada in &entradas {
        let _ = writeln!(
            checksums,
            "{}  {}",
            sha256_hex(&entrada.datos),
            entrada.ruta
        );
    }
    entradas.push(Entrada {
        ruta: ARCHIVO_CHECKSUMS.to_string(),
        datos: checksums.clone().into_bytes(),
        ejecutable: false,
    });

    let mut clave_publica = None;
    if let Some(semilla) = &opciones.semilla_firma {
        let publica = crate::cripto::clave_publica_de_semilla(semilla.trim())
            .map_err(|error| error.mensaje)?;
        let firma = crate::cripto::firmar(
            semilla.trim(),
            &bytes_firmados(&texto_manifiesto, &checksums),
        )
        .map_err(|error| error.mensaje)?;
        let texto_firma = format!(
            "algoritmo = \"ed25519\"\nclave-publica = \"{publica}\"\nfirma = \"{firma}\"\n"
        );
        entradas.push(Entrada {
            ruta: ARCHIVO_FIRMA.to_string(),
            datos: texto_firma.into_bytes(),
            ejecutable: false,
        });
        clave_publica = Some(publica);
    }

    entradas.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    let con_raiz: Vec<Entrada> = entradas
        .into_iter()
        .map(|entrada| Entrada {
            ruta: format!("{raiz}/{}", entrada.ruta),
            datos: entrada.datos,
            ejecutable: entrada.ejecutable,
        })
        .collect();
    let tar = escribir_tar(&con_raiz, opciones.fecha_epoch)?;

    fs::create_dir_all(&opciones.directorio_salida).map_err(|fallo| {
        format!(
            "no se pudo crear el directorio de salida {}: {fallo}",
            opciones.directorio_salida.display()
        )
    })?;
    let nombre = format!("{raiz}.tar");
    let ruta_salida = opciones.directorio_salida.join(&nombre);
    if ruta_salida.exists() || ruta_salida.is_symlink() {
        return Err(format!(
            "ya existe {}: no se sobrescribe un paquete",
            ruta_salida.display()
        ));
    }
    let mut archivo = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&ruta_salida)
        .map_err(|fallo| format!("no se pudo crear {}: {fallo}", ruta_salida.display()))?;
    archivo
        .write_all(&tar)
        .map_err(|fallo| format!("no se pudo escribir {}: {fallo}", ruta_salida.display()))?;

    Ok(PaqueteGenerado {
        sha256: sha256_hex(&tar),
        ruta: ruta_salida,
        nombre,
        version,
        plataforma,
        clave_publica,
    })
}

/// Escribe un tar ustar determinista: entradas tal como llegan
/// (ordenadas por el llamador), uid/gid 0, sin uname/gname y con
/// la fecha fijada.
fn escribir_tar(entradas: &[Entrada], fecha_epoch: u64) -> Result<Vec<u8>, String> {
    let mut salida: Vec<u8> = Vec::new();
    for entrada in entradas {
        validar_ruta_paquete(&entrada.ruta)?;
        let mut cabecera = [0_u8; 512];
        escribir_campo(&mut cabecera[0..100], entrada.ruta.as_bytes())?;
        let modo = if entrada.ejecutable { 0o755 } else { 0o644 };
        escribir_octal(&mut cabecera[100..108], modo);
        escribir_octal(&mut cabecera[108..116], 0);
        escribir_octal(&mut cabecera[116..124], 0);
        let tamano = u64::try_from(entrada.datos.len())
            .map_err(|_| "archivo demasiado grande para el paquete".to_string())?;
        escribir_octal(&mut cabecera[124..136], tamano);
        escribir_octal(&mut cabecera[136..148], fecha_epoch);
        cabecera[156] = b'0';
        escribir_campo(&mut cabecera[257..263], b"ustar\0")?;
        escribir_campo(&mut cabecera[263..265], b"00")?;
        // Checksum: suma de la cabecera con el campo a espacios.
        for byte in &mut cabecera[148..156] {
            *byte = b' ';
        }
        let suma: u32 = cabecera.iter().map(|byte| u32::from(*byte)).sum();
        let texto = format!("{suma:06o}\0 ");
        escribir_campo(&mut cabecera[148..156], texto.as_bytes())?;
        salida.extend_from_slice(&cabecera);
        salida.extend_from_slice(&entrada.datos);
        let resto = entrada.datos.len() % 512;
        if resto != 0 {
            salida.resize(salida.len() + (512 - resto), 0);
        }
    }
    salida.resize(salida.len() + 1024, 0);
    Ok(salida)
}

fn escribir_campo(campo: &mut [u8], datos: &[u8]) -> Result<(), String> {
    if datos.len() > campo.len() {
        return Err("ruta demasiado larga para el formato tar ustar".to_string());
    }
    campo[..datos.len()].copy_from_slice(datos);
    Ok(())
}

fn escribir_octal(campo: &mut [u8], valor: u64) {
    let texto = format!("{:0ancho$o}", valor, ancho = campo.len() - 1);
    let bytes = texto.as_bytes();
    let copia = bytes.len().min(campo.len() - 1);
    campo[..copia].copy_from_slice(&bytes[..copia]);
    campo[copia] = 0;
}

/// Una ruta de paquete válida: relativa, sin `..`, sin componentes
/// vacíos ni barras invertidas.
fn validar_ruta_paquete(ruta: &str) -> Result<(), String> {
    if ruta.is_empty()
        || ruta.starts_with('/')
        || ruta.contains('\\')
        || ruta.contains('\0')
        || ruta
            .split('/')
            .any(|parte| parte.is_empty() || parte == "." || parte == "..")
    {
        return Err(format!("ruta de paquete no válida: «{ruta}»"));
    }
    Ok(())
}

fn leer_octal(campo: &[u8]) -> Result<u64, String> {
    let texto: String = campo
        .iter()
        .take_while(|byte| **byte != 0 && **byte != b' ')
        .map(|byte| char::from(*byte))
        .collect();
    if texto.is_empty() {
        return Ok(0);
    }
    u64::from_str_radix(texto.trim(), 8)
        .map_err(|_| "cabecera tar con un número octal inválido".to_string())
}

fn texto_campo(campo: &[u8]) -> String {
    let fin = campo
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(campo.len());
    String::from_utf8_lossy(&campo[..fin]).into_owned()
}

/// Analiza un tar ustar con validación estricta: checksum de cada
/// cabecera, solo archivos y directorios, rutas seguras, sin
/// duplicados y con límites de entradas y tamaño total.
fn leer_tar(datos: &[u8]) -> Result<Vec<Entrada>, String> {
    if datos.len() % 512 != 0 {
        return Err("paquete tar truncado (no es múltiplo de 512 bytes)".to_string());
    }
    let mut entradas: Vec<Entrada> = Vec::new();
    let mut vistas: BTreeSet<String> = BTreeSet::new();
    let mut total: u64 = 0;
    let mut desplazamiento = 0_usize;
    while desplazamiento + 512 <= datos.len() {
        let cabecera = &datos[desplazamiento..desplazamiento + 512];
        if cabecera.iter().all(|byte| *byte == 0) {
            if datos[desplazamiento..].iter().any(|byte| *byte != 0) {
                return Err("paquete tar con datos tras el bloque final".to_string());
            }
            break;
        }
        let suma_esperada = leer_octal(&cabecera[148..156])?;
        let suma: u64 = cabecera
            .iter()
            .enumerate()
            .map(|(indice, byte)| {
                if (148..156).contains(&indice) {
                    u64::from(b' ')
                } else {
                    u64::from(*byte)
                }
            })
            .sum();
        if suma != suma_esperada {
            return Err("cabecera tar con checksum inválido (paquete alterado)".to_string());
        }
        if &cabecera[257..262] != b"ustar" {
            return Err("paquete sin formato tar ustar".to_string());
        }
        let nombre = texto_campo(&cabecera[0..100]);
        let prefijo = texto_campo(&cabecera[345..500]);
        let ruta = if prefijo.is_empty() {
            nombre
        } else {
            format!("{prefijo}/{nombre}")
        };
        validar_ruta_paquete(ruta.trim_end_matches('/'))?;
        let tipo = cabecera[156];
        let tamano = leer_octal(&cabecera[124..136])?;
        total = total.saturating_add(tamano);
        if total > LIMITE_BYTES_PAQUETE {
            return Err("paquete demasiado grande".to_string());
        }
        let inicio = desplazamiento + 512;
        let longitud = usize::try_from(tamano)
            .map_err(|_| "archivo del paquete demasiado grande".to_string())?;
        let fin = inicio
            .checked_add(longitud)
            .filter(|fin| *fin <= datos.len())
            .ok_or_else(|| "paquete tar truncado".to_string())?;
        match tipo {
            b'0' | 0 => {
                if !vistas.insert(ruta.clone()) {
                    return Err(format!("archivo duplicado en el paquete: «{ruta}»"));
                }
                if entradas.len() >= LIMITE_ENTRADAS {
                    return Err("paquete con demasiadas entradas".to_string());
                }
                let modo = leer_octal(&cabecera[100..108])?;
                entradas.push(Entrada {
                    ruta,
                    datos: datos[inicio..fin].to_vec(),
                    ejecutable: modo & 0o111 != 0,
                });
            }
            b'5' => {
                if tamano != 0 {
                    return Err("directorio tar con contenido".to_string());
                }
            }
            otro => {
                return Err(format!(
                    "tipo de entrada tar no admitido ({}) en «{ruta}»: solo archivos y directorios",
                    char::from(otro)
                ));
            }
        }
        let bloques = longitud.div_ceil(512);
        desplazamiento = inicio + bloques * 512;
    }
    if entradas.is_empty() {
        return Err("paquete tar vacío".to_string());
    }
    Ok(entradas)
}

/// Analiza campos `clave = "valor"` estrictos, en el orden dado.
fn analizar_campos(texto: &str, claves: &[&str], contexto: &str) -> Result<Vec<String>, String> {
    let lineas: Vec<&str> = texto.lines().collect();
    if lineas.len() != claves.len() {
        return Err(format!(
            "{contexto}: se esperaban {} líneas y hay {}",
            claves.len(),
            lineas.len()
        ));
    }
    let mut valores = Vec::new();
    for (linea, clave) in lineas.iter().zip(claves) {
        let prefijo = format!("{clave} = \"");
        let valor = linea
            .strip_prefix(&prefijo)
            .and_then(|resto| resto.strip_suffix('"'))
            .ok_or_else(|| format!("{contexto}: línea inválida: «{linea}»"))?;
        if valor.contains('"') || valor.contains('\\') {
            return Err(format!("{contexto}: valor no válido en «{clave}»"));
        }
        valores.push(valor.to_string());
    }
    Ok(valores)
}

fn analizar_manifiesto(texto: &str) -> Result<ManifiestoRelease, String> {
    let valores = analizar_campos(
        texto,
        &[
            "formato",
            "version-formato",
            "nombre",
            "version",
            "especificacion",
            "plataforma",
            "commit",
            "fecha-epoch",
        ],
        ARCHIVO_MANIFIESTO,
    )?;
    if valores[0] != "zor-release" || valores[1] != "1" {
        return Err("manifiesto de release con formato no admitido".to_string());
    }
    if valores[2] != "zor" {
        return Err("manifiesto de release de otro producto".to_string());
    }
    analizar_version(&valores[3])?;
    analizar_version(&valores[4])?;
    if !texto_valido(&valores[5]) || !texto_valido(&valores[6]) {
        return Err("manifiesto de release con plataforma o commit inválidos".to_string());
    }
    let fecha_epoch: u64 = valores[7]
        .parse()
        .map_err(|_| "manifiesto de release con fecha-epoch inválida".to_string())?;
    Ok(ManifiestoRelease {
        nombre: valores[2].clone(),
        version: valores[3].clone(),
        especificacion: valores[4].clone(),
        plataforma: valores[5].clone(),
        commit: valores[6].clone(),
        fecha_epoch,
    })
}

fn es_hex(texto: &str, longitud: usize) -> bool {
    texto.len() == longitud
        && texto
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// Verifica un paquete de release sin extraerlo: estructura tar,
/// raíz única coherente con el manifiesto, checksums SHA-256 de
/// todos los archivos y firma Ed25519 si la hay. Si se da una
/// clave pública esperada, la firma es obligatoria y debe ser de
/// esa clave (eso es lo que autentica el origen).
///
/// # Errores
///
/// Cualquier alteración, archivo de más o de menos, checksum que
/// no coincida o firma inválida/ausente cuando se exige.
#[allow(clippy::missing_errors_doc)]
pub fn verificar_paquete(
    ruta: &Path,
    clave_publica_esperada: Option<&str>,
) -> Result<PaqueteVerificado, String> {
    let datos = leer_archivo(ruta, "el paquete")?;
    verificar_datos_paquete(&datos, clave_publica_esperada).map(|mut verificado| {
        verificado.sha256_paquete = sha256_hex(&datos);
        verificado
    })
}

#[allow(clippy::too_many_lines)]
fn verificar_datos_paquete(
    datos: &[u8],
    clave_publica_esperada: Option<&str>,
) -> Result<PaqueteVerificado, String> {
    let entradas = leer_tar(datos)?;
    let raiz = entradas[0]
        .ruta
        .split('/')
        .next()
        .unwrap_or_default()
        .to_string();
    let mut archivos: BTreeMap<String, &Entrada> = BTreeMap::new();
    for entrada in &entradas {
        let relativa = entrada
            .ruta
            .strip_prefix(&format!("{raiz}/"))
            .ok_or_else(|| {
                format!(
                    "el paquete debe tener una única raíz «{raiz}»: «{}»",
                    entrada.ruta
                )
            })?;
        archivos.insert(relativa.to_string(), entrada);
    }
    let texto_de = |nombre: &str| -> Result<String, String> {
        let entrada = archivos
            .get(nombre)
            .ok_or_else(|| format!("al paquete le falta {nombre}"))?;
        String::from_utf8(entrada.datos.clone())
            .map_err(|_| format!("{nombre} no es texto UTF-8 válido"))
    };
    let texto_manifiesto = texto_de(ARCHIVO_MANIFIESTO)?;
    let manifiesto = analizar_manifiesto(&texto_manifiesto)?;
    let raiz_esperada = format!("zor-{}-{}", manifiesto.version, manifiesto.plataforma);
    if raiz != raiz_esperada {
        return Err(format!(
            "la raíz del paquete «{raiz}» no coincide con el manifiesto «{raiz_esperada}»"
        ));
    }
    for requerido in [
        format!("bin/{}", nombre_binario(&manifiesto.plataforma)),
        "LICENSE".to_string(),
        "README.md".to_string(),
        "ejemplos/hola_mundo.zor".to_string(),
        ARCHIVO_SBOM.to_string(),
    ] {
        if !archivos.contains_key(&requerido) {
            return Err(format!("al paquete le falta {requerido}"));
        }
    }
    let texto_checksums = texto_de(ARCHIVO_CHECKSUMS)?;
    let mut declarados: BTreeMap<String, String> = BTreeMap::new();
    for linea in texto_checksums.lines() {
        let (hash, nombre) = linea
            .split_once("  ")
            .ok_or_else(|| format!("línea de {ARCHIVO_CHECKSUMS} inválida: «{linea}»"))?;
        if !es_hex(hash, 64) {
            return Err(format!(
                "hash inválido en {ARCHIVO_CHECKSUMS} para «{nombre}»"
            ));
        }
        validar_ruta_paquete(nombre)?;
        if declarados
            .insert(nombre.to_string(), hash.to_string())
            .is_some()
        {
            return Err(format!("checksum duplicado para «{nombre}»"));
        }
    }
    let esperados: BTreeSet<String> = archivos
        .keys()
        .filter(|nombre| *nombre != ARCHIVO_CHECKSUMS && *nombre != ARCHIVO_FIRMA)
        .cloned()
        .collect();
    let declarados_set: BTreeSet<String> = declarados.keys().cloned().collect();
    if esperados != declarados_set {
        return Err(format!(
            "{ARCHIVO_CHECKSUMS} no cubre exactamente los archivos del paquete"
        ));
    }
    for (nombre, hash) in &declarados {
        let entrada = archivos
            .get(nombre)
            .ok_or_else(|| format!("checksum de un archivo ausente: «{nombre}»"))?;
        if sha256_hex(&entrada.datos) != *hash {
            return Err(format!(
                "checksum SHA-256 no coincide para «{nombre}» (paquete alterado)"
            ));
        }
    }

    let (firmado, clave_publica) = match archivos.get(ARCHIVO_FIRMA) {
        Some(entrada) => {
            let texto = String::from_utf8(entrada.datos.clone())
                .map_err(|_| format!("{ARCHIVO_FIRMA} no es texto UTF-8 válido"))?;
            let valores = analizar_campos(
                &texto,
                &["algoritmo", "clave-publica", "firma"],
                ARCHIVO_FIRMA,
            )?;
            if valores[0] != "ed25519" {
                return Err("firma del paquete con algoritmo no admitido".to_string());
            }
            let valida = crate::cripto::verificar_firma(
                &valores[1],
                &bytes_firmados(&texto_manifiesto, &texto_checksums),
                &valores[2],
            )
            .map_err(|error| error.mensaje)?;
            if !valida {
                return Err(
                    "la firma Ed25519 del paquete no es válida (paquete alterado)".to_string(),
                );
            }
            (true, Some(valores[1].clone()))
        }
        None => (false, None),
    };
    if let Some(esperada) = clave_publica_esperada {
        if !firmado {
            return Err(
                "el paquete no está firmado y se exige una clave pública: no se acepta".to_string(),
            );
        }
        if clave_publica.as_deref() != Some(esperada.trim()) {
            return Err("la clave pública del paquete no es la esperada: no se acepta".to_string());
        }
    }

    Ok(PaqueteVerificado {
        manifiesto,
        sha256_paquete: String::new(),
        firmado,
        clave_publica,
        archivos: archivos.keys().cloned().collect(),
    })
}

/// Instala un paquete verificado en `destino`, que no debe existir:
/// no sobrescribe nada, no toca el sistema y deja un marcador para
/// [`desinstalar`]. Si algo falla a mitad, retira lo creado.
///
/// # Errores
///
/// Si el paquete no verifica, el destino ya existe o no se puede
/// escribir.
#[allow(clippy::missing_errors_doc)]
pub fn instalar_paquete(
    ruta: &Path,
    destino: &Path,
    clave_publica_esperada: Option<&str>,
) -> Result<PaqueteVerificado, String> {
    let datos = leer_archivo(ruta, "el paquete")?;
    let mut verificado = verificar_datos_paquete(&datos, clave_publica_esperada)?;
    verificado.sha256_paquete = sha256_hex(&datos);
    if destino.exists() || destino.is_symlink() {
        return Err(format!(
            "ya existe {}: no se sobrescribe nada al instalar",
            destino.display()
        ));
    }
    let entradas = leer_tar(&datos)?;
    let raiz = format!(
        "zor-{}-{}/",
        verificado.manifiesto.version, verificado.manifiesto.plataforma
    );
    let resultado = (|| -> Result<(), String> {
        fs::create_dir_all(destino).map_err(|fallo| {
            format!("no se pudo crear el destino {}: {fallo}", destino.display())
        })?;
        for entrada in &entradas {
            let relativa = entrada
                .ruta
                .strip_prefix(&raiz)
                .ok_or_else(|| format!("ruta fuera de la raíz del paquete: «{}»", entrada.ruta))?;
            validar_ruta_paquete(relativa)?;
            let destino_archivo = destino.join(relativa);
            if let Some(padre) = destino_archivo.parent() {
                fs::create_dir_all(padre)
                    .map_err(|fallo| format!("no se pudo crear {}: {fallo}", padre.display()))?;
            }
            let mut archivo = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&destino_archivo)
                .map_err(|fallo| {
                    format!("no se pudo crear {}: {fallo}", destino_archivo.display())
                })?;
            archivo.write_all(&entrada.datos).map_err(|fallo| {
                format!("no se pudo escribir {}: {fallo}", destino_archivo.display())
            })?;
            #[cfg(unix)]
            if entrada.ejecutable {
                use std::os::unix::fs::PermissionsExt as _;
                fs::set_permissions(&destino_archivo, fs::Permissions::from_mode(0o755)).map_err(
                    |fallo| {
                        format!(
                            "no se pudo marcar ejecutable {}: {fallo}",
                            destino_archivo.display()
                        )
                    },
                )?;
            }
        }
        let marcador = format!(
            "zor-instalacion 1\nversion = \"{}\"\nplataforma = \"{}\"\nsha256-paquete = \"{}\"\n",
            verificado.manifiesto.version,
            verificado.manifiesto.plataforma,
            verificado.sha256_paquete
        );
        fs::write(destino.join(ARCHIVO_INSTALACION), marcador)
            .map_err(|fallo| format!("no se pudo escribir el marcador de instalación: {fallo}"))?;
        Ok(())
    })();
    if let Err(mensaje) = resultado {
        let _ = fs::remove_dir_all(destino);
        return Err(mensaje);
    }
    Ok(verificado)
}

/// Desinstala una instalación local creada por [`instalar_paquete`]:
/// exige su marcador y retira el directorio completo. No toca
/// ninguna otra ruta.
///
/// # Errores
///
/// Si el destino no es una instalación de Zor reconocible.
#[allow(clippy::missing_errors_doc)]
pub fn desinstalar(destino: &Path) -> Result<(), String> {
    let marcador = destino.join(ARCHIVO_INSTALACION);
    let texto = fs::read_to_string(&marcador).map_err(|_| {
        format!(
            "{} no parece una instalación de Zor (falta {ARCHIVO_INSTALACION}): no se retira nada",
            destino.display()
        )
    })?;
    if !texto.starts_with("zor-instalacion 1\n") {
        return Err(format!(
            "marcador de instalación no reconocido en {}: no se retira nada",
            destino.display()
        ));
    }
    if destino.components().count() < 2
        || destino.components().any(|componente| {
            matches!(componente, Component::RootDir) && destino.components().count() == 1
        })
    {
        return Err("destino de desinstalación demasiado amplio: no se retira nada".to_string());
    }
    fs::remove_dir_all(destino)
        .map_err(|fallo| format!("no se pudo desinstalar {}: {fallo}", destino.display()))
}

/// Genera el manifiesto de actualización firmado para un paquete:
/// exige que el paquete ya esté firmado con la misma clave.
///
/// # Errores
///
/// Si el paquete no verifica con esa clave o la semilla no sirve.
#[allow(clippy::missing_errors_doc)]
pub fn generar_manifiesto_actualizacion(
    ruta_paquete: &Path,
    semilla_firma: &str,
) -> Result<String, String> {
    let publica = crate::cripto::clave_publica_de_semilla(semilla_firma.trim())
        .map_err(|error| error.mensaje)?;
    let verificado = verificar_paquete(ruta_paquete, Some(&publica))?;
    let nombre = ruta_paquete
        .file_name()
        .map(|nombre| nombre.to_string_lossy().into_owned())
        .ok_or_else(|| "ruta de paquete sin nombre de archivo".to_string())?;
    if nombre.contains('/') || nombre.contains('\\') || nombre.contains('"') {
        return Err(format!("nombre de paquete no válido: «{nombre}»"));
    }
    let cuerpo = format!(
        "formato = \"zor-actualizacion\"\nversion-formato = \"1\"\nversion = \"{}\"\npaquete = \"{}\"\nsha256 = \"{}\"\nplataforma = \"{}\"\n",
        verificado.manifiesto.version,
        nombre,
        verificado.sha256_paquete,
        verificado.manifiesto.plataforma
    );
    let firma = crate::cripto::firmar(semilla_firma.trim(), cuerpo.as_bytes())
        .map_err(|error| error.mensaje)?;
    Ok(format!(
        "{cuerpo}[firma]\nalgoritmo = \"ed25519\"\nclave-publica = \"{publica}\"\nfirma = \"{firma}\"\n"
    ))
}

/// Verifica un manifiesto de actualización firmado local: firma
/// Ed25519 válida (y de la clave esperada si se da) y versión
/// estrictamente mayor que la actual. Sin servidor ni descargas:
/// esto solo decide si una actualización local es aceptable.
///
/// # Errores
///
/// Manifiesto alterado, firma inválida o de otra clave, o versión
/// igual o menor (degradación rechazada).
#[allow(clippy::missing_errors_doc)]
pub fn verificar_manifiesto_actualizacion(
    texto: &str,
    version_actual: &str,
    clave_publica_esperada: Option<&str>,
) -> Result<Actualizacion, String> {
    let (cuerpo, seccion_firma) = texto
        .split_once("[firma]\n")
        .ok_or_else(|| "manifiesto de actualización sin sección [firma]".to_string())?;
    let valores = analizar_campos(
        cuerpo,
        &[
            "formato",
            "version-formato",
            "version",
            "paquete",
            "sha256",
            "plataforma",
        ],
        "manifiesto de actualización",
    )?;
    if valores[0] != "zor-actualizacion" || valores[1] != "1" {
        return Err("manifiesto de actualización con formato no admitido".to_string());
    }
    analizar_version(&valores[2])?;
    if valores[3].is_empty()
        || valores[3].contains('/')
        || valores[3].contains('\\')
        || valores[3] == "."
        || valores[3] == ".."
    {
        return Err("manifiesto de actualización con nombre de paquete inválido".to_string());
    }
    if !es_hex(&valores[4], 64) {
        return Err("manifiesto de actualización con sha256 inválido".to_string());
    }
    if !texto_valido(&valores[5]) {
        return Err("manifiesto de actualización con plataforma inválida".to_string());
    }
    let firma = analizar_campos(
        seccion_firma,
        &["algoritmo", "clave-publica", "firma"],
        "firma de actualización",
    )?;
    if firma[0] != "ed25519" {
        return Err("actualización con algoritmo de firma no admitido".to_string());
    }
    if let Some(esperada) = clave_publica_esperada {
        if firma[1] != esperada.trim() {
            return Err(
                "la clave pública de la actualización no es la esperada: no se acepta".to_string(),
            );
        }
    }
    let valida = crate::cripto::verificar_firma(&firma[1], cuerpo.as_bytes(), &firma[2])
        .map_err(|error| error.mensaje)?;
    if !valida {
        return Err(
            "la firma Ed25519 de la actualización no es válida (manifiesto alterado)".to_string(),
        );
    }
    match comparar_versiones(&valores[2], version_actual)? {
        Ordering::Greater => Ok(Actualizacion {
            version: valores[2].clone(),
            paquete: valores[3].clone(),
            sha256: valores[4].clone(),
            plataforma: valores[5].clone(),
            clave_publica: firma[1].clone(),
        }),
        Ordering::Equal => Err(format!(
            "la actualización es la misma versión instalada ({version_actual}): no se acepta"
        )),
        Ordering::Less => Err(format!(
            "degradación de versión rechazada: {} es menor que la instalada {version_actual}",
            valores[2]
        )),
    }
}

#[cfg(test)]
mod pruebas {
    use super::{comparar_versiones, validar_ruta_paquete};
    use std::cmp::Ordering;

    #[test]
    fn comparar_versiones_numericas() {
        assert_eq!(
            comparar_versiones("0.11.0", "0.10.0").expect("válidas"),
            Ordering::Greater
        );
        assert_eq!(
            comparar_versiones("1.0.0", "1.0.0").expect("válidas"),
            Ordering::Equal
        );
        assert_eq!(
            comparar_versiones("0.9.9", "0.10.0").expect("válidas"),
            Ordering::Less
        );
        assert!(comparar_versiones("1.0", "1.0.0").is_err());
        assert!(comparar_versiones("v1.0.0", "1.0.0").is_err());
    }

    #[test]
    fn rutas_de_paquete_seguras() {
        assert!(validar_ruta_paquete("zor-0.11.0-linux-x86_64/bin/zorc").is_ok());
        assert!(validar_ruta_paquete("../fuera").is_err());
        assert!(validar_ruta_paquete("/absoluta").is_err());
        assert!(validar_ruta_paquete("a//b").is_err());
        assert!(validar_ruta_paquete("a\\b").is_err());
    }
}
