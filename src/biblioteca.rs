//! Biblioteca estándar de la Etapa 6: archivos delimitados y HTTP.
//!
//! Implementa las APIs de la especificación §13 ampliada en esta
//! etapa: `leer_archivo` y `escribir_archivo` (capacidades
//! `archivos.leer` / `archivos.escribir` con raíz `en "..."`) y
//! `http_obtener` (capacidad `red.conectar` con destino `a "..."`).
//! La autorización (declarado ∩ concedido) la deciden el runtime, el
//! broker de Zor Shield o el código generado; aquí vive la operación
//! ya autorizada con sus límites, compartida por el intérprete y el
//! broker para que la paridad no dependa de duplicar lógica. El
//! código generado por la Etapa 4 lleva su propia copia equivalente
//! en la plantilla, porque el ejecutable es autocontenido.
//!
//! Seguridad, sin exagerar: las rutas del programa son relativas a
//! una raíz declarada; `..`, rutas absolutas y enlaces simbólicos
//! que salen de la raíz se rechazan tras canonicalizar. `http://`
//! va en claro y `https://` usa TLS de `rustls` con verificación de
//! certificado y de host contra las raíces públicas de Mozilla
//! (`webpki-roots`), desde el cierre de parciales de 0.9.0 con
//! dependencias revisadas (docs/DEPENDENCIAS.md); nada de TLS a
//! mano. El ejecutable generado por `compilar` no enlaza la
//! biblioteca TLS y rechaza `https://` de forma cerrada. Nada de
//! esto está auditado por un tercero.

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{TcpStream, ToSocketAddrs as _};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::runtime::ErrorEjecucion;

/// Tamaño máximo de un archivo leído o escrito, en bytes.
pub const LIMITE_BYTES_ARCHIVO: usize = 1_000_000;

/// Tamaño máximo del cuerpo de una respuesta HTTP, en bytes.
pub const LIMITE_BYTES_HTTP: usize = 1_000_000;

/// Timeout por defecto de una petición HTTP (conexión y lectura).
pub const TIMEOUT_HTTP_POR_DEFECTO: Duration = Duration::from_secs(5);

fn error_archivo(mensaje: impl Into<String>) -> ErrorEjecucion {
    ErrorEjecucion::nuevo("archivo", mensaje)
}

fn error_red(mensaje: impl Into<String>) -> ErrorEjecucion {
    ErrorEjecucion::nuevo("red", mensaje)
}

/// Resuelve `ruta` dentro de una de las raíces declaradas.
///
/// La raíz declarada es relativa a `base` (el directorio del
/// proyecto). La ruta del programa debe ser relativa, sin `..` ni
/// componentes raíz; el destino final, tras canonicalizar la raíz y
/// el archivo (o su directorio padre si aún no existe), debe quedar
/// dentro de la raíz canonicalizada, de modo que un enlace
/// simbólico que apunta fuera se rechaza.
fn resolver_en_raiz(
    base: &Path,
    raices: &[String],
    ruta: &str,
    para_escribir: bool,
) -> Result<PathBuf, ErrorEjecucion> {
    if raices.is_empty() {
        return Err(ErrorEjecucion::nuevo(
            "capacidad",
            "no hay ninguna raíz declarada para archivos en el manifiesto",
        ));
    }
    let ruta_path = Path::new(ruta);
    if ruta.is_empty()
        || ruta_path.is_absolute()
        || ruta_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(error_archivo(format!(
            "ruta fuera de la raíz permitida: «{ruta}» (debe ser relativa y sin «..»)"
        )));
    }
    let mut ultimo_error = None;
    for raiz in raices {
        match resolver_en_una_raiz(base, raiz, ruta_path, para_escribir) {
            Ok(resuelta) => return Ok(resuelta),
            Err(error) => ultimo_error = Some(error),
        }
    }
    Err(ultimo_error.unwrap_or_else(|| error_archivo("ruta fuera de la raíz permitida")))
}

fn resolver_en_una_raiz(
    base: &Path,
    raiz: &str,
    ruta: &Path,
    para_escribir: bool,
) -> Result<PathBuf, ErrorEjecucion> {
    let raiz_absoluta = if Path::new(raiz).is_absolute() {
        PathBuf::from(raiz)
    } else {
        base.join(raiz)
    };
    let raiz_canonica = fs::canonicalize(&raiz_absoluta).map_err(|fallo| {
        error_archivo(format!(
            "la raíz declarada «{raiz}» no existe o no es accesible: {fallo}"
        ))
    })?;
    if !raiz_canonica.is_dir() {
        return Err(error_archivo(format!(
            "la raíz declarada «{raiz}» no es un directorio"
        )));
    }
    let candidata = raiz_canonica.join(ruta);
    // Canonicalizar el destino si existe (atrapa symlinks que salen)
    // o su padre si se va a crear (atrapa symlinks en el camino).
    let a_canonicalizar = if candidata.exists() || candidata.is_symlink() {
        candidata.clone()
    } else if para_escribir {
        candidata
            .parent()
            .map_or_else(|| raiz_canonica.clone(), Path::to_path_buf)
    } else {
        candidata.clone()
    };
    let canonica = fs::canonicalize(&a_canonicalizar).map_err(|fallo| {
        error_archivo(format!("no se pudo resolver «{}»: {fallo}", ruta.display()))
    })?;
    if !canonica.starts_with(&raiz_canonica) {
        return Err(error_archivo(format!(
            "ruta fuera de la raíz permitida: «{}»",
            ruta.display()
        )));
    }
    if para_escribir && !candidata.exists() {
        // El padre canonicalizado está dentro; el nombre final es un
        // componente simple (sin `..`, ya rechazado arriba).
        let nombre = candidata.file_name().ok_or_else(|| {
            error_archivo(format!("ruta de archivo inválida: «{}»", ruta.display()))
        })?;
        return Ok(canonica.join(nombre));
    }
    Ok(canonica)
}

/// `leer_archivo(ruta) -> Texto`: lee un archivo de texto UTF-8
/// dentro de una raíz declarada, con límite de tamaño.
///
/// # Errores
///
/// `capacidad` sin raíz, `archivo` si la ruta escapa de la raíz, no
/// existe, no es UTF-8 o es un directorio, y `limite` si supera
/// [`LIMITE_BYTES_ARCHIVO`].
#[allow(clippy::missing_errors_doc)]
pub fn leer_archivo_delimitado(
    base: &Path,
    raices: &[String],
    ruta: &str,
) -> Result<String, ErrorEjecucion> {
    let resuelta = resolver_en_raiz(base, raices, ruta, false)?;
    let metadatos = fs::metadata(&resuelta)
        .map_err(|fallo| error_archivo(format!("no se pudo leer «{ruta}»: {fallo}")))?;
    if !metadatos.is_file() {
        return Err(error_archivo(format!("«{ruta}» no es un archivo")));
    }
    if metadatos.len() > LIMITE_BYTES_ARCHIVO as u64 {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!("«{ruta}» supera el límite de {LIMITE_BYTES_ARCHIVO} bytes por archivo"),
        ));
    }
    let bytes = fs::read(&resuelta)
        .map_err(|fallo| error_archivo(format!("no se pudo leer «{ruta}»: {fallo}")))?;
    if bytes.len() > LIMITE_BYTES_ARCHIVO {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!("«{ruta}» supera el límite de {LIMITE_BYTES_ARCHIVO} bytes por archivo"),
        ));
    }
    String::from_utf8(bytes)
        .map_err(|_| error_archivo(format!("«{ruta}» no contiene texto UTF-8 válido")))
}

/// `escribir_archivo(ruta, contenido) -> Nulo`: crea o reemplaza un
/// archivo de texto dentro de una raíz declarada. No crea
/// directorios: el directorio padre debe existir dentro de la raíz.
///
/// # Errores
///
/// Como [`leer_archivo_delimitado`], y `limite` si el contenido
/// supera [`LIMITE_BYTES_ARCHIVO`].
#[allow(clippy::missing_errors_doc)]
pub fn escribir_archivo_delimitado(
    base: &Path,
    raices: &[String],
    ruta: &str,
    contenido: &str,
) -> Result<(), ErrorEjecucion> {
    if contenido.len() > LIMITE_BYTES_ARCHIVO {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!("el contenido supera el límite de {LIMITE_BYTES_ARCHIVO} bytes por archivo"),
        ));
    }
    let resuelta = resolver_en_raiz(base, raices, ruta, true)?;
    if resuelta.is_dir() {
        return Err(error_archivo(format!("«{ruta}» es un directorio")));
    }
    fs::write(&resuelta, contenido)
        .map_err(|fallo| error_archivo(format!("no se pudo escribir «{ruta}»: {fallo}")))
}

/// Partes de una URL `http://` o `https://` ya validada.
struct UrlHttp {
    host: String,
    puerto: u16,
    ruta: String,
    tls: bool,
}

fn analizar_url(url: &str) -> Result<UrlHttp, ErrorEjecucion> {
    let (resto, tls) = if let Some(resto) = url.strip_prefix("https://") {
        (resto, true)
    } else if let Some(resto) = url.strip_prefix("http://") {
        (resto, false)
    } else {
        return Err(error_red(format!(
            "URL no admitida: «{url}» (solo http:// o https:// con destino declarado)"
        )));
    };
    let puerto_defecto: u16 = if tls { 443 } else { 80 };
    // Etapa 7: ningún carácter de control ni espacio en toda la URL.
    // Antes solo se revisaba la autoridad y un CRLF en la ruta podía
    // partir la petición HTTP (inyección de cabeceras).
    if resto.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(error_red(format!("URL no admitida: «{url}»")));
    }
    let (autoridad, ruta) = match resto.find('/') {
        Some(indice) => (&resto[..indice], &resto[indice..]),
        None => (resto, "/"),
    };
    if autoridad.is_empty() || autoridad.contains('@') || autoridad.contains(char::is_whitespace) {
        return Err(error_red(format!("URL no admitida: «{url}»")));
    }
    let (host, puerto) = if let Some(cierre) = autoridad
        .strip_prefix('[')
        .and_then(|r| r.find(']').map(|fin| (r[..fin].to_string(), &r[fin + 1..])))
    {
        let puerto = if cierre.1.is_empty() {
            puerto_defecto
        } else if let Some(p) = cierre.1.strip_prefix(':') {
            p.parse::<u16>()
                .map_err(|_| error_red(format!("puerto inválido en «{url}»")))?
        } else {
            return Err(error_red(format!("URL no admitida: «{url}»")));
        };
        (cierre.0, puerto)
    } else if let Some((host, puerto)) = autoridad.rsplit_once(':') {
        (
            host.to_string(),
            puerto
                .parse::<u16>()
                .map_err(|_| error_red(format!("puerto inválido en «{url}»")))?,
        )
    } else {
        (autoridad.to_string(), puerto_defecto)
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | ':'))
    {
        return Err(error_red(format!("URL sin destino válido: «{url}»")));
    }
    Ok(UrlHttp {
        host,
        puerto,
        ruta: ruta.to_string(),
        tls,
    })
}

/// Flujo de lectura y escritura: TCP en claro o TLS sobre TCP.
trait LeerEscribir: std::io::Read + std::io::Write {}
impl<T: std::io::Read + std::io::Write> LeerEscribir for T {}

fn destino_permitido(destinos: &[String], url: &UrlHttp) -> bool {
    destinos.iter().any(|destino| {
        let destino = destino.trim();
        destino.eq_ignore_ascii_case(&url.host)
            || destino.eq_ignore_ascii_case(&format!("{}:{}", url.host, url.puerto))
    })
}

/// `http_obtener(url) -> Texto`: GET HTTP/1.1, solo a un destino
/// declarado (`red.conectar a "host"` o `a "host:puerto"`), con
/// timeout y límite de respuesta. `http://` va en claro;
/// `https://` usa TLS (`rustls`) con verificación de certificado y
/// de host (SNI incluido) contra las raíces públicas de Mozilla
/// (`webpki-roots`). Las redirecciones se rechazan: no se sigue a
/// otro destino sin declarar.
///
/// # Errores
///
/// `capacidad` si el destino no está declarado, `red` ante URL no
/// admitida, fallo de conexión, timeout, estado no 2xx o
/// redirección, y `limite` si el cuerpo supera
/// [`LIMITE_BYTES_HTTP`].
#[allow(clippy::missing_errors_doc)]
pub fn http_obtener(
    url: &str,
    destinos: &[String],
    timeout: Duration,
) -> Result<String, ErrorEjecucion> {
    http_obtener_interno(url, destinos, timeout, None)
}

/// Como [`http_obtener`], pero verificando TLS solo contra las
/// raíces DER dadas en vez de las públicas. Existe para pruebas con
/// un servidor TLS local y certificado autofirmado, y para uso
/// embebido con una PKI propia; **no** está expuesto a programas Zor
/// ni a la CLI, que siempre verifican contra las raíces públicas.
///
/// # Errores
///
/// Los de [`http_obtener`], y `red` si una raíz DER no es válida.
#[allow(clippy::missing_errors_doc)]
pub fn http_obtener_con_raices_tls(
    url: &str,
    destinos: &[String],
    timeout: Duration,
    raices_der: &[Vec<u8>],
) -> Result<String, ErrorEjecucion> {
    http_obtener_interno(url, destinos, timeout, Some(raices_der))
}

fn http_obtener_interno(
    url: &str,
    destinos: &[String],
    timeout: Duration,
    raices_tls: Option<&[Vec<u8>]>,
) -> Result<String, ErrorEjecucion> {
    let url_http = analizar_url(url)?;
    if !destino_permitido(destinos, &url_http) {
        return Err(ErrorEjecucion::nuevo(
            "capacidad",
            format!(
                "destino de red no declarado: «{}» (declara red.conectar a \"{}\")",
                url_http.host, url_http.host
            ),
        ));
    }
    let direcciones: Vec<_> = (url_http.host.as_str(), url_http.puerto)
        .to_socket_addrs()
        .map_err(|fallo| error_red(format!("no se pudo resolver «{}»: {fallo}", url_http.host)))?
        .collect();
    if direcciones.is_empty() {
        return Err(error_red(format!(
            "no se pudo resolver «{}»",
            url_http.host
        )));
    }
    let mut ultimo_error = None;
    let mut flujo = None;
    for direccion in &direcciones {
        match TcpStream::connect_timeout(direccion, timeout) {
            Ok(conexion) => {
                flujo = Some(conexion);
                break;
            }
            Err(fallo) => ultimo_error = Some(fallo),
        }
    }
    let flujo_tcp = flujo.ok_or_else(|| {
        error_red(format!(
            "no se pudo conectar con «{}:{}»: {}",
            url_http.host,
            url_http.puerto,
            ultimo_error.map_or_else(|| "sin direcciones".to_string(), |e| e.to_string())
        ))
    })?;
    flujo_tcp
        .set_read_timeout(Some(timeout))
        .and_then(|()| flujo_tcp.set_write_timeout(Some(timeout)))
        .map_err(|fallo| error_red(format!("no se pudo fijar el timeout: {fallo}")))?;
    // https: TLS con verificación de certificado y host (SNI con el
    // host de la URL) sobre el mismo TCP y los mismos timeouts. Un
    // certificado inválido o de otro host hace fallar el handshake
    // al escribir/leer, con error `red`, sin enviar la petición en
    // claro ni degradar a http.
    let mut flujo: Box<dyn LeerEscribir> = if url_http.tls {
        Box::new(flujo_tls(flujo_tcp, &url_http.host, raices_tls)?)
    } else {
        Box::new(flujo_tcp)
    };
    let puerto_defecto: u16 = if url_http.tls { 443 } else { 80 };
    let host_cabecera = if url_http.puerto == puerto_defecto {
        url_http.host.clone()
    } else {
        format!("{}:{}", url_http.host, url_http.puerto)
    };
    let peticion = format!(
        "GET {} HTTP/1.1\r\nHost: {host_cabecera}\r\nAccept: text/plain, */*\r\nConnection: close\r\n\r\n",
        url_http.ruta
    );
    flujo
        .write_all(peticion.as_bytes())
        .map_err(|fallo| error_red(format!("no se pudo enviar la petición: {fallo}")))?;
    // Cabeceras acotadas + cuerpo acotado: nunca se lee sin límite.
    let tope_total = LIMITE_BYTES_HTTP + 64 * 1024;
    let mut respuesta = Vec::new();
    let mut bufer = [0_u8; 8192];
    loop {
        let leidos = match flujo.read(&mut bufer) {
            Ok(leidos) => leidos,
            Err(fallo) => {
                // TLS sin close_notify tras un cuerpo ya completo
                // (Content-Length cumplido o chunked terminado): la
                // respuesta es válida, no un error de red.
                if respuesta_esta_completa(&respuesta) {
                    break;
                }
                return Err(
                    if fallo.kind() == std::io::ErrorKind::WouldBlock
                        || fallo.kind() == std::io::ErrorKind::TimedOut
                    {
                        error_red(format!(
                            "la petición a «{}» superó el timeout de {} ms",
                            url_http.host,
                            timeout.as_millis()
                        ))
                    } else {
                        error_red(format!("fallo al leer la respuesta: {fallo}"))
                    },
                );
            }
        };
        if leidos == 0 {
            break;
        }
        respuesta.extend_from_slice(&bufer[..leidos]);
        if respuesta.len() > tope_total {
            return Err(ErrorEjecucion::nuevo(
                "limite",
                format!("la respuesta supera el límite de {LIMITE_BYTES_HTTP} bytes"),
            ));
        }
    }
    let texto = String::from_utf8_lossy(&respuesta);
    let (cabeceras, cuerpo_crudo) = texto
        .split_once("\r\n\r\n")
        .ok_or_else(|| error_red("respuesta HTTP malformada: sin fin de cabeceras"))?;
    let mut lineas = cabeceras.lines();
    let estado = lineas.next().unwrap_or_default();
    let codigo: u16 = estado
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| error_red(format!("respuesta HTTP malformada: «{estado}»")))?;
    if (300..400).contains(&codigo) {
        return Err(error_red(format!(
            "redirección HTTP {codigo} rechazada: no se sigue a destinos sin declarar"
        )));
    }
    if !(200..300).contains(&codigo) {
        return Err(error_red(format!(
            "el servidor respondió HTTP {codigo} a «{}»",
            url_http.host
        )));
    }
    let es_chunked = cabeceras.lines().any(|linea| {
        linea.to_ascii_lowercase().starts_with("transfer-encoding:")
            && linea.to_ascii_lowercase().contains("chunked")
    });
    let cuerpo = if es_chunked {
        decodificar_chunked(cuerpo_crudo)?
    } else {
        cuerpo_crudo.to_string()
    };
    if cuerpo.len() > LIMITE_BYTES_HTTP {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!("la respuesta supera el límite de {LIMITE_BYTES_HTTP} bytes"),
        ));
    }
    Ok(cuerpo)
}

/// Si la respuesta ya trae cabeceras completas y el cuerpo entero
/// según `Content-Length` o el terminador chunked.
fn respuesta_esta_completa(respuesta: &[u8]) -> bool {
    let texto = String::from_utf8_lossy(respuesta);
    let Some((cabeceras, cuerpo)) = texto.split_once("\r\n\r\n") else {
        return false;
    };
    for linea in cabeceras.lines() {
        let minusculas = linea.to_ascii_lowercase();
        if let Some(valor) = minusculas.strip_prefix("content-length:") {
            if let Ok(esperado) = valor.trim().parse::<usize>() {
                return cuerpo.len() >= esperado;
            }
        }
        if minusculas.starts_with("transfer-encoding:") && minusculas.contains("chunked") {
            return cuerpo.ends_with("0\r\n\r\n") || cuerpo.contains("\r\n0\r\n");
        }
    }
    false
}

/// Envuelve el TCP en TLS de cliente (`rustls`, proveedor `ring`):
/// raíces públicas de Mozilla salvo raíces DER explícitas (pruebas),
/// SNI y verificación de host con el host de la URL.
fn flujo_tls(
    flujo_tcp: TcpStream,
    host: &str,
    raices_tls: Option<&[Vec<u8>]>,
) -> Result<rustls::StreamOwned<rustls::ClientConnection, TcpStream>, ErrorEjecucion> {
    let mut raices = rustls::RootCertStore::empty();
    match raices_tls {
        Some(der) => {
            for certificado in der {
                raices
                    .add(rustls_pki_types::CertificateDer::from(certificado.clone()))
                    .map_err(|fallo| error_red(format!("raíz TLS no válida: {fallo}")))?;
            }
        }
        None => {
            raices.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        }
    }
    // ring como proveedor criptográfico de rustls: no ofrece
    // algoritmos post-cuánticos (de ahí el aviso de deprecación de
    // rustls), limitación aceptada y documentada en
    // docs/DEPENDENCIAS.md; TLS 1.2/1.3 clásico verificado.
    #[allow(deprecated)]
    let configuracion = rustls::ClientConfig::builder_with_provider(std::sync::Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|fallo| error_red(format!("TLS no disponible: {fallo}")))?
    .with_root_certificates(raices)
    .with_no_client_auth();
    let nombre_servidor = rustls_pki_types::ServerName::try_from(host.to_string())
        .map_err(|_| error_red(format!("host no válido para TLS: «{host}»")))?;
    let conexion =
        rustls::ClientConnection::new(std::sync::Arc::new(configuracion), nombre_servidor)
            .map_err(|fallo| error_red(format!("no se pudo iniciar TLS con «{host}»: {fallo}")))?;
    Ok(rustls::StreamOwned::new(conexion, flujo_tcp))
}

fn decodificar_chunked(cuerpo: &str) -> Result<String, ErrorEjecucion> {
    let mut salida = String::new();
    let mut resto = cuerpo;
    loop {
        let (linea_tamano, tras) = resto
            .split_once("\r\n")
            .ok_or_else(|| error_red("respuesta chunked malformada"))?;
        let tamano = usize::from_str_radix(
            linea_tamano.trim().split(';').next().unwrap_or("").trim(),
            16,
        )
        .map_err(|_| error_red("respuesta chunked malformada: tamaño inválido"))?;
        if tamano == 0 {
            return Ok(salida);
        }
        if tras.len() < tamano {
            return Err(error_red("respuesta chunked truncada"));
        }
        // Etapa 7: un tamaño que parte un carácter UTF-8 multibyte
        // hacía panic al cortar el texto; es respuesta malformada.
        if !tras.is_char_boundary(tamano) {
            return Err(error_red(
                "respuesta chunked malformada: fragmento parte un carácter UTF-8",
            ));
        }
        salida.push_str(&tras[..tamano]);
        if salida.len() > LIMITE_BYTES_HTTP {
            return Err(ErrorEjecucion::nuevo(
                "limite",
                format!("la respuesta supera el límite de {LIMITE_BYTES_HTTP} bytes"),
            ));
        }
        resto = tras[tamano..]
            .strip_prefix("\r\n")
            .unwrap_or(&tras[tamano..]);
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        escribir_archivo_delimitado, http_obtener, leer_archivo_delimitado, LIMITE_BYTES_ARCHIVO,
    };
    use std::fs;
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::time::Duration;

    fn temporal(nombre: &str) -> PathBuf {
        let ruta =
            std::env::temp_dir().join(format!("zor-biblioteca-{}-{nombre}", std::process::id()));
        let _ = fs::remove_dir_all(&ruta);
        fs::create_dir_all(&ruta).expect("temporal");
        ruta
    }

    #[test]
    fn archivos_dentro_de_la_raiz_y_escapes_denegados() {
        let base = temporal("archivos");
        fs::create_dir_all(base.join("datos")).expect("raíz");
        fs::write(base.join("secreto.txt"), "fuera").expect("secreto");
        let raices = vec!["datos".to_string()];
        escribir_archivo_delimitado(&base, &raices, "nota.txt", "hola").expect("escribir");
        assert_eq!(
            leer_archivo_delimitado(&base, &raices, "nota.txt").expect("leer"),
            "hola"
        );
        for ruta in ["../secreto.txt", "/etc/passwd", "sub/../../secreto.txt"] {
            assert!(
                leer_archivo_delimitado(&base, &raices, ruta).is_err(),
                "{ruta}"
            );
            assert!(
                escribir_archivo_delimitado(&base, &raices, ruta, "x").is_err(),
                "{ruta}"
            );
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(base.join("secreto.txt"), base.join("datos/enlace.txt"))
                .expect("symlink");
            assert!(leer_archivo_delimitado(&base, &raices, "enlace.txt").is_err());
            assert!(escribir_archivo_delimitado(&base, &raices, "enlace.txt", "x").is_err());
            assert_eq!(
                fs::read_to_string(base.join("secreto.txt")).expect("intacto"),
                "fuera"
            );
        }
        let enorme = "x".repeat(LIMITE_BYTES_ARCHIVO + 1);
        assert_eq!(
            escribir_archivo_delimitado(&base, &raices, "enorme.txt", &enorme)
                .expect_err("límite")
                .categoria,
            "limite"
        );
        let _ = fs::remove_dir_all(&base);
    }

    fn servidor(respuesta: &'static str) -> (u16, std::thread::JoinHandle<()>) {
        let oyente = TcpListener::bind("127.0.0.1:0").expect("bind");
        let puerto = oyente.local_addr().expect("addr").port();
        let hilo = std::thread::spawn(move || {
            if let Ok((mut flujo, _)) = oyente.accept() {
                let mut bufer = [0_u8; 4096];
                let _ = flujo.read(&mut bufer);
                let _ = flujo.write_all(respuesta.as_bytes());
            }
        });
        (puerto, hilo)
    }

    #[test]
    fn http_local_permitido_y_denegado_por_destino() {
        let (puerto, hilo) = servidor(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 4\r\n\r\nhola",
        );
        let url = format!("http://127.0.0.1:{puerto}/saludo");
        let destinos = vec![format!("127.0.0.1:{puerto}")];
        assert_eq!(
            http_obtener(&url, &destinos, Duration::from_secs(2)).expect("ok"),
            "hola"
        );
        hilo.join().expect("servidor");
        // Destino no declarado: ni siquiera se conecta.
        let error = http_obtener(&url, &["ejemplo.com".to_string()], Duration::from_secs(2))
            .expect_err("denegado");
        assert_eq!(error.categoria, "capacidad");
        // https a un destino no declarado: capacidad, sin conectar.
        // El TLS real se prueba en tests/seguridad_cierre.rs con un
        // servidor local y certificado autofirmado.
        let error = http_obtener(
            "https://127.0.0.1/saludo",
            &["ejemplo.com".to_string()],
            Duration::from_secs(2),
        )
        .expect_err("https no declarado");
        assert_eq!(error.categoria, "capacidad");
    }

    #[test]
    fn http_timeout_y_respuesta_enorme() {
        // Servidor que acepta y no responde: timeout corto.
        let oyente = TcpListener::bind("127.0.0.1:0").expect("bind");
        let puerto = oyente.local_addr().expect("addr").port();
        let hilo = std::thread::spawn(move || {
            if let Ok((_flujo, _)) = oyente.accept() {
                std::thread::sleep(Duration::from_millis(600));
            }
        });
        let url = format!("http://127.0.0.1:{puerto}/lento");
        let error = http_obtener(
            &url,
            &[format!("127.0.0.1:{puerto}")],
            Duration::from_millis(100),
        )
        .expect_err("timeout");
        assert_eq!(error.categoria, "red");
        hilo.join().expect("servidor lento");

        let cuerpo = "x".repeat(super::LIMITE_BYTES_HTTP + 10);
        let respuesta = Box::leak(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{cuerpo}",
                cuerpo.len()
            )
            .into_boxed_str(),
        );
        let (puerto, hilo) = servidor(respuesta);
        let url = format!("http://127.0.0.1:{puerto}/enorme");
        let error = http_obtener(
            &url,
            &[format!("127.0.0.1:{puerto}")],
            Duration::from_secs(5),
        )
        .expect_err("límite");
        assert_eq!(error.categoria, "limite");
        hilo.join().expect("servidor enorme");
    }
}
