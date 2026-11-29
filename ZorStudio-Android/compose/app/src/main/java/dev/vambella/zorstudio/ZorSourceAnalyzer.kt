package dev.vambella.zorstudio

/**
 * Reglas léxicas preliminares del editor. No sustituye al parser del lenguaje Zor.
 */
internal object ZorSourceAnalyzer {
    fun checkIndentation(source: String): List<String> {
        val issues = mutableListOf<String>()
        source.lines().forEachIndexed { index, line ->
            val leading = line.takeWhile { it == ' ' || it == '\t' }
            when {
                '\t' in leading -> issues += "Línea ${index + 1}: usa espacios, no tabuladores."
                leading.length % 4 != 0 -> issues += "Línea ${index + 1}: la indentación debe avanzar en bloques de 4 espacios."
            }
        }
        return issues
    }
}
