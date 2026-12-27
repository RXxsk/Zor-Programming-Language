//! Gestor de paquetes local, bloqueo (`zor.lock`), hashes y SBOM
//! (Etapa 6).
//!
//! Las dependencias de esta etapa son **solo locales**: el manifiesto
//! las declara con una línea de nivel superior
//! `dependencia saludo en "paquetes/saludo" version "0.1.0"` y el
//! paquete vive en un directorio dentro del proyecto. No hay registro
//! remoto, ni descarga, ni resolución de versiones: la ruta y la
//! versión declaradas son las que se bloquean.
//!
//! `zor.lock` fija, de forma determinista, el nombre, la procedencia
//! local (ruta), la versión y el hash de contenido de cada dependencia,
//! para detectar cambios accidentales o no revisados en el paquete
//! local. El SBOM en JSON sigue el formato `CycloneDX` 1.5.
//!
//! Precisión importante: el hash SHA-256 de cada paquete es
//! **integridad local** (detectar que el contenido cambió respecto a
//! lo bloqueado). Desde 0.9.0 el bloqueo puede además firmarse con
//! Ed25519 ([`firmar_bloqueo`]): una firma inválida hace fallar la
//! verificación y nada se ejecuta. La confianza en una firma exige
//! conocer la clave pública esperada: el manifiesto puede fijarla con
//! `clave_firma "..."` y entonces otra clave no verifica.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use crate::capabilities::Manifiesto;

/// Versión del formato de texto de `zor.lock` que genera este módulo.
const VERSION_FORMATO_BLOQUEO: u32 = 1;

/// Entrada de bloqueo de una dependencia local, tal como queda fijada en
/// `zor.lock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaBloqueo {
    /// Nombre de la dependencia, p. ej. `saludo`.
    pub nombre: String,
    /// Procedencia local: ruta relativa del paquete dentro del
    /// proyecto, p. ej. `paquetes/saludo`.
    pub ruta: String,
    /// Versión declarada en el manifiesto, p. ej. `0.1.0`.
    pub version: String,
    /// Hash SHA-256 (hexadecimal en minúsculas) del contenido del
    /// paquete, según el algoritmo documentado en [`generar_bloqueo`].
    /// Es integridad local, no una firma.
    pub hash: String,
}

/// Calcula el SHA-256 de `datos` y lo devuelve en hexadecimal en
/// minúsculas (64 caracteres).
///
/// Biblioteca revisada `sha2` (`RustCrypto`) desde 0.9.0. Como hash de
/// paquete es integridad local: detectar que un contenido cambió
/// respecto a un valor bloqueado. Por sí solo no es una firma ni
/// autentica origen; para eso está la firma Ed25519 de
/// [`firmar_bloqueo`].
#[must_use]
pub fn sha256_hex(datos: &[u8]) -> String {
    let mut resumen = Sha256::nuevo();
    resumen.actualizar(datos);
    a_hexadecimal(&resumen.finalizar())
}

/// Genera el texto determinista de `zor.lock` para las dependencias
/// locales declaradas en `manifiesto`, resueltas respecto a `base` (la
/// raíz del proyecto).
///
/// El texto lleva una cabecera con el formato y su versión, y una
/// entrada `[[paquete]]` por dependencia, ordenadas por nombre, cada
/// una con `nombre`, `ruta` (procedencia local), `version` y `hash`.
/// Mismo manifiesto y mismo contenido producen el mismo texto byte a
/// byte: no se incluyen fechas, rutas absolutas ni orden del sistema de
/// archivos.
///
/// Algoritmo del hash de un paquete: se recorre recursivamente el
/// directorio `base.join(ruta)`, excluyendo cualquier archivo
/// `zor.lock` y cualquier directorio `target/` o `.git/` (a cualquier
/// profundidad). Los archivos restantes se ordenan por su ruta relativa
/// al paquete, con separador `/`, y se alimenta el SHA-256, por cada
/// archivo y en ese orden, con: ruta relativa en UTF-8, un byte `\0`,
/// la longitud del contenido en decimal ASCII, un byte `\0`, el
/// contenido tal cual y un byte `\0` final. El hash es de integridad
/// local, no una firma (ver [`sha256_hex`]).
///
/// # Errores
///
/// Devuelve un mensaje en español si un nombre de dependencia está
/// duplicado o vacío, si la versión o la ruta están vacías, si la ruta
/// es absoluta o escapa de `base` con `..`, si la ruta no existe o no
/// es un directorio, si el paquete no contiene ningún archivo `.zor`,
/// si aparece un enlace simbólico dentro del paquete o si un archivo no
/// se puede leer.
#[allow(clippy::missing_errors_doc)]
pub fn generar_bloqueo(base: &Path, manifiesto: &Manifiesto) -> Result<String, String> {
    let entradas = entradas_actuales(base, manifiesto)?;
    Ok(renderizar_bloqueo(&entradas))
}

/// Analiza el texto de un `zor.lock` en el formato que genera
/// [`generar_bloqueo`], con validación estricta.
///
/// Se exige la cabecera `formato = "zor.lock"` seguida de la versión de
/// formato soportada, entradas `[[paquete]]` con los campos `nombre`,
/// `ruta`, `version` y `hash` exactamente en ese orden y sin campos
/// extra, nombres únicos y ordenados, rutas relativas sin `..` y hashes
/// de 64 dígitos hexadecimales en minúsculas. Solo se toleran líneas en
/// blanco y comentarios con `#`.
///
/// # Errores
///
/// Devuelve un mensaje en español con el número de línea cuando el
/// texto no cumple el formato.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_bloqueo(texto: &str) -> Result<Vec<EntradaBloqueo>, String> {
    Ok(analizar_bloqueo_firmado(texto)?.0)
}

/// Firma Ed25519 de un `zor.lock`: clave pública y firma, en
/// hexadecimal, tal como quedan en la sección `[firma]` final.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmaBloqueo {
    /// Clave pública Ed25519 (64 dígitos hexadecimales).
    pub clave_publica: String,
    /// Firma Ed25519 (128 dígitos hexadecimales) sobre el texto del
    /// bloqueo anterior a la sección `[firma]`, byte a byte.
    pub firma: String,
}

/// Separa el texto firmado (todo lo anterior a la sección `[firma]`)
/// de la firma, si la hay. La sección debe ser la última y llevar
/// exactamente `algoritmo`, `clave_publica` y `firma` en ese orden.
fn separar_firma(texto: &str) -> Result<(&str, Option<FirmaBloqueo>), String> {
    let Some(indice) = texto.find("\n[firma]\n") else {
        if texto.contains("[firma]") {
            return Err(
                "zor.lock: la sección [firma] debe ser la última, tras una línea en blanco"
                    .to_string(),
            );
        }
        return Ok((texto, None));
    };
    // El texto firmado es todo lo anterior a la línea en blanco que
    // precede a [firma], byte a byte tal como se firmó.
    let (firmado, resto) = texto.split_at(indice);
    let mut lineas = resto.lines();
    let _ = lineas.next(); // línea en blanco
    let _ = lineas.next(); // [firma]
    let mut campos: Vec<(&str, &str)> = Vec::new();
    for linea in lineas {
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let Some((clave, valor)) = linea.split_once(" = ") else {
            return Err(format!(
                "zor.lock, sección [firma]: línea no reconocida: «{linea}»"
            ));
        };
        campos.push((clave, valor));
    }
    let esperado = ["algoritmo", "clave_publica", "firma"];
    if campos.len() != esperado.len()
        || campos
            .iter()
            .zip(esperado)
            .any(|((clave, _), esperado)| *clave != esperado)
    {
        return Err(
            "zor.lock, sección [firma]: se esperaba algoritmo, clave_publica y firma en ese orden"
                .to_string(),
        );
    }
    let valor = |indice: usize| -> Result<String, String> {
        desescapar_cadena_bloqueo(campos[indice].1).ok_or_else(|| {
            format!(
                "zor.lock, sección [firma]: el valor de «{}» no es una cadena válida",
                campos[indice].0
            )
        })
    };
    if valor(0)? != "ed25519" {
        return Err("zor.lock, sección [firma]: algoritmo no admitido (solo ed25519)".to_string());
    }
    let clave_publica = valor(1)?.to_ascii_lowercase();
    let firma = valor(2)?.to_ascii_lowercase();
    let hex_valido = |texto: &str, digitos: usize| {
        texto.len() == digitos && texto.bytes().all(|b| b.is_ascii_hexdigit())
    };
    if !hex_valido(&clave_publica, 64) || !hex_valido(&firma, 128) {
        return Err(
            "zor.lock, sección [firma]: clave_publica debe tener 64 dígitos hexadecimales y firma 128"
                .to_string(),
        );
    }
    Ok((
        firmado,
        Some(FirmaBloqueo {
            clave_publica,
            firma,
        }),
    ))
}

/// Como [`analizar_bloqueo`], devolviendo también la firma Ed25519 si
/// el bloqueo la lleva. Analizar no verifica la firma: eso lo hace
/// [`verificar_bloqueo`].
///
/// # Errores
///
/// Los de [`analizar_bloqueo`] y de formato de la sección `[firma]`.
#[allow(clippy::missing_errors_doc)]
pub fn analizar_bloqueo_firmado(
    texto: &str,
) -> Result<(Vec<EntradaBloqueo>, Option<FirmaBloqueo>), String> {
    let (sin_firma, firma) = separar_firma(texto)?;
    let texto = sin_firma;
    let mut estado = EstadoBloqueo::EsperandoFormato;
    let mut entradas: Vec<EntradaBloqueo> = Vec::new();
    let mut parcial: Option<EntradaParcial> = None;

    for (indice, linea_cruda) in texto.lines().enumerate() {
        let numero = indice + 1;
        let linea = linea_cruda.strip_suffix('\r').unwrap_or(linea_cruda);
        if linea.contains('\t') {
            return Err(format!(
                "zor.lock, línea {numero}: los tabuladores están prohibidos"
            ));
        }
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        if linea.trim() != linea {
            return Err(format!(
                "zor.lock, línea {numero}: espacios sobrantes al principio o al final"
            ));
        }
        match estado {
            EstadoBloqueo::EsperandoFormato => {
                if linea != "formato = \"zor.lock\"" {
                    return Err(format!(
                        "zor.lock, línea {numero}: se esperaba la cabecera \
                         formato = \"zor.lock\""
                    ));
                }
                estado = EstadoBloqueo::EsperandoVersion;
            }
            EstadoBloqueo::EsperandoVersion => {
                let esperada = format!("version = {VERSION_FORMATO_BLOQUEO}");
                if linea != esperada {
                    return Err(format!(
                        "zor.lock, línea {numero}: se esperaba «{esperada}» \
                         (versión de formato no soportada o cabecera incompleta)"
                    ));
                }
                estado = EstadoBloqueo::FueraDePaquete;
            }
            EstadoBloqueo::FueraDePaquete | EstadoBloqueo::EnPaquete => {
                if linea == "[[paquete]]" {
                    if let Some(anterior) = parcial.take() {
                        entradas.push(anterior.completar(numero)?);
                    }
                    parcial = Some(EntradaParcial::nueva(numero));
                    estado = EstadoBloqueo::EnPaquete;
                } else if let Some(actual) = parcial.as_mut() {
                    actual.agregar_campo(linea, numero)?;
                } else {
                    return Err(format!(
                        "zor.lock, línea {numero}: línea no reconocida fuera de \
                         un [[paquete]]: «{linea}»"
                    ));
                }
            }
        }
    }

    match estado {
        EstadoBloqueo::EsperandoFormato => {
            Err("zor.lock vacío: falta la cabecera formato = \"zor.lock\"".to_string())
        }
        EstadoBloqueo::EsperandoVersion => Err(format!(
            "zor.lock incompleto: falta «version = {VERSION_FORMATO_BLOQUEO}» tras la cabecera"
        )),
        EstadoBloqueo::FueraDePaquete | EstadoBloqueo::EnPaquete => {
            if let Some(ultima) = parcial.take() {
                let numero = texto.lines().count().max(1);
                entradas.push(ultima.completar(numero)?);
            }
            validar_orden_y_unicos(&entradas)?;
            Ok((entradas, firma))
        }
    }
}

/// Firma el texto de un `zor.lock` con una semilla privada Ed25519
/// hexadecimal de 32 bytes y devuelve el texto con la sección
/// `[firma]` final. Si ya llevaba firma, se reemplaza. La firma
/// cubre el texto anterior byte a byte: cualquier cambio posterior
/// en paquetes, rutas, versiones o hashes la invalida.
///
/// La clave privada es secreta: no debe entrar en el repositorio ni
/// en registros. Generarla y guardarla es trabajo de la CLI
/// (`zorc claves generar`), que la escribe con permisos 0600.
///
/// # Errores
///
/// Mensaje en español si el bloqueo no analiza o la semilla no es
/// hexadecimal de 32 bytes.
#[allow(clippy::missing_errors_doc)]
pub fn firmar_bloqueo(texto: &str, semilla_hex: &str) -> Result<String, String> {
    let (sin_firma, _) = separar_firma(texto)?;
    analizar_bloqueo(sin_firma)?;
    let clave_publica =
        crate::cripto::clave_publica_de_semilla(semilla_hex).map_err(|error| error.mensaje)?;
    let mut salida = sin_firma.to_string();
    if !salida.ends_with('\n') {
        salida.push('\n');
    }
    let firma =
        crate::cripto::firmar(semilla_hex, salida.as_bytes()).map_err(|error| error.mensaje)?;
    salida.push_str("\n[firma]\n");
    let _ = writeln!(salida, "algoritmo = \"ed25519\"");
    let _ = writeln!(salida, "clave_publica = {}", cadena_bloqueo(&clave_publica));
    let _ = writeln!(salida, "firma = {}", cadena_bloqueo(&firma));
    Ok(salida)
}

/// Verifica que el texto de `zor.lock` coincida con las dependencias
/// locales actuales del manifiesto y su contenido en disco.
///
/// Si el bloqueo lleva firma Ed25519, se verifica sobre el texto
/// firmado: firma inválida o manipulada es error y nada debe
/// ejecutarse. Si el manifiesto fija `clave_firma`, la firma es
/// obligatoria y debe ser de esa clave; sin fijarla, una firma
/// válida de cualquier clave pasa y la confianza exige comparar la
/// clave pública por otro canal. Sin firma ni clave fijada se
/// mantiene el comportamiento de integridad local de la Etapa 6.
///
/// Regenera las entradas desde `base` y `manifiesto` y las compara con
/// las bloqueadas. Si todo coincide, devuelve las entradas verificadas.
///
/// # Errores
///
/// Devuelve un mensaje en español indicando la dependencia afectada si
/// falta o sobra una entrada en el bloqueo, si cambia su versión o su
/// ruta, o si el hash del contenido difiere del bloqueado. También
/// propaga los errores de [`generar_bloqueo`] y de [`analizar_bloqueo`].
#[allow(clippy::missing_errors_doc)]
pub fn verificar_bloqueo(
    base: &Path,
    manifiesto: &Manifiesto,
    bloqueo: &str,
) -> Result<Vec<EntradaBloqueo>, String> {
    let actuales = entradas_actuales(base, manifiesto)?;
    let (bloqueadas, firma) = analizar_bloqueo_firmado(bloqueo)
        .map_err(|error| format!("el bloqueo no es válido: {error}"))?;
    match (&firma, &manifiesto.clave_firma) {
        (None, Some(_)) => {
            return Err("el manifiesto fija clave_firma y zor.lock no lleva firma: \
                 fírmalo con «zorc paquetes firmar»"
                .to_string());
        }
        (Some(firma), esperada) => {
            if let Some(esperada) = esperada {
                if &firma.clave_publica != esperada {
                    return Err(format!(
                        "zor.lock está firmado con la clave {} y el manifiesto fija {}: \
                         firma no confiable, no se ejecuta nada",
                        firma.clave_publica, esperada
                    ));
                }
            }
            let (firmado, _) = separar_firma(bloqueo)?;
            let valida = crate::cripto::verificar_firma(
                &firma.clave_publica,
                firmado.as_bytes(),
                &firma.firma,
            )
            .map_err(|error| error.mensaje)?;
            if !valida {
                return Err(
                    "la firma Ed25519 de zor.lock no es válida (bloqueo manipulado o \
                     firma de otro contenido): no se ejecuta nada"
                        .to_string(),
                );
            }
        }
        (None, None) => {}
    }

    let actuales_por_nombre: BTreeMap<&str, &EntradaBloqueo> = actuales
        .iter()
        .map(|entrada| (entrada.nombre.as_str(), entrada))
        .collect();
    let bloqueadas_por_nombre: BTreeMap<&str, &EntradaBloqueo> = bloqueadas
        .iter()
        .map(|entrada| (entrada.nombre.as_str(), entrada))
        .collect();

    for actual in &actuales {
        let Some(bloqueada) = bloqueadas_por_nombre.get(actual.nombre.as_str()) else {
            return Err(format!(
                "la dependencia «{}» está en el manifiesto pero falta en zor.lock; \
                 regenera el bloqueo",
                actual.nombre
            ));
        };
        if bloqueada.ruta != actual.ruta {
            return Err(format!(
                "la dependencia «{}» cambió de ruta: zor.lock dice «{}» y el \
                 manifiesto dice «{}»; regenera el bloqueo si el cambio es intencional",
                actual.nombre, bloqueada.ruta, actual.ruta
            ));
        }
        if bloqueada.version != actual.version {
            return Err(format!(
                "la dependencia «{}» cambió de versión: zor.lock dice «{}» y el \
                 manifiesto dice «{}»; regenera el bloqueo si el cambio es intencional",
                actual.nombre, bloqueada.version, actual.version
            ));
        }
        if bloqueada.hash != actual.hash {
            return Err(format!(
                "el contenido de la dependencia «{}» no coincide con zor.lock \
                 (hash bloqueado {}, hash actual {}); revisa el cambio y regenera \
                 el bloqueo solo si es intencional",
                actual.nombre, bloqueada.hash, actual.hash
            ));
        }
    }
    for bloqueada in &bloqueadas {
        if !actuales_por_nombre.contains_key(bloqueada.nombre.as_str()) {
            return Err(format!(
                "zor.lock bloquea la dependencia «{}», que ya no está en el \
                 manifiesto; regenera el bloqueo",
                bloqueada.nombre
            ));
        }
    }
    Ok(actuales)
}

/// Genera un SBOM en JSON con formato `CycloneDX` 1.5 para un componente
/// principal (`nombre` y `version`, p. ej. la aplicación) y sus
/// dependencias locales bloqueadas.
///
/// Cada componente lleva su nombre, versión, hash SHA-256 de integridad
/// y propiedades de procedencia con la ruta local. La salida es
/// determinista (componentes ordenados por nombre) y las cadenas se
/// escapan según JSON.
#[must_use]
pub fn sbom_json(nombre: &str, version: &str, componentes: &[EntradaBloqueo]) -> String {
    sbom_json_interno(nombre, version, componentes, None, &[])
}

/// SBOM de la propia herramienta `zorc`, en `CycloneDX` 1.5.
///
/// Desde 0.9.0 `zorc` tiene dependencias revisadas: el SBOM lista el
/// árbol completo fijado en `Cargo.lock` (directas y transitivas, de
/// compilación, desarrollo y otras plataformas) con versión,
/// licencia declarada y checksum SHA-256 de crates.io, desde el
/// inventario de [`crate::dependencias::DEPENDENCIAS_ZORC`].
#[must_use]
pub fn sbom_zorc() -> String {
    let componentes: Vec<EntradaBloqueo> = crate::dependencias::DEPENDENCIAS_ZORC
        .iter()
        .map(|(nombre, version, licencia, checksum)| EntradaBloqueo {
            nombre: (*nombre).to_string(),
            ruta: format!("crates.io; licencia {licencia}"),
            version: (*version).to_string(),
            hash: (*checksum).to_string(),
        })
        .collect();
    sbom_json_interno(
        "zorc",
        crate::VERSION_IMPLEMENTACION,
        &componentes,
        Some("MIT"),
        &[(
            "dependencias externas",
            "revisadas y auditadas; ver docs/DEPENDENCIAS.md",
        )],
    )
}

/// Entradas actuales de las dependencias del manifiesto, ordenadas por
/// nombre, con el hash de contenido calculado desde disco.
fn entradas_actuales(base: &Path, manifiesto: &Manifiesto) -> Result<Vec<EntradaBloqueo>, String> {
    let mut entradas: Vec<EntradaBloqueo> = Vec::new();
    for dependencia in &manifiesto.dependencias {
        if dependencia.nombre.trim().is_empty() {
            return Err("hay una dependencia sin nombre en el manifiesto".to_string());
        }
        if dependencia.version.trim().is_empty() {
            return Err(format!(
                "la dependencia «{}» no declara versión en el manifiesto",
                dependencia.nombre
            ));
        }
        if entradas
            .iter()
            .any(|entrada| entrada.nombre == dependencia.nombre)
        {
            return Err(format!(
                "la dependencia «{}» está declarada dos veces en el manifiesto",
                dependencia.nombre
            ));
        }
        validar_ruta_relativa(&dependencia.ruta)
            .map_err(|motivo| format!("la dependencia «{}»: {motivo}", dependencia.nombre))?;
        let destino = base.join(&dependencia.ruta);
        let metadatos = std::fs::symlink_metadata(&destino).map_err(|error| {
            format!(
                "la dependencia «{}»: la ruta «{}» no existe o no se puede leer ({error})",
                dependencia.nombre, dependencia.ruta
            )
        })?;
        if metadatos.file_type().is_symlink() {
            return Err(format!(
                "la dependencia «{}»: la ruta «{}» es un enlace simbólico y no se \
                 admite como paquete local",
                dependencia.nombre, dependencia.ruta
            ));
        }
        if !metadatos.is_dir() {
            return Err(format!(
                "la dependencia «{}»: la ruta «{}» no es un directorio",
                dependencia.nombre, dependencia.ruta
            ));
        }
        let hash = hash_paquete(&destino, &dependencia.nombre)?;
        entradas.push(EntradaBloqueo {
            nombre: dependencia.nombre.clone(),
            ruta: dependencia.ruta.clone(),
            version: dependencia.version.clone(),
            hash,
        });
    }
    entradas.sort_by(|a, b| a.nombre.cmp(&b.nombre).then_with(|| a.ruta.cmp(&b.ruta)));
    Ok(entradas)
}

/// Rechaza rutas absolutas, con `..`, vacías o con separador `\` (la
/// procedencia local se escribe siempre con `/`).
fn validar_ruta_relativa(ruta: &str) -> Result<(), String> {
    if ruta.trim().is_empty() {
        return Err("la ruta del paquete está vacía".to_string());
    }
    if ruta.contains('\\') {
        return Err(format!("la ruta «{ruta}» usa «\\» como separador; usa «/»"));
    }
    if ruta.contains('\0') {
        return Err("la ruta del paquete contiene un carácter nulo".to_string());
    }
    let camino = Path::new(ruta);
    if camino.is_absolute() {
        return Err(format!(
            "la ruta «{ruta}» es absoluta; la procedencia local debe ser \
             relativa a la raíz del proyecto"
        ));
    }
    for componente in camino.components() {
        match componente {
            Component::ParentDir => {
                return Err(format!(
                    "la ruta «{ruta}» escapa del proyecto con «..» y no se admite"
                ));
            }
            Component::Prefix(_) | Component::RootDir => {
                return Err(format!(
                    "la ruta «{ruta}» es absoluta; la procedencia local debe ser \
                     relativa a la raíz del proyecto"
                ));
            }
            Component::CurDir | Component::Normal(_) => {}
        }
    }
    Ok(())
}

/// Hash SHA-256 de integridad del contenido de un paquete, según el
/// algoritmo documentado en [`generar_bloqueo`].
fn hash_paquete(raiz: &Path, nombre: &str) -> Result<String, String> {
    let archivos = listar_archivos_paquete(raiz, nombre)?;
    let mut resumen = Sha256::nuevo();
    for (relativa, camino) in &archivos {
        alimentar_archivo(&mut resumen, relativa, camino, nombre)?;
    }
    Ok(a_hexadecimal(&resumen.finalizar()))
}

/// Archivos bloqueables de un paquete: (ruta relativa con `/`, camino),
/// ordenados por ruta relativa y sin `zor.lock`, `target/` ni `.git/`.
fn listar_archivos_paquete(raiz: &Path, nombre: &str) -> Result<Vec<(String, PathBuf)>, String> {
    let mut archivos: Vec<(String, PathBuf)> = Vec::new();
    let mut pendientes: Vec<PathBuf> = vec![raiz.to_path_buf()];
    while let Some(directorio) = pendientes.pop() {
        let lectura = std::fs::read_dir(&directorio).map_err(|error| {
            format!(
                "la dependencia «{nombre}»: no se puede leer el directorio «{}» ({error})",
                directorio.display()
            )
        })?;
        let mut elementos: Vec<PathBuf> = Vec::new();
        for elemento in lectura {
            let elemento = elemento.map_err(|error| {
                format!(
                    "la dependencia «{nombre}»: error al recorrer «{}» ({error})",
                    directorio.display()
                )
            })?;
            elementos.push(elemento.path());
        }
        elementos.sort();
        for camino in elementos {
            let metadatos = std::fs::symlink_metadata(&camino).map_err(|error| {
                format!(
                    "la dependencia «{nombre}»: no se puede inspeccionar «{}» ({error})",
                    camino.display()
                )
            })?;
            let tipo = metadatos.file_type();
            let nombre_elemento = camino
                .file_name()
                .map(|valor| valor.to_string_lossy().into_owned())
                .unwrap_or_default();
            if tipo.is_symlink() {
                return Err(format!(
                    "la dependencia «{nombre}»: «{}» es un enlace simbólico y no \
                     se admite dentro de un paquete local",
                    camino.display()
                ));
            }
            if tipo.is_dir() {
                if nombre_elemento != "target" && nombre_elemento != ".git" {
                    pendientes.push(camino);
                }
            } else if tipo.is_file() {
                if nombre_elemento == "zor.lock" {
                    continue;
                }
                let relativa = ruta_relativa_con_barras(raiz, &camino).ok_or_else(|| {
                    format!(
                        "la dependencia «{nombre}»: la ruta «{}» no es UTF-8 válido \
                         y no se puede bloquear de forma determinista",
                        camino.display()
                    )
                })?;
                archivos.push((relativa, camino));
            } else {
                return Err(format!(
                    "la dependencia «{nombre}»: «{}» no es un archivo ni un \
                     directorio regular y no se admite en un paquete local",
                    camino.display()
                ));
            }
        }
    }

    archivos.sort_by(|a, b| a.0.cmp(&b.0));
    let hay_zor = archivos.iter().any(|(_, camino)| {
        camino
            .extension()
            .is_some_and(|extension| extension == "zor")
    });
    if !hay_zor {
        return Err(format!(
            "la dependencia «{nombre}» no contiene ningún archivo .zor; \
             no parece un paquete de Zor"
        ));
    }
    Ok(archivos)
}

/// Alimenta el resumen con un archivo según el algoritmo de
/// [`generar_bloqueo`]: ruta relativa, `\0`, longitud decimal, `\0`,
/// contenido y `\0`.
fn alimentar_archivo(
    resumen: &mut Sha256,
    relativa: &str,
    camino: &Path,
    nombre: &str,
) -> Result<(), String> {
    let mut archivo = File::open(camino).map_err(|error| {
        format!(
            "la dependencia «{nombre}»: no se puede abrir «{}» ({error})",
            camino.display()
        )
    })?;
    let longitud = archivo
        .metadata()
        .map_err(|error| {
            format!(
                "la dependencia «{nombre}»: no se puede inspeccionar «{}» ({error})",
                camino.display()
            )
        })?
        .len();
    resumen.actualizar(relativa.as_bytes());
    resumen.actualizar(&[0]);
    resumen.actualizar(longitud.to_string().as_bytes());
    resumen.actualizar(&[0]);
    let mut leidos: u64 = 0;
    let mut bufer = [0_u8; 8192];
    loop {
        let cantidad = archivo.read(&mut bufer).map_err(|error| {
            format!(
                "la dependencia «{nombre}»: error al leer «{}» ({error})",
                camino.display()
            )
        })?;
        if cantidad == 0 {
            break;
        }
        resumen.actualizar(&bufer[..cantidad]);
        leidos = leidos.saturating_add(u64::try_from(cantidad).unwrap_or(u64::MAX));
    }
    if leidos != longitud {
        return Err(format!(
            "la dependencia «{nombre}»: «{}» cambió de tamaño durante la \
             lectura; vuelve a generar el bloqueo",
            camino.display()
        ));
    }
    resumen.actualizar(&[0]);
    Ok(())
}

/// Ruta de `camino` relativa a `raiz`, con separador `/`, o `None` si
/// algún componente no es UTF-8 válido.
fn ruta_relativa_con_barras(raiz: &Path, camino: &Path) -> Option<String> {
    let relativa = camino.strip_prefix(raiz).ok()?;
    let mut partes: Vec<&str> = Vec::new();
    for componente in relativa.components() {
        match componente {
            Component::Normal(parte) => partes.push(parte.to_str()?),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(partes.join("/"))
}

/// Texto de `zor.lock` para unas entradas ya ordenadas por nombre.
fn renderizar_bloqueo(entradas: &[EntradaBloqueo]) -> String {
    let mut texto = String::new();
    texto.push_str("# zor.lock — bloqueo de dependencias locales de Zor (Etapa 6).\n");
    texto.push_str("# Generado por zorc. No editar a mano: regenerar y verificar.\n");
    texto.push_str("# El hash es SHA-256 de integridad local del contenido; no es una firma.\n");
    let _ = writeln!(texto, "formato = \"zor.lock\"");
    let _ = writeln!(texto, "version = {VERSION_FORMATO_BLOQUEO}");
    if entradas.is_empty() {
        texto.push_str("\n# Sin dependencias.\n");
    }
    for entrada in entradas {
        texto.push_str("\n[[paquete]]\n");
        let _ = writeln!(texto, "nombre = {}", cadena_bloqueo(&entrada.nombre));
        let _ = writeln!(texto, "ruta = {}", cadena_bloqueo(&entrada.ruta));
        let _ = writeln!(texto, "version = {}", cadena_bloqueo(&entrada.version));
        let _ = writeln!(texto, "hash = {}", cadena_bloqueo(&entrada.hash));
    }
    texto
}

/// Cadena entre comillas del formato de bloqueo, con escapes.
fn cadena_bloqueo(valor: &str) -> String {
    let mut salida = String::with_capacity(valor.len() + 2);
    salida.push('"');
    for caracter in valor.chars() {
        match caracter {
            '"' => salida.push_str("\\\""),
            '\\' => salida.push_str("\\\\"),
            '\n' => salida.push_str("\\n"),
            '\r' => salida.push_str("\\r"),
            '\t' => salida.push_str("\\t"),
            control if control.is_control() => {
                let _ = write!(salida, "\\u{{{:04x}}}", u32::from(control));
            }
            otro => salida.push(otro),
        }
    }
    salida.push('"');
    salida
}

/// Estado del analizador estricto de `zor.lock`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EstadoBloqueo {
    EsperandoFormato,
    EsperandoVersion,
    FueraDePaquete,
    EnPaquete,
}

/// Entrada `[[paquete]]` en construcción durante el análisis.
struct EntradaParcial {
    linea_inicio: usize,
    campos: Vec<(String, String)>,
}

impl EntradaParcial {
    fn nueva(linea_inicio: usize) -> Self {
        Self {
            linea_inicio,
            campos: Vec::new(),
        }
    }

    fn agregar_campo(&mut self, linea: &str, numero: usize) -> Result<(), String> {
        const ORDEN: [&str; 4] = ["nombre", "ruta", "version", "hash"];
        let Some(esperado) = ORDEN.get(self.campos.len()) else {
            return Err(format!(
                "zor.lock, línea {numero}: campo extra en el [[paquete]] que \
                 empieza en la línea {}; solo se admiten nombre, ruta, version y hash",
                self.linea_inicio
            ));
        };
        let Some((clave, valor_crudo)) = linea.split_once(" = ") else {
            return Err(format!(
                "zor.lock, línea {numero}: se esperaba «{esperado} = \"...\"»"
            ));
        };
        if clave != *esperado {
            return Err(format!(
                "zor.lock, línea {numero}: se esperaba el campo «{esperado}» y \
                 apareció «{clave}» (orden fijo: nombre, ruta, version, hash)"
            ));
        }
        let valor = desescapar_cadena_bloqueo(valor_crudo).ok_or_else(|| {
            format!(
                "zor.lock, línea {numero}: el valor de «{clave}» no es una cadena \
                 válida entre comillas"
            )
        })?;
        self.campos.push((clave.to_string(), valor));
        Ok(())
    }

    fn completar(self, numero: usize) -> Result<EntradaBloqueo, String> {
        if self.campos.len() != 4 {
            return Err(format!(
                "zor.lock, línea {numero}: el [[paquete]] que empieza en la línea \
                 {} está incompleto (faltan campos de nombre, ruta, version, hash)",
                self.linea_inicio
            ));
        }
        let mut valores = self.campos.into_iter().map(|(_, valor)| valor);
        let nombre = valores.next().unwrap_or_default();
        let ruta = valores.next().unwrap_or_default();
        let version = valores.next().unwrap_or_default();
        let hash = valores.next().unwrap_or_default();
        if nombre.trim().is_empty() {
            return Err(format!(
                "zor.lock, línea {}: el nombre del paquete está vacío",
                self.linea_inicio
            ));
        }
        if version.trim().is_empty() {
            return Err(format!(
                "zor.lock, línea {}: la versión de «{nombre}» está vacía",
                self.linea_inicio
            ));
        }
        validar_ruta_relativa(&ruta).map_err(|motivo| {
            format!(
                "zor.lock, línea {}: la dependencia «{nombre}»: {motivo}",
                self.linea_inicio
            )
        })?;
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(format!(
                "zor.lock, línea {}: el hash de «{nombre}» debe ser SHA-256 en \
                 64 dígitos hexadecimales en minúsculas",
                self.linea_inicio
            ));
        }
        Ok(EntradaBloqueo {
            nombre,
            ruta,
            version,
            hash,
        })
    }
}

/// Nombres únicos y en orden ascendente, como los genera el bloqueo.
fn validar_orden_y_unicos(entradas: &[EntradaBloqueo]) -> Result<(), String> {
    for pareja in entradas.windows(2) {
        if pareja[0].nombre == pareja[1].nombre {
            return Err(format!(
                "zor.lock bloquea la dependencia «{}» dos veces",
                pareja[0].nombre
            ));
        }
        if pareja[0].nombre > pareja[1].nombre {
            return Err(format!(
                "zor.lock no está ordenado por nombre («{}» va antes que «{}»); \
                 regenera el bloqueo",
                pareja[0].nombre, pareja[1].nombre
            ));
        }
    }
    Ok(())
}

/// Desescapa una cadena entre comillas del formato de bloqueo; `None`
/// si no es exactamente una cadena válida.
fn desescapar_cadena_bloqueo(texto: &str) -> Option<String> {
    let interior = texto.strip_prefix('"')?.strip_suffix('"')?;
    let mut salida = String::with_capacity(interior.len());
    let mut caracteres = interior.chars();
    while let Some(caracter) = caracteres.next() {
        match caracter {
            '"' => return None,
            control if control.is_control() => return None,
            '\\' => match caracteres.next()? {
                '"' => salida.push('"'),
                '\\' => salida.push('\\'),
                'n' => salida.push('\n'),
                'r' => salida.push('\r'),
                't' => salida.push('\t'),
                'u' => {
                    if caracteres.next()? != '{' {
                        return None;
                    }
                    let mut digitos = String::new();
                    loop {
                        match caracteres.next()? {
                            '}' => break,
                            digito if digito.is_ascii_hexdigit() && digitos.len() < 6 => {
                                digitos.push(digito);
                            }
                            _ => return None,
                        }
                    }
                    if digitos.is_empty() {
                        return None;
                    }
                    let codigo = u32::from_str_radix(&digitos, 16).ok()?;
                    salida.push(char::from_u32(codigo)?);
                }
                _ => return None,
            },
            otro => salida.push(otro),
        }
    }
    Some(salida)
}

/// SBOM `CycloneDX` 1.5 con licencia y propiedades extra opcionales para
/// el componente principal.
fn sbom_json_interno(
    nombre: &str,
    version: &str,
    componentes: &[EntradaBloqueo],
    licencia: Option<&str>,
    propiedades: &[(&str, &str)],
) -> String {
    let mut ordenados: Vec<&EntradaBloqueo> = componentes.iter().collect();
    ordenados.sort_by(|a, b| a.nombre.cmp(&b.nombre).then_with(|| a.ruta.cmp(&b.ruta)));

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str("  \"bomFormat\": \"CycloneDX\",\n");
    json.push_str("  \"specVersion\": \"1.5\",\n");
    json.push_str("  \"version\": 1,\n");
    json.push_str("  \"metadata\": {\n");
    json.push_str("    \"component\": {\n");
    json.push_str("      \"type\": \"application\",\n");
    let _ = writeln!(json, "      \"name\": {},", cadena_json(nombre));
    let _ = write!(json, "      \"version\": {}", cadena_json(version));
    if let Some(licencia) = licencia {
        json.push_str(",\n      \"licenses\": [\n");
        json.push_str("        {\n");
        json.push_str("          \"license\": {\n");
        let _ = writeln!(json, "            \"id\": {}", cadena_json(licencia));
        json.push_str("          }\n");
        json.push_str("        }\n");
        json.push_str("      ]");
    }
    if !propiedades.is_empty() {
        json.push_str(",\n      \"properties\": [\n");
        for (indice, (clave, valor)) in propiedades.iter().enumerate() {
            let coma = if indice + 1 == propiedades.len() {
                ""
            } else {
                ","
            };
            json.push_str("        {\n");
            let _ = writeln!(json, "          \"name\": {},", cadena_json(clave));
            let _ = writeln!(json, "          \"value\": {}", cadena_json(valor));
            let _ = writeln!(json, "        }}{coma}");
        }
        json.push_str("      ]");
    }
    json.push_str("\n    }\n");
    json.push_str("  },\n");
    if ordenados.is_empty() {
        json.push_str("  \"components\": []\n");
    } else {
        json.push_str("  \"components\": [\n");
        for (indice, componente) in ordenados.iter().enumerate() {
            let coma = if indice + 1 == ordenados.len() {
                ""
            } else {
                ","
            };
            let hash = componente
                .hash
                .strip_prefix("sha256:")
                .unwrap_or(&componente.hash);
            json.push_str("    {\n");
            json.push_str("      \"type\": \"library\",\n");
            let _ = writeln!(json, "      \"name\": {},", cadena_json(&componente.nombre));
            let _ = writeln!(
                json,
                "      \"version\": {},",
                cadena_json(&componente.version)
            );
            json.push_str("      \"hashes\": [\n");
            json.push_str("        {\n");
            json.push_str("          \"alg\": \"SHA-256\",\n");
            let _ = writeln!(json, "          \"content\": {}", cadena_json(hash));
            json.push_str("        }\n");
            json.push_str("      ],\n");
            json.push_str("      \"properties\": [\n");
            json.push_str("        {\n");
            json.push_str("          \"name\": \"zor:procedencia\",\n");
            let procedencia = if componente.ruta.starts_with("crates.io") {
                "crates.io"
            } else {
                "local"
            };
            let _ = writeln!(json, "          \"value\": {}", cadena_json(procedencia));
            json.push_str("        },\n");
            json.push_str("        {\n");
            json.push_str("          \"name\": \"zor:ruta\",\n");
            let _ = writeln!(
                json,
                "          \"value\": {}",
                cadena_json(&componente.ruta)
            );
            json.push_str("        }\n");
            json.push_str("      ]\n");
            let _ = writeln!(json, "    }}{coma}");
        }
        json.push_str("  ]\n");
    }
    json.push_str("}\n");
    json
}

/// Cadena JSON entre comillas, con el escape que exige JSON.
fn cadena_json(valor: &str) -> String {
    let mut salida = String::with_capacity(valor.len() + 2);
    salida.push('"');
    for caracter in valor.chars() {
        match caracter {
            '"' => salida.push_str("\\\""),
            '\\' => salida.push_str("\\\\"),
            '\n' => salida.push_str("\\n"),
            '\r' => salida.push_str("\\r"),
            '\t' => salida.push_str("\\t"),
            '\u{0008}' => salida.push_str("\\b"),
            '\u{000c}' => salida.push_str("\\f"),
            control if control.is_control() => {
                let _ = write!(salida, "\\u{:04x}", u32::from(control));
            }
            otro => salida.push(otro),
        }
    }
    salida.push('"');
    salida
}

/// Bytes a hexadecimal en minúsculas.
fn a_hexadecimal(bytes: &[u8]) -> String {
    let mut salida = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(salida, "{byte:02x}");
    }
    salida
}

/// Constantes de ronda de SHA-256 (FIPS 180-4).
/// SHA-256 incremental de la biblioteca revisada `sha2`
/// (`RustCrypto`), para el hash de integridad de paquetes y
/// [`sha256_hex`]. Desde 0.9.0 ya no hay SHA-256 propio.
struct Sha256(sha2::Sha256);

impl Sha256 {
    fn nuevo() -> Self {
        use sha2::Digest as _;
        Self(sha2::Sha256::new())
    }

    fn actualizar(&mut self, datos: &[u8]) {
        use sha2::Digest as _;
        self.0.update(datos);
    }

    fn finalizar(self) -> [u8; 32] {
        use sha2::Digest as _;
        self.0.finalize().into()
    }
}

/// Límite de paquetes importados (directos y transitivos) por programa.
pub const LIMITE_PAQUETES_IMPORTADOS: usize = 64;
/// Límite de profundidad de importaciones transitivas.
pub const LIMITE_PROFUNDIDAD_IMPORTACION: usize = 16;
/// Tamaño máximo del `principal.zor` de un paquete importado.
const LIMITE_BYTES_PRINCIPAL_PAQUETE: u64 = 1_000_000;

/// Resuelve las importaciones `usar <paquete>` de un programa contra
/// las dependencias locales declaradas en el manifiesto principal y
/// devuelve una única fuente con las tareas importadas delante del
/// programa principal, lista para el frontend completo.
///
/// El punto de entrada de un paquete es `principal.zor` en su raíz y
/// solo puede contener definiciones de tareas y otros `usar`
/// (transitivos, declarados en el `manifiesto.zor` del propio paquete
/// y bloqueados en su `zor.lock`). La resolución es determinista:
/// dependencias antes que dependientes, en orden de aparición, y
/// cada paquete se carga una sola vez. Un ciclo, un paquete no
/// declarado, instrucciones sueltas en un paquete o superar los
/// límites es un error claro y no se ejecuta nada.
///
/// Seguridad: el llamante debe haber verificado antes el `zor.lock`
/// principal ([`verificar_bloqueo`]); el hash cubre todo el contenido
/// del paquete, incluidos subpaquetes anidados. Las tareas
/// importadas se analizan después contra el manifiesto principal y
/// las concesiones del usuario: el manifiesto de un paquete solo
/// declara sus dependencias, nunca concede capacidades, así que un
/// paquete no puede ampliar privilegios.
///
/// # Errores
///
/// Mensaje en español si falta el manifiesto, el paquete no está
/// declarado, hay un ciclo, falta `principal.zor`, el paquete tiene
/// instrucciones de nivel superior o se superan los límites.
#[allow(clippy::missing_errors_doc)]
pub fn resolver_importaciones(
    base: &Path,
    fuente: &str,
    manifiesto: Option<&Manifiesto>,
) -> Result<String, String> {
    let programa = crate::parser::analizar_sintaxis(fuente).map_err(|diagnosticos| {
        diagnosticos
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let importaciones: Vec<String> = programa
        .elementos
        .iter()
        .filter_map(|elemento| match elemento {
            crate::ast::Elemento::Usar { paquete, .. } => Some(paquete.clone()),
            _ => None,
        })
        .collect();
    if importaciones.is_empty() {
        return Ok(fuente.to_string());
    }
    let Some(manifiesto) = manifiesto else {
        return Err(format!(
            "«usar {}» requiere un manifiesto.zor que declare la dependencia local y un zor.lock íntegro",
            importaciones[0]
        ));
    };
    let mut cargados: Vec<String> = Vec::new();
    let mut fuentes_paquetes: Vec<String> = Vec::new();
    for nombre in &importaciones {
        cargar_paquete(
            base,
            manifiesto,
            nombre,
            &mut Vec::new(),
            &mut cargados,
            &mut fuentes_paquetes,
        )?;
    }
    let mut salida = String::new();
    for fuente_paquete in &fuentes_paquetes {
        salida.push_str(fuente_paquete);
        if !salida.ends_with('\n') {
            salida.push('\n');
        }
    }
    salida.push_str(&sin_lineas_usar(fuente, &programa));
    Ok(salida)
}

/// Quita las líneas `usar ...` de una fuente ya parseada, conservando
/// el resto tal cual (las posiciones posteriores se desplazan, lo que
/// se documenta como limitación de diagnóstico).
fn sin_lineas_usar(fuente: &str, programa: &crate::ast::Programa) -> String {
    let lineas_usar: std::collections::HashSet<usize> = programa
        .elementos
        .iter()
        .filter_map(|elemento| match elemento {
            crate::ast::Elemento::Usar { posicion, .. } => Some(posicion.linea),
            _ => None,
        })
        .collect();
    let mut salida = String::new();
    for (indice, linea) in fuente.lines().enumerate() {
        if !lineas_usar.contains(&(indice + 1)) {
            salida.push_str(linea);
            salida.push('\n');
        }
    }
    salida
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn cargar_paquete(
    base: &Path,
    manifiesto: &Manifiesto,
    nombre: &str,
    pila: &mut Vec<String>,
    cargados: &mut Vec<String>,
    fuentes: &mut Vec<String>,
) -> Result<(), String> {
    if pila.iter().any(|en_pila| en_pila == nombre) {
        let mut ciclo = pila.clone();
        ciclo.push(nombre.to_string());
        return Err(format!(
            "ciclo de dependencias entre paquetes: {}",
            ciclo.join(" -> ")
        ));
    }
    if cargados.iter().any(|cargado| cargado == nombre) {
        return Ok(());
    }
    if pila.len() >= LIMITE_PROFUNDIDAD_IMPORTACION {
        return Err(format!(
            "importaciones demasiado profundas: el límite es {LIMITE_PROFUNDIDAD_IMPORTACION} niveles"
        ));
    }
    if cargados.len() >= LIMITE_PAQUETES_IMPORTADOS {
        return Err(format!(
            "demasiados paquetes importados: el límite es {LIMITE_PAQUETES_IMPORTADOS}"
        ));
    }
    let Some(dependencia) = manifiesto
        .dependencias
        .iter()
        .find(|dependencia| dependencia.nombre == nombre)
    else {
        return Err(format!(
            "«usar {nombre}»: el paquete no está declarado como dependencia local en el manifiesto"
        ));
    };
    validar_ruta_relativa(&dependencia.ruta)
        .map_err(|motivo| format!("la dependencia «{nombre}»: {motivo}"))?;
    let directorio = base.join(&dependencia.ruta);
    let metadatos = std::fs::symlink_metadata(&directorio).map_err(|error| {
        format!(
            "la dependencia «{nombre}»: no se puede leer «{}» ({error})",
            dependencia.ruta
        )
    })?;
    if metadatos.file_type().is_symlink() || !metadatos.is_dir() {
        return Err(format!(
            "la dependencia «{nombre}»: «{}» no es un directorio de paquete válido",
            dependencia.ruta
        ));
    }
    let ruta_principal = directorio.join("principal.zor");
    let metadatos_principal = std::fs::symlink_metadata(&ruta_principal).map_err(|_| {
        format!(
            "la dependencia «{nombre}» no tiene principal.zor en su raíz: es el punto de entrada importable"
        )
    })?;
    if metadatos_principal.file_type().is_symlink() || !metadatos_principal.is_file() {
        return Err(format!(
            "la dependencia «{nombre}»: principal.zor no es un archivo válido"
        ));
    }
    let fuente = leer_limitado(&ruta_principal, LIMITE_BYTES_PRINCIPAL_PAQUETE)
        .map_err(|motivo| format!("la dependencia «{nombre}»: {motivo}"))?;
    let programa = crate::parser::analizar_sintaxis(&fuente).map_err(|diagnosticos| {
        format!(
            "la dependencia «{nombre}» (principal.zor): {}",
            diagnosticos
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ")
        )
    })?;
    let mut transitivas: Vec<String> = Vec::new();
    for elemento in &programa.elementos {
        match elemento {
            crate::ast::Elemento::Usar { paquete, .. } => transitivas.push(paquete.clone()),
            crate::ast::Elemento::Tarea(_) => {}
            crate::ast::Elemento::Instruccion(instruccion) => {
                return Err(format!(
                    "la dependencia «{nombre}» tiene una instrucción de nivel superior en principal.zor (línea {}): un paquete solo exporta tareas",
                    instruccion.posicion.linea
                ));
            }
        }
    }
    if !transitivas.is_empty() {
        // Las transitivas se declaran en el manifiesto del paquete y
        // se bloquean en su zor.lock; ese manifiesto no concede
        // capacidades a nadie.
        let ruta_manifiesto = directorio.join("manifiesto.zor");
        let texto_manifiesto = leer_limitado(&ruta_manifiesto, LIMITE_BYTES_PRINCIPAL_PAQUETE)
            .map_err(|_| {
                format!(
                    "la dependencia «{nombre}» importa paquetes pero no tiene manifiesto.zor que los declare"
                )
            })?;
        let manifiesto_paquete = crate::capabilities::analizar_manifiesto(&texto_manifiesto)
            .map_err(|diagnosticos| {
                format!(
                    "la dependencia «{nombre}» (manifiesto.zor): {}",
                    diagnosticos
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; ")
                )
            })?;
        if !manifiesto_paquete.dependencias.is_empty() {
            let bloqueo = leer_limitado(&directorio.join("zor.lock"), LIMITE_BYTES_PRINCIPAL_PAQUETE)
                .map_err(|_| {
                    format!(
                        "la dependencia «{nombre}» declara dependencias y falta su zor.lock: no se importa sin bloqueo íntegro"
                    )
                })?;
            verificar_bloqueo(&directorio, &manifiesto_paquete, &bloqueo)
                .map_err(|motivo| format!("la dependencia «{nombre}»: {motivo}"))?;
        }
        pila.push(nombre.to_string());
        for transitiva in &transitivas {
            cargar_paquete(
                &directorio,
                &manifiesto_paquete,
                transitiva,
                pila,
                cargados,
                fuentes,
            )?;
        }
        pila.pop();
    }
    cargados.push(nombre.to_string());
    fuentes.push(sin_lineas_usar(&fuente, &programa));
    Ok(())
}

fn leer_limitado(ruta: &Path, limite: u64) -> Result<String, String> {
    let archivo = File::open(ruta)
        .map_err(|error| format!("no se pudo leer {} ({error})", ruta.display()))?;
    let mut bytes = Vec::new();
    archivo
        .take(limite + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("no se pudo leer {} ({error})", ruta.display()))?;
    if bytes.len() as u64 > limite {
        return Err(format!(
            "{} supera el límite de {limite} bytes",
            ruta.display()
        ));
    }
    String::from_utf8(bytes)
        .map_err(|_| format!("{} no contiene texto UTF-8 válido", ruta.display()))
}

#[cfg(test)]
mod pruebas {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::{
        analizar_bloqueo, generar_bloqueo, sbom_json, sbom_zorc, sha256_hex, verificar_bloqueo,
        EntradaBloqueo,
    };
    use crate::capabilities::{Dependencia, Manifiesto};

    static CONTADOR: AtomicU64 = AtomicU64::new(0);

    /// Directorio temporal único que se borra al salir de la prueba.
    struct Temporal(PathBuf);

    impl Temporal {
        fn nuevo() -> Self {
            let unico = CONTADOR.fetch_add(1, Ordering::SeqCst);
            let camino = std::env::temp_dir().join(format!(
                "zorc-paquetes-prueba-{}-{unico}",
                std::process::id()
            ));
            std::fs::create_dir_all(&camino).expect("crear temporal");
            Self(camino)
        }

        fn base(&self) -> &Path {
            &self.0
        }

        fn escribir(&self, relativa: &str, contenido: &str) {
            let destino = self.0.join(relativa);
            if let Some(padre) = destino.parent() {
                std::fs::create_dir_all(padre).expect("crear directorios");
            }
            std::fs::write(&destino, contenido).expect("escribir archivo");
        }
    }

    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn dependencia(nombre: &str, ruta: &str, version: &str) -> Dependencia {
        Dependencia {
            nombre: nombre.to_string(),
            ruta: ruta.to_string(),
            version: version.to_string(),
        }
    }

    fn manifiesto_con(dependencias: Vec<Dependencia>) -> Manifiesto {
        Manifiesto {
            aplicacion: "Prueba".to_string(),
            modulos: Vec::new(),
            dependencias,
            clave_firma: None,
        }
    }

    fn proyecto_con_saludo() -> (Temporal, Manifiesto) {
        let temporal = Temporal::nuevo();
        temporal.escribir(
            "paquetes/saludo/principal.zor",
            "tarea saludar() -> Texto\n    devolver \"hola\"\n",
        );
        temporal.escribir("paquetes/saludo/datos/nota.txt", "nota\n");
        let manifiesto = manifiesto_con(vec![dependencia("saludo", "paquetes/saludo", "0.1.0")]);
        (temporal, manifiesto)
    }

    #[test]
    fn sha256_vectores_oficiales() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // Vector largo de FIPS 180-4 (56 bytes: cruza el relleno).
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Un millón de «a»: vector oficial de varios bloques.
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn bloqueo_es_determinista_y_ordenado() {
        let temporal = Temporal::nuevo();
        temporal.escribir("paquetes/zeta/zeta.zor", "mostrar \"z\"\n");
        temporal.escribir("paquetes/saludo/principal.zor", "mostrar \"hola\"\n");
        temporal.escribir("paquetes/saludo/zor.lock", "no cuenta\n");
        temporal.escribir("paquetes/saludo/target/basura.zor", "no cuenta\n");
        temporal.escribir("paquetes/saludo/.git/config", "no cuenta\n");
        let manifiesto = manifiesto_con(vec![
            dependencia("zeta", "paquetes/zeta", "2.0.0"),
            dependencia("saludo", "paquetes/saludo", "0.1.0"),
        ]);

        let primero = generar_bloqueo(temporal.base(), &manifiesto).expect("genera");
        // Cambiar lo excluido no cambia el bloqueo.
        temporal.escribir("paquetes/saludo/target/basura.zor", "otra cosa\n");
        temporal.escribir("paquetes/saludo/zor.lock", "otra cosa\n");
        let segundo = generar_bloqueo(temporal.base(), &manifiesto).expect("genera de nuevo");
        assert_eq!(primero, segundo);
        assert!(primero.starts_with("# zor.lock"));
        assert!(primero.contains("formato = \"zor.lock\"\nversion = 1\n"));

        let entradas = analizar_bloqueo(&primero).expect("analiza lo generado");
        let nombres: Vec<&str> = entradas.iter().map(|e| e.nombre.as_str()).collect();
        assert_eq!(nombres, ["saludo", "zeta"]);
        assert_eq!(entradas[0].ruta, "paquetes/saludo");
        assert_eq!(entradas[0].version, "0.1.0");
        assert_eq!(entradas[0].hash.len(), 64);
    }

    #[test]
    fn hash_del_paquete_sigue_el_algoritmo_documentado() {
        let (temporal, manifiesto) = proyecto_con_saludo();
        let bloqueo = generar_bloqueo(temporal.base(), &manifiesto).expect("genera");
        let entradas = analizar_bloqueo(&bloqueo).expect("analiza");

        let mut alimento: Vec<u8> = Vec::new();
        for (relativa, contenido) in [
            ("datos/nota.txt", "nota\n"),
            (
                "principal.zor",
                "tarea saludar() -> Texto\n    devolver \"hola\"\n",
            ),
        ] {
            alimento.extend_from_slice(relativa.as_bytes());
            alimento.push(0);
            alimento.extend_from_slice(contenido.len().to_string().as_bytes());
            alimento.push(0);
            alimento.extend_from_slice(contenido.as_bytes());
            alimento.push(0);
        }
        assert_eq!(entradas[0].hash, sha256_hex(&alimento));
    }

    #[test]
    fn verificar_pasa_con_el_bloqueo_generado() {
        let (temporal, manifiesto) = proyecto_con_saludo();
        let bloqueo = generar_bloqueo(temporal.base(), &manifiesto).expect("genera");
        let entradas = verificar_bloqueo(temporal.base(), &manifiesto, &bloqueo).expect("verifica");
        assert_eq!(entradas.len(), 1);
        assert_eq!(entradas[0].nombre, "saludo");
    }

    #[test]
    fn contenido_alterado_falla_la_verificacion() {
        let (temporal, manifiesto) = proyecto_con_saludo();
        let bloqueo = generar_bloqueo(temporal.base(), &manifiesto).expect("genera");
        temporal.escribir("paquetes/saludo/principal.zor", "mostrar \"cambiado\"\n");
        let error =
            verificar_bloqueo(temporal.base(), &manifiesto, &bloqueo).expect_err("debe fallar");
        assert!(error.contains("saludo"), "error: {error}");
        assert!(error.contains("no coincide"), "error: {error}");
    }

    #[test]
    fn verificar_detecta_falta_sobra_y_cambio_de_version() {
        let (temporal, manifiesto) = proyecto_con_saludo();
        let bloqueo = generar_bloqueo(temporal.base(), &manifiesto).expect("genera");

        let sin_dependencias = manifiesto_con(Vec::new());
        let error =
            verificar_bloqueo(temporal.base(), &sin_dependencias, &bloqueo).expect_err("sobra");
        assert!(error.contains("ya no está"), "error: {error}");

        let vacio = generar_bloqueo(temporal.base(), &sin_dependencias).expect("genera vacío");
        let error = verificar_bloqueo(temporal.base(), &manifiesto, &vacio).expect_err("falta");
        assert!(error.contains("falta en zor.lock"), "error: {error}");

        let otra_version = manifiesto_con(vec![dependencia("saludo", "paquetes/saludo", "0.2.0")]);
        let error =
            verificar_bloqueo(temporal.base(), &otra_version, &bloqueo).expect_err("versión");
        assert!(error.contains("cambió de versión"), "error: {error}");
    }

    #[test]
    fn ruta_con_puntos_puntos_o_absoluta_se_rechaza() {
        let temporal = Temporal::nuevo();
        temporal.escribir("fuera/fuera.zor", "mostrar \"x\"\n");
        for ruta in ["../fuera", "paquetes/../../fuera", "/tmp/fuera"] {
            let manifiesto = manifiesto_con(vec![dependencia("fuera", ruta, "0.1.0")]);
            let error = generar_bloqueo(temporal.base(), &manifiesto).expect_err("rechaza");
            assert!(
                error.contains("escapa") || error.contains("absoluta"),
                "ruta {ruta}: {error}"
            );
        }
    }

    #[test]
    fn errores_de_paquete_inexistente_sin_zor_y_duplicado() {
        let temporal = Temporal::nuevo();
        temporal.escribir("paquetes/vacio/nota.txt", "sin zor\n");

        let inexistente = manifiesto_con(vec![dependencia("nada", "paquetes/nada", "0.1.0")]);
        let error = generar_bloqueo(temporal.base(), &inexistente).expect_err("no existe");
        assert!(error.contains("no existe"), "error: {error}");

        let sin_zor = manifiesto_con(vec![dependencia("vacio", "paquetes/vacio", "0.1.0")]);
        let error = generar_bloqueo(temporal.base(), &sin_zor).expect_err("sin .zor");
        assert!(error.contains(".zor"), "error: {error}");

        temporal.escribir("paquetes/vacio/vacio.zor", "mostrar \"x\"\n");
        let duplicado = manifiesto_con(vec![
            dependencia("vacio", "paquetes/vacio", "0.1.0"),
            dependencia("vacio", "paquetes/vacio", "0.1.0"),
        ]);
        let error = generar_bloqueo(temporal.base(), &duplicado).expect_err("duplicado");
        assert!(error.contains("dos veces"), "error: {error}");
    }

    #[test]
    fn analizar_bloqueo_es_estricto() {
        assert!(analizar_bloqueo("").is_err());
        assert!(analizar_bloqueo("version = 1\n").is_err());
        assert!(analizar_bloqueo("formato = \"zor.lock\"\nversion = 99\n").is_err());
        let hash_malo = "formato = \"zor.lock\"\nversion = 1\n\n[[paquete]]\n\
            nombre = \"saludo\"\nruta = \"paquetes/saludo\"\nversion = \"0.1.0\"\n\
            hash = \"XYZ\"\n";
        assert!(analizar_bloqueo(hash_malo).is_err());
        let campo_extra = format!(
            "formato = \"zor.lock\"\nversion = 1\n\n[[paquete]]\n\
             nombre = \"saludo\"\nruta = \"paquetes/saludo\"\nversion = \"0.1.0\"\n\
             hash = \"{}\"\nextra = \"x\"\n",
            "a".repeat(64)
        );
        assert!(analizar_bloqueo(&campo_extra).is_err());
        let sin_dependencias =
            analizar_bloqueo("formato = \"zor.lock\"\nversion = 1\n").expect("vacío válido");
        assert_eq!(sin_dependencias.len(), 0);
    }

    #[test]
    fn sbom_contiene_nombre_hash_y_escapa_comillas() {
        let componentes = vec![EntradaBloqueo {
            nombre: "saludo \"grande\" \\ zor".to_string(),
            ruta: "paquetes/saludo".to_string(),
            version: "0.1.0".to_string(),
            hash: "a".repeat(64),
        }];
        let json = sbom_json("Mi \"App\"", "1.0.0", &componentes);
        assert!(json.contains("\"bomFormat\": \"CycloneDX\""), "{json}");
        assert!(json.contains("\"specVersion\": \"1.5\""), "{json}");
        assert!(json.contains("\"name\": \"Mi \\\"App\\\"\""), "{json}");
        assert!(
            json.contains("\"name\": \"saludo \\\"grande\\\" \\\\ zor\""),
            "{json}"
        );
        assert!(json.contains("\"alg\": \"SHA-256\""), "{json}");
        assert!(json.contains(&"a".repeat(64)), "{json}");
        assert!(json.contains("\"value\": \"paquetes/saludo\""), "{json}");
        assert!(json.contains("\"value\": \"local\""), "{json}");
    }

    #[test]
    fn sbom_de_zorc_declara_mit_y_dependencias_revisadas() {
        let json = sbom_zorc();
        assert!(json.contains("\"name\": \"zorc\""), "{json}");
        assert!(
            json.contains(&format!(
                "\"version\": \"{}\"",
                crate::VERSION_IMPLEMENTACION
            )),
            "{json}"
        );
        assert!(json.contains("\"id\": \"MIT\""), "{json}");
        assert!(json.contains("dependencias externas"), "{json}");
        // Árbol completo de Cargo.lock con licencias y checksums.
        for nombre in ["rustls", "ed25519-dalek", "landlock", "seccompiler"] {
            assert!(json.contains(&format!("\"name\": \"{nombre}\"")), "{json}");
        }
        assert!(json.contains("licencia"), "{json}");
        assert_eq!(
            json.matches("\"type\": \"library\"").count(),
            crate::dependencias::DEPENDENCIAS_ZORC.len(),
            "{json}"
        );
    }
}
