//! Zor Studio (Etapa 8): núcleo de herramientas del editor.
//!
//! Lo implementado en la rama es el soporte de herramientas que un
//! editor necesita, sin interfaz gráfica: diagnósticos estructurados
//! del frontend, informe de permisos y diagnósticos de seguridad
//! desde el manifiesto, formateador oficial idempotente, catálogo de
//! palabras clave e incorporadas para hover/completado, servidor LSP
//! por stdio (JSON-RPC propio, acotado y robusto ante mensajes
//! malformados) y un editor de terminal con consola integrada
//! (`zorc studio <archivo.zor>`).
//!
//! No es la IDE gráfica: las aplicaciones Zor Studio de Android,
//! Linux y Windows viven en Main y esta etapa no las incorpora ni
//! las reconcilia; esa reconciliación sigue pendiente de la
//! autorización de Jefe. Ver `docs/ETAPA_8.md`.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, Read as _, Write};
use std::path::{Path, PathBuf};

use crate::ast::{Diagnostico, Elemento};
use crate::capabilities::{analizar_manifiesto, Proceso};
use crate::runtime::{ejecutar_con_opciones, OpcionesEjecucion};

/// Tope de un mensaje LSP (cabecera `Content-Length`).
pub const LIMITE_BYTES_MENSAJE_LSP: usize = 4 * 1024 * 1024;
/// Tope de anidamiento JSON aceptado por el servidor LSP.
const LIMITE_PROFUNDIDAD_JSON: usize = 64;
/// Tope de documentos abiertos simultáneamente en el LSP.
const LIMITE_DOCUMENTOS: usize = 256;

// ---------------------------------------------------------------------
// Diagnósticos y permisos
// ---------------------------------------------------------------------

/// Diagnósticos estructurados del frontend para un documento, con el
/// manifiesto del proyecto si se aporta. Vacío si el programa es
/// válido. Es la misma comprobación que `zorc ejecutar`: un editor
/// nunca ve un programa «válido» que la CLI rechace.
#[must_use]
pub fn diagnosticos(fuente: &str, manifiesto: Option<&str>) -> Vec<Diagnostico> {
    match crate::analizar_con_manifiesto(fuente, manifiesto) {
        Ok(_) => Vec::new(),
        Err(errores) => errores,
    }
}

/// Permiso declarado en el manifiesto, tal como Studio lo muestra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermisoStudio {
    /// Módulo que lo declara.
    pub modulo: String,
    /// Capacidad solicitada, p. ej. `archivos.leer`.
    pub capacidad: String,
    /// Restricción `en`/`a`, si la hay.
    pub restriccion: Option<String>,
    /// Si el módulo corre en proceso aislado.
    pub proceso_aislado: bool,
    /// Si la capacidad exige proceso aislado (§12.2).
    pub exige_aislamiento: bool,
}

/// Informe de permisos y seguridad de un proyecto para Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InformePermisos {
    /// Nombre de la aplicación del manifiesto, si hay manifiesto.
    pub aplicacion: Option<String>,
    /// Permisos declarados, en orden de declaración.
    pub permisos: Vec<PermisoStudio>,
    /// Notas de seguridad en español (denegación por defecto,
    /// declarar no es conceder, aislamiento exigido, límites).
    pub notas: Vec<String>,
}

/// Capacidades que exigen proceso aislado (especificación §12.2).
const EXIGEN_AISLAMIENTO: &[&str] = &[
    "camara.capturar",
    "microfono.capturar",
    "red.conectar",
    "proceso.crear",
];

/// Construye el informe de permisos desde el texto del manifiesto.
/// Sin manifiesto, ninguna capacidad está declarada (denegación por
/// defecto) y así se informa.
///
/// # Errores
///
/// Diagnósticos del manifiesto si es inválido.
#[allow(clippy::missing_errors_doc)]
pub fn informe_permisos(manifiesto: Option<&str>) -> Result<InformePermisos, Vec<Diagnostico>> {
    let Some(texto) = manifiesto else {
        return Ok(InformePermisos {
            aplicacion: None,
            permisos: Vec::new(),
            notas: vec![
                "Sin manifiesto.zor: ninguna capacidad declarada; denegación por defecto."
                    .to_string(),
                "mostrar y pedir de la consola no requieren capacidad (§11.1).".to_string(),
            ],
        });
    };
    let manifiesto = analizar_manifiesto(texto)?;
    let mut permisos = Vec::new();
    let mut notas = vec![
        "Declarar no es conceder: cada capacidad debe concederse de forma explícita al ejecutar."
            .to_string(),
    ];
    for modulo in &manifiesto.modulos {
        for permiso in &modulo.permisos {
            let exige = EXIGEN_AISLAMIENTO.contains(&permiso.capacidad.as_str());
            if exige {
                notas.push(format!(
                    "«{}» exige proceso aislado (§12.2): en modo --aislado la atiende el broker de Zor Shield.",
                    permiso.capacidad
                ));
            }
            permisos.push(PermisoStudio {
                modulo: modulo.nombre.clone(),
                capacidad: permiso.capacidad.clone(),
                restriccion: permiso.restriccion.clone(),
                proceso_aislado: modulo.proceso == Proceso::Aislado,
                exige_aislamiento: exige,
            });
        }
        for limite in &modulo.limites {
            notas.push(format!(
                "Límite declarado en «{}»: {} {} {}.",
                modulo.nombre, limite.clase, limite.valor, limite.unidad
            ));
        }
    }
    if permisos.is_empty() {
        notas.push("El manifiesto no declara ninguna capacidad.".to_string());
    }
    Ok(InformePermisos {
        aplicacion: Some(manifiesto.aplicacion),
        permisos,
        notas,
    })
}

// ---------------------------------------------------------------------
// Catálogo para hover y completado
// ---------------------------------------------------------------------

/// Entrada del catálogo de Studio (palabra clave o incorporada).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntradaCatalogo {
    /// Nombre tal como se escribe en Zor.
    pub nombre: &'static str,
    /// Firma o forma de uso.
    pub firma: &'static str,
    /// Descripción breve en español.
    pub descripcion: &'static str,
    /// Si es función incorporada (completado tipo función) o palabra
    /// clave.
    pub es_incorporada: bool,
}

const fn clave(
    nombre: &'static str,
    firma: &'static str,
    descripcion: &'static str,
) -> EntradaCatalogo {
    EntradaCatalogo {
        nombre,
        firma,
        descripcion,
        es_incorporada: false,
    }
}
const fn incorporada(
    nombre: &'static str,
    firma: &'static str,
    descripcion: &'static str,
) -> EntradaCatalogo {
    EntradaCatalogo {
        nombre,
        firma,
        descripcion,
        es_incorporada: true,
    }
}

/// Catálogo completo de palabras clave e incorporadas (§3 y §13).
pub const CATALOGO: &[EntradaCatalogo] = &[
    clave(
        "definir",
        "definir [mutable] nombre [: Tipo] = valor",
        "Declara una variable, inmutable salvo «mutable».",
    ),
    clave(
        "mutable",
        "definir mutable nombre = valor",
        "Permite reasignar la variable declarada.",
    ),
    clave(
        "mostrar",
        "mostrar expresión",
        "Escribe el valor en la consola, con salto de línea.",
    ),
    clave(
        "pedir",
        "pedir \"mensaje\" -> Texto",
        "Muestra el mensaje y devuelve la línea leída.",
    ),
    clave(
        "tarea",
        "tarea nombre(parámetros) [-> Tipo]",
        "Define una tarea reutilizable con bloque indentado.",
    ),
    clave(
        "usar",
        "usar <paquete>",
        "Importa las tareas de un paquete local bloqueado en zor.lock.",
    ),
    clave(
        "devolver",
        "devolver [expresión]",
        "Termina la tarea devolviendo un valor.",
    ),
    clave(
        "si",
        "si condición",
        "Condicional con bloque indentado; «si no si» y «si no» encadenan ramas.",
    ),
    clave(
        "mientras",
        "mientras condición",
        "Bucle mientras la condición sea verdadera.",
    ),
    clave(
        "por cada",
        "por cada nombre en colección",
        "Recorre una lista o un rango.",
    ),
    clave("salir", "salir", "Sale del bucle más interno."),
    clave(
        "continuar",
        "continuar",
        "Pasa a la siguiente vuelta del bucle.",
    ),
    clave(
        "intentar",
        "intentar / si falla nombre",
        "Bloque protegido; «si falla» recibe el error tipado.",
    ),
    clave(
        "en paralelo",
        "en paralelo / hilo",
        "Ejecuta bloques hilo en paralelo con unión implícita.",
    ),
    clave(
        "hilo",
        "hilo",
        "Bloque que corre en un hilo dentro de «en paralelo».",
    ),
    clave(
        "prestar",
        "prestar [mutable] nombre",
        "Préstamo de lectura o mutable exclusivo, sin mover el valor.",
    ),
    clave(
        "clonar",
        "clonar valor",
        "Copia profunda e independiente de un valor.",
    ),
    clave("verdadero", "verdadero", "Valor booleano verdadero."),
    clave("falso", "falso", "Valor booleano falso."),
    clave("nulo", "nulo", "Ausencia de valor."),
    incorporada(
        "longitud",
        "longitud(prestar Texto o Lista o Mapa) -> Entero",
        "Caracteres Unicode o elementos de la colección.",
    ),
    incorporada(
        "rango",
        "rango(Entero, Entero) -> Lista",
        "Enteros desde el primero sin incluir el segundo.",
    ),
    incorporada(
        "tiempo_actual",
        "tiempo_actual() -> Entero",
        "Milisegundos Unix. Requiere tiempo.consultar.",
    ),
    incorporada(
        "esperar",
        "esperar(Entero) -> Nulo",
        "Espera milisegundos (0–60000). Requiere tiempo.consultar.",
    ),
    incorporada(
        "agregar",
        "agregar(Lista, valor) -> Lista",
        "Lista nueva con el valor al final, sin mutar la original.",
    ),
    incorporada(
        "contiene",
        "contiene(Lista, valor) -> Booleano",
        "Pertenencia por igualdad o subcadena en Texto.",
    ),
    incorporada(
        "leer_archivo",
        "leer_archivo(Texto) -> Texto",
        "Lee texto dentro de la raíz declarada. Requiere archivos.leer.",
    ),
    incorporada(
        "escribir_archivo",
        "escribir_archivo(Texto, Texto) -> Nulo",
        "Escribe texto dentro de la raíz declarada. Requiere archivos.escribir.",
    ),
    incorporada(
        "http_obtener",
        "http_obtener(Texto) -> Texto",
        "GET a un destino declarado, con timeout y límites. Requiere red.conectar.",
    ),
    incorporada(
        "crear_canal",
        "crear_canal(Entero) -> Canal",
        "Canal acotado de concurrencia (capacidad 1–1024).",
    ),
    incorporada(
        "enviar",
        "enviar(Canal, valor) -> Nulo",
        "Mueve el valor al canal; espera si está lleno.",
    ),
    incorporada(
        "recibir",
        "recibir(Canal) -> valor",
        "Recibe el mensaje más antiguo; espera si está vacío.",
    ),
    incorporada(
        "cerrar_canal",
        "cerrar_canal(Canal) -> Nulo",
        "Cierra el canal y despierta a los bloqueados.",
    ),
    incorporada(
        "resumen_sha256",
        "resumen_sha256(Texto) -> Texto",
        "Resumen SHA-256 en hexadecimal.",
    ),
    incorporada(
        "autenticar_hmac",
        "autenticar_hmac(Texto, Texto) -> Texto",
        "HMAC-SHA-256 con clave hexadecimal de 32 bytes.",
    ),
    incorporada(
        "verificar_hmac",
        "verificar_hmac(Texto, Texto, Texto) -> Booleano",
        "Verificación HMAC en tiempo constante.",
    ),
    incorporada(
        "cifrar",
        "cifrar(Texto, Texto) -> Texto",
        "XChaCha20-Poly1305 con nonce aleatorio, en hexadecimal.",
    ),
    incorporada(
        "descifrar",
        "descifrar(Texto, Texto) -> Texto",
        "Descifra y verifica autenticidad; error cripto si falla.",
    ),
    incorporada(
        "generar_clave",
        "generar_clave() -> Texto",
        "Clave aleatoria segura de 32 bytes en hexadecimal.",
    ),
    incorporada(
        "aleatorio_seguro",
        "aleatorio_seguro(Entero) -> Texto",
        "Bytes aleatorios seguros (1–1024) en hexadecimal.",
    ),
];

/// Busca una entrada del catálogo por nombre exacto.
#[must_use]
pub fn buscar_en_catalogo(nombre: &str) -> Option<&'static EntradaCatalogo> {
    CATALOGO.iter().find(|entrada| entrada.nombre == nombre)
}

/// Palabra (identificador Unicode) bajo una posición 1-based en
/// caracteres, si la hay.
#[must_use]
pub fn palabra_en(fuente: &str, linea: usize, columna: usize) -> Option<String> {
    let texto_linea = fuente.lines().nth(linea.checked_sub(1)?)?;
    let caracteres: Vec<char> = texto_linea.chars().collect();
    let indice = columna.checked_sub(1)?;
    if indice >= caracteres.len() {
        return None;
    }
    let es_parte = |c: char| c.is_alphanumeric() || c == '_';
    if !es_parte(caracteres[indice]) {
        return None;
    }
    let mut inicio = indice;
    while inicio > 0 && es_parte(caracteres[inicio - 1]) {
        inicio -= 1;
    }
    let mut fin = indice;
    while fin + 1 < caracteres.len() && es_parte(caracteres[fin + 1]) {
        fin += 1;
    }
    Some(caracteres[inicio..=fin].iter().collect())
}

/// Tareas definidas en el documento: nombre, firma legible y posición
/// (línea, columna) de la definición. Si el documento no analiza, se
/// extraen por escaneo de líneas `tarea nombre(...)` para que el
/// editor siga ofreciendo hover/completado/definición con errores.
#[must_use]
pub fn tareas_definidas(fuente: &str) -> Vec<(String, String, usize, usize)> {
    let mut tareas = Vec::new();
    if let Ok(programa) = crate::parser::analizar_sintaxis(fuente) {
        for elemento in &programa.elementos {
            if let Elemento::Tarea(tarea) = elemento {
                let parametros: Vec<String> = tarea
                    .parametros
                    .iter()
                    .map(|p| format!("{}: {}", p.nombre, p.tipo.nombre()))
                    .collect();
                let retorno = tarea
                    .retorno
                    .map(|tipo| format!(" -> {}", tipo.nombre()))
                    .unwrap_or_default();
                tareas.push((
                    tarea.nombre.clone(),
                    format!("tarea {}({}){retorno}", tarea.nombre, parametros.join(", ")),
                    tarea.posicion.linea,
                    tarea.posicion.columna,
                ));
            }
        }
        return tareas;
    }
    for (numero, linea) in fuente.lines().enumerate() {
        let recortada = linea.trim_start();
        if let Some(resto) = recortada.strip_prefix("tarea ") {
            let nombre: String = resto
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !nombre.is_empty() {
                let columna = linea.chars().count() - recortada.chars().count() + 1;
                tareas.push((
                    nombre,
                    recortada.trim_end().to_string(),
                    numero + 1,
                    columna,
                ));
            }
        }
    }
    tareas
}

// ---------------------------------------------------------------------
// Formateador oficial
// ---------------------------------------------------------------------

/// Formatea código Zor de forma conservadora e idempotente:
/// indentación normalizada a múltiplos de 4 espacios según el nivel
/// de cada línea (un tabulador inicial cuenta como un nivel), sin
/// espacios al final, como máximo una línea en blanco seguida, sin
/// líneas en blanco al principio ni al final y con salto de línea
/// final. No reescribe el contenido de ninguna línea, así que un
/// programa válido formateado sigue siendo válido y con la misma
/// semántica; un programa con indentación inválida no se «arregla»
/// en silencio más allá de redondear al múltiplo de 4 más cercano y
/// el frontend sigue diagnosticándolo si el nivel no cuadra.
#[must_use]
pub fn formatear(fuente: &str) -> String {
    let mut salida = String::new();
    let mut blanco_pendiente = false;
    let mut primera = true;
    for linea in fuente.lines() {
        let contenido = linea.trim();
        if contenido.is_empty() {
            if !primera {
                blanco_pendiente = true;
            }
            continue;
        }
        if blanco_pendiente {
            salida.push('\n');
            blanco_pendiente = false;
        }
        primera = false;
        // Nivel según la indentación de entrada: tabuladores cuentan
        // un nivel cada uno; espacios se redondean al múltiplo de 4
        // más cercano.
        let mut nivel = 0usize;
        let mut espacios = 0usize;
        for c in linea.chars() {
            match c {
                '\t' => nivel += 1,
                ' ' => espacios += 1,
                _ => break,
            }
        }
        nivel += (espacios + 2) / 4;
        for _ in 0..nivel {
            salida.push_str("    ");
        }
        salida.push_str(contenido);
        salida.push('\n');
    }
    if salida.is_empty() {
        salida.push('\n');
    }
    salida
}

// ---------------------------------------------------------------------
// JSON mínimo y acotado para LSP (sin dependencias nuevas)
// ---------------------------------------------------------------------

/// Valor JSON para el protocolo LSP. Analizador propio con límites
/// de profundidad y tamaño: un cliente hostil no agota la pila ni la
/// memoria del servidor.
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Nulo,
    Booleano(bool),
    Numero(f64),
    Texto(String),
    Lista(Vec<Json>),
    Objeto(Vec<(String, Json)>),
}

impl Json {
    fn campo(&self, nombre: &str) -> Option<&Json> {
        match self {
            Self::Objeto(campos) => campos
                .iter()
                .find(|(clave, _)| clave == nombre)
                .map(|(_, valor)| valor),
            _ => None,
        }
    }
    fn texto(&self) -> Option<&str> {
        match self {
            Self::Texto(texto) => Some(texto),
            _ => None,
        }
    }
    fn entero(&self) -> Option<i64> {
        match self {
            Self::Numero(numero) if numero.is_finite() =>
            {
                #[allow(clippy::cast_possible_truncation)]
                Some(*numero as i64)
            }
            _ => None,
        }
    }
    fn serializar(&self, salida: &mut String) {
        match self {
            Self::Nulo => salida.push_str("null"),
            Self::Booleano(valor) => salida.push_str(if *valor { "true" } else { "false" }),
            Self::Numero(numero) => {
                if numero.fract() == 0.0 && numero.is_finite() {
                    #[allow(clippy::cast_possible_truncation)]
                    let entero = *numero as i64;
                    let _ = write!(salida, "{entero}");
                } else {
                    let _ = write!(salida, "{numero}");
                }
            }
            Self::Texto(texto) => serializar_texto_json(texto, salida),
            Self::Lista(elementos) => {
                salida.push('[');
                for (indice, elemento) in elementos.iter().enumerate() {
                    if indice > 0 {
                        salida.push(',');
                    }
                    elemento.serializar(salida);
                }
                salida.push(']');
            }
            Self::Objeto(campos) => {
                salida.push('{');
                for (indice, (clave, valor)) in campos.iter().enumerate() {
                    if indice > 0 {
                        salida.push(',');
                    }
                    serializar_texto_json(clave, salida);
                    salida.push(':');
                    valor.serializar(salida);
                }
                salida.push('}');
            }
        }
    }
}

fn serializar_texto_json(texto: &str, salida: &mut String) {
    salida.push('"');
    for c in texto.chars() {
        match c {
            '"' => salida.push_str("\\\""),
            '\\' => salida.push_str("\\\\"),
            '\n' => salida.push_str("\\n"),
            '\r' => salida.push_str("\\r"),
            '\t' => salida.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(salida, "\\u{:04x}", c as u32);
            }
            c => salida.push(c),
        }
    }
    salida.push('"');
}

struct AnalizadorJson<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl AnalizadorJson<'_> {
    fn saltar_espacios(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }
    fn valor(&mut self, profundidad: usize) -> Option<Json> {
        if profundidad > LIMITE_PROFUNDIDAD_JSON {
            return None;
        }
        self.saltar_espacios();
        match *self.bytes.get(self.pos)? {
            b'{' => {
                self.pos += 1;
                let mut campos = Vec::new();
                self.saltar_espacios();
                if self.bytes.get(self.pos) == Some(&b'}') {
                    self.pos += 1;
                    return Some(Json::Objeto(campos));
                }
                loop {
                    self.saltar_espacios();
                    let Json::Texto(clave) = self.valor(profundidad + 1)? else {
                        return None;
                    };
                    self.saltar_espacios();
                    if self.bytes.get(self.pos) != Some(&b':') {
                        return None;
                    }
                    self.pos += 1;
                    let valor = self.valor(profundidad + 1)?;
                    campos.push((clave, valor));
                    self.saltar_espacios();
                    match self.bytes.get(self.pos) {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Some(Json::Objeto(campos));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.pos += 1;
                let mut elementos = Vec::new();
                self.saltar_espacios();
                if self.bytes.get(self.pos) == Some(&b']') {
                    self.pos += 1;
                    return Some(Json::Lista(elementos));
                }
                loop {
                    elementos.push(self.valor(profundidad + 1)?);
                    self.saltar_espacios();
                    match self.bytes.get(self.pos) {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Some(Json::Lista(elementos));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => self.cadena().map(Json::Texto),
            b't' => self.literal("true", Json::Booleano(true)),
            b'f' => self.literal("false", Json::Booleano(false)),
            b'n' => self.literal("null", Json::Nulo),
            _ => self.numero(),
        }
    }
    fn literal(&mut self, texto: &str, valor: Json) -> Option<Json> {
        if self.bytes[self.pos..].starts_with(texto.as_bytes()) {
            self.pos += texto.len();
            Some(valor)
        } else {
            None
        }
    }
    fn numero(&mut self) -> Option<Json> {
        let inicio = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        if inicio == self.pos {
            return None;
        }
        std::str::from_utf8(&self.bytes[inicio..self.pos])
            .ok()?
            .parse::<f64>()
            .ok()
            .filter(|numero| numero.is_finite())
            .map(Json::Numero)
    }
    fn cadena(&mut self) -> Option<String> {
        if self.bytes.get(self.pos) != Some(&b'"') {
            return None;
        }
        self.pos += 1;
        let mut salida = String::new();
        loop {
            let byte = *self.bytes.get(self.pos)?;
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Some(salida);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = *self.bytes.get(self.pos)?;
                    self.pos += 1;
                    match escape {
                        b'"' => salida.push('"'),
                        b'\\' => salida.push('\\'),
                        b'/' => salida.push('/'),
                        b'b' => salida.push('\u{0008}'),
                        b'f' => salida.push('\u{000c}'),
                        b'n' => salida.push('\n'),
                        b'r' => salida.push('\r'),
                        b't' => salida.push('\t'),
                        b'u' => {
                            let unidad = self.hex4()?;
                            if (0xD800..0xDC00).contains(&unidad) {
                                // Par sustituto: debe seguir \uDC00–\uDFFF.
                                if self.bytes.get(self.pos) == Some(&b'\\')
                                    && self.bytes.get(self.pos + 1) == Some(&b'u')
                                {
                                    self.pos += 2;
                                    let baja = self.hex4()?;
                                    if !(0xDC00..0xE000).contains(&baja) {
                                        return None;
                                    }
                                    let codigo =
                                        0x1_0000 + ((unidad - 0xD800) << 10) + (baja - 0xDC00);
                                    salida.push(char::from_u32(codigo)?);
                                } else {
                                    return None;
                                }
                            } else {
                                salida.push(char::from_u32(unidad)?);
                            }
                        }
                        _ => return None,
                    }
                }
                0x00..=0x1F => return None,
                _ => {
                    // Copia el carácter UTF-8 completo validándolo.
                    let resto = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
                    let c = resto.chars().next()?;
                    salida.push(c);
                    self.pos += c.len_utf8();
                }
            }
        }
    }
    fn hex4(&mut self) -> Option<u32> {
        let texto = std::str::from_utf8(self.bytes.get(self.pos..self.pos + 4)?).ok()?;
        self.pos += 4;
        u32::from_str_radix(texto, 16).ok()
    }
}

fn analizar_json(texto: &str) -> Option<Json> {
    let mut analizador = AnalizadorJson {
        bytes: texto.as_bytes(),
        pos: 0,
    };
    let valor = analizador.valor(0)?;
    analizador.saltar_espacios();
    if analizador.pos == analizador.bytes.len() {
        Some(valor)
    } else {
        None
    }
}

fn objeto(campos: Vec<(&str, Json)>) -> Json {
    Json::Objeto(
        campos
            .into_iter()
            .map(|(clave, valor)| (clave.to_string(), valor))
            .collect(),
    )
}
fn texto_json(texto: impl Into<String>) -> Json {
    Json::Texto(texto.into())
}
#[allow(clippy::cast_precision_loss)]
fn numero_json(valor: usize) -> Json {
    Json::Numero(valor as f64)
}

// ---------------------------------------------------------------------
// Servidor LSP por stdio
// ---------------------------------------------------------------------

/// Convierte una columna en caracteres (1-based, como el frontend) a
/// unidades UTF-16 (0-based, como LSP) dentro de su línea.
fn columna_utf16(fuente: &str, linea: usize, columna: usize) -> usize {
    let Some(texto) = fuente.lines().nth(linea.saturating_sub(1)) else {
        return columna.saturating_sub(1);
    };
    texto
        .chars()
        .take(columna.saturating_sub(1))
        .map(char::len_utf16)
        .sum()
}

fn rango_json(fuente: &str, linea: usize, columna: usize, longitud: usize) -> Json {
    let inicio = columna_utf16(fuente, linea, columna);
    objeto(vec![
        (
            "start",
            objeto(vec![
                ("line", numero_json(linea.saturating_sub(1))),
                ("character", numero_json(inicio)),
            ]),
        ),
        (
            "end",
            objeto(vec![
                ("line", numero_json(linea.saturating_sub(1))),
                ("character", numero_json(inicio + longitud.max(1))),
            ]),
        ),
    ])
}

/// Manifiesto junto al documento `file://`, si existe y es legible
/// con tope de tamaño. Solo lectura para diagnósticos/permisos.
fn manifiesto_junto_a(uri: &str) -> Option<String> {
    let ruta = uri.strip_prefix("file://")?;
    let ruta = decodificar_porcentaje(ruta);
    let directorio = Path::new(&ruta).parent()?;
    let candidato: PathBuf = directorio.join("manifiesto.zor");
    let archivo = std::fs::File::open(candidato).ok()?;
    let mut bytes = Vec::new();
    archivo.take(1024 * 1024 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 1024 * 1024 {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn decodificar_porcentaje(texto: &str) -> String {
    let bytes = texto.as_bytes();
    let mut salida: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut indice = 0;
    while indice < bytes.len() {
        let decodificado = if bytes[indice] == b'%' && indice + 2 < bytes.len() {
            std::str::from_utf8(&bytes[indice + 1..indice + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        } else {
            None
        };
        if let Some(byte) = decodificado {
            salida.push(byte);
            indice += 3;
        } else {
            salida.push(bytes[indice]);
            indice += 1;
        }
    }
    String::from_utf8_lossy(&salida).into_owned()
}

struct ServidorLsp {
    documentos: BTreeMap<String, String>,
    apagado: bool,
}

impl ServidorLsp {
    fn publicar_diagnosticos(uri: &str, fuente: &str) -> Json {
        let manifiesto = manifiesto_junto_a(uri);
        let diagnosticos: Vec<Json> = diagnosticos(fuente, manifiesto.as_deref())
            .iter()
            .map(|diagnostico| {
                objeto(vec![
                    (
                        "range",
                        rango_json(
                            fuente,
                            diagnostico.posicion.linea,
                            diagnostico.posicion.columna,
                            1,
                        ),
                    ),
                    ("severity", numero_json(1)),
                    ("source", texto_json("zorc")),
                    ("code", texto_json(diagnostico.categoria.nombre())),
                    ("message", texto_json(diagnostico.mensaje.clone())),
                ])
            })
            .collect();
        objeto(vec![
            ("jsonrpc", texto_json("2.0")),
            ("method", texto_json("textDocument/publishDiagnostics")),
            (
                "params",
                objeto(vec![
                    ("uri", texto_json(uri)),
                    ("diagnostics", Json::Lista(diagnosticos)),
                ]),
            ),
        ])
    }

    fn posicion_de(params: &Json) -> Option<(String, usize, usize)> {
        let uri = params
            .campo("textDocument")?
            .campo("uri")?
            .texto()?
            .to_string();
        let posicion = params.campo("position")?;
        let linea = usize::try_from(posicion.campo("line")?.entero()?).ok()? + 1;
        let caracter = usize::try_from(posicion.campo("character")?.entero()?).ok()?;
        Some((uri, linea, caracter))
    }

    /// Columna en caracteres (1-based) desde el desplazamiento UTF-16
    /// de LSP.
    fn columna_caracteres(fuente: &str, linea: usize, utf16: usize) -> usize {
        let Some(texto) = fuente.lines().nth(linea.saturating_sub(1)) else {
            return utf16 + 1;
        };
        let mut acumulado = 0usize;
        for (indice, c) in texto.chars().enumerate() {
            if acumulado >= utf16 {
                return indice + 1;
            }
            acumulado += c.len_utf16();
        }
        texto.chars().count() + 1
    }

    fn hover(&self, params: &Json) -> Json {
        let Some((uri, linea, utf16)) = Self::posicion_de(params) else {
            return Json::Nulo;
        };
        let Some(fuente) = self.documentos.get(&uri) else {
            return Json::Nulo;
        };
        let columna = Self::columna_caracteres(fuente, linea, utf16);
        let Some(palabra) = palabra_en(fuente, linea, columna) else {
            return Json::Nulo;
        };
        if let Some(entrada) = buscar_en_catalogo(&palabra) {
            return objeto(vec![(
                "contents",
                objeto(vec![
                    ("kind", texto_json("markdown")),
                    (
                        "value",
                        texto_json(format!(
                            "```zor\n{}\n```\n\n{}",
                            entrada.firma, entrada.descripcion
                        )),
                    ),
                ]),
            )]);
        }
        for (nombre, firma, _, _) in tareas_definidas(fuente) {
            if nombre == palabra {
                return objeto(vec![(
                    "contents",
                    objeto(vec![
                        ("kind", texto_json("markdown")),
                        (
                            "value",
                            texto_json(format!(
                                "```zor\n{firma}\n```\n\nTarea definida en este documento."
                            )),
                        ),
                    ]),
                )]);
            }
        }
        Json::Nulo
    }

    fn completado(&self, params: &Json) -> Json {
        let mut elementos: Vec<Json> = CATALOGO
            .iter()
            .map(|entrada| {
                objeto(vec![
                    ("label", texto_json(entrada.nombre)),
                    // CompletionItemKind: 3 = Function, 14 = Keyword.
                    (
                        "kind",
                        numero_json(if entrada.es_incorporada { 3 } else { 14 }),
                    ),
                    ("detail", texto_json(entrada.firma)),
                    ("documentation", texto_json(entrada.descripcion)),
                ])
            })
            .collect();
        if let Some((uri, _, _)) = Self::posicion_de(params) {
            if let Some(fuente) = self.documentos.get(&uri) {
                for (nombre, firma, _, _) in tareas_definidas(fuente) {
                    elementos.push(objeto(vec![
                        ("label", texto_json(nombre)),
                        ("kind", numero_json(3)),
                        ("detail", texto_json(firma)),
                        (
                            "documentation",
                            texto_json("Tarea definida en este documento."),
                        ),
                    ]));
                }
            }
        }
        Json::Lista(elementos)
    }

    fn definicion(&self, params: &Json) -> Json {
        let Some((uri, linea, utf16)) = Self::posicion_de(params) else {
            return Json::Nulo;
        };
        let Some(fuente) = self.documentos.get(&uri) else {
            return Json::Nulo;
        };
        let columna = Self::columna_caracteres(fuente, linea, utf16);
        let Some(palabra) = palabra_en(fuente, linea, columna) else {
            return Json::Nulo;
        };
        for (nombre, _, linea_def, columna_def) in tareas_definidas(fuente) {
            if nombre == palabra {
                return objeto(vec![
                    ("uri", texto_json(uri.clone())),
                    (
                        "range",
                        rango_json(fuente, linea_def, columna_def, nombre.chars().count()),
                    ),
                ]);
            }
        }
        Json::Nulo
    }

    fn formateo(&self, params: &Json) -> Json {
        let Some(uri) = params
            .campo("textDocument")
            .and_then(|doc| doc.campo("uri"))
            .and_then(Json::texto)
        else {
            return Json::Lista(Vec::new());
        };
        let Some(fuente) = self.documentos.get(uri) else {
            return Json::Lista(Vec::new());
        };
        let formateado = formatear(fuente);
        if formateado == *fuente {
            return Json::Lista(Vec::new());
        }
        let lineas = fuente.lines().count();
        Json::Lista(vec![objeto(vec![
            (
                "range",
                objeto(vec![
                    (
                        "start",
                        objeto(vec![
                            ("line", numero_json(0)),
                            ("character", numero_json(0)),
                        ]),
                    ),
                    (
                        "end",
                        objeto(vec![
                            ("line", numero_json(lineas)),
                            ("character", numero_json(0)),
                        ]),
                    ),
                ]),
            ),
            ("newText", texto_json(formateado)),
        ])])
    }

    /// Procesa un mensaje y devuelve las respuestas/notificaciones a
    /// enviar, y si el servidor debe terminar (`exit`).
    #[allow(clippy::too_many_lines)]
    fn procesar(&mut self, mensaje: &Json) -> (Vec<Json>, bool) {
        let metodo = mensaje.campo("method").and_then(Json::texto).unwrap_or("");
        let id = mensaje.campo("id").cloned();
        let params = mensaje.campo("params").cloned().unwrap_or(Json::Nulo);
        let respuesta = |resultado: Json| -> Vec<Json> {
            match &id {
                Some(id) => vec![objeto(vec![
                    ("jsonrpc", texto_json("2.0")),
                    ("id", id.clone()),
                    ("result", resultado),
                ])],
                None => Vec::new(),
            }
        };
        match metodo {
            "initialize" => (
                respuesta(objeto(vec![
                    (
                        "capabilities",
                        objeto(vec![
                            // 1 = sincronización completa del documento.
                            ("textDocumentSync", numero_json(1)),
                            ("hoverProvider", Json::Booleano(true)),
                            (
                                "completionProvider",
                                objeto(vec![(
                                    "triggerCharacters",
                                    Json::Lista(vec![texto_json(".")]),
                                )]),
                            ),
                            ("definitionProvider", Json::Booleano(true)),
                            ("documentFormattingProvider", Json::Booleano(true)),
                        ]),
                    ),
                    (
                        "serverInfo",
                        objeto(vec![
                            ("name", texto_json("zorc studio")),
                            ("version", texto_json(crate::VERSION_IMPLEMENTACION)),
                        ]),
                    ),
                ])),
                false,
            ),
            "initialized" => (Vec::new(), false),
            "shutdown" => {
                self.apagado = true;
                (respuesta(Json::Nulo), false)
            }
            "exit" => (Vec::new(), true),
            "textDocument/didOpen" | "textDocument/didChange" => {
                let documento = params.campo("textDocument").cloned().unwrap_or(Json::Nulo);
                let uri = documento
                    .campo("uri")
                    .and_then(Json::texto)
                    .map(str::to_string);
                let texto = if metodo.ends_with("didOpen") {
                    documento
                        .campo("text")
                        .and_then(Json::texto)
                        .map(str::to_string)
                } else {
                    match params.campo("contentChanges") {
                        Some(Json::Lista(cambios)) => cambios
                            .last()
                            .and_then(|cambio| cambio.campo("text"))
                            .and_then(Json::texto)
                            .map(str::to_string),
                        _ => None,
                    }
                };
                match (uri, texto) {
                    (Some(uri), Some(texto))
                        if texto.len() <= LIMITE_BYTES_MENSAJE_LSP
                            && (self.documentos.contains_key(&uri)
                                || self.documentos.len() < LIMITE_DOCUMENTOS) =>
                    {
                        let notificacion = Self::publicar_diagnosticos(&uri, &texto);
                        self.documentos.insert(uri, texto);
                        (vec![notificacion], false)
                    }
                    _ => (Vec::new(), false),
                }
            }
            "textDocument/didClose" => {
                if let Some(uri) = params
                    .campo("textDocument")
                    .and_then(|doc| doc.campo("uri"))
                    .and_then(Json::texto)
                {
                    self.documentos.remove(uri);
                    let limpia = objeto(vec![
                        ("jsonrpc", texto_json("2.0")),
                        ("method", texto_json("textDocument/publishDiagnostics")),
                        (
                            "params",
                            objeto(vec![
                                ("uri", texto_json(uri)),
                                ("diagnostics", Json::Lista(Vec::new())),
                            ]),
                        ),
                    ]);
                    return (vec![limpia], false);
                }
                (Vec::new(), false)
            }
            "textDocument/hover" => (respuesta(self.hover(&params)), false),
            "textDocument/completion" => (respuesta(self.completado(&params)), false),
            "textDocument/definition" => (respuesta(self.definicion(&params)), false),
            "textDocument/formatting" => (respuesta(self.formateo(&params)), false),
            _ => {
                // Petición desconocida: error JSON-RPC -32601.
                // Notificación desconocida: se ignora.
                match id {
                    Some(id) => (
                        vec![objeto(vec![
                            ("jsonrpc", texto_json("2.0")),
                            ("id", id),
                            (
                                "error",
                                objeto(vec![
                                    ("code", Json::Numero(-32601.0)),
                                    (
                                        "message",
                                        texto_json(format!("método no soportado: {metodo}")),
                                    ),
                                ]),
                            ),
                        ])],
                        false,
                    ),
                    None => (Vec::new(), false),
                }
            }
        }
    }
}

/// Sirve LSP por stdio hasta `exit` o fin de entrada. Cabeceras
/// `Content-Length` acotadas a [`LIMITE_BYTES_MENSAJE_LSP`]; un JSON
/// malformado responde error -32700 y el servidor sigue vivo; una
/// cabecera inválida o sobredimensionada termina el servidor sin
/// pánico (fallo cerrado).
///
/// # Errores
///
/// Errores de E/S de la entrada o la salida.
#[allow(clippy::missing_errors_doc)]
pub fn servir_lsp<R: BufRead, W: Write>(mut entrada: R, mut salida: W) -> std::io::Result<()> {
    let mut servidor = ServidorLsp {
        documentos: BTreeMap::new(),
        apagado: false,
    };
    loop {
        // Cabeceras hasta línea en blanco.
        let mut longitud: Option<usize> = None;
        loop {
            let mut linea = String::new();
            let leidos = entrada.read_line(&mut linea)?;
            if leidos == 0 {
                return Ok(());
            }
            let linea = linea.trim_end_matches(['\r', '\n']);
            if linea.is_empty() {
                break;
            }
            if let Some((nombre, valor)) = linea.split_once(':') {
                if nombre.trim().eq_ignore_ascii_case("content-length") {
                    longitud = valor.trim().parse::<usize>().ok();
                }
            }
        }
        let Some(longitud) = longitud else {
            return Ok(());
        };
        if longitud > LIMITE_BYTES_MENSAJE_LSP {
            return Ok(());
        }
        let mut cuerpo = vec![0u8; longitud];
        entrada.read_exact(&mut cuerpo)?;
        let respuestas = match std::str::from_utf8(&cuerpo).ok().and_then(analizar_json) {
            Some(mensaje) => {
                let (respuestas, terminar) = servidor.procesar(&mensaje);
                if terminar {
                    return Ok(());
                }
                respuestas
            }
            None => vec![objeto(vec![
                ("jsonrpc", texto_json("2.0")),
                ("id", Json::Nulo),
                (
                    "error",
                    objeto(vec![
                        ("code", Json::Numero(-32700.0)),
                        ("message", texto_json("JSON malformado")),
                    ]),
                ),
            ])],
        };
        for respuesta in respuestas {
            let mut texto = String::new();
            respuesta.serializar(&mut texto);
            write!(salida, "Content-Length: {}\r\n\r\n{}", texto.len(), texto)?;
        }
        salida.flush()?;
    }
}

// ---------------------------------------------------------------------
// Editor de terminal con consola integrada
// ---------------------------------------------------------------------

/// Editor de terminal de Zor Studio: abre un archivo `.zor`, lo
/// muestra numerado y acepta comandos por línea (scriptable por
/// stdin, sin TTY):
///
/// - `ver` muestra el documento numerado.
/// - `e <n> <texto>` reemplaza la línea n; `i <n> <texto>` inserta
///   antes de n (n puede ser líneas+1); `d <n>` borra la línea n.
/// - `diagnosticos` muestra los diagnósticos del frontend.
/// - `permisos` muestra el informe de permisos del manifiesto junto
///   al archivo (o su ausencia).
/// - `formatear` aplica el formateador oficial en memoria.
/// - `ejecutar` corre el programa en la consola integrada, sin
///   capacidades concedidas (declarar no es conceder).
/// - `guardar` escribe el archivo; `salir` termina (avisa si hay
///   cambios sin guardar, pero sale igualmente al repetirlo o con
///   fin de entrada).
///
/// Devuelve si el documento quedó guardado o sin cambios.
///
/// # Errores
///
/// Errores de E/S al leer comandos, escribir la consola o guardar.
#[allow(clippy::missing_errors_doc, clippy::too_many_lines)]
pub fn editor_terminal<R: BufRead, W: Write>(
    ruta: &Path,
    mut entrada: R,
    mut salida: W,
) -> std::io::Result<bool> {
    let inicial = if ruta.exists() {
        let archivo = std::fs::File::open(ruta)?;
        let mut bytes = Vec::new();
        archivo
            .take(LIMITE_BYTES_MENSAJE_LSP as u64 + 1)
            .read_to_end(&mut bytes)?;
        String::from_utf8(bytes).unwrap_or_default()
    } else {
        String::new()
    };
    let mut lineas: Vec<String> = inicial.lines().map(str::to_string).collect();
    let mut sucio = false;
    let mut aviso_sin_guardar = false;
    writeln!(
        salida,
        "Zor Studio (terminal) — {}. Comandos: ver, e/i/d <n> <texto>, diagnosticos, permisos, formatear, ejecutar, guardar, salir.",
        ruta.display()
    )?;
    mostrar_documento(&lineas, &mut salida)?;
    loop {
        write!(salida, "studio> ")?;
        salida.flush()?;
        let mut comando = String::new();
        if entrada.read_line(&mut comando)? == 0 {
            break;
        }
        let comando = comando.trim_end_matches(['\r', '\n']);
        let (orden, resto) = match comando.split_once(' ') {
            Some((orden, resto)) => (orden, resto),
            None => (comando, ""),
        };
        match orden {
            "salir" => {
                if sucio && !aviso_sin_guardar {
                    aviso_sin_guardar = true;
                    writeln!(
                        salida,
                        "Hay cambios sin guardar. Escribe «guardar» o repite «salir» para descartarlos."
                    )?;
                } else {
                    break;
                }
            }
            "ver" => mostrar_documento(&lineas, &mut salida)?,
            "guardar" => {
                let mut texto = lineas.join("\n");
                if !texto.is_empty() {
                    texto.push('\n');
                }
                std::fs::write(ruta, texto)?;
                sucio = false;
                aviso_sin_guardar = false;
                writeln!(salida, "Guardado en {}.", ruta.display())?;
            }
            "formatear" => {
                let texto = formatear(&lineas.join("\n"));
                lineas = texto.lines().map(str::to_string).collect();
                sucio = true;
                writeln!(salida, "Formateado (sin guardar).")?;
                mostrar_documento(&lineas, &mut salida)?;
            }
            "diagnosticos" => {
                let manifiesto = manifiesto_junto_a(&format!("file://{}", ruta.display()));
                let errores = diagnosticos(&lineas.join("\n"), manifiesto.as_deref());
                if errores.is_empty() {
                    writeln!(
                        salida,
                        "Sin diagnósticos: el programa analiza correctamente."
                    )?;
                }
                for error in errores {
                    writeln!(salida, "{error}")?;
                }
            }
            "permisos" => {
                let manifiesto = manifiesto_junto_a(&format!("file://{}", ruta.display()));
                match informe_permisos(manifiesto.as_deref()) {
                    Ok(informe) => {
                        if let Some(aplicacion) = &informe.aplicacion {
                            writeln!(salida, "Aplicación: {aplicacion}")?;
                        }
                        for permiso in &informe.permisos {
                            let restriccion = permiso
                                .restriccion
                                .as_deref()
                                .map(|r| format!(" en/a «{r}»"))
                                .unwrap_or_default();
                            let proceso = if permiso.proceso_aislado {
                                "proceso aislado"
                            } else {
                                "proceso principal"
                            };
                            writeln!(
                                salida,
                                "- {}: {}{} ({})",
                                permiso.modulo, permiso.capacidad, restriccion, proceso
                            )?;
                        }
                        for nota in &informe.notas {
                            writeln!(salida, "Nota: {nota}")?;
                        }
                    }
                    Err(errores) => {
                        for error in errores {
                            writeln!(salida, "Manifiesto inválido: {error}")?;
                        }
                    }
                }
            }
            "ejecutar" => {
                let manifiesto = manifiesto_junto_a(&format!("file://{}", ruta.display()));
                // La salida se captura y se vuelca en la consola de
                // Studio al terminar: imprimir desde el hilo del
                // runtime bloquearía contra el lock de stdout que
                // el editor mantiene. Sin capacidades concedidas.
                let captura = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
                let resultado = ejecutar_con_opciones(
                    &lineas.join("\n"),
                    manifiesto.as_deref(),
                    OpcionesEjecucion::default(),
                    ConsolaStudio(std::sync::Arc::clone(&captura)),
                );
                if let Ok(texto) = captura.lock() {
                    for linea in texto.lines() {
                        writeln!(salida, "[consola] {linea}")?;
                    }
                }
                match resultado {
                    Ok(()) => writeln!(salida, "[consola] programa terminado sin errores")?,
                    Err(error) => writeln!(salida, "[consola] {error}")?,
                }
            }
            "e" | "i" | "d" => {
                let (numero, texto) = match resto.split_once(' ') {
                    Some((numero, texto)) => (numero, texto),
                    None => (resto, ""),
                };
                let Ok(numero) = numero.parse::<usize>() else {
                    writeln!(salida, "Uso: {orden} <número de línea> <texto>")?;
                    continue;
                };
                match orden {
                    "e" if (1..=lineas.len()).contains(&numero) => {
                        lineas[numero - 1] = texto.to_string();
                        sucio = true;
                    }
                    "i" if (1..=lineas.len() + 1).contains(&numero) => {
                        lineas.insert(numero - 1, texto.to_string());
                        sucio = true;
                    }
                    "d" if (1..=lineas.len()).contains(&numero) => {
                        lineas.remove(numero - 1);
                        sucio = true;
                    }
                    _ => writeln!(salida, "Línea fuera de rango: {numero}")?,
                }
            }
            "" => {}
            otra => writeln!(salida, "Comando desconocido: {otra}")?,
        }
    }
    Ok(!sucio)
}

fn mostrar_documento<W: Write>(lineas: &[String], salida: &mut W) -> std::io::Result<()> {
    if lineas.is_empty() {
        writeln!(salida, "(documento vacío)")?;
    }
    for (indice, linea) in lineas.iter().enumerate() {
        writeln!(salida, "{:>4} | {linea}", indice + 1)?;
    }
    Ok(())
}

/// Consola de Studio: captura la salida del programa para que el
/// editor la vuelque en su terminal. `pedir` no tiene entrada
/// interactiva en esta consola y devuelve error de entrada tipado.
struct ConsolaStudio(std::sync::Arc<std::sync::Mutex<String>>);

impl crate::runtime::EntradaSalida for ConsolaStudio {
    fn mostrar(&mut self, texto: &str) {
        if let Ok(mut captura) = self.0.lock() {
            captura.push_str(texto);
        }
    }
    fn pedir(&mut self, mensaje: &str) -> Result<String, crate::runtime::ErrorEjecucion> {
        if let Ok(mut captura) = self.0.lock() {
            captura.push_str(mensaje);
        }
        Err(crate::runtime::ErrorEjecucion::nuevo(
            "entrada",
            "la consola de Studio no acepta entrada interactiva para pedir",
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::{
        analizar_json, buscar_en_catalogo, diagnosticos, formatear, informe_permisos, palabra_en,
        tareas_definidas, Json, CATALOGO,
    };

    #[test]
    fn formateador_idempotente_y_conserva_semantica() {
        let fuente = "tarea saludar(nombre: Texto) -> Texto\n\tdevolver \"Hola, \" + nombre\n\n\n\nmostrar saludar(\"Zor\")   \n";
        let una = formatear(fuente);
        assert_eq!(una, formatear(&una));
        assert!(una.contains("\n    devolver"));
        assert_eq!(diagnosticos(&una, None).len(), 0);
    }

    #[test]
    fn catalogo_cubre_incorporadas_y_claves() {
        assert!(buscar_en_catalogo("leer_archivo").is_some());
        assert!(buscar_en_catalogo("definir").is_some());
        assert!(buscar_en_catalogo("no_existe").is_none());
        assert!(CATALOGO.len() >= 35);
    }

    #[test]
    fn palabra_y_tareas() {
        let fuente = "tarea saludar(nombre: Texto) -> Texto\n    devolver nombre\nmostrar saludar(\"Zor\")\n";
        assert_eq!(palabra_en(fuente, 3, 10).as_deref(), Some("saludar"));
        let tareas = tareas_definidas(fuente);
        assert_eq!(tareas.len(), 1);
        assert_eq!(tareas[0].0, "saludar");
        assert_eq!(tareas[0].2, 1);
    }

    #[test]
    fn informe_sin_manifiesto_deniega_por_defecto() {
        let informe = informe_permisos(None).expect("sin manifiesto");
        assert_eq!(informe.permisos.len(), 0);
        assert!(informe.notas.iter().any(|nota| nota.contains("denegación")));
    }

    #[test]
    fn json_robusto_ante_basura_y_profundidad() {
        assert!(analizar_json("{\"a\":[1,\"x\\u00e9\",true,null]}").is_some());
        assert!(analizar_json("{no json").is_none());
        assert!(analizar_json(&"[".repeat(500)).is_none());
        assert!(matches!(
            analizar_json("\"\\ud83d\\ude00\""),
            Some(Json::Texto(_))
        ));
    }
}
