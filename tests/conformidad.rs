//! Pruebas de conformidad de la especificación (Etapa 1).
//!
//! Todavía no hay parser (eso es la Etapa 2), así que estas pruebas no
//! afirman que los programas compilen ni se ejecuten. Verifican el
//! catálogo de `tests/conformidad/README.md`, la existencia de cada
//! caso y los invariantes comprobables sin parser: los ejemplos
//! positivos usan indentación de múltiplos de cuatro espacios y no
//! contienen tabuladores, y cada caso negativo declara su categoría
//! de error esperada.

use std::fs;
use std::path::{Path, PathBuf};

const EJEMPLOS_POSITIVOS: &[&str] = &[
    "hola_mundo.zor",
    "variables_tipos.zor",
    "control_flujo.zor",
    "tareas.zor",
    "colecciones.zor",
    "errores.zor",
    "prestamos.zor",
    "concurrencia.zor",
    "entrada_salida.zor",
];

const CATEGORIAS: &[&str] = &[
    "lexico",
    "indentacion",
    "sintaxis",
    "semantica",
    "tipos",
    "propiedad",
    "capacidades",
];

fn leer(ruta: &Path) -> String {
    fs::read_to_string(ruta).unwrap_or_else(|error| panic!("leer {}: {error}", ruta.display()))
}

#[test]
fn ejemplos_positivos_existen_y_respetan_la_indentacion() {
    for nombre in EJEMPLOS_POSITIVOS {
        let ruta = Path::new("ejemplos").join(nombre);
        let contenido = leer(&ruta);
        assert!(
            !contenido.contains('\t'),
            "{}: los tabuladores están prohibidos",
            ruta.display()
        );
        for (numero, linea) in contenido.lines().enumerate() {
            if linea.trim().is_empty() {
                continue;
            }
            let espacios = linea.len() - linea.trim_start_matches(' ').len();
            assert_eq!(
                espacios % 4,
                0,
                "{}:{}: la indentación debe ser múltiplo de cuatro espacios",
                ruta.display(),
                numero + 1
            );
        }
    }
}

#[test]
fn catalogo_menciona_todos_los_ejemplos_positivos() {
    let catalogo = leer(Path::new("tests/conformidad/README.md"));
    for nombre in EJEMPLOS_POSITIVOS {
        assert!(
            catalogo.contains(nombre),
            "el catálogo no menciona ejemplos/{nombre}"
        );
    }
}

fn casos_negativos() -> Vec<PathBuf> {
    let directorio = Path::new("tests/conformidad/negativos");
    let mut rutas: Vec<PathBuf> = fs::read_dir(directorio)
        .unwrap_or_else(|error| panic!("leer {}: {error}", directorio.display()))
        .map(|entrada| entrada.expect("entrada del directorio").path())
        .filter(|ruta| ruta.extension().is_some_and(|ext| ext == "zor"))
        .collect();
    rutas.sort();
    rutas
}

#[test]
fn casos_negativos_declaran_categoria_valida() {
    let casos = casos_negativos();
    assert!(
        casos.len() >= 10,
        "se esperaban al menos 10 casos negativos y hay {}",
        casos.len()
    );
    for ruta in &casos {
        let contenido = leer(ruta);
        let primera = contenido.lines().next().unwrap_or_default();
        let categoria = primera
            .strip_prefix("# error-esperado: ")
            .unwrap_or_else(|| panic!("{}: falta «# error-esperado:»", ruta.display()));
        assert!(
            CATEGORIAS.contains(&categoria),
            "{}: categoría desconocida «{categoria}»",
            ruta.display()
        );
    }
}

#[test]
fn catalogo_menciona_todos_los_casos_negativos() {
    let catalogo = leer(Path::new("tests/conformidad/README.md"));
    for ruta in casos_negativos() {
        let nombre = ruta
            .file_name()
            .expect("nombre de archivo")
            .to_string_lossy();
        assert!(
            catalogo.contains(nombre.as_ref()),
            "el catálogo no menciona negativos/{nombre}"
        );
    }
}

#[test]
fn especificacion_cubre_los_temas_de_la_etapa_1() {
    let especificacion = leer(Path::new("docs/ESPECIFICACION.md"));
    for tema in [
        "Gramática sintáctica",
        "Comentarios",
        "Cadenas y escapes",
        "mutabilidad",
        "ámbitos",
        "Tipos",
        "Propiedad",
        "préstamos",
        "duración",
        "precedencia",
        "asociatividad",
        "Errores",
        "Concurrencia sin data races",
        "Manifiesto de capacidades",
        "denegación por defecto",
        "Límites de confianza",
        "módulos aislados",
        "Conformidad",
    ] {
        assert!(
            especificacion.contains(tema),
            "la especificación no cubre «{tema}»"
        );
    }
}
