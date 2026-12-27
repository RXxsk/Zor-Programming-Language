//! Comprobador de capacidades y manifiesto (Etapa 2).
//!
//! Implementa la especificación §11 y §12.2: denegación por defecto,
//! manifiesto `manifiesto.zor` con su gramática, las ocho capacidades
//! conocidas, restricciones obligatorias (`en` para archivos, `a` para
//! red), capacidad desconocida como error y proceso aislado obligatorio
//! para los módulos que solicitan cámara, micrófono, red o crear
//! procesos. Declarar no es conceder: la concesión es del entorno de
//! ejecución y del broker de Zor Shield (Etapa 5), no de este comprobador.
//!
//! Las APIs que exigen capacidad son `tiempo_actual`
//! (`tiempo.consultar`), `leer_archivo` (`archivos.leer`),
//! `escribir_archivo` (`archivos.escribir`), `http_obtener`
//! (`red.conectar`) y `esperar` (`tiempo.consultar`), §13; `mostrar` y `pedir` de la
//! consola del módulo principal no requieren capacidad (§11.1). Como el
//! lenguaje todavía no declara a qué módulo pertenece el programa
//! principal, una capacidad se considera declarada si algún módulo del
//! manifiesto la declara; queda documentado en `docs/ETAPA_2.md`.

use crate::ast::{
    CategoriaError, ClaseExpresion, ClaseInstruccion, Diagnostico, Elemento, Expresion,
    Instruccion, Posicion, Programa,
};

/// Capacidades conocidas (especificación §11.2).
pub const CAPACIDADES_CONOCIDAS: &[&str] = &[
    "camara.capturar",
    "microfono.capturar",
    "pantalla.mostrar",
    "archivos.leer",
    "archivos.escribir",
    "red.conectar",
    "tiempo.consultar",
    "proceso.crear",
];

/// Capacidades que exigen proceso aislado (§12.2).
const EXIGEN_AISLAMIENTO: &[&str] = &[
    "camara.capturar",
    "microfono.capturar",
    "red.conectar",
    "proceso.crear",
];

/// Clase de proceso de un módulo del manifiesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proceso {
    /// Módulo principal, sin aislamiento fuerte.
    Principal,
    /// Módulo en proceso aislado (Zor Shield, Etapa 5).
    Aislado,
}

/// Permiso declarado en el manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permiso {
    /// Capacidad solicitada, p. ej. `archivos.leer`.
    pub capacidad: String,
    /// Restricción: raíz `en` para archivos o destino `a` para red.
    pub restriccion: Option<String>,
}

/// Límite de recursos declarado en el manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limite {
    /// Clase de límite: `memoria`, `tiempo` o `procesos`.
    pub clase: String,
    /// Valor del techo.
    pub valor: i64,
    /// Unidad: `MB`, `s` o `ms`.
    pub unidad: String,
}

/// Módulo declarado en el manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modulo {
    /// Nombre del módulo.
    pub nombre: String,
    /// Clase de proceso.
    pub proceso: Proceso,
    /// Permisos solicitados.
    pub permisos: Vec<Permiso>,
    /// Límites declarados.
    pub limites: Vec<Limite>,
}

/// Dependencia local declarada en el manifiesto (Etapa 6).
///
/// Gramática: `dependencia nombre en "ruta" version "x.y.z"` en el
/// nivel superior. Solo paquetes locales por ruta: no hay registro
/// remoto ni descarga en esta etapa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependencia {
    /// Nombre del paquete.
    pub nombre: String,
    /// Ruta local del paquete, relativa al manifiesto.
    pub ruta: String,
    /// Versión declarada del paquete.
    pub version: String,
}

/// Manifiesto de capacidades ya analizado y validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifiesto {
    /// Nombre de la aplicación.
    pub aplicacion: String,
    /// Módulos declarados.
    pub modulos: Vec<Modulo>,
    /// Dependencias locales declaradas (Etapa 6).
    pub dependencias: Vec<Dependencia>,
    /// Clave pública Ed25519 esperada para la firma de `zor.lock`
    /// (hexadecimal de 32 bytes), si el manifiesto la fija con
    /// `clave_firma "..."`. Sin fijarla, una firma válida de
    /// cualquier clave se acepta y la confianza exige comparar la
    /// clave por otro canal; fijándola, otra clave no verifica.
    pub clave_firma: Option<String>,
}

impl Manifiesto {
    /// Si algún módulo declara la capacidad dada.
    #[must_use]
    pub fn declara(&self, capacidad: &str) -> bool {
        self.modulos
            .iter()
            .flat_map(|modulo| &modulo.permisos)
            .any(|permiso| permiso.capacidad == capacidad)
    }

    /// Restricciones declaradas para una capacidad (`en`/`a`), en
    /// orden de declaración y sin duplicados.
    #[must_use]
    pub fn restricciones(&self, capacidad: &str) -> Vec<String> {
        let mut salida: Vec<String> = Vec::new();
        for permiso in self.modulos.iter().flat_map(|m| &m.permisos) {
            if permiso.capacidad == capacidad {
                if let Some(restriccion) = &permiso.restriccion {
                    if !salida.contains(restriccion) {
                        salida.push(restriccion.clone());
                    }
                }
            }
        }
        salida
    }
}

fn error(mensaje: String, posicion: Posicion) -> Diagnostico {
    Diagnostico::nuevo(CategoriaError::Capacidades, mensaje, posicion)
}

/// Analiza y valida un `manifiesto.zor` (gramática de la §11.3).
///
/// # Errores
///
/// Devuelve diagnósticos de categoría `capacidades`: capacidad
/// desconocida, restricción obligatoria ausente, módulo que exige
/// proceso aislado declarado como principal, duplicados o gramática
/// del manifiesto incumplida.
#[allow(clippy::missing_errors_doc, clippy::too_many_lines)]
pub fn analizar_manifiesto(fuente: &str) -> Result<Manifiesto, Vec<Diagnostico>> {
    let mut errores = Vec::new();
    let mut aplicacion: Option<String> = None;
    let mut modulos: Vec<Modulo> = Vec::new();
    let mut dependencias: Vec<Dependencia> = Vec::new();
    let mut clave_firma: Option<String> = None;

    for (indice, linea_cruda) in fuente.lines().enumerate() {
        let numero = indice + 1;
        let linea = linea_cruda.strip_suffix('\r').unwrap_or(linea_cruda);
        if linea.contains('\t') {
            errores.push(error(
                "los tabuladores están prohibidos en el manifiesto".to_string(),
                Posicion::nueva(numero, 1),
            ));
            continue;
        }
        let contenido = linea.trim_end();
        if contenido.trim().is_empty() || contenido.trim_start().starts_with('#') {
            continue;
        }
        let espacios = contenido.len() - contenido.trim_start_matches(' ').len();
        let texto = contenido[espacios..].trim();
        let posicion = Posicion::nueva(numero, espacios + 1);
        let palabras: Vec<&str> = texto.split_whitespace().collect();

        match (espacios, palabras.first().copied()) {
            (0, Some("aplicacion")) => {
                if aplicacion.is_some() {
                    errores.push(error(
                        "el manifiesto declara «aplicacion» dos veces".to_string(),
                        posicion,
                    ));
                }
                match cadena_entre_comillas(texto.strip_prefix("aplicacion").unwrap_or("")) {
                    Some(nombre) => aplicacion = Some(nombre),
                    None => errores.push(error(
                        "se esperaba: aplicacion \"Nombre\"".to_string(),
                        posicion,
                    )),
                }
            }
            (0, Some("dependencia")) => match analizar_dependencia(texto) {
                Some(dependencia) => {
                    if dependencias.iter().any(|d| d.nombre == dependencia.nombre) {
                        errores.push(error(
                            format!(
                                "la dependencia «{}» está declarada dos veces",
                                dependencia.nombre
                            ),
                            posicion,
                        ));
                    } else {
                        dependencias.push(dependencia);
                    }
                }
                None => errores.push(error(
                    "se esperaba: dependencia nombre en \"ruta\" version \"x.y.z\"".to_string(),
                    posicion,
                )),
            },
            (0, Some("clave_firma")) => {
                if clave_firma.is_some() {
                    errores.push(error(
                        "el manifiesto declara «clave_firma» dos veces".to_string(),
                        posicion,
                    ));
                }
                match cadena_entre_comillas(texto.strip_prefix("clave_firma").unwrap_or("")) {
                    Some(clave)
                        if clave.len() == 64
                            && clave.bytes().all(|b| b.is_ascii_hexdigit()) =>
                    {
                        clave_firma = Some(clave.to_ascii_lowercase());
                    }
                    _ => errores.push(error(
                        "se esperaba: clave_firma \"<clave pública Ed25519 en 64 dígitos hexadecimales>\""
                            .to_string(),
                        posicion,
                    )),
                }
            }
            (4, Some("modulo")) => {
                if palabras.len() == 2 {
                    if modulos.iter().any(|m: &Modulo| m.nombre == palabras[1]) {
                        errores.push(error(
                            format!("el módulo «{}» está declarado dos veces", palabras[1]),
                            posicion,
                        ));
                    }
                    modulos.push(Modulo {
                        nombre: palabras[1].to_string(),
                        proceso: Proceso::Principal,
                        permisos: Vec::new(),
                        limites: Vec::new(),
                    });
                } else {
                    errores.push(error("se esperaba: modulo Nombre".to_string(), posicion));
                }
            }
            (8, Some(_)) => {
                let Some(modulo) = modulos.last_mut() else {
                    errores.push(error(
                        "línea de manifiesto fuera de un módulo".to_string(),
                        posicion,
                    ));
                    continue;
                };
                linea_de_modulo(modulo, texto, &palabras, posicion, &mut errores);
            }
            _ => {
                errores.push(error(
                    format!(
                        "línea de manifiesto no reconocida o con indentación incorrecta: «{texto}»"
                    ),
                    posicion,
                ));
            }
        }
    }

    let Some(aplicacion) = aplicacion else {
        errores.push(error(
            "el manifiesto debe empezar con: aplicacion \"Nombre\"".to_string(),
            Posicion::nueva(1, 1),
        ));
        return Err(errores);
    };

    // Proceso aislado obligatorio para ciertas capacidades (§12.2).
    for modulo in &modulos {
        if modulo.proceso == Proceso::Principal {
            for permiso in &modulo.permisos {
                if EXIGEN_AISLAMIENTO.contains(&permiso.capacidad.as_str()) {
                    errores.push(error(
                        format!(
                            "el módulo «{}» solicita {} y debe declararse «proceso aislado»",
                            modulo.nombre, permiso.capacidad
                        ),
                        Posicion::nueva(1, 1),
                    ));
                }
            }
        }
    }

    if errores.is_empty() {
        Ok(Manifiesto {
            aplicacion,
            modulos,
            dependencias,
            clave_firma,
        })
    } else {
        Err(errores)
    }
}

#[allow(clippy::too_many_lines)]
fn linea_de_modulo(
    modulo: &mut Modulo,
    texto: &str,
    palabras: &[&str],
    posicion: Posicion,
    errores: &mut Vec<Diagnostico>,
) {
    match palabras.first().copied() {
        Some("proceso") => match palabras.get(1).copied() {
            Some("aislado") if palabras.len() == 2 => modulo.proceso = Proceso::Aislado,
            Some("principal") if palabras.len() == 2 => modulo.proceso = Proceso::Principal,
            _ => errores.push(error(
                "se esperaba: proceso aislado | proceso principal".to_string(),
                posicion,
            )),
        },
        Some("permitir") => {
            let Some(capacidad) = palabras.get(1).copied() else {
                errores.push(error(
                    "se esperaba: permitir capacidad".to_string(),
                    posicion,
                ));
                return;
            };
            if !CAPACIDADES_CONOCIDAS.contains(&capacidad) {
                errores.push(error(
                    format!("capacidad desconocida: «{capacidad}»"),
                    posicion,
                ));
                return;
            }
            if modulo
                .permisos
                .iter()
                .any(|permiso| permiso.capacidad == capacidad)
            {
                errores.push(error(
                    format!(
                        "la capacidad «{capacidad}» está declarada dos veces en el módulo «{}»",
                        modulo.nombre
                    ),
                    posicion,
                ));
                return;
            }
            // Restricción opcional: `en "raíz"` o `a "destino"`.
            let resto = texto
                .strip_prefix("permitir")
                .unwrap_or("")
                .trim()
                .strip_prefix(capacidad)
                .unwrap_or("")
                .trim();
            let restriccion = if resto.is_empty() {
                None
            } else if let Some(raiz) = resto.strip_prefix("en ") {
                cadena_entre_comillas(raiz).map(|valor| (true, valor))
            } else if let Some(destino) = resto.strip_prefix("a ") {
                cadena_entre_comillas(destino).map(|valor| (false, valor))
            } else {
                None
            };
            let exige_en = matches!(capacidad, "archivos.leer" | "archivos.escribir");
            let exige_a = capacidad == "red.conectar";
            match (exige_en, exige_a, &restriccion) {
                (true, _, Some((true, _))) | (_, true, Some((false, _))) => {}
                (true, _, _) => {
                    errores.push(error(
                        format!("«{capacidad}» exige restricción: en \"raíz\""),
                        posicion,
                    ));
                    return;
                }
                (_, true, _) => {
                    errores.push(error(
                        format!("«{capacidad}» exige restricción: a \"destino\""),
                        posicion,
                    ));
                    return;
                }
                (false, false, Some(_)) => {
                    errores.push(error(
                        format!("«{capacidad}» no admite restricción en/a"),
                        posicion,
                    ));
                    return;
                }
                (false, false, None) => {
                    if !resto.is_empty() {
                        errores.push(error(
                            format!("restricción no reconocida: «{resto}»"),
                            posicion,
                        ));
                        return;
                    }
                }
            }
            modulo.permisos.push(Permiso {
                capacidad: capacidad.to_string(),
                restriccion: restriccion.map(|(_, valor)| valor),
            });
        }
        Some("limite") => {
            let valida = palabras.len() == 4
                && matches!(palabras[1], "memoria" | "tiempo" | "procesos")
                && matches!(palabras[3], "MB" | "s" | "ms");
            if !valida {
                errores.push(error(
                    "se esperaba: limite (memoria|tiempo|procesos) N (MB|s|ms)".to_string(),
                    posicion,
                ));
                return;
            }
            match palabras[2].parse::<i64>() {
                Ok(valor) if valor > 0 => modulo.limites.push(Limite {
                    clase: palabras[1].to_string(),
                    valor,
                    unidad: palabras[3].to_string(),
                }),
                _ => errores.push(error(
                    "el límite debe ser un entero positivo".to_string(),
                    posicion,
                )),
            }
        }
        _ => errores.push(error(
            format!("línea de módulo no reconocida: «{texto}»"),
            posicion,
        )),
    }
}

/// Analiza `dependencia nombre en "ruta" version "x.y.z"`.
fn analizar_dependencia(texto: &str) -> Option<Dependencia> {
    let resto = texto.strip_prefix("dependencia")?.trim();
    let (nombre, resto) = resto.split_once(char::is_whitespace)?;
    if nombre.is_empty()
        || !nombre
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        return None;
    }
    let resto = resto.trim().strip_prefix("en ")?.trim();
    let (ruta, resto) = cadena_y_resto(resto)?;
    let resto = resto.trim().strip_prefix("version ")?.trim();
    let (version, resto) = cadena_y_resto(resto)?;
    if !resto.trim().is_empty() || ruta.is_empty() || version.is_empty() {
        return None;
    }
    Some(Dependencia {
        nombre: nombre.to_string(),
        ruta,
        version,
    })
}

/// Extrae una cadena entre comillas al principio y devuelve el resto.
fn cadena_y_resto(texto: &str) -> Option<(String, &str)> {
    let interior = texto.strip_prefix('"')?;
    let fin = interior.find('"')?;
    Some((interior[..fin].to_string(), &interior[fin + 1..]))
}

/// Extrae el contenido de una cadena entre comillas que ocupa todo el
/// texto (tras recortar espacios), sin escapes: los nombres y rutas del
/// manifiesto son literales simples en esta versión.
fn cadena_entre_comillas(texto: &str) -> Option<String> {
    let texto = texto.trim();
    let interior = texto.strip_prefix('"')?.strip_suffix('"')?;
    if interior.contains('"') {
        None
    } else {
        Some(interior.to_string())
    }
}

/// Comprueba que las APIs con capacidad usadas por el programa estén
/// declaradas en el manifiesto (denegación por defecto, §11.1).
///
/// # Errores
///
/// Devuelve diagnósticos de categoría `capacidades` por cada uso sin
/// declarar.
#[allow(clippy::missing_errors_doc)]
pub fn comprobar_capacidades(
    programa: &Programa,
    manifiesto: Option<&Manifiesto>,
) -> Result<(), Vec<Diagnostico>> {
    let mut errores = Vec::new();
    for elemento in &programa.elementos {
        match elemento {
            Elemento::Tarea(tarea) => {
                for instruccion in &tarea.cuerpo {
                    instruccion_capacidades(instruccion, manifiesto, &mut errores);
                }
            }
            Elemento::Instruccion(instruccion) => {
                instruccion_capacidades(instruccion, manifiesto, &mut errores);
            }
            // Sin resolver lo rechaza el análisis semántico; resuelto,
            // las tareas del paquete se comprueban contra este mismo
            // manifiesto: un paquete nunca amplía privilegios.
            Elemento::Usar { .. } => {}
        }
    }
    if errores.is_empty() {
        Ok(())
    } else {
        Err(errores)
    }
}

fn instruccion_capacidades(
    instruccion: &Instruccion,
    manifiesto: Option<&Manifiesto>,
    errores: &mut Vec<Diagnostico>,
) {
    match &instruccion.clase {
        ClaseInstruccion::Definicion { valor, .. } => {
            expresion_capacidades(valor, manifiesto, errores);
        }
        ClaseInstruccion::Asignacion { destino, valor } => {
            if let crate::ast::Destino::Indice { base, indice } = destino {
                expresion_capacidades(base, manifiesto, errores);
                expresion_capacidades(indice, manifiesto, errores);
            }
            expresion_capacidades(valor, manifiesto, errores);
        }
        ClaseInstruccion::Mostrar(valor) => expresion_capacidades(valor, manifiesto, errores),
        ClaseInstruccion::Devolver(valor) => {
            if let Some(valor) = valor {
                expresion_capacidades(valor, manifiesto, errores);
            }
        }
        ClaseInstruccion::Condicional { ramas, si_no } => {
            for (condicion, cuerpo) in ramas {
                expresion_capacidades(condicion, manifiesto, errores);
                for instruccion in cuerpo {
                    instruccion_capacidades(instruccion, manifiesto, errores);
                }
            }
            if let Some(cuerpo) = si_no {
                for instruccion in cuerpo {
                    instruccion_capacidades(instruccion, manifiesto, errores);
                }
            }
        }
        ClaseInstruccion::Mientras { condicion, cuerpo } => {
            expresion_capacidades(condicion, manifiesto, errores);
            for instruccion in cuerpo {
                instruccion_capacidades(instruccion, manifiesto, errores);
            }
        }
        ClaseInstruccion::PorCada {
            coleccion, cuerpo, ..
        } => {
            expresion_capacidades(coleccion, manifiesto, errores);
            for instruccion in cuerpo {
                instruccion_capacidades(instruccion, manifiesto, errores);
            }
        }
        ClaseInstruccion::Salir | ClaseInstruccion::Continuar => {}
        ClaseInstruccion::Intentar {
            cuerpo, al_fallar, ..
        } => {
            for instruccion in cuerpo.iter().chain(al_fallar.iter()) {
                instruccion_capacidades(instruccion, manifiesto, errores);
            }
        }
        ClaseInstruccion::EnParalelo { hilos } => {
            for hilo in hilos {
                for instruccion in hilo {
                    instruccion_capacidades(instruccion, manifiesto, errores);
                }
            }
        }
        ClaseInstruccion::Llamada { nombre, argumentos } => {
            comprobar_llamada(nombre, instruccion.posicion, manifiesto, errores);
            for argumento in argumentos {
                expresion_capacidades(argumento, manifiesto, errores);
            }
        }
    }
}

fn expresion_capacidades(
    expresion: &Expresion,
    manifiesto: Option<&Manifiesto>,
    errores: &mut Vec<Diagnostico>,
) {
    match &expresion.clase {
        ClaseExpresion::Llamada { nombre, argumentos } => {
            comprobar_llamada(nombre, expresion.posicion, manifiesto, errores);
            for argumento in argumentos {
                expresion_capacidades(argumento, manifiesto, errores);
            }
        }
        ClaseExpresion::Lista(elementos) => {
            for elemento in elementos {
                expresion_capacidades(elemento, manifiesto, errores);
            }
        }
        ClaseExpresion::Mapa(pares) => {
            for (_, valor) in pares {
                expresion_capacidades(valor, manifiesto, errores);
            }
        }
        ClaseExpresion::Binaria {
            izquierdo, derecho, ..
        } => {
            expresion_capacidades(izquierdo, manifiesto, errores);
            expresion_capacidades(derecho, manifiesto, errores);
        }
        ClaseExpresion::Unaria { operando, .. }
        | ClaseExpresion::Pedir(operando)
        | ClaseExpresion::Clonar(operando) => {
            expresion_capacidades(operando, manifiesto, errores);
        }
        ClaseExpresion::Indice { base, indice } => {
            expresion_capacidades(base, manifiesto, errores);
            expresion_capacidades(indice, manifiesto, errores);
        }
        ClaseExpresion::Campo { base, .. } => {
            expresion_capacidades(base, manifiesto, errores);
        }
        ClaseExpresion::Entero(_)
        | ClaseExpresion::Decimal(_)
        | ClaseExpresion::Texto(_)
        | ClaseExpresion::Booleano(_)
        | ClaseExpresion::Nulo
        | ClaseExpresion::Nombre(_)
        | ClaseExpresion::Prestar { .. } => {}
    }
}

fn comprobar_llamada(
    nombre: &str,
    posicion: Posicion,
    manifiesto: Option<&Manifiesto>,
    errores: &mut Vec<Diagnostico>,
) {
    // APIs con capacidad de la biblioteca (§13, Etapas 3 y 6).
    let capacidad = match nombre {
        "tiempo_actual" | "esperar" => Some("tiempo.consultar"),
        "leer_archivo" => Some("archivos.leer"),
        "escribir_archivo" => Some("archivos.escribir"),
        "http_obtener" => Some("red.conectar"),
        _ => None,
    };
    if let Some(capacidad) = capacidad {
        if !manifiesto.is_some_and(|m| m.declara(capacidad)) {
            errores.push(error(
                format!(
                    "«{nombre}» requiere la capacidad {capacidad}, no declarada en el manifiesto"
                ),
                posicion,
            ));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::{analizar_manifiesto, comprobar_capacidades};
    use crate::ast::CategoriaError;
    use crate::parser::analizar_sintaxis;

    const MANIFIESTO_EJEMPLO: &str = "aplicacion \"DispositivoSeguro\"\n    modulo Camara\n        proceso aislado\n        permitir camara.capturar\n        limite memoria 128 MB\n        limite tiempo 5 s\n    modulo Red\n        proceso aislado\n        permitir red.conectar a \"api.ejemplo.com\"\n";

    #[test]
    fn manifiesto_de_la_especificacion_es_valido() {
        let manifiesto = analizar_manifiesto(MANIFIESTO_EJEMPLO).expect("válido");
        assert_eq!(manifiesto.aplicacion, "DispositivoSeguro");
        assert_eq!(manifiesto.modulos.len(), 2);
        assert!(manifiesto.declara("camara.capturar"));
    }

    #[test]
    fn capacidad_desconocida_es_error() {
        let fuente =
            "aplicacion \"X\"\n    modulo M\n        proceso aislado\n        permitir camara.borrar\n";
        let error = analizar_manifiesto(fuente).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Capacidades);
    }

    #[test]
    fn archivos_sin_restriccion_es_error() {
        let fuente =
            "aplicacion \"X\"\n    modulo M\n        proceso principal\n        permitir archivos.leer\n";
        assert!(analizar_manifiesto(fuente).is_err());
        let con_raiz = "aplicacion \"X\"\n    modulo M\n        proceso principal\n        permitir archivos.leer en \"datos\"\n";
        assert!(analizar_manifiesto(con_raiz).is_ok());
    }

    #[test]
    fn red_en_proceso_principal_es_error() {
        let fuente = "aplicacion \"X\"\n    modulo M\n        proceso principal\n        permitir red.conectar a \"api.ejemplo.com\"\n";
        assert!(analizar_manifiesto(fuente).is_err());
    }

    #[test]
    fn tiempo_actual_sin_declarar_es_capacidades() {
        let programa = analizar_sintaxis("definir ahora = tiempo_actual()\n").expect("parsea");
        let error = comprobar_capacidades(&programa, None).expect_err("falla");
        assert_eq!(error[0].categoria, CategoriaError::Capacidades);
        let manifiesto = analizar_manifiesto(
            "aplicacion \"X\"\n    modulo Principal\n        proceso principal\n        permitir tiempo.consultar\n",
        )
        .expect("manifiesto válido");
        comprobar_capacidades(&programa, Some(&manifiesto)).expect("declarada");
    }
}
