package dev.vambella.zorstudio

import dev.vambella.zorstudio.compiler.ZorCompilerV01

/**
 * Puente de compatibilidad para el editor. La comprobación completa delega
 * en el analizador del subconjunto documentado Zor v0.1.
 */
internal object ZorSourceAnalyzer {
    fun analyze(source: String): ZorCompilerV01.AnalysisResult =
        ZorCompilerV01.analyze(source)

    // Se conserva para los consumidores y pruebas anteriores del editor.
    fun checkIndentation(source: String): List<String> {
        val issues = mutableListOf<String>()
        source.lines().forEachIndexed { index, line ->
            val leading = line.takeWhile { it == ' ' || it == '\t' }
            when {
                '\t' in leading -> issues += "Línea " + (index + 1) + ": usa espacios, no tabuladores."
                leading.length % 4 != 0 -> issues += "Línea " + (index + 1) + ": la indentación debe avanzar en bloques de 4 espacios."
            }
        }
        return issues
    }
}
