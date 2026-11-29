package dev.vambella.zorstudio.compiler

/**
 * Analizador Android del subconjunto definido en docs/FRONTEND_V0_1.md.
 * No ejecuta código, no genera binarios y no implementa préstamos explícitos.
 */
object ZorCompilerV01 {
    enum class Category { LEXICAL, INDENTATION, SYNTAX, SEMANTIC, OWNERSHIP }

    data class Diagnostic(
        val category: Category,
        val message: String,
        val line: Int,
        val column: Int
    ) {
        override fun toString(): String =
            category.name.lowercase() + ": " + message +
                " (línea " + line + ", columna " + column + ")"
    }

    data class AnalysisResult(
        val diagnostics: List<Diagnostic>,
        val symbolCount: Int,
        val successful: Boolean
    )

    private enum class TokenType { DEFINE, SHOW, IDENTIFIER, INTEGER, DECIMAL, STRING, EQUAL, NEWLINE }

    private data class Token(
        val type: TokenType,
        val text: String,
        val value: String,
        val line: Int,
        val column: Int
    )

    private sealed interface Expr {
        val line: Int
        val column: Int
        data class Atom(val type: TokenType, val value: String, override val line: Int, override val column: Int) : Expr
    }

    private sealed interface Statement {
        data class Define(val name: String, val nameLine: Int, val nameColumn: Int, val value: Expr) : Statement
        data class Show(val value: Expr) : Statement
    }

    private enum class ValueType { INTEGER, DECIMAL, TEXT }
    private data class Symbol(val type: ValueType)

    fun analyze(source: String): AnalysisResult {
        val diagnostics = mutableListOf<Diagnostic>()
        diagnostics += checkIndentation(source)

        val tokens = when (val result = lex(source)) {
            is LexResult.Failure -> {
                diagnostics += result.diagnostics
                return AnalysisResult(diagnostics, 0, false)
            }
            is LexResult.Success -> result.tokens
        }

        val statements = when (val result = parse(tokens)) {
            is ParseResult.Failure -> {
                diagnostics += result.diagnostics
                return AnalysisResult(diagnostics, 0, false)
            }
            is ParseResult.Success -> result.statements
        }

        val symbols = linkedMapOf<String, Symbol>()
        val semanticErrors = mutableListOf<Diagnostic>()

        fun infer(expr: Expr): ValueType? {
            if (expr !is Expr.Atom) return null
            return when (expr.type) {
                TokenType.INTEGER -> ValueType.INTEGER
                TokenType.DECIMAL -> ValueType.DECIMAL
                TokenType.STRING -> ValueType.TEXT
                TokenType.IDENTIFIER -> {
                    val symbol = symbols[expr.value]
                    if (symbol == null) {
                        semanticErrors += Diagnostic(
                            Category.SEMANTIC,
                            "El identificador '" + expr.value + "' no está declarado antes de su uso.",
                            expr.line,
                            expr.column
                        )
                        null
                    } else symbol.type
                }
                else -> null
            }
        }

        for (statement in statements) {
            when (statement) {
                is Statement.Define -> {
                    val inferred = infer(statement.value)
                    if (symbols.containsKey(statement.name)) {
                        semanticErrors += Diagnostic(
                            Category.SEMANTIC,
                            "El nombre '" + statement.name + "' ya fue declarado en este ámbito.",
                            statement.nameLine,
                            statement.nameColumn
                        )
                    } else if (inferred != null) {
                        symbols[statement.name] = Symbol(inferred)
                    }
                }
                is Statement.Show -> infer(statement.value)
            }
        }

        if (semanticErrors.isNotEmpty()) {
            diagnostics += semanticErrors
            return AnalysisResult(diagnostics, symbols.size, false)
        }

        val movedAt = mutableMapOf<String, Pair<Int, Int>>()
        val ownershipErrors = mutableListOf<Diagnostic>()
        for (statement in statements) {
            when (statement) {
                is Statement.Define -> {
                    val value = statement.value
                    if (value is Expr.Atom && value.type == TokenType.IDENTIFIER &&
                        symbols[value.value]?.type == ValueType.TEXT
                    ) {
                        val previousMove = movedAt[value.value]
                        if (previousMove != null) {
                            ownershipErrors += useAfterMove(value, previousMove)
                        } else {
                            movedAt[value.value] = value.line to value.column
                        }
                    }
                }
                is Statement.Show -> {
                    val value = statement.value
                    if (value is Expr.Atom && value.type == TokenType.IDENTIFIER) {
                        val previousMove = movedAt[value.value]
                        if (previousMove != null) ownershipErrors += useAfterMove(value, previousMove)
                    }
                }
            }
        }

        diagnostics += ownershipErrors
        return AnalysisResult(diagnostics, symbols.size, diagnostics.isEmpty())
    }

    private fun useAfterMove(expr: Expr.Atom, movedAt: Pair<Int, Int>) = Diagnostic(
        Category.OWNERSHIP,
        "No se puede usar '" + expr.value + "': su valor de texto ya fue movido en la línea " +
            movedAt.first + ", columna " + movedAt.second + ".",
        expr.line,
        expr.column
    )

    private fun checkIndentation(source: String): List<Diagnostic> {
        val diagnostics = mutableListOf<Diagnostic>()
        source.split('\n').forEachIndexed { index, raw ->
            val line = raw.removeSuffix("\r")
            var width = 0
            var hasTab = false
            for (char in line) {
                when (char) {
                    ' ' -> width++
                    '\t' -> hasTab = true
                    else -> break
                }
            }
            if (hasTab) {
                diagnostics += Diagnostic(
                    Category.INDENTATION,
                    "No se permiten tabuladores; utiliza cuatro espacios por nivel.",
                    index + 1,
                    1
                )
            } else if (width % 4 != 0) {
                diagnostics += Diagnostic(
                    Category.INDENTATION,
                    "La indentación tiene " + width + " espacios; debe ser múltiplo de cuatro.",
                    index + 1,
                    1
                )
            }
        }
        return diagnostics
    }

    private sealed interface LexResult {
        data class Success(val tokens: List<Token>) : LexResult
        data class Failure(val diagnostics: List<Diagnostic>) : LexResult
    }

    private fun lex(source: String): LexResult {
        val tokens = mutableListOf<Token>()
        val errors = mutableListOf<Diagnostic>()
        var index = 0
        var line = 1
        var column = 1

        fun advanceChar(): Char {
            val char = source[index++]
            column++
            return char
        }

        while (index < source.length) {
            val char = source[index]
            when {
                char == '\r' || char == '\n' -> {
                    val startLine = line
                    val startColumn = column
                    if (char == '\r' && index + 1 < source.length && source[index + 1] == '\n') index += 2
                    else index++
                    tokens += Token(TokenType.NEWLINE, "\n", "\n", startLine, startColumn)
                    line++
                    column = 1
                }
                char == ' ' || char == '\t' -> advanceChar()
                char == '=' -> {
                    tokens += Token(TokenType.EQUAL, "=", "=", line, column)
                    advanceChar()
                }
                char == '"' -> {
                    val startLine = line
                    val startColumn = column
                    val startIndex = index
                    advanceChar()
                    val value = StringBuilder()
                    var closed = false
                    while (index < source.length) {
                        val current = source[index]
                        if (current == '"' ) {
                            advanceChar()
                            closed = true
                            break
                        }
                        if (current == '\n' || current == '\r') break
                        if (current == '\\') {
                            advanceChar()
                            if (index >= source.length) break
                            val escaped = advanceChar()
                            when (escaped) {
                                'n' -> value.append('\n')
                                'r' -> value.append('\r')
                                't' -> value.append('\t')
                                '"' -> value.append('"')
                                '\\' -> value.append('\\')
                                else -> errors += Diagnostic(
                                    Category.LEXICAL,
                                    "Secuencia de escape desconocida: \\" + escaped + ".",
                                    line,
                                    column - 2
                                )
                            }
                        } else {
                            value.append(advanceChar())
                        }
                    }
                    if (!closed) {
                        errors += Diagnostic(
                            Category.LEXICAL,
                            "Cadena sin cerrar; las cadenas deben ocupar una sola línea.",
                            startLine,
                            startColumn
                        )
                    } else {
                        tokens += Token(TokenType.STRING, source.substring(startIndex, index), value.toString(), startLine, startColumn)
                    }
                }
                char.isDigit() -> {
                    val start = index
                    val startColumn = column
                    while (index < source.length && source[index].isDigit()) advanceChar()
                    var type = TokenType.INTEGER
                    if (index + 1 < source.length && source[index] == '.' && source[index + 1].isDigit()) {
                        type = TokenType.DECIMAL
                        advanceChar()
                        while (index < source.length && source[index].isDigit()) advanceChar()
                    }
                    val text = source.substring(start, index)
                    tokens += Token(type, text, text, line, startColumn)
                }
                char == '_' || char.isLetter() -> {
                    val start = index
                    val startColumn = column
                    advanceChar()
                    while (index < source.length && (source[index] == '_' || source[index].isLetterOrDigit())) advanceChar()
                    val text = source.substring(start, index)
                    val type = when (text) {
                        "definir" -> TokenType.DEFINE
                        "mostrar" -> TokenType.SHOW
                        else -> TokenType.IDENTIFIER
                    }
                    tokens += Token(type, text, text, line, startColumn)
                }
                else -> {
                    errors += Diagnostic(
                        Category.LEXICAL,
                        "Carácter no reconocido: '" + char + "'.",
                        line,
                        column
                    )
                    advanceChar()
                }
            }
        }

        return if (errors.isEmpty()) LexResult.Success(tokens) else LexResult.Failure(errors)
    }

    private sealed interface ParseResult {
        data class Success(val statements: List<Statement>) : ParseResult
        data class Failure(val diagnostics: List<Diagnostic>) : ParseResult
    }

    private fun parse(tokens: List<Token>): ParseResult {
        val statements = mutableListOf<Statement>()
        val errors = mutableListOf<Diagnostic>()
        var cursor = 0

        fun current(): Token? = tokens.getOrNull(cursor)
        fun skipNewlines() {
            while (current()?.type == TokenType.NEWLINE) cursor++
        }
        fun synchronize() {
            while (current() != null && current()?.type != TokenType.NEWLINE) cursor++
            if (current()?.type == TokenType.NEWLINE) cursor++
        }
        fun syntax(message: String, token: Token?) {
            errors += Diagnostic(Category.SYNTAX, message, token?.line ?: (tokens.lastOrNull()?.line ?: 1), token?.column ?: 1)
        }
        fun parseAtom(): Expr? {
            val token = current()
            if (token == null) {
                syntax("Se esperaba un valor.", null)
                return null
            }
            if (token.type !in setOf(TokenType.INTEGER, TokenType.DECIMAL, TokenType.STRING, TokenType.IDENTIFIER)) {
                syntax("Se esperaba un literal o identificador.", token)
                return null
            }
            cursor++
            return Expr.Atom(token.type, token.value, token.line, token.column)
        }

        while (cursor < tokens.size) {
            skipNewlines()
            if (cursor >= tokens.size) break
            val token = current()
            val statement = when (token?.type) {
                TokenType.DEFINE -> {
                    cursor++
                    val name = current()
                    if (name?.type != TokenType.IDENTIFIER) {
                        syntax("Después de 'definir' se esperaba un identificador.", name)
                        null
                    } else {
                        cursor++
                        if (current()?.type != TokenType.EQUAL) {
                            syntax("Después del nombre se esperaba '='.", current())
                            null
                        } else {
                            cursor++
                            val value = parseAtom()
                            if (value == null) null else Statement.Define(name.value, name.line, name.column, value)
                        }
                    }
                }
                TokenType.SHOW -> {
                    cursor++
                    parseAtom()?.let { Statement.Show(it) }
                }
                else -> {
                    syntax("Instrucción no incluida en el subconjunto actual; se esperaba 'definir' o 'mostrar'.", token)
                    null
                }
            }

            if (statement != null) {
                if (current() != null && current()?.type != TokenType.NEWLINE) {
                    syntax("Hay tokens adicionales después de la instrucción.", current())
                    synchronize()
                } else {
                    statements += statement
                    if (current()?.type == TokenType.NEWLINE) cursor++
                }
            } else {
                synchronize()
            }
        }

        return if (errors.isEmpty()) ParseResult.Success(statements) else ParseResult.Failure(errors)
    }
}
