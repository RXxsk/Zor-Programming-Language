//! Exportaciones JNI para Zor Studio Android.
//!
//! Todas las funciones convierten errores y pánicos en texto controlado;
//! nunca dejan que un pánico cruce la frontera JNI.

use std::panic::{catch_unwind, AssertUnwindSafe};

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;

use crate::{analizar, compilar_a_rust, ejecutar};

fn leer_fuente(env: &mut JNIEnv<'_>, entrada: &JString<'_>) -> Result<String, String> {
    env.get_string(entrada)
        .map(Into::into)
        .map_err(|error| format!("No se pudo leer el código fuente: {error}"))
}

fn devolver_texto(env: &mut JNIEnv<'_>, texto: String) -> jstring {
    env.new_string(texto)
        .map(|valor| valor.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_dev_vambella_zorstudio_runtime_NativeZorEngine_nativeVersion(
    mut env: JNIEnv<'_>,
    _clase: JClass<'_>,
) -> jstring {
    let texto = catch_unwind(AssertUnwindSafe(|| zorc::version()))
        .unwrap_or_else(|_| "ERROR: no se pudo consultar la versión del motor".to_string());
    devolver_texto(&mut env, texto)
}

#[no_mangle]
pub extern "system" fn Java_dev_vambella_zorstudio_runtime_NativeZorEngine_nativeAnalyze(
    mut env: JNIEnv<'_>,
    _clase: JClass<'_>,
    entrada: JString<'_>,
) -> jstring {
    let texto = catch_unwind(AssertUnwindSafe(|| {
        let fuente = match leer_fuente(&mut env, &entrada) {
            Ok(fuente) => fuente,
            Err(error) => return format!("ERROR:{error}"),
        };
        let resultado = analizar(&fuente);
        resultado.diagnosticos.join("\n")
    }))
    .unwrap_or_else(|_| "ERROR: el motor de análisis terminó inesperadamente".to_string());
    devolver_texto(&mut env, texto)
}

#[no_mangle]
pub extern "system" fn Java_dev_vambella_zorstudio_runtime_NativeZorEngine_nativeCompile(
    mut env: JNIEnv<'_>,
    _clase: JClass<'_>,
    entrada: JString<'_>,
) -> jstring {
    let texto = catch_unwind(AssertUnwindSafe(|| {
        let fuente = match leer_fuente(&mut env, &entrada) {
            Ok(fuente) => fuente,
            Err(error) => return format!("ERROR:{error}"),
        };
        match compilar_a_rust(&fuente) {
            Ok(resultado) => resultado.codigo_rust,
            Err(errores) => format!("ERROR:{}", errores.join("\n")),
        }
    }))
    .unwrap_or_else(|_| "ERROR: el backend de Zor terminó inesperadamente".to_string());
    devolver_texto(&mut env, texto)
}

#[no_mangle]
pub extern "system" fn Java_dev_vambella_zorstudio_runtime_NativeZorEngine_nativeExecute(
    mut env: JNIEnv<'_>,
    _clase: JClass<'_>,
    entrada: JString<'_>,
) -> jstring {
    let texto = catch_unwind(AssertUnwindSafe(|| {
        let fuente = match leer_fuente(&mut env, &entrada) {
            Ok(fuente) => fuente,
            Err(error) => return format!("\0ERROR:{error}"),
        };
        let resultado = ejecutar(&fuente);
        format!(
            "{}\0{}",
            resultado.salida,
            resultado.error.unwrap_or_default()
        )
    }))
    .unwrap_or_else(|_| "\0ERROR: el runtime de Zor terminó inesperadamente".to_string());
    devolver_texto(&mut env, texto)
}
