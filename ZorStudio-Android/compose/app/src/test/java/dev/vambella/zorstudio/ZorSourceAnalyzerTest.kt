package dev.vambella.zorstudio

import org.junit.Assert.assertEquals
import org.junit.Test

class ZorSourceAnalyzerTest {
    @Test
    fun acceptsUnindentedAndFourSpaceIndentation() {
        val source = "definir valor = 1\nsi valor es 1\n    mostrar valor"
        assertEquals(emptyList<String>(), ZorSourceAnalyzer.checkIndentation(source))
    }

    @Test
    fun reportsTabsInLeadingWhitespace() {
        val issues = ZorSourceAnalyzer.checkIndentation("definir valor = 1\n\tmostrar valor")
        assertEquals(1, issues.size)
        assertEquals("Línea 2: usa espacios, no tabuladores.", issues.single())
    }

    @Test
    fun reportsIndentationThatIsNotMultipleOfFour() {
        val issues = ZorSourceAnalyzer.checkIndentation("definir valor = 1\n  mostrar valor")
        assertEquals(1, issues.size)
        assertEquals(
            "Línea 2: la indentación debe avanzar en bloques de 4 espacios.",
            issues.single()
        )
    }

    @Test
    fun reportsEachInvalidLineWithItsLineNumber() {
        val source = "inicio\n  uno\n\t dos\n    correcto"
        val issues = ZorSourceAnalyzer.checkIndentation(source)
        assertEquals(2, issues.size)
        assertEquals("Línea 2: la indentación debe avanzar en bloques de 4 espacios.", issues[0])
        assertEquals("Línea 3: usa espacios, no tabuladores.", issues[1])
    }
}
