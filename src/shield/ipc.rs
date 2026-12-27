//! IPC tipado, validado y limitado entre supervisor y trabajador
//! (Etapa 5, Zor Shield).
//!
//! Protocolo propio, sin dependencias externas, sobre las tuberías
//! estándar del proceso hijo (stdin del trabajador para órdenes del
//! supervisor, stdout del trabajador para mensajes al supervisor; el
//! stderr del trabajador queda capturado aparte por el supervisor).
//!
//! Formato de marco: longitud de la carga en 4 bytes big-endian,
//! seguida de la carga en UTF-8. La carga es una línea de campos
//! separados por tabuladores; el primer campo es la etiqueta del tipo
//! de mensaje y los campos de texto escapan `\\`, tabulador, salto de
//! línea y retorno de carro. Todo marco se valida al recibirse:
//! longitud dentro del límite, UTF-8 válido, etiqueta conocida,
//! número exacto de campos, escapes válidos y números dentro de
//! rango. Un marco inválido es un error de protocolo: el supervisor
//! termina al trabajador y sobrevive; nunca se interpreta a medias.
//!
//! Solo cruzan valores serializables (texto, enteros, booleanos): los
//! préstamos nunca cruzan esta frontera (especificación §12.3). El
//! protocolo no permite ejecutar comandos arbitrarios ni pasar
//! handles: las únicas peticiones del trabajador son salida de
//! consola, una línea de entrada y operaciones de capacidad que el
//! broker autoriza una a una.

use std::io::{self, Read, Write};

/// Versión del protocolo IPC supervisor↔trabajador.
pub const VERSION_PROTOCOLO: u32 = 3;

/// Tamaño máximo por defecto de la carga de un marco, en bytes.
pub const LIMITE_BYTES_MENSAJE_POR_DEFECTO: usize = 4 * 1024 * 1024;

/// Error de protocolo IPC: marco malformado, desconocido o enorme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErrorIpc(pub String);

impl std::fmt::Display for ErrorIpc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "IPC inválido: {}", self.0)
    }
}

impl std::error::Error for ErrorIpc {}

fn invalido(mensaje: impl Into<String>) -> ErrorIpc {
    ErrorIpc(mensaje.into())
}

/// Mensaje del supervisor al trabajador. Es la única vía de órdenes:
/// no hay comandos arbitrarios.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MensajeSupervisor {
    /// Primera orden: ejecutar este programa con estos límites. El
    /// trabajador comprueba versión y nonce contra su entorno antes
    /// de aceptar nada.
    Iniciar {
        /// Versión del protocolo que habla el supervisor.
        version: u32,
        /// Nonce de sesión que el supervisor puso en el entorno del
        /// hijo; un trabajador lanzado a mano sin él se niega.
        nonce: String,
        /// Límite de pasos del runtime.
        limite_pasos: u64,
        /// Límite de profundidad de llamadas del runtime.
        limite_llamadas: usize,
        /// Tamaño máximo de marco IPC que acepta el supervisor.
        limite_bytes_mensaje: usize,
        /// Código fuente Zor a ejecutar.
        fuente: String,
        /// Contenido de `manifiesto.zor`, si lo hay.
        manifiesto: Option<String>,
    },
    /// Respuesta a una petición de entrada (`pedir`): la línea
    /// leída, o `None` si se acabó la entrada.
    Entrada {
        /// Identificador de la petición que responde.
        id: u64,
        /// Línea leída sin salto final.
        linea: Option<String>,
    },
    /// Respuesta del broker a una operación de capacidad.
    Capacidad {
        /// Identificador de la petición que responde.
        id: u64,
        /// Valor devuelto como texto serializable (milisegundos
        /// Unix, contenido de archivo, cuerpo HTTP) o error tipado
        /// con su categoría.
        resultado: Result<String, (String, String)>,
    },
}

/// Mensaje del trabajador al supervisor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MensajeTrabajador {
    /// El trabajador aceptó el inicio, aplicó el sandbox de la
    /// plataforma si lo hay y va a ejecutar.
    Listo {
        /// Versión del protocolo que habla el trabajador.
        version: u32,
        /// Sandbox del SO realmente aplicado antes de ejecutar:
        /// `landlock+seccomp` en Linux con soporte, `ninguno` en el
        /// resto o si el kernel no lo permite.
        sandbox: String,
    },
    /// Salida de consola (`mostrar`).
    Salida {
        /// Texto ya formateado, con su salto de línea si lo lleva.
        texto: String,
    },
    /// Petición de una línea de entrada (`pedir`).
    Pedir {
        /// Identificador secuencial de la petición.
        id: u64,
        /// Mensaje que se muestra antes de leer.
        mensaje: String,
    },
    /// Petición de una operación con capacidad: la decide el broker.
    Capacidad {
        /// Identificador secuencial de la petición.
        id: u64,
        /// Capacidad solicitada, p. ej. `tiempo.consultar`.
        capacidad: String,
        /// Operación solicitada, p. ej. `tiempo_actual`.
        operacion: String,
        /// Argumentos de texto serializables (ruta, contenido, URL).
        argumentos: Vec<String>,
    },
    /// El programa terminó bien.
    Terminado,
    /// El programa terminó con un error tipado no capturado.
    Error {
        /// Categoría del error (§9.1).
        categoria: String,
        /// Mensaje en español.
        mensaje: String,
        /// Línea en el fuente, 0 si no se conoce.
        linea: usize,
        /// Columna en el fuente, 0 si no se conoce.
        columna: usize,
        /// Si el error era capturable por `intentar`.
        capturable: bool,
    },
}

fn escapar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    for caracter in texto.chars() {
        match caracter {
            '\\' => salida.push_str("\\\\"),
            '\t' => salida.push_str("\\t"),
            '\n' => salida.push_str("\\n"),
            '\r' => salida.push_str("\\r"),
            otro => salida.push(otro),
        }
    }
    salida
}

fn desescapar(texto: &str) -> Result<String, ErrorIpc> {
    let mut salida = String::with_capacity(texto.len());
    let mut caracteres = texto.chars();
    while let Some(caracter) = caracteres.next() {
        if caracter == '\\' {
            match caracteres.next() {
                Some('\\') => salida.push('\\'),
                Some('t') => salida.push('\t'),
                Some('n') => salida.push('\n'),
                Some('r') => salida.push('\r'),
                _ => return Err(invalido("escape no reconocido en un campo")),
            }
        } else if caracter == '\n' || caracter == '\r' {
            return Err(invalido("salto de línea sin escapar en un campo"));
        } else {
            salida.push(caracter);
        }
    }
    Ok(salida)
}

fn campos(carga: &str) -> Result<Vec<String>, ErrorIpc> {
    carga.split('\t').map(desescapar).collect()
}

fn numero<T: std::str::FromStr>(campo: &str, nombre: &str) -> Result<T, ErrorIpc> {
    campo
        .parse::<T>()
        .map_err(|_| invalido(format!("campo {nombre} no es un número válido: «{campo}»")))
}

fn booleano(campo: &str, nombre: &str) -> Result<bool, ErrorIpc> {
    match campo {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(invalido(format!(
            "campo {nombre} debe ser 0 o 1: «{campo}»"
        ))),
    }
}

fn exigir_campos(campos: &[String], esperados: usize, etiqueta: &str) -> Result<(), ErrorIpc> {
    if campos.len() == esperados {
        Ok(())
    } else {
        Err(invalido(format!(
            "mensaje «{etiqueta}» con {} campos; se esperaban {esperados}",
            campos.len()
        )))
    }
}

impl MensajeSupervisor {
    fn codificar(&self) -> String {
        match self {
            Self::Iniciar {
                version,
                nonce,
                limite_pasos,
                limite_llamadas,
                limite_bytes_mensaje,
                fuente,
                manifiesto,
            } => format!(
                "iniciar\t{version}\t{}\t{limite_pasos}\t{limite_llamadas}\t{limite_bytes_mensaje}\t{}\t{}\t{}",
                escapar(nonce),
                escapar(fuente),
                u8::from(manifiesto.is_some()),
                escapar(manifiesto.as_deref().unwrap_or(""))
            ),
            Self::Entrada { id, linea } => format!(
                "entrada\t{id}\t{}\t{}",
                u8::from(linea.is_some()),
                escapar(linea.as_deref().unwrap_or(""))
            ),
            Self::Capacidad { id, resultado } => match resultado {
                Ok(valor) => format!(
                    "capacidad_resultado\t{id}\tok\t{}\t",
                    escapar(valor)
                ),
                Err((categoria, mensaje)) => format!(
                    "capacidad_resultado\t{id}\terror\t{}\t{}",
                    escapar(categoria),
                    escapar(mensaje)
                ),
            },
        }
    }

    fn decodificar(carga: &str) -> Result<Self, ErrorIpc> {
        let campos = campos(carga)?;
        match campos.first().map(String::as_str) {
            Some("iniciar") => {
                exigir_campos(&campos, 9, "iniciar")?;
                let manifiesto = if booleano(&campos[7], "manifiesto_presente")? {
                    Some(campos[8].clone())
                } else {
                    None
                };
                Ok(Self::Iniciar {
                    version: numero(&campos[1], "version")?,
                    nonce: campos[2].clone(),
                    limite_pasos: numero(&campos[3], "limite_pasos")?,
                    limite_llamadas: numero(&campos[4], "limite_llamadas")?,
                    limite_bytes_mensaje: numero(&campos[5], "limite_bytes_mensaje")?,
                    fuente: campos[6].clone(),
                    manifiesto,
                })
            }
            Some("entrada") => {
                exigir_campos(&campos, 4, "entrada")?;
                let linea = if booleano(&campos[2], "presente")? {
                    Some(campos[3].clone())
                } else {
                    None
                };
                Ok(Self::Entrada {
                    id: numero(&campos[1], "id")?,
                    linea,
                })
            }
            Some("capacidad_resultado") => {
                exigir_campos(&campos, 5, "capacidad_resultado")?;
                let id = numero(&campos[1], "id")?;
                let resultado = match campos[2].as_str() {
                    "ok" => Ok(campos[3].clone()),
                    "error" => Err((campos[3].clone(), campos[4].clone())),
                    otro => {
                        return Err(invalido(format!(
                            "estado de capacidad desconocido: «{otro}»"
                        )));
                    }
                };
                Ok(Self::Capacidad { id, resultado })
            }
            Some(otra) => Err(invalido(format!(
                "mensaje del supervisor desconocido: «{otra}»"
            ))),
            None => Err(invalido("mensaje vacío")),
        }
    }
}

impl MensajeTrabajador {
    fn codificar(&self) -> String {
        match self {
            Self::Listo { version, sandbox } => {
                format!("listo\t{version}\t{}", escapar(sandbox))
            }
            Self::Salida { texto } => format!("salida\t{}", escapar(texto)),
            Self::Pedir { id, mensaje } => format!("pedir\t{id}\t{}", escapar(mensaje)),
            Self::Capacidad {
                id,
                capacidad,
                operacion,
                argumentos,
            } => {
                let mut salida = format!(
                    "capacidad\t{id}\t{}\t{}\t{}",
                    escapar(capacidad),
                    escapar(operacion),
                    argumentos.len()
                );
                for argumento in argumentos {
                    salida.push('\t');
                    salida.push_str(&escapar(argumento));
                }
                salida
            }
            Self::Terminado => "terminado".to_string(),
            Self::Error {
                categoria,
                mensaje,
                linea,
                columna,
                capturable,
            } => format!(
                "error\t{}\t{}\t{linea}\t{columna}\t{}",
                escapar(categoria),
                escapar(mensaje),
                u8::from(*capturable)
            ),
        }
    }

    fn decodificar(carga: &str) -> Result<Self, ErrorIpc> {
        let campos = campos(carga)?;
        match campos.first().map(String::as_str) {
            Some("listo") => {
                exigir_campos(&campos, 3, "listo")?;
                if campos[2].len() > 64
                    || !campos[2]
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'_'))
                {
                    return Err(invalido("mensaje «listo» con sandbox inválido"));
                }
                Ok(Self::Listo {
                    version: numero(&campos[1], "version")?,
                    sandbox: campos[2].clone(),
                })
            }
            Some("salida") => {
                exigir_campos(&campos, 2, "salida")?;
                Ok(Self::Salida {
                    texto: campos[1].clone(),
                })
            }
            Some("pedir") => {
                exigir_campos(&campos, 3, "pedir")?;
                Ok(Self::Pedir {
                    id: numero(&campos[1], "id")?,
                    mensaje: campos[2].clone(),
                })
            }
            Some("capacidad") => {
                if campos.len() < 5 {
                    return Err(invalido("mensaje «capacidad» con campos de menos"));
                }
                let cantidad: usize = numero(&campos[4], "argumentos")?;
                if cantidad > 8 || campos.len() != 5 + cantidad {
                    return Err(invalido(
                        "mensaje «capacidad» con número de argumentos inválido",
                    ));
                }
                Ok(Self::Capacidad {
                    id: numero(&campos[1], "id")?,
                    capacidad: campos[2].clone(),
                    operacion: campos[3].clone(),
                    argumentos: campos[5..].to_vec(),
                })
            }
            Some("terminado") => {
                exigir_campos(&campos, 1, "terminado")?;
                Ok(Self::Terminado)
            }
            Some("error") => {
                exigir_campos(&campos, 6, "error")?;
                Ok(Self::Error {
                    categoria: campos[1].clone(),
                    mensaje: campos[2].clone(),
                    linea: numero(&campos[3], "linea")?,
                    columna: numero(&campos[4], "columna")?,
                    capturable: booleano(&campos[5], "capturable")?,
                })
            }
            Some(otra) => Err(invalido(format!(
                "mensaje del trabajador desconocido: «{otra}»"
            ))),
            None => Err(invalido("mensaje vacío")),
        }
    }
}

/// Escribe un marco con longitud prefijada, rechazando cargas que
/// superan el límite antes de escribir nada.
///
/// # Errores
///
/// [`ErrorIpc`] si la carga supera `limite_bytes` o la tubería falla.
#[allow(clippy::missing_errors_doc)]
pub fn escribir_marco(
    escritor: &mut impl Write,
    carga: &str,
    limite_bytes: usize,
) -> Result<(), ErrorIpc> {
    if carga.len() > limite_bytes {
        return Err(invalido(format!(
            "mensaje de {} bytes; el límite es {limite_bytes}",
            carga.len()
        )));
    }
    let longitud = u32::try_from(carga.len())
        .map_err(|_| invalido("mensaje demasiado grande para el protocolo"))?;
    escritor
        .write_all(&longitud.to_be_bytes())
        .and_then(|()| escritor.write_all(carga.as_bytes()))
        .and_then(|()| escritor.flush())
        .map_err(|fallo| invalido(format!("no se pudo escribir en la tubería IPC: {fallo}")))
}

/// Lee un marco validado. Devuelve `Ok(None)` solo si la tubería se
/// cerró limpiamente antes de un marco nuevo; un marco parcial, una
/// longitud fuera de límite o una carga no UTF-8 son errores.
///
/// # Errores
///
/// [`ErrorIpc`] ante cualquier marco malformado o fallo de E/S.
#[allow(clippy::missing_errors_doc)]
pub fn leer_marco(lector: &mut impl Read, limite_bytes: usize) -> Result<Option<String>, ErrorIpc> {
    let mut cabecera = [0_u8; 4];
    match lector.read_exact(&mut cabecera) {
        Ok(()) => {}
        Err(fallo) if fallo.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(fallo) => {
            return Err(invalido(format!(
                "no se pudo leer la cabecera IPC: {fallo}"
            )));
        }
    }
    let longitud = u32::from_be_bytes(cabecera) as usize;
    if longitud == 0 || longitud > limite_bytes {
        return Err(invalido(format!(
            "longitud de mensaje IPC fuera de límite: {longitud} bytes (máximo {limite_bytes})"
        )));
    }
    let mut carga = vec![0_u8; longitud];
    lector
        .read_exact(&mut carga)
        .map_err(|fallo| invalido(format!("marco IPC truncado: {fallo}")))?;
    String::from_utf8(carga)
        .map(Some)
        .map_err(|_| invalido("la carga IPC no es UTF-8 válido"))
}

/// Envía un mensaje del supervisor al trabajador.
///
/// # Errores
///
/// Como [`escribir_marco`].
#[allow(clippy::missing_errors_doc)]
pub fn enviar_supervisor(
    escritor: &mut impl Write,
    mensaje: &MensajeSupervisor,
    limite_bytes: usize,
) -> Result<(), ErrorIpc> {
    escribir_marco(escritor, &mensaje.codificar(), limite_bytes)
}

/// Envía un mensaje del trabajador al supervisor.
///
/// # Errores
///
/// Como [`escribir_marco`].
#[allow(clippy::missing_errors_doc)]
pub fn enviar_trabajador(
    escritor: &mut impl Write,
    mensaje: &MensajeTrabajador,
    limite_bytes: usize,
) -> Result<(), ErrorIpc> {
    escribir_marco(escritor, &mensaje.codificar(), limite_bytes)
}

/// Recibe y valida un mensaje del supervisor (lado trabajador).
///
/// # Errores
///
/// Como [`leer_marco`], más etiqueta o campos inválidos.
#[allow(clippy::missing_errors_doc)]
pub fn recibir_supervisor(
    lector: &mut impl Read,
    limite_bytes: usize,
) -> Result<Option<MensajeSupervisor>, ErrorIpc> {
    match leer_marco(lector, limite_bytes)? {
        Some(carga) => MensajeSupervisor::decodificar(&carga).map(Some),
        None => Ok(None),
    }
}

/// Recibe y valida un mensaje del trabajador (lado supervisor).
///
/// # Errores
///
/// Como [`leer_marco`], más etiqueta o campos inválidos.
#[allow(clippy::missing_errors_doc)]
pub fn recibir_trabajador(
    lector: &mut impl Read,
    limite_bytes: usize,
) -> Result<Option<MensajeTrabajador>, ErrorIpc> {
    match leer_marco(lector, limite_bytes)? {
        Some(carga) => MensajeTrabajador::decodificar(&carga).map(Some),
        None => Ok(None),
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        enviar_supervisor, enviar_trabajador, leer_marco, recibir_supervisor, recibir_trabajador,
        MensajeSupervisor, MensajeTrabajador, VERSION_PROTOCOLO,
    };
    use std::io::Cursor;

    #[test]
    fn ida_y_vuelta_con_escapes() {
        let mensaje = MensajeSupervisor::Iniciar {
            version: VERSION_PROTOCOLO,
            nonce: "abc\t123".to_string(),
            limite_pasos: 10_000_000,
            limite_llamadas: 256,
            limite_bytes_mensaje: 4096,
            fuente: "mostrar \"hola\\nmundo\"\n".to_string(),
            manifiesto: None,
        };
        let mut tuberia = Vec::new();
        enviar_supervisor(&mut tuberia, &mensaje, 4096).expect("enviar");
        let recibido = recibir_supervisor(&mut Cursor::new(tuberia), 4096)
            .expect("recibir")
            .expect("hay mensaje");
        assert_eq!(recibido, mensaje);

        let salida = MensajeTrabajador::Salida {
            texto: "línea\tcon\\escapes\n".to_string(),
        };
        let mut tuberia = Vec::new();
        enviar_trabajador(&mut tuberia, &salida, 4096).expect("enviar");
        assert_eq!(
            recibir_trabajador(&mut Cursor::new(tuberia), 4096)
                .expect("recibir")
                .expect("hay mensaje"),
            salida
        );
    }

    #[test]
    fn marco_sobredimensionado_se_rechaza_sin_leer_la_carga() {
        let datos = [0xff, 0xff, 0xff, 0xff];
        assert!(leer_marco(&mut Cursor::new(datos), 4096).is_err());
        assert!(leer_marco(&mut Cursor::new([0, 0, 0, 0]), 4096).is_err());
    }

    #[test]
    fn marco_malformado_y_tipo_desconocido_se_rechazan() {
        assert!(recibir_trabajador(&mut Cursor::new([0, 0, 0, 1, 0xff]), 4096).is_err());
        for carga in ["inventado\t1", "salida\tmal\\x", "salida"] {
            let mut datos = Vec::new();
            datos.extend_from_slice(&u32::try_from(carga.len()).expect("cabe").to_be_bytes());
            datos.extend_from_slice(carga.as_bytes());
            assert!(
                recibir_trabajador(&mut Cursor::new(datos), 4096).is_err(),
                "{carga}"
            );
        }
        assert!(leer_marco(&mut Cursor::new([0, 0, 0, 10, b'a']), 4096).is_err());
    }

    #[test]
    fn cierre_limpio_es_none_y_enviar_enorme_falla_antes() {
        assert_eq!(leer_marco(&mut Cursor::new(Vec::new()), 4096), Ok(None));
        let enorme = MensajeTrabajador::Salida {
            texto: "x".repeat(5000),
        };
        let mut tuberia = Vec::new();
        assert!(enviar_trabajador(&mut tuberia, &enorme, 4096).is_err());
        assert!(tuberia.is_empty(), "no se escribió nada");
    }
}
