package dev.vambella.zorstudio.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Diseño AMOLED monocromático blanco y negro (2026-12-26):
 * fondo negro puro #000000 para pantallas AMOLED, superficies y
 * bordes en grises neutros (R=G=B), texto blanco y ningún acento
 * de color. El modo claro es el inverso exacto: blanco puro,
 * grises neutros y texto negro.
 */
object ZorPalette {
    // Oscuro AMOLED
    val AmoledBlack = Color(0xFF000000)
    val DarkSurface = Color(0xFF0A0A0A)
    val DarkSurfaceVariant = Color(0xFF161616)
    val DarkOutline = Color(0xFF2E2E2E)
    val DarkText = Color(0xFFFFFFFF)
    val DarkMuted = Color(0xFF9E9E9E)
    // Claro monocromático
    val PureWhite = Color(0xFFFFFFFF)
    val LightSurface = Color(0xFFFAFAFA)
    val LightSurfaceVariant = Color(0xFFF0F0F0)
    val LightOutline = Color(0xFFD9D9D9)
    val LightText = Color(0xFF000000)
    val LightMuted = Color(0xFF5F5F5F)
}

private val ZorTypography = Typography(
    headlineSmall = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.Bold, fontSize = 22.sp, letterSpacing = 0.2.sp),
    titleMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.SemiBold, fontSize = 16.sp),
    bodyMedium = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.Normal, fontSize = 14.sp, lineHeight = 20.sp),
    labelSmall = TextStyle(fontFamily = FontFamily.SansSerif, fontWeight = FontWeight.SemiBold, fontSize = 11.sp, letterSpacing = 0.8.sp)
)

private val ZorShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(20.dp)
)

@Composable
fun ZorTheme(dark: Boolean, content: @Composable () -> Unit) {
    val scheme = if (dark) darkColorScheme(
        primary = Color.White,
        onPrimary = Color.Black,
        secondary = Color(0xFFBDBDBD),
        onSecondary = Color.Black,
        tertiary = Color(0xFF8A8A8A),
        onTertiary = Color.Black,
        background = ZorPalette.AmoledBlack,
        onBackground = ZorPalette.DarkText,
        surface = ZorPalette.DarkSurface,
        onSurface = ZorPalette.DarkText,
        surfaceVariant = ZorPalette.DarkSurfaceVariant,
        onSurfaceVariant = ZorPalette.DarkMuted,
        outline = ZorPalette.DarkOutline,
        outlineVariant = Color(0xFF1F1F1F),
        error = Color.White,
        onError = Color.Black,
        errorContainer = Color(0xFF262626),
        onErrorContainer = Color.White
    ) else lightColorScheme(
        primary = Color.Black,
        onPrimary = Color.White,
        secondary = Color(0xFF424242),
        onSecondary = Color.White,
        tertiary = Color(0xFF757575),
        onTertiary = Color.White,
        background = ZorPalette.PureWhite,
        onBackground = ZorPalette.LightText,
        surface = ZorPalette.LightSurface,
        onSurface = ZorPalette.LightText,
        surfaceVariant = ZorPalette.LightSurfaceVariant,
        onSurfaceVariant = ZorPalette.LightMuted,
        outline = ZorPalette.LightOutline,
        outlineVariant = Color(0xFFE6E6E6),
        error = Color.Black,
        onError = Color.White,
        errorContainer = Color(0xFFEDEDED),
        onErrorContainer = Color.Black
    )
    MaterialTheme(colorScheme = scheme, typography = ZorTypography, shapes = ZorShapes, content = content)
}

/**
 * Panel plano monocromático: superficie gris neutra sobre negro
 * AMOLED (o blanco en modo claro) con borde fino, sin degradados
 * ni sombras de color.
 */
fun Modifier.glassSurface(dark: Boolean, radius: Int = 16): Modifier {
    val shape = RoundedCornerShape(radius.dp)
    val fill = if (dark) ZorPalette.DarkSurface else ZorPalette.LightSurface
    val edge = if (dark) ZorPalette.DarkOutline else ZorPalette.LightOutline
    return this
        .background(fill, shape)
        .border(BorderStroke(1.dp, edge), shape)
}
