package dev.vambella.zorstudio.runtime

/**
 * Deliberately limited preview interpreter. This is NOT zorc and must never be used
 * as a security boundary or presented as native compilation.
 */
class ZorPreviewRuntime {
    data class Result(val output: List<String>, val errors: List<String>)

    fun execute(source: String): Result {
        val variables = linkedMapOf<String, String>()
        val output = mutableListOf<String>()
        val errors = mutableListOf<String>()
        var skippedBlockIndent: Int? = null
        source.lines().forEachIndexed { index, raw ->
            val indent = raw.takeWhile { it == ' ' }.length
            val line = raw.trim()
            if (line.isEmpty() || line.startsWith("#")) return@forEachIndexed
            val skipIndent = skippedBlockIndent
            if (skipIndent != null && indent > skipIndent) return@forEachIndexed
            if (skipIndent != null) skippedBlockIndent = null
            when {
                line.startsWith("definir ") -> {
                    val assignment = line.removePrefix("definir ").split("=", limit = 2)
                    if (assignment.size != 2 || !assignment[0].trim().matches(Regex("[A-Za-z_][A-Za-z0-9_]*"))) {
                        errors += "Línea ${index + 1}: definición no compatible con el simulador."
                    } else {
                        variables[assignment[0].trim()] = unquote(assignment[1].trim())
                    }
                }
                line.startsWith("fijo ") -> {
                    val assignment = line.removePrefix("fijo ").split("=", limit = 2)
                    if (assignment.size == 2) variables[assignment[0].trim()] = unquote(assignment[1].trim())
                    else errors += "Línea ${index + 1}: declaración fijo no compatible."
                }
                line.startsWith("mostrar ") ->
                    output += evaluate(line.removePrefix("mostrar ").trim(), variables)
                line.startsWith("devolver") ->
                    output += evaluate(line.removePrefix("devolver").trim(), variables)
                line.startsWith("tarea ") || line.startsWith("si ") || line == "si no" ||
                    line.startsWith("por cada ") || line.startsWith("mientras ") ||
                    line.startsWith("en paralelo") || line.startsWith("hilo ") ||
                    line.startsWith("intentar") || line.startsWith("si falla") -> {
                    errors += "Línea ${index + 1}: estructura reconocida, pero aún no ejecutada por el simulador."
                    skippedBlockIndent = indent
                }
                else -> errors += "Línea ${index + 1}: instrucción fuera del subconjunto experimental."
            }
        }
        return Result(output, errors)
    }

    private fun unquote(value: String): String =
        if (value.length >= 2 && ((value.first() == '"' && value.last() == '"') ||
            (value.first() == '\'' && value.last() == '\''))) value.substring(1, value.length - 1) else value

    private fun evaluate(value: String, variables: Map<String, String>): String {
        val expression = unquote(value)
        if (expression.matches(Regex("[A-Za-z_][A-Za-z0-9_]*"))) {
            return variables[expression] ?: expression
        }
        return interpolate(expression, variables)
    }

    private fun interpolate(value: String, variables: Map<String, String>): String =
        Regex("""\{([A-Za-z_][A-Za-z0-9_]*)}""").replace(value) { match ->
            variables[match.groupValues[1]] ?: match.value
        }
}
