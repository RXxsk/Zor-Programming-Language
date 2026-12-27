package dev.vambella.zorstudio.runtime

/**
 * Puente Kotlin hacia el motor Rust oficial empaquetado en la aplicación.
 * No contiene lógica del lenguaje: toda validación y ejecución ocurre en zorc.
 */
internal object NativeZorEngine {
    private val loaded: Boolean = try {
        System.loadLibrary("zor_android_engine")
        true
    } catch (_: UnsatisfiedLinkError) {
        false
    } catch (_: SecurityException) {
        false
    }

    data class ExecutionResult(val output: String, val error: String?)

    fun isAvailable(): Boolean = loaded

    fun version(): String =
        if (loaded) nativeVersion() else "Motor nativo de Zor no disponible en este dispositivo."

    fun analyze(source: String): String =
        if (loaded) nativeAnalyze(source)
        else "ERROR: no se pudo cargar el motor nativo de Zor."

    fun compileToRust(source: String): Result<String> {
        if (!loaded) return Result.failure(IllegalStateException("El motor nativo de Zor no está disponible."))
        val generated = nativeCompile(source)
        return if (generated.startsWith("ERROR:")) {
            Result.failure(IllegalArgumentException(generated.removePrefix("ERROR:")))
        } else {
            Result.success(generated)
        }
    }

    fun execute(source: String): ExecutionResult {
        if (!loaded) {
            return ExecutionResult("", "El motor nativo de Zor no está disponible.")
        }
        val response = nativeExecute(source)
        val separator = response.indexOf('\n')
        if (separator < 0) return ExecutionResult("", response.ifBlank { null })
        val outputLength = response.substring(0, separator).toIntOrNull()
            ?: return ExecutionResult("", "Respuesta inválida del motor nativo.")
        val outputStart = separator + 1
        val outputEnd = outputStart + outputLength
        if (outputLength < 0 || outputLength > response.length - outputStart) {
            return ExecutionResult("", "Respuesta incompleta del motor nativo.")
        }
        val output = response.substring(outputStart, outputEnd)
        val error = response.substring(outputEnd).ifBlank { null }
        return ExecutionResult(output, error)
    }

    @JvmStatic external fun nativeVersion(): String
    @JvmStatic external fun nativeAnalyze(source: String): String
    @JvmStatic external fun nativeCompile(source: String): String
    @JvmStatic external fun nativeExecute(source: String): String
}
