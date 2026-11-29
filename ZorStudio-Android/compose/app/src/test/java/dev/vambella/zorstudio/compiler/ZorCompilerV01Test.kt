package dev.vambella.zorstudio.compiler

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ZorCompilerV01Test {
    @Test
    fun acceptsCanonicalProgramAndInfersSymbols() {
        val result = ZorCompilerV01.analyze(
            "definir saludo = \"Hola, mundo desde Zor\"\nmostrar saludo"
        )
        assertTrue(result.diagnostics.toString(), result.successful)
        assertEquals(1, result.symbolCount)
    }

    @Test
    fun infersIntegerDecimalAndTextAndAllowsScalarCopies() {
        val result = ZorCompilerV01.analyze(
            "definir edad = 28\n" +
                "definir precio = 3.5\n" +
                "definir nombre = \"Ada\"\n" +
                "definir edad_copia = edad\n" +
                "mostrar edad"
        )
        assertTrue(result.diagnostics.toString(), result.successful)
        assertEquals(4, result.symbolCount)
    }

    @Test
    fun reportsUnknownIdentifierAndUseBeforeDeclaration() {
        val unknown = ZorCompilerV01.analyze("mostrar fantasma")
        assertEquals(ZorCompilerV01.Category.SEMANTIC, unknown.diagnostics.single().category)

        val before = ZorCompilerV01.analyze("mostrar futuro\ndefinir futuro = 1")
        assertEquals(ZorCompilerV01.Category.SEMANTIC, before.diagnostics.single().category)
    }

    @Test
    fun rejectsDuplicateDeclarations() {
        val result = ZorCompilerV01.analyze("definir dato = 1\ndefinir dato = 2")
        assertFalse(result.successful)
        assertTrue(result.diagnostics.single().message.contains("ya fue declarado"))
    }

    @Test
    fun detectsTextUseAfterMoveAndSecondMove() {
        val result = ZorCompilerV01.analyze(
            "definir original = \"hola\"\n" +
                "definir destino = original\n" +
                "mostrar original\n" +
                "definir segundo = original"
        )
        assertEquals(2, result.diagnostics.size)
        assertTrue(result.diagnostics.all { it.category == ZorCompilerV01.Category.OWNERSHIP })
        assertTrue(result.diagnostics.first().message.contains("línea 2"))
    }

    @Test
    fun allowsReadingTextBeforeMoveAndAfterMoveThroughNewOwner() {
        val result = ZorCompilerV01.analyze(
            "definir original = \"hola\"\n" +
                "mostrar original\n" +
                "definir destino = original\n" +
                "mostrar destino"
        )
        assertTrue(result.diagnostics.toString(), result.successful)
    }

    @Test
    fun acceptsCrLfAndFinalLineWithoutNewline() {
        val result = ZorCompilerV01.analyze("mostrar 1\r\nmostrar 2")
        assertTrue(result.diagnostics.toString(), result.successful)
    }

    @Test
    fun rejectsUnknownEscapeAndReportsLexicalCategory() {
        val result = ZorCompilerV01.analyze("mostrar \"texto\\q\"")
        assertEquals(ZorCompilerV01.Category.LEXICAL, result.diagnostics.single().category)
    }

    @Test
    fun decodesSupportedEscapes() {
        val result = ZorCompilerV01.analyze("mostrar \"a\\\"b\\\\c\\n\"")
        assertTrue(result.diagnostics.toString(), result.successful)
    }

    @Test
    fun reportsUnicodeColumnsByCharacter() {
        val result = ZorCompilerV01.analyze("mostrar ñ")
        assertEquals(1, result.diagnostics.size)
        assertEquals(9, result.diagnostics.single().column)
    }

    @Test
    fun rejectsUnsupportedSyntaxAndTrailingTokens() {
        val unsupported = ZorCompilerV01.analyze("si verdadero\n    mostrar 1")
        assertEquals(ZorCompilerV01.Category.SYNTAX, unsupported.diagnostics.first().category)

        val trailing = ZorCompilerV01.analyze("mostrar 1 2")
        assertEquals(ZorCompilerV01.Category.SYNTAX, trailing.diagnostics.single().category)
    }

    @Test
    fun reportsIndentationWithoutAcceptingUnsupportedBlocks() {
        val result = ZorCompilerV01.analyze("mostrar 1\n  mostrar 2")
        assertTrue(result.diagnostics.any { it.category == ZorCompilerV01.Category.INDENTATION })
        assertFalse(result.diagnostics.any { it.category == ZorCompilerV01.Category.SYNTAX })
    }

    @Test
    fun recoversAndReportsMultipleSyntaxErrors() {
        val result = ZorCompilerV01.analyze("mostrar\nxyz\n")
        assertEquals(2, result.diagnostics.count { it.category == ZorCompilerV01.Category.SYNTAX })
    }

    @Test
    fun acceptsEmptyProgram() {
        val result = ZorCompilerV01.analyze("")
        assertTrue(result.successful)
        assertEquals(0, result.symbolCount)
    }
}
