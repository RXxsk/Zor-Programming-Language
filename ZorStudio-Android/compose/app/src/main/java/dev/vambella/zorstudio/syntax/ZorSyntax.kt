package dev.vambella.zorstudio.syntax

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation

class ZorSyntaxTransformation(
    private val language: String = "zor",
    private val commentColor: Color = Color(0xFF6A9955),
    private val stringColor: Color = Color(0xFFCE9178),
    private val keywordColor: Color = Color(0xFFC586C0),
    private val commandColor: Color = Color(0xFF569CD6),
    private val numberColor: Color = Color(0xFFB5CEA8)
) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val source = text.text
        val result = AnnotatedString.Builder(source)
        val structural = setOf(
            "app", "importar", "definir", "fijo", "tarea", "devolver", "si", "no", "por", "cada",
            "en", "mientras", "intentar", "falla", "paralelo", "hilo", "estructura", "romper", "continuar"
        )
        val commands = setOf(
            "mostrar", "pedir", "agregar", "guardar", "leer", "borrar", "archivo", "crear", "carpeta",
            "obtener_web", "enviar_web", "esperar"
        )
        val commonKeywords = setOf(
            "const", "let", "var", "function", "return", "if", "else", "for", "while", "class", "new",
            "import", "from", "export", "default", "async", "await", "true", "false", "null", "def",
            "self", "try", "except", "finally", "with", "as", "pass", "break", "continue"
        )
        val operators = setOf("es", "mayor", "menor", "que", "y", "o", "verdadero", "falso", "nulo")
        val regex = Regex("""(?s)/\*.*?\*/|<!--.*?-->|//[^\n]*|#[^\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`[^`]*`|</?[A-Za-z][^>]*>|\b[A-Za-z_][A-Za-z0-9_]*\b|\b\d+(?:\.\d+)?\b""")
        regex.findAll(source).forEach { match ->
            val token = match.value
            val comment = token.startsWith("/*") || token.startsWith("//") || token.startsWith("<!--") ||
                (token.startsWith("#") && (language == "zor" || language == "py"))
            val style = when {
                comment -> SpanStyle(color = commentColor, fontWeight = FontWeight.Normal)
                token.startsWith("\\\"") || token.startsWith("'") || token.startsWith("`") -> SpanStyle(color = stringColor)
                token.startsWith("<") && (language == "html" || language == "xml" || language == "svg") ->
                    SpanStyle(color = commandColor, fontWeight = FontWeight.SemiBold)
                token in structural || token in commonKeywords -> SpanStyle(color = keywordColor, fontWeight = FontWeight.Bold)
                token in commands -> SpanStyle(color = commandColor, fontWeight = FontWeight.SemiBold)
                token in operators || token.firstOrNull()?.isDigit() == true -> SpanStyle(color = numberColor)
                else -> null
            }
            if (style != null) result.addStyle(style, match.range.first, match.range.last + 1)
        }
        return TransformedText(result.toAnnotatedString(), OffsetMapping.Identity)
    }
}
