package dev.vambella.zorstudio.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object ZorPalette {
    val DarkBackground = Color(0xFF08090B)
    val LightBackground = Color(0xFFF2F3F5)
    val DarkText = Color(0xFFF3F4F6)
    val LightText = Color(0xFF17191D)
    val Silver = Color(0xFFD4D7DD)
    val Muted = Color(0xFF858B96)
    val DarkGlass = Color.White.copy(alpha = 0.06f)
    val LightGlass = Color.Black.copy(alpha = 0.05f)
    val DarkBorder = Color.White.copy(alpha = 0.16f)
    val LightBorder = Color.Black.copy(alpha = 0.12f)
}

@Composable
fun ZorTheme(dark: Boolean, content: @Composable () -> Unit) {
    val scheme = if (dark) darkColorScheme(
        primary = Color.White,
        onPrimary = Color.Black,
        background = ZorPalette.DarkBackground,
        surface = Color(0xFF111317),
        onBackground = ZorPalette.DarkText,
        onSurface = ZorPalette.DarkText,
        surfaceVariant = Color(0xFF1A1D22),
        onSurfaceVariant = ZorPalette.Muted
    ) else lightColorScheme(
        primary = Color(0xFF17191D),
        onPrimary = Color.White,
        background = ZorPalette.LightBackground,
        surface = Color(0xFFF9FAFB),
        onBackground = ZorPalette.LightText,
        onSurface = ZorPalette.LightText,
        surfaceVariant = Color(0xFFE7E9ED),
        onSurfaceVariant = Color(0xFF626873)
    )
    MaterialTheme(colorScheme = scheme, content = content)
}

/** Glass panel with translucent fill, a subtle specular edge and soft elevation. */
fun Modifier.glassSurface(dark: Boolean, radius: Int = 18): Modifier {
    val shape = RoundedCornerShape(radius.dp)
    val fill = if (dark) ZorPalette.DarkGlass else ZorPalette.LightGlass
    val edge = if (dark) ZorPalette.DarkBorder else ZorPalette.LightBorder
    val top = if (dark) Color.White.copy(alpha = 0.22f) else Color.White.copy(alpha = 0.75f)
    val bottom = if (dark) Color.White.copy(alpha = 0.04f) else Color.Black.copy(alpha = 0.025f)
    return this
        .shadow(12.dp, shape, clip = false)
        .background(fill, shape)
        .background(Brush.verticalGradient(listOf(top.copy(alpha = 0.07f), bottom)), shape)
        .border(BorderStroke(1.dp, Brush.verticalGradient(listOf(top, edge))), shape)
}
