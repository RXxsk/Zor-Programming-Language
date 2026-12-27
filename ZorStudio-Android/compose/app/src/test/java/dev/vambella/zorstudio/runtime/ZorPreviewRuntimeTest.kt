package dev.vambella.zorstudio.runtime

import org.junit.Assert.assertEquals
import org.junit.Test

class ZorPreviewRuntimeTest {
    @Test
    fun evaluatesVariableAndPrintsInterpolatedText() {
        val result = ZorPreviewRuntime().execute(
            "definir nombre = \"Zor\"\nmostrar \"Hola {nombre}\""
        )
        assertEquals(listOf("Hola Zor"), result.output)
        assertEquals(emptyList<String>(), result.errors)
    }

    @Test
    fun reportsUnsupportedControlFlowInsteadOfPretendingToExecuteIt() {
        val result = ZorPreviewRuntime().execute("si verdadero\n    mostrar \"ok\"")
        assertEquals(1, result.errors.size)
        assertEquals(emptyList<String>(), result.output)
    }

    @Test
    fun skipsCommentsAndBlankLines() {
        val result = ZorPreviewRuntime().execute("# comentario\n\ndefinir valor = 7\nmostrar valor")
        assertEquals(listOf("7"), result.output)
        assertEquals(emptyList<String>(), result.errors)
    }
}
