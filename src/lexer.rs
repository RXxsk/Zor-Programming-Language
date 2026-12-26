//! Lexer de Zor: tokens, posiciones e indentación (Etapa 2).
//!
//! Implementa las reglas léxicas de `docs/ESPECIFICACION.md` §2 y §3:
//! comentarios con `#`, cadenas sin multilínea con escapes cerrados,
//! identificadores Unicode, palabras clave incluidos los compuestos
//! (`si no si`, `por cada`, `en paralelo`, `mayor o igual que`…),
//! tabuladores prohibidos e indentación en múltiplos exactos de cuatro
//! espacios. Produce tokens implícitos de aumento y disminución de
//! indentación y de fin de línea, como anuncia la gramática (§4).

use crate::ast::{CategoriaError, Diagnostico, Posicion, Tipo};

/// Token léxico con su posición de origen.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// Clase de token.
    pub clase: ClaseToken,
    /// Posición donde empieza el token.
    pub posicion: Posicion,
}

/// Clases de token de Zor.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaseToken {
    /// Identificador no reservado.
    Identificador(String),
    /// Nombre de tipo (`Entero`, `Texto`, …).
    Tipo(Tipo),
    /// Literal entero ya validado.
    Entero(i64),
    /// Literal decimal ya validado.
    Decimal(f64),
    /// Literal de texto con los escapes resueltos.
    Cadena(String),
    /// Palabra clave simple o compuesta, normalizada con un espacio.
    PalabraClave(&'static str),
    /// Símbolo de puntuación u operador: `= + - * / % ( ) [ ] { } , : . ->`
    Simbolo(&'static str),
    /// Aumento de indentación (inicio de bloque).
    Indentacion,
    /// Disminución de indentación (fin de bloque).
    Desindentacion,
    /// Fin de línea lógica con contenido.
    FinDeLinea,
    /// Fin del archivo.
    FinDeArchivo,
}

impl ClaseToken {
    /// Descripción breve para mensajes de error de sintaxis.
    #[must_use]
    pub fn descripcion(&self) -> String {
        match self {
            Self::Identificador(nombre) => format!("el nombre «{nombre}»"),
            Self::Tipo(tipo) => format!("el tipo «{}»", tipo.nombre()),
            Self::Entero(valor) => format!("el entero «{valor}»"),
            Self::Decimal(valor) => format!("el decimal «{valor}»"),
            Self::Cadena(_) => "una cadena".to_string(),
            Self::PalabraClave(palabra) => format!("«{palabra}»"),
            Self::Simbolo(simbolo) => format!("«{simbolo}»"),
            Self::Indentacion => "un bloque indentado".to_string(),
            Self::Desindentacion => "el fin del bloque".to_string(),
            Self::FinDeLinea => "el fin de la línea".to_string(),
            Self::FinDeArchivo => "el fin del archivo".to_string(),
        }
    }
}

/// Palabras clave simples reservadas (especificación §3).
const PALABRAS_SIMPLES: &[&str] = &[
    "definir",
    "mutable",
    "mostrar",
    "pedir",
    "tarea",
    "devolver",
    "si",
    "mientras",
    "salir",
    "continuar",
    "intentar",
    "hilo",
    "prestar",
    "clonar",
    "verdadero",
    "falso",
    "nulo",
    "es",
    "y",
    "o",
    "no",
    "en",
];

/// Construcciones compuestas, de la más larga a la más corta para que
/// `si no si` gane a `si no` y `mayor o igual que` a `mayor que`.
const COMPUESTOS: &[&[&str]] = &[
    &["mayor", "o", "igual", "que"],
    &["menor", "o", "igual", "que"],
    &["si", "no", "si"],
    &["si", "falla"],
    &["si", "no"],
    &["por", "cada"],
    &["en", "paralelo"],
    &["mayor", "que"],
    &["menor", "que"],
    &["no", "es"],
];

/// Nombre normalizado de cada compuesto, en el mismo orden que
/// [`COMPUESTOS`].
const NOMBRES_COMPUESTOS: &[&str] = &[
    "mayor o igual que",
    "menor o igual que",
    "si no si",
    "si falla",
    "si no",
    "por cada",
    "en paralelo",
    "mayor que",
    "menor que",
    "no es",
];

fn error(categoria: CategoriaError, mensaje: String, posicion: Posicion) -> Diagnostico {
    Diagnostico::nuevo(categoria, mensaje, posicion)
}

/// Tokeniza el fuente completo.
///
/// Devuelve los tokens terminados en [`ClaseToken::FinDeArchivo`], o el
/// primer diagnóstico léxico o de indentación encontrado.
///
/// # Errores
///
/// Devuelve un diagnóstico de categoría `lexico` o `indentacion` si el
/// fuente viola las reglas de la especificación §2.
#[allow(clippy::missing_errors_doc)]
pub fn tokenizar(fuente: &str) -> Result<Vec<Token>, Vec<Diagnostico>> {
    let mut tokens = Vec::new();
    let mut nivel_actual: usize = 0;
    let mut ultima_linea_con_contenido = 1_usize;

    for (indice, linea_cruda) in fuente.lines().enumerate() {
        let numero = indice + 1;
        let linea = linea_cruda.strip_suffix('\r').unwrap_or(linea_cruda);
        revisar_tabuladores(linea, numero)?;
        let sin_comentario = quitar_comentario(linea);
        let contenido = sin_comentario.trim_end();
        if contenido.trim().is_empty() {
            continue;
        }
        ultima_linea_con_contenido = numero;
        let espacios = contenido.len() - contenido.trim_start_matches(' ').len();
        if espacios % 4 != 0 {
            return Err(vec![error(
                CategoriaError::Indentacion,
                format!("la indentación debe ser múltiplo de cuatro espacios y hay {espacios}"),
                Posicion::nueva(numero, 1),
            )]);
        }
        let nivel = espacios / 4;
        if nivel > nivel_actual + 1 {
            return Err(vec![error(
                CategoriaError::Indentacion,
                "la indentación solo puede aumentar un nivel por línea".to_string(),
                Posicion::nueva(numero, 1),
            )]);
        }
        if nivel == nivel_actual + 1 {
            tokens.push(Token {
                clase: ClaseToken::Indentacion,
                posicion: Posicion::nueva(numero, 1),
            });
        }
        while nivel < nivel_actual {
            nivel_actual -= 1;
            tokens.push(Token {
                clase: ClaseToken::Desindentacion,
                posicion: Posicion::nueva(numero, 1),
            });
        }
        nivel_actual = nivel;
        tokenizar_linea(&contenido[espacios..], numero, espacios, &mut tokens)?;
        tokens.push(Token {
            clase: ClaseToken::FinDeLinea,
            posicion: Posicion::nueva(numero, contenido.chars().count() + 1),
        });
    }

    while nivel_actual > 0 {
        nivel_actual -= 1;
        tokens.push(Token {
            clase: ClaseToken::Desindentacion,
            posicion: Posicion::nueva(ultima_linea_con_contenido, 1),
        });
    }
    tokens.push(Token {
        clase: ClaseToken::FinDeArchivo,
        posicion: Posicion::nueva(ultima_linea_con_contenido, 1),
    });
    Ok(tokens)
}

/// Los tabuladores están prohibidos fuera de una cadena (§2.2).
fn revisar_tabuladores(linea: &str, numero: usize) -> Result<(), Vec<Diagnostico>> {
    let mut en_cadena = false;
    let mut escapado = false;
    for (columna, caracter) in linea.chars().enumerate() {
        if en_cadena {
            if escapado {
                escapado = false;
            } else if caracter == '\\' {
                escapado = true;
            } else if caracter == '"' {
                en_cadena = false;
            }
        } else if caracter == '"' {
            en_cadena = true;
        } else if caracter == '\t' {
            return Err(vec![error(
                CategoriaError::Indentacion,
                "los tabuladores están prohibidos; usa cuatro espacios por nivel".to_string(),
                Posicion::nueva(numero, columna + 1),
            )]);
        }
    }
    Ok(())
}

/// Quita el comentario `# …` respetando las cadenas, donde `#` es literal.
fn quitar_comentario(linea: &str) -> &str {
    let mut en_cadena = false;
    let mut escapado = false;
    for (indice, caracter) in linea.char_indices() {
        if en_cadena {
            if escapado {
                escapado = false;
            } else if caracter == '\\' {
                escapado = true;
            } else if caracter == '"' {
                en_cadena = false;
            }
        } else if caracter == '"' {
            en_cadena = true;
        } else if caracter == '#' {
            return &linea[..indice];
        }
    }
    linea
}

/// Una palabra cruda con su columna, antes de resolver compuestos.
struct Palabra {
    texto: String,
    columna: usize,
}

#[allow(clippy::too_many_lines)]
fn tokenizar_linea(
    texto: &str,
    numero: usize,
    desplazamiento: usize,
    tokens: &mut Vec<Token>,
) -> Result<(), Vec<Diagnostico>> {
    // Primera pasada: tokens crudos; las palabras quedan pendientes para
    // poder unir las construcciones compuestas de la §3.
    enum Crudo {
        Palabra(Palabra),
        Token(Token),
    }
    let mut crudos: Vec<Crudo> = Vec::new();
    let caracteres: Vec<(usize, char)> = texto.char_indices().collect();
    let mut i = 0_usize;
    let columna_de = |byte: usize| desplazamiento + texto[..byte].chars().count() + 1;

    while i < caracteres.len() {
        let (byte, caracter) = caracteres[i];
        let posicion = Posicion::nueva(numero, columna_de(byte));
        if caracter == ' ' {
            i += 1;
            continue;
        }
        if caracter == '"' {
            let (cadena, siguiente) = leer_cadena(texto, byte, posicion)?;
            crudos.push(Crudo::Token(Token {
                clase: ClaseToken::Cadena(cadena),
                posicion,
            }));
            i += siguiente;
            continue;
        }
        if caracter.is_ascii_digit() {
            let (token, siguiente) = leer_numero(texto, byte, posicion)?;
            crudos.push(Crudo::Token(token));
            i += siguiente;
            continue;
        }
        if caracter.is_alphabetic() || caracter == '_' {
            let inicio = byte;
            let mut fin = byte + caracter.len_utf8();
            i += 1;
            while i < caracteres.len() {
                let (b, c) = caracteres[i];
                if c.is_alphanumeric() || c == '_' {
                    fin = b + c.len_utf8();
                    i += 1;
                } else {
                    break;
                }
            }
            crudos.push(Crudo::Palabra(Palabra {
                texto: texto[inicio..fin].to_string(),
                columna: posicion.columna,
            }));
            continue;
        }
        if caracter == '.'
            && caracteres
                .get(i + 1)
                .is_some_and(|(_, c)| c.is_ascii_digit())
        {
            return Err(vec![error(
                CategoriaError::Lexico,
                "un decimal exige dígitos a ambos lados del punto".to_string(),
                posicion,
            )]);
        }
        // Símbolos, con `->` como unidad.
        let resto = &texto[byte..];
        if let Some(simbolo) = [
            "->", "=", "+", "-", "*", "/", "%", "(", ")", "[", "]", "{", "}", ",", ":", ".",
        ]
        .iter()
        .find(|s| resto.starts_with(**s))
        {
            crudos.push(Crudo::Token(Token {
                clase: ClaseToken::Simbolo(simbolo),
                posicion,
            }));
            i += simbolo.chars().count();
            continue;
        }
        return Err(vec![error(
            CategoriaError::Lexico,
            format!("carácter no reconocido: «{caracter}»"),
            posicion,
        )]);
    }

    // Segunda pasada: unir compuestos y clasificar palabras.
    let palabras: Vec<Option<&str>> = crudos
        .iter()
        .map(|crudo| match crudo {
            Crudo::Palabra(p) => Some(p.texto.as_str()),
            Crudo::Token(_) => None,
        })
        .collect();
    let mut j = 0_usize;
    while j < crudos.len() {
        match &crudos[j] {
            Crudo::Token(token) => {
                tokens.push(token.clone());
                j += 1;
            }
            Crudo::Palabra(_) => {
                if let Some((nombre, longitud)) = compuesto_en(&palabras, j) {
                    let columna = match &crudos[j] {
                        Crudo::Palabra(p) => p.columna,
                        Crudo::Token(_) => unreachable!(),
                    };
                    tokens.push(Token {
                        clase: ClaseToken::PalabraClave(nombre),
                        posicion: Posicion::nueva(numero, columna),
                    });
                    j += longitud;
                    continue;
                }
                let palabra = match &crudos[j] {
                    Crudo::Palabra(p) => p,
                    Crudo::Token(_) => unreachable!(),
                };
                let posicion = Posicion::nueva(numero, palabra.columna);
                if let Some(tipo) = Tipo::desde_nombre(&palabra.texto) {
                    tokens.push(Token {
                        clase: ClaseToken::Tipo(tipo),
                        posicion,
                    });
                } else if let Some(clave) = PALABRAS_SIMPLES.iter().find(|p| **p == palabra.texto) {
                    tokens.push(Token {
                        clase: ClaseToken::PalabraClave(clave),
                        posicion,
                    });
                } else {
                    tokens.push(Token {
                        clase: ClaseToken::Identificador(palabra.texto.clone()),
                        posicion,
                    });
                }
                j += 1;
            }
        }
    }
    Ok(())
}

/// Si en `palabras[inicio..]` empieza una construcción compuesta,
/// devuelve su nombre normalizado y cuántas palabras consume.
fn compuesto_en(palabras: &[Option<&str>], inicio: usize) -> Option<(&'static str, usize)> {
    for (indice, compuesto) in COMPUESTOS.iter().enumerate() {
        let coincide = compuesto.iter().enumerate().all(|(k, esperado)| {
            palabras
                .get(inicio + k)
                .copied()
                .flatten()
                .is_some_and(|texto| texto == *esperado)
        });
        if coincide {
            return Some((NOMBRES_COMPUESTOS[indice], compuesto.len()));
        }
    }
    None
}

/// Lee una cadena desde la comilla en `inicio`. Devuelve el valor con los
/// escapes resueltos y el índice de carácter siguiente a la comilla final.
fn leer_cadena(
    texto: &str,
    inicio: usize,
    posicion: Posicion,
) -> Result<(String, usize), Vec<Diagnostico>> {
    let mut valor = String::new();
    let mut caracteres = texto[inicio + 1..].char_indices().peekable();
    let mut consumidos = 1_usize; // la comilla inicial
    while let Some((desplazamiento, caracter)) = caracteres.next() {
        consumidos += 1;
        match caracter {
            '"' => return Ok((valor, consumidos)),
            '\\' => {
                let Some((_, escape)) = caracteres.next() else {
                    break;
                };
                consumidos += 1;
                match escape {
                    '"' => valor.push('"'),
                    '\\' => valor.push('\\'),
                    'n' => valor.push('\n'),
                    't' => valor.push('\t'),
                    'r' => valor.push('\r'),
                    '0' => valor.push('\0'),
                    'u' => {
                        let (escalar, extra) =
                            leer_escape_unicode(&mut caracteres, posicion, desplazamiento)?;
                        valor.push(escalar);
                        consumidos += extra;
                    }
                    otro => {
                        return Err(vec![error(
                            CategoriaError::Lexico,
                            format!("escape no reconocido: «\\{otro}»"),
                            Posicion::nueva(posicion.linea, posicion.columna + consumidos - 2),
                        )]);
                    }
                }
            }
            _ => valor.push(caracter),
        }
    }
    Err(vec![error(
        CategoriaError::Lexico,
        "cadena sin cerrar antes del fin de la línea".to_string(),
        posicion,
    )])
}

/// Lee `\u{XXXXXX}` tras haber consumido `\u`. Devuelve el carácter y
/// cuántos caracteres extra se consumieron.
fn leer_escape_unicode(
    caracteres: &mut std::iter::Peekable<std::str::CharIndices<'_>>,
    posicion: Posicion,
    _desplazamiento: usize,
) -> Result<(char, usize), Vec<Diagnostico>> {
    let invalido = || {
        vec![error(
            CategoriaError::Lexico,
            "escape Unicode inválido: se esperaba \\u{XXXXXX}".to_string(),
            posicion,
        )]
    };
    let mut consumidos = 0_usize;
    match caracteres.next() {
        Some((_, '{')) => consumidos += 1,
        _ => return Err(invalido()),
    }
    let mut digitos = String::new();
    loop {
        match caracteres.next() {
            Some((_, '}')) => {
                consumidos += 1;
                break;
            }
            Some((_, c)) if c.is_ascii_hexdigit() && digitos.len() < 6 => {
                digitos.push(c);
                consumidos += 1;
            }
            _ => return Err(invalido()),
        }
    }
    if digitos.is_empty() {
        return Err(invalido());
    }
    let valor = u32::from_str_radix(&digitos, 16).map_err(|_| invalido())?;
    char::from_u32(valor)
        .map(|c| (c, consumidos))
        .ok_or_else(invalido)
}

/// Lee un literal numérico entero o decimal (§2.5).
fn leer_numero(
    texto: &str,
    inicio: usize,
    posicion: Posicion,
) -> Result<(Token, usize), Vec<Diagnostico>> {
    let resto = &texto[inicio..];
    let mut fin = 0_usize;
    let bytes = resto.as_bytes();
    while fin < bytes.len() && (bytes[fin].is_ascii_digit() || bytes[fin] == b'_') {
        fin += 1;
    }
    let parte_entera = &resto[..fin];
    validar_guiones(parte_entera, posicion)?;
    let mut es_decimal = false;
    // Punto decimal: exige dígitos a ambos lados (§2.5). Un punto seguido
    // de no-dígito es acceso a campo o error posterior, no parte del número,
    // salvo que el número termine en punto pegado a un identificador.
    if fin < bytes.len() && bytes[fin] == b'.' {
        if fin + 1 < bytes.len() && bytes[fin + 1].is_ascii_digit() {
            es_decimal = true;
            fin += 1;
            let inicio_frac = fin;
            while fin < bytes.len() && (bytes[fin].is_ascii_digit() || bytes[fin] == b'_') {
                fin += 1;
            }
            validar_guiones(&resto[inicio_frac..fin], posicion)?;
        } else if fin + 1 >= bytes.len()
            || !(bytes[fin + 1].is_ascii_alphabetic() || bytes[fin + 1] == b'_')
        {
            return Err(vec![error(
                CategoriaError::Lexico,
                "un decimal exige dígitos a ambos lados del punto".to_string(),
                posicion,
            )]);
        }
    }
    // Exponente opcional.
    if fin < bytes.len() && (bytes[fin] == b'e' || bytes[fin] == b'E') {
        let mut cursor = fin + 1;
        if cursor < bytes.len() && (bytes[cursor] == b'+' || bytes[cursor] == b'-') {
            cursor += 1;
        }
        if cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            es_decimal = true;
            while cursor < bytes.len() && (bytes[cursor].is_ascii_digit() || bytes[cursor] == b'_')
            {
                cursor += 1;
            }
            fin = cursor;
        }
    }
    // Un identificador pegado al número es error léxico (p. ej. `42abc`).
    if fin < resto.len() {
        let siguiente = resto[fin..].chars().next().unwrap_or(' ');
        if siguiente.is_alphabetic() || siguiente == '_' {
            return Err(vec![error(
                CategoriaError::Lexico,
                "literal numérico mal formado".to_string(),
                posicion,
            )]);
        }
    }
    let limpio: String = resto[..fin].chars().filter(|c| *c != '_').collect();
    let consumidos = resto[..fin].chars().count();
    if es_decimal {
        let valor: f64 = limpio.parse().map_err(|_| {
            vec![error(
                CategoriaError::Lexico,
                format!("decimal inválido: «{}»", &resto[..fin]),
                posicion,
            )]
        })?;
        Ok((
            Token {
                clase: ClaseToken::Decimal(valor),
                posicion,
            },
            consumidos,
        ))
    } else {
        let valor: i64 = limpio.parse().map_err(|_| {
            vec![error(
                CategoriaError::Lexico,
                format!("entero fuera del rango de 64 bits: «{}»", &resto[..fin]),
                posicion,
            )]
        })?;
        Ok((
            Token {
                clase: ClaseToken::Entero(valor),
                posicion,
            },
            consumidos,
        ))
    }
}

/// `_` en números: separa grupos, no abre, cierra ni se duplica (§2.5).
fn validar_guiones(parte: &str, posicion: Posicion) -> Result<(), Vec<Diagnostico>> {
    if parte.starts_with('_') || parte.ends_with('_') || parte.contains("__") {
        return Err(vec![error(
            CategoriaError::Lexico,
            "el guión bajo en un número solo separa grupos de dígitos".to_string(),
            posicion,
        )]);
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::{tokenizar, ClaseToken};
    use crate::ast::CategoriaError;

    fn clases(fuente: &str) -> Vec<ClaseToken> {
        tokenizar(fuente)
            .expect("tokenizar")
            .into_iter()
            .map(|t| t.clase)
            .collect()
    }

    #[test]
    fn compuestos_se_unen_en_una_sola_palabra_clave() {
        let tokens = clases("si no si verdadero\n    mostrar 1\n");
        assert!(tokens.contains(&ClaseToken::PalabraClave("si no si")));
        let tokens = clases("definir x = 1 mayor o igual que 2\n");
        assert!(tokens.contains(&ClaseToken::PalabraClave("mayor o igual que")));
    }

    #[test]
    fn indentacion_produce_bloques() {
        let tokens = clases("si verdadero\n    mostrar 1\nmostrar 2\n");
        let indentaciones = tokens
            .iter()
            .filter(|t| **t == ClaseToken::Indentacion)
            .count();
        let desindentaciones = tokens
            .iter()
            .filter(|t| **t == ClaseToken::Desindentacion)
            .count();
        assert_eq!(indentaciones, 1);
        assert_eq!(desindentaciones, 1);
    }

    #[test]
    fn tabulador_es_error_de_indentacion() {
        let error = tokenizar("si verdadero\n\tmostrar 1\n").expect_err("debe fallar");
        assert_eq!(error[0].categoria, CategoriaError::Indentacion);
    }

    #[test]
    fn escape_invalido_es_error_lexico() {
        let error = tokenizar("definir t = \"mal \\q\"\n").expect_err("debe fallar");
        assert_eq!(error[0].categoria, CategoriaError::Lexico);
    }

    #[test]
    fn escapes_validos_se_resuelven() {
        let tokens = clases("mostrar \"a\\nb\\u{41}\"\n");
        assert!(tokens.contains(&ClaseToken::Cadena("a\nbA".to_string())));
    }

    #[test]
    fn numeros_con_guiones_y_decimales() {
        let tokens = clases("definir a = 1_000\ndefinir b = 1.0e3\n");
        assert!(tokens.contains(&ClaseToken::Entero(1000)));
        assert!(tokens.contains(&ClaseToken::Decimal(1000.0)));
        assert!(tokenizar("definir a = 1__2\n").is_err());
        assert!(tokenizar("definir a = 3.\n").is_err());
    }

    #[test]
    fn comentario_y_numeral_en_cadena() {
        let tokens = clases("mostrar \"#no\" # comentario\n");
        assert!(tokens.contains(&ClaseToken::Cadena("#no".to_string())));
    }
}
