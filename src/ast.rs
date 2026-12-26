//! AST de Zor y diagnósticos del frontend (Etapa 2).
//!
//! Los nodos conservan la ubicación de origen (línea y columna) para que
//! los diagnósticos señalen el punto exacto del error, como pide
//! `docs/COMPILADOR.md`. Las categorías de error coinciden con el
//! catálogo de conformidad de `tests/conformidad/README.md`.

use std::fmt;

/// Posición en el archivo fuente. Línea y columna empiezan en 1; la
/// columna cuenta caracteres Unicode, no bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Posicion {
    /// Línea, desde 1.
    pub linea: usize,
    /// Columna en caracteres, desde 1.
    pub columna: usize,
}

impl Posicion {
    /// Crea una posición.
    #[must_use]
    pub const fn nueva(linea: usize, columna: usize) -> Self {
        Self { linea, columna }
    }
}

impl fmt::Display for Posicion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.linea, self.columna)
    }
}

/// Categoría de un error de compilación, según la especificación (§9.1)
/// y el catálogo de conformidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoriaError {
    /// Error léxico: cadena sin cerrar, escape inválido, carácter extraño.
    Lexico,
    /// Error de indentación: tabuladores o niveles que no son múltiplos
    /// de cuatro espacios.
    Indentacion,
    /// Error de sintaxis: la secuencia de tokens no sigue la gramática.
    Sintaxis,
    /// Error semántico: nombre no declarado, reasignar un inmutable,
    /// redeclarar en el mismo ámbito.
    Semantica,
    /// Error de tipos demostrable en compilación.
    Tipos,
    /// Error de propiedad, movimientos o préstamos.
    Propiedad,
    /// Error de capacidades o de manifiesto.
    Capacidades,
}

impl CategoriaError {
    /// Nombre de la categoría tal como aparece en `# error-esperado:`.
    #[must_use]
    pub const fn nombre(self) -> &'static str {
        match self {
            Self::Lexico => "lexico",
            Self::Indentacion => "indentacion",
            Self::Sintaxis => "sintaxis",
            Self::Semantica => "semantica",
            Self::Tipos => "tipos",
            Self::Propiedad => "propiedad",
            Self::Capacidades => "capacidades",
        }
    }
}

impl fmt::Display for CategoriaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.nombre())
    }
}

/// Un diagnóstico del frontend: categoría, mensaje y ubicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostico {
    /// Categoría del error.
    pub categoria: CategoriaError,
    /// Mensaje en español, pensado para quien escribe el programa.
    pub mensaje: String,
    /// Ubicación del error en el fuente.
    pub posicion: Posicion,
}

impl Diagnostico {
    /// Crea un diagnóstico.
    #[must_use]
    pub fn nuevo(
        categoria: CategoriaError,
        mensaje: impl Into<String>,
        posicion: Posicion,
    ) -> Self {
        Self {
            categoria,
            mensaje: mensaje.into(),
            posicion,
        }
    }
}

impl fmt::Display for Diagnostico {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: [{}] {}",
            self.posicion, self.categoria, self.mensaje
        )
    }
}

impl std::error::Error for Diagnostico {}

/// Tipo anotable en el código Zor (especificación §6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tipo {
    /// Entero con signo de 64 bits. Categoría copia.
    Entero,
    /// IEEE 754 de 64 bits. Categoría copia.
    Decimal,
    /// Cadena UTF-8. Categoría movimiento.
    Texto,
    /// `verdadero` o `falso`. Categoría copia.
    Booleano,
    /// Colección ordenada homogénea. Categoría movimiento.
    Lista,
    /// Colección de pares clave-valor. Categoría movimiento.
    Mapa,
    /// Ausencia de valor. Categoría copia.
    Nulo,
    /// Canal de concurrencia acotado (cierre de parciales Etapa 6).
    /// El manejador es categoría copia: copiarlo comparte el mismo
    /// canal sincronizado internamente, sin alias mutable a los
    /// valores que viajan por él (esos se mueven).
    Canal,
}

impl Tipo {
    /// Nombre del tipo tal como se escribe en Zor.
    #[must_use]
    pub const fn nombre(self) -> &'static str {
        match self {
            Self::Entero => "Entero",
            Self::Decimal => "Decimal",
            Self::Texto => "Texto",
            Self::Booleano => "Booleano",
            Self::Lista => "Lista",
            Self::Mapa => "Mapa",
            Self::Nulo => "Nulo",
            Self::Canal => "Canal",
        }
    }

    /// Tipo a partir de su nombre, si es un tipo conocido.
    #[must_use]
    pub fn desde_nombre(nombre: &str) -> Option<Self> {
        match nombre {
            "Entero" => Some(Self::Entero),
            "Decimal" => Some(Self::Decimal),
            "Texto" => Some(Self::Texto),
            "Booleano" => Some(Self::Booleano),
            "Lista" => Some(Self::Lista),
            "Mapa" => Some(Self::Mapa),
            "Nulo" => Some(Self::Nulo),
            "Canal" => Some(Self::Canal),
            _ => None,
        }
    }

    /// Si los valores de este tipo se copian al asignar/pasar/devolver
    /// (especificación §6.1). Los demás se mueven.
    #[must_use]
    pub const fn es_copia(self) -> bool {
        matches!(
            self,
            Self::Entero | Self::Decimal | Self::Booleano | Self::Nulo | Self::Canal
        )
    }
}

impl fmt::Display for Tipo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.nombre())
    }
}

/// Programa completo: definiciones de tareas e instrucciones del nivel
/// superior, en orden de aparición.
#[derive(Debug, Clone, PartialEq)]
pub struct Programa {
    /// Elementos del nivel superior.
    pub elementos: Vec<Elemento>,
}

/// Elemento del nivel superior de un programa.
#[derive(Debug, Clone, PartialEq)]
pub enum Elemento {
    /// Definición de una tarea.
    Tarea(Tarea),
    /// Instrucción del programa principal.
    Instruccion(Instruccion),
    /// `usar <paquete>`: importa las tareas de un paquete local
    /// declarado en el manifiesto y bloqueado en `zor.lock`. Solo
    /// es válido tras resolverlo contra el proyecto (CLI); el
    /// frontend sin proyecto lo rechaza.
    Usar {
        /// Nombre de la dependencia importada.
        paquete: String,
        /// Posición de la palabra `usar`.
        posicion: Posicion,
    },
}

/// Definición de tarea (especificación §4 y §8.4).
#[derive(Debug, Clone, PartialEq)]
pub struct Tarea {
    /// Nombre de la tarea.
    pub nombre: String,
    /// Parámetros en orden.
    pub parametros: Vec<Parametro>,
    /// Tipo de retorno declarado con `-> Tipo`, si lo hay.
    pub retorno: Option<Tipo>,
    /// Cuerpo indentado.
    pub cuerpo: Vec<Instruccion>,
    /// Posición de la palabra `tarea`.
    pub posicion: Posicion,
}

/// Parámetro de una tarea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parametro {
    /// Nombre del parámetro.
    pub nombre: String,
    /// Tipo anotado (obligatorio, especificación §6.2).
    pub tipo: Tipo,
    /// Cómo se recibe: por valor, préstamo de lectura o mutable.
    pub prestamo: ClasePrestamo,
    /// Posición del parámetro.
    pub posicion: Posicion,
}

/// Clase de préstamo declarado o creado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClasePrestamo {
    /// Sin préstamo: el valor se copia o se mueve.
    Ninguno,
    /// Préstamo de lectura compartido.
    Lectura,
    /// Préstamo mutable exclusivo.
    Mutable,
}

/// Instrucción de Zor, con su posición.
#[derive(Debug, Clone, PartialEq)]
pub struct Instruccion {
    /// Clase de instrucción.
    pub clase: ClaseInstruccion,
    /// Posición de la instrucción.
    pub posicion: Posicion,
}

/// Clases de instrucción según la gramática de la especificación §4.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaseInstruccion {
    /// `definir [mutable] nombre [: Tipo] = expresión`.
    Definicion {
        /// Nombre declarado.
        nombre: String,
        /// Si se declaró `mutable`.
        mutable: bool,
        /// Anotación de tipo, si la hay.
        anotacion: Option<Tipo>,
        /// Valor inicial.
        valor: Expresion,
    },
    /// `nombre = expresión` o `coleccion[indice] = expresión`.
    Asignacion {
        /// Destino de la asignación.
        destino: Destino,
        /// Nuevo valor.
        valor: Expresion,
    },
    /// `mostrar expresión`.
    Mostrar(Expresion),
    /// `devolver [expresión]`.
    Devolver(Option<Expresion>),
    /// `si` / `si no si` / `si no`.
    Condicional {
        /// Ramas con condición, en orden.
        ramas: Vec<(Expresion, Vec<Instruccion>)>,
        /// Bloque `si no`, si lo hay.
        si_no: Option<Vec<Instruccion>>,
    },
    /// `mientras condición` con su bloque.
    Mientras {
        /// Condición del bucle.
        condicion: Expresion,
        /// Cuerpo del bucle.
        cuerpo: Vec<Instruccion>,
    },
    /// `por cada nombre en expresión` con su bloque.
    PorCada {
        /// Variable de iteración (inmutable).
        variable: String,
        /// Colección a recorrer.
        coleccion: Expresion,
        /// Cuerpo del bucle.
        cuerpo: Vec<Instruccion>,
    },
    /// `salir` del bucle más interno.
    Salir,
    /// `continuar` con la siguiente iteración.
    Continuar,
    /// `intentar` / `si falla nombre`.
    Intentar {
        /// Bloque protegido.
        cuerpo: Vec<Instruccion>,
        /// Nombre del valor de error en el bloque `si falla`.
        nombre_error: String,
        /// Bloque que maneja el error.
        al_fallar: Vec<Instruccion>,
    },
    /// `en paralelo` con sus bloques `hilo`.
    EnParalelo {
        /// Cuerpo de cada `hilo`, en orden de declaración.
        hilos: Vec<Vec<Instruccion>>,
    },
    /// Llamada a una tarea como instrucción.
    Llamada {
        /// Nombre de la tarea llamada.
        nombre: String,
        /// Argumentos en orden.
        argumentos: Vec<Expresion>,
    },
}

/// Destino de una asignación.
#[derive(Debug, Clone, PartialEq)]
pub enum Destino {
    /// Un nombre declarado.
    Nombre(String),
    /// Un elemento de colección: `base[indice]`.
    Indice {
        /// Expresión de la colección.
        base: Box<Expresion>,
        /// Expresión del índice o clave.
        indice: Box<Expresion>,
    },
}

/// Expresión de Zor, con su posición.
#[derive(Debug, Clone, PartialEq)]
pub struct Expresion {
    /// Clase de expresión.
    pub clase: ClaseExpresion,
    /// Posición de la expresión.
    pub posicion: Posicion,
}

/// Clases de expresión según la gramática de la especificación §4.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaseExpresion {
    /// Literal entero.
    Entero(i64),
    /// Literal decimal.
    Decimal(f64),
    /// Literal de texto ya con los escapes resueltos.
    Texto(String),
    /// Literal booleano.
    Booleano(bool),
    /// Literal `nulo`.
    Nulo,
    /// Nombre de variable o parámetro.
    Nombre(String),
    /// Literal de lista.
    Lista(Vec<Expresion>),
    /// Literal de mapa: pares clave literal y valor.
    Mapa(Vec<(ClaveMapa, Expresion)>),
    /// Operación binaria.
    Binaria {
        /// Operador.
        operador: OperadorBinario,
        /// Operando izquierdo.
        izquierdo: Box<Expresion>,
        /// Operando derecho.
        derecho: Box<Expresion>,
    },
    /// Operación unaria (`-` o `no`).
    Unaria {
        /// Operador.
        operador: OperadorUnario,
        /// Operando.
        operando: Box<Expresion>,
    },
    /// Acceso por índice o clave: `base[indice]`.
    Indice {
        /// Colección.
        base: Box<Expresion>,
        /// Índice o clave.
        indice: Box<Expresion>,
    },
    /// Acceso a campo de solo lectura (`error.categoria`, §9.1).
    Campo {
        /// Valor base.
        base: Box<Expresion>,
        /// Nombre del campo.
        campo: String,
    },
    /// Llamada a tarea o función incorporada.
    Llamada {
        /// Nombre llamado.
        nombre: String,
        /// Argumentos en orden.
        argumentos: Vec<Expresion>,
    },
    /// `pedir expresión`: lee una línea de la consola (§13).
    Pedir(Box<Expresion>),
    /// `prestar [mutable] nombre`.
    Prestar {
        /// Nombre prestado.
        nombre: String,
        /// Si es préstamo mutable exclusivo.
        mutable: bool,
    },
    /// `clonar expresión`: copia profunda explícita (§8.1).
    Clonar(Box<Expresion>),
}

/// Clave literal de un mapa: solo `Texto` o `Entero` (§6.4).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ClaveMapa {
    /// Clave de texto.
    Texto(String),
    /// Clave entera.
    Entero(i64),
}

/// Operadores binarios (especificación §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperadorBinario {
    /// `o` lógico con cortocircuito.
    O,
    /// `y` lógico con cortocircuito.
    Y,
    /// `es`.
    Es,
    /// `no es`.
    NoEs,
    /// `mayor que`.
    MayorQue,
    /// `menor que`.
    MenorQue,
    /// `mayor o igual que`.
    MayorOIgualQue,
    /// `menor o igual que`.
    MenorOIgualQue,
    /// `+` numérico o concatenación de `Texto`.
    Suma,
    /// `-` numérico.
    Resta,
    /// `*` numérico.
    Producto,
    /// `/` numérico.
    Division,
    /// `%` resto.
    Resto,
}

impl OperadorBinario {
    /// Si es un operador de comparación (no asociativo, §5.1).
    #[must_use]
    pub const fn es_comparacion(self) -> bool {
        matches!(
            self,
            Self::Es
                | Self::NoEs
                | Self::MayorQue
                | Self::MenorQue
                | Self::MayorOIgualQue
                | Self::MenorOIgualQue
        )
    }
}

/// Operadores unarios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperadorUnario {
    /// `-` numérico.
    Negacion,
    /// `no` lógico.
    No,
}
