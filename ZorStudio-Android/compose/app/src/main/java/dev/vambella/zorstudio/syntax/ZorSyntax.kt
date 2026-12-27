package dev.vambella.zorstudio.syntax

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation

class ZorSyntaxTransformation : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val source = text.text
        val result = AnnotatedString.Builder(source)
        val structural = setOf("app", "importar", "definir", "fijo", "tarea", "devolver", "si", "no", "por", "cada", "en", "mientras", "intentar", "falla", "paralelo", "hilo", "estructura", "romper", "continuar")
        val commands = setOf("mostrar", "pedir", "agregar", "guardar", "leer", "borrar", "archivo", "crear", "carpeta", "obtener_web", "enviar_web", "esperar")
        val operators = setOf("es", "mayor", "menor", "que", "y", "o", "verdadero", "falso", "nulo")
        val regex = Regex("""#[^\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[A-Za-z_][A-Za-z0-9_]*|\b\d+(?:\.\d+)?\b""")
        regex.findAll(source).forEach { match ->
            val token = match.value
            val style = when {
                token.startsWith("#") -> SpanStyle(color = Color(0xFF757575), fontWeight = FontWeight.Normal)
                token.startsWith("\"") || token.startsWith("'") -> SpanStyle(color = Color(0xFFE0E0E0))
                token in structural -> SpanStyle(color = Color.White, fontWeight = FontWeight.Bold)
                token in commands -> SpanStyle(color = Color(0xFFBDBDBD), fontWeight = FontWeight.SemiBold)
                token in operators || token.firstOrNull()?.isDigit() == true -> SpanStyle(color = Color(0xFF9E9E9E))
                else -> null
            }
            if (style != null) result.addStyle(style, match.range.first, match.range.last + 1)
        }
        return TransformedText(result.toAnnotatedString(), OffsetMapping.Identity)
    }
}
