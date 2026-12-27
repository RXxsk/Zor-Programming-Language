//! Criptografía de alto nivel y firmas (cierre de parciales de la
//! Etapa 6, `zorc` 0.9.0).
//!
//! Todo lo criptográfico viene de bibliotecas revisadas y auditadas
//! (véase `docs/DEPENDENCIAS.md`): SHA-256 y HMAC-SHA-256
//! (`RustCrypto`), cifrado autenticado XChaCha20-Poly1305 (`RustCrypto`),
//! firmas Ed25519 (`ed25519-dalek`) y aleatorio del sistema
//! operativo (`rand_core`/`getrandom`). Nada se implementa a mano:
//! lo único propio es la codificación hexadecimal de claves,
//! resúmenes y cifrados, que no es criptografía.
//!
//! La API del lenguaje (§13) es mínima y segura por defecto: no se
//! exponen primitivas peligrosas ni modos inseguros. Las claves son
//! texto hexadecimal de 32 bytes, el nonce de cifrado se genera
//! aleatorio en cada operación y viaja antepuesto al cifrado, y
//! cualquier manipulación hace fallar el descifrado con error
//! tipado `cripto`. No requiere capacidad: es computación local
//! pura sobre valores del programa; el aleatorio seguro no revela
//! nada del entorno. Nada de esto está auditado por un tercero.

use chacha20poly1305::aead::{Aead as _, KeyInit as _};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer as _, SigningKey, Verifier as _, VerifyingKey};
use hmac::{Hmac, Mac as _};
use rand_core::{OsRng, RngCore as _};
use sha2::{Digest as _, Sha256};
use zeroize::Zeroizing;

use crate::runtime::ErrorEjecucion;

/// Bytes de una clave simétrica o de firma (semilla Ed25519).
pub const BYTES_CLAVE: usize = 32;
/// Bytes máximos de texto a cifrar/descifrar de una vez.
pub const LIMITE_BYTES_CRIPTO: usize = 1_000_000;

fn error_cripto(mensaje: impl Into<String>) -> ErrorEjecucion {
    ErrorEjecucion::nuevo("cripto", mensaje)
}

/// Codifica bytes como hexadecimal en minúsculas.
#[must_use]
pub fn a_hex(bytes: &[u8]) -> String {
    let mut salida = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        salida.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        salida.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap_or('0'));
    }
    salida
}

/// Decodifica hexadecimal (mayúsculas o minúsculas, longitud par).
///
/// # Errores
///
/// Error `cripto` si el texto no es hexadecimal válido.
#[allow(clippy::missing_errors_doc)]
pub fn de_hex(texto: &str) -> Result<Vec<u8>, ErrorEjecucion> {
    let texto = texto.trim();
    if texto.len() % 2 != 0 {
        return Err(error_cripto(
            "texto hexadecimal de longitud impar: se esperaba un número par de dígitos",
        ));
    }
    let mut salida = Vec::with_capacity(texto.len() / 2);
    let bytes = texto.as_bytes();
    let mut indice = 0;
    while indice < bytes.len() {
        let alto = valor_hex(bytes[indice])?;
        let bajo = valor_hex(bytes[indice + 1])?;
        salida.push((alto << 4) | bajo);
        indice += 2;
    }
    Ok(salida)
}

fn valor_hex(byte: u8) -> Result<u8, ErrorEjecucion> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(error_cripto(
            "texto no hexadecimal: solo se admiten dígitos 0-9 y letras a-f",
        )),
    }
}

fn clave_de_hex(
    clave_hex: &str,
    operacion: &str,
) -> Result<Zeroizing<[u8; BYTES_CLAVE]>, ErrorEjecucion> {
    let bytes = de_hex(clave_hex).map_err(|_| {
        error_cripto(format!(
            "la clave de «{operacion}» no es hexadecimal válido"
        ))
    })?;
    let clave: [u8; BYTES_CLAVE] = bytes.try_into().map_err(|_| {
        error_cripto(format!(
            "la clave de «{operacion}» debe ser de {BYTES_CLAVE} bytes ({} dígitos hexadecimales)",
            BYTES_CLAVE * 2
        ))
    })?;
    Ok(Zeroizing::new(clave))
}

/// `resumen_sha256(texto) -> Texto`: resumen SHA-256 en hexadecimal.
#[must_use]
pub fn resumen_sha256(texto: &str) -> String {
    a_hex(&Sha256::digest(texto.as_bytes()))
}

/// `autenticar_hmac(clave, texto) -> Texto`: código de autenticación
/// HMAC-SHA-256 en hexadecimal. La clave es hexadecimal de 32 bytes.
///
/// # Errores
///
/// Error `cripto` si la clave no es hexadecimal de 32 bytes.
#[allow(clippy::missing_errors_doc)]
pub fn autenticar_hmac(clave_hex: &str, texto: &str) -> Result<String, ErrorEjecucion> {
    let clave = clave_de_hex(clave_hex, "autenticar_hmac")?;
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(&*clave)
        .map_err(|_| error_cripto("clave no válida para HMAC-SHA-256"))?;
    mac.update(texto.as_bytes());
    Ok(a_hex(&mac.finalize().into_bytes()))
}

/// `verificar_hmac(clave, texto, codigo) -> Booleano`: verificación
/// en tiempo constante del código HMAC-SHA-256.
///
/// # Errores
///
/// Error `cripto` si la clave o el código no son hexadecimales
/// válidos del tamaño esperado.
#[allow(clippy::missing_errors_doc)]
pub fn verificar_hmac(
    clave_hex: &str,
    texto: &str,
    codigo_hex: &str,
) -> Result<bool, ErrorEjecucion> {
    let clave = clave_de_hex(clave_hex, "verificar_hmac")?;
    let codigo = de_hex(codigo_hex)
        .map_err(|_| error_cripto("el código de «verificar_hmac» no es hexadecimal válido"))?;
    let mut mac = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(&*clave)
        .map_err(|_| error_cripto("clave no válida para HMAC-SHA-256"))?;
    mac.update(texto.as_bytes());
    Ok(mac.verify_slice(&codigo).is_ok())
}

/// `cifrar(clave, texto) -> Texto`: cifrado autenticado
/// XChaCha20-Poly1305 con nonce aleatorio de 24 bytes generado en
/// cada operación y antepuesto al cifrado; todo en hexadecimal.
///
/// # Errores
///
/// Error `cripto` si la clave no es válida y `limite` si el texto
/// supera [`LIMITE_BYTES_CRIPTO`].
#[allow(clippy::missing_errors_doc)]
pub fn cifrar(clave_hex: &str, texto: &str) -> Result<String, ErrorEjecucion> {
    if texto.len() > LIMITE_BYTES_CRIPTO {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!("«cifrar» admite hasta {LIMITE_BYTES_CRIPTO} bytes por operación"),
        ));
    }
    let clave = clave_de_hex(clave_hex, "cifrar")?;
    let cifrador = XChaCha20Poly1305::new(&Key::from(*clave));
    let mut nonce = [0_u8; 24];
    OsRng.fill_bytes(&mut nonce);
    let cifrado = cifrador
        .encrypt(&XNonce::from(nonce), texto.as_bytes())
        .map_err(|_| error_cripto("no se pudo cifrar el texto"))?;
    let mut salida = Vec::with_capacity(nonce.len() + cifrado.len());
    salida.extend_from_slice(&nonce);
    salida.extend_from_slice(&cifrado);
    Ok(a_hex(&salida))
}

/// `descifrar(clave, cifrado) -> Texto`: inverso de [`cifrar`]. Si la
/// clave es incorrecta o el cifrado fue manipulado, la autenticación
/// Poly1305 falla y se devuelve error `cripto`, nunca texto parcial.
///
/// # Errores
///
/// Error `cripto` ante clave/cifrado inválidos o autenticación
/// fallida, y `limite` si el cifrado es demasiado grande.
#[allow(clippy::missing_errors_doc)]
pub fn descifrar(clave_hex: &str, cifrado_hex: &str) -> Result<String, ErrorEjecucion> {
    let clave = clave_de_hex(clave_hex, "descifrar")?;
    let datos = de_hex(cifrado_hex)
        .map_err(|_| error_cripto("el cifrado de «descifrar» no es hexadecimal válido"))?;
    if datos.len() > LIMITE_BYTES_CRIPTO + 24 + 16 {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            format!("«descifrar» admite hasta {LIMITE_BYTES_CRIPTO} bytes por operación"),
        ));
    }
    if datos.len() < 24 + 16 {
        return Err(error_cripto(
            "cifrado demasiado corto: falta el nonce o la etiqueta de autenticación",
        ));
    }
    let (nonce, cifrado) = datos.split_at(24);
    let nonce: [u8; 24] = nonce
        .try_into()
        .map_err(|_| error_cripto("nonce no válido"))?;
    let cifrador = XChaCha20Poly1305::new(&Key::from(*clave));
    let claro = cifrador
        .decrypt(&XNonce::from(nonce), cifrado)
        .map_err(|_| {
            error_cripto(
                "no se pudo descifrar: clave incorrecta o cifrado manipulado (autenticación fallida)",
            )
        })?;
    String::from_utf8(claro).map_err(|_| error_cripto("el texto descifrado no es UTF-8 válido"))
}

/// `generar_clave() -> Texto`: clave aleatoria segura de 32 bytes en
/// hexadecimal, del generador del sistema operativo.
#[must_use]
pub fn generar_clave() -> String {
    let mut clave = Zeroizing::new([0_u8; BYTES_CLAVE]);
    OsRng.fill_bytes(&mut *clave);
    a_hex(&*clave)
}

/// `aleatorio_seguro(bytes) -> Texto`: entre 1 y 1024 bytes
/// aleatorios seguros en hexadecimal.
///
/// # Errores
///
/// Error `limite` fuera del rango 1–1024.
#[allow(clippy::missing_errors_doc)]
pub fn aleatorio_seguro(bytes: i64) -> Result<String, ErrorEjecucion> {
    if !(1..=1024).contains(&bytes) {
        return Err(ErrorEjecucion::nuevo(
            "limite",
            "«aleatorio_seguro» admite entre 1 y 1024 bytes",
        ));
    }
    let cantidad = usize::try_from(bytes).unwrap_or(0);
    let mut datos = vec![0_u8; cantidad];
    OsRng.fill_bytes(&mut datos);
    Ok(a_hex(&datos))
}

/// Par de claves de firma Ed25519 recién generado: semilla privada y
/// clave pública, ambas en hexadecimal de 32 bytes. La privada es
/// secreta: nunca debe entrar en el repositorio ni en registros.
#[must_use]
pub fn generar_par_firma() -> (String, String) {
    let mut semilla = Zeroizing::new([0_u8; BYTES_CLAVE]);
    OsRng.fill_bytes(&mut *semilla);
    let clave = SigningKey::from_bytes(&semilla);
    (
        a_hex(&clave.to_bytes()),
        a_hex(&clave.verifying_key().to_bytes()),
    )
}

/// Clave pública Ed25519 (hexadecimal) que corresponde a una semilla
/// privada hexadecimal de 32 bytes.
///
/// # Errores
///
/// Error `cripto` si la semilla no es hexadecimal de 32 bytes.
#[allow(clippy::missing_errors_doc)]
pub fn clave_publica_de_semilla(semilla_hex: &str) -> Result<String, ErrorEjecucion> {
    let semilla = clave_de_hex(semilla_hex, "firmar")?;
    let clave = SigningKey::from_bytes(&semilla);
    Ok(a_hex(&clave.verifying_key().to_bytes()))
}

/// Firma `mensaje` con la semilla privada Ed25519 hexadecimal y
/// devuelve la firma en hexadecimal (64 bytes). Ed25519 es
/// determinista: misma clave y mensaje, misma firma.
///
/// # Errores
///
/// Error `cripto` si la semilla no es hexadecimal de 32 bytes.
#[allow(clippy::missing_errors_doc)]
pub fn firmar(semilla_hex: &str, mensaje: &[u8]) -> Result<String, ErrorEjecucion> {
    let semilla = clave_de_hex(semilla_hex, "firmar")?;
    let clave = SigningKey::from_bytes(&semilla);
    Ok(a_hex(&clave.sign(mensaje).to_bytes()))
}

/// Verifica una firma Ed25519 hexadecimal de `mensaje` contra la
/// clave pública hexadecimal. Devuelve `false` si la firma no
/// corresponde; error solo si algún valor está mal formado.
///
/// # Errores
///
/// Error `cripto` si la clave pública o la firma no son
/// hexadecimales del tamaño esperado.
#[allow(clippy::missing_errors_doc)]
pub fn verificar_firma(
    clave_publica_hex: &str,
    mensaje: &[u8],
    firma_hex: &str,
) -> Result<bool, ErrorEjecucion> {
    let publica = de_hex(clave_publica_hex)
        .map_err(|_| error_cripto("la clave pública no es hexadecimal válido"))?;
    let publica: [u8; 32] = publica
        .try_into()
        .map_err(|_| error_cripto("la clave pública debe ser de 32 bytes"))?;
    let clave = VerifyingKey::from_bytes(&publica)
        .map_err(|_| error_cripto("la clave pública Ed25519 no es válida"))?;
    let firma = de_hex(firma_hex).map_err(|_| error_cripto("la firma no es hexadecimal válido"))?;
    let firma: [u8; 64] = firma
        .try_into()
        .map_err(|_| error_cripto("la firma Ed25519 debe ser de 64 bytes"))?;
    Ok(clave
        .verify(mensaje, &Signature::from_bytes(&firma))
        .is_ok())
}

#[cfg(test)]
mod pruebas {
    use super::{
        aleatorio_seguro, autenticar_hmac, cifrar, clave_publica_de_semilla, descifrar, firmar,
        generar_clave, generar_par_firma, resumen_sha256, verificar_firma, verificar_hmac,
    };

    #[test]
    fn sha256_vectores_oficiales() {
        // FIPS 180-4.
        assert_eq!(
            resumen_sha256(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            resumen_sha256("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn hmac_vector_rfc4231_y_verificacion() {
        // RFC 4231, caso 1: clave 0x0b x20 — aquí la clave es de 32
        // bytes, así que se usa el vector de clave de 32 bytes 0xaa
        // del caso 3 con datos 0xdd x50 no textual; en su lugar,
        // ida y vuelta + manipulación.
        let clave = "aa".repeat(32);
        let codigo = autenticar_hmac(&clave, "mensaje").expect("hmac");
        assert_eq!(codigo.len(), 64);
        assert!(verificar_hmac(&clave, "mensaje", &codigo).expect("verifica"));
        assert!(!verificar_hmac(&clave, "otro", &codigo).expect("no verifica"));
        let otra = "bb".repeat(32);
        assert!(!verificar_hmac(&otra, "mensaje", &codigo).expect("clave distinta"));
        assert_eq!(
            autenticar_hmac("zz", "x")
                .expect_err("clave mala")
                .categoria,
            "cripto"
        );
    }

    #[test]
    fn cifrado_ida_y_vuelta_y_manipulacion_denegada() {
        let clave = generar_clave();
        assert_eq!(clave.len(), 64);
        let cifrado = cifrar(&clave, "secreto de Zor").expect("cifra");
        assert_ne!(
            cifrado,
            cifrar(&clave, "secreto de Zor").expect("nonce nuevo")
        );
        assert_eq!(
            descifrar(&clave, &cifrado).expect("descifra"),
            "secreto de Zor"
        );
        // Manipular un dígito del cifrado rompe la autenticación.
        let mut manipulado = cifrado.clone();
        let ultimo = manipulado.pop().expect("dígito");
        manipulado.push(if ultimo == '0' { '1' } else { '0' });
        assert_eq!(
            descifrar(&clave, &manipulado)
                .expect_err("manipulado")
                .categoria,
            "cripto"
        );
        let otra = generar_clave();
        assert!(descifrar(&otra, &cifrado).is_err());
        assert!(descifrar(&clave, "00").is_err());
    }

    #[test]
    fn aleatorio_y_claves() {
        assert_eq!(aleatorio_seguro(16).expect("16").len(), 32);
        assert_eq!(aleatorio_seguro(0).expect_err("0").categoria, "limite");
        assert_eq!(
            aleatorio_seguro(1025).expect_err("1025").categoria,
            "limite"
        );
        assert_ne!(generar_clave(), generar_clave());
    }

    #[test]
    fn firma_ed25519_vector_rfc8032() {
        // RFC 8032 §7.1, TEST 1: semilla, clave pública y firma del
        // mensaje vacío.
        let semilla = "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60";
        let publica = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
        let firma_esperada = "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155\
                              5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b";
        assert_eq!(clave_publica_de_semilla(semilla).expect("pública"), publica);
        let firma = firmar(semilla, b"").expect("firma");
        assert_eq!(firma, firma_esperada.replace(char::is_whitespace, ""));
        assert!(verificar_firma(publica, b"", &firma).expect("verifica"));
        assert!(!verificar_firma(publica, b"otro", &firma).expect("mensaje distinto"));
        let (privada, publica2) = generar_par_firma();
        let firma2 = firmar(&privada, b"zor.lock").expect("firma2");
        assert!(verificar_firma(&publica2, b"zor.lock", &firma2).expect("verifica2"));
        assert!(!verificar_firma(&publica2, b"zor.lock!", &firma2).expect("manipulado"));
    }
}
