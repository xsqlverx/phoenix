package dev.kenaz.phoenix

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

internal object PhoenixPalette {
    val Bg = Color(0xFF030407)
    val Panel = Color(0xFF080B10)
    val Panel2 = Color(0xFF0E131B)
    val Panel3 = Color(0xFF141B27)
    val Line = Color(0x18EBF0F8)
    val LineStrong = Color(0x4D7CC6FF)
    val TextPrimary = Color(0xFFF7F3EA)
    val TextSecondary = Color(0xFFB8C4D4)
    val TextMuted = Color(0xFF7D899B)
    val SkyDeep = Color(0xFF1B72E8)
    val SkyBright = Color(0xFF3DA4FF)
    val Sky = Color(0xFF7CC6FF)
    val SkyIce = Color(0xFFCCE9FF)
    val Cream = Color(0xFFF5E6CC)
    val Amber = Color(0xFFF2AA52)
    val AmberCream = Color(0xFFFFDFB4)
    val Danger = Color(0xFFFF8478)

    val CardShape = RoundedCornerShape(20.dp)
    val InnerShape = RoundedCornerShape(16.dp)
    val PillShape = RoundedCornerShape(50)

    val CardGlass = Brush.linearGradient(listOf(Color(0xFF111621), Color(0xFF080B10)))
    val FocusGlass = Brush.linearGradient(listOf(Color(0x28389EF8), Color(0x0CF2AA52), Color(0xE8080B10)))
    val ActionGradient = Brush.linearGradient(listOf(Color(0xFF3DA4FF), Color(0xFF1964D6)))
    val DockRim = Brush.linearGradient(listOf(Color(0x88CCE9FF), Color(0x1AEBF0F8), Color(0x66FFDFB4)))
}

internal val PhoenixColorScheme = darkColorScheme(
    primary = PhoenixPalette.Sky,
    onPrimary = Color(0xFF06162B),
    secondary = PhoenixPalette.AmberCream,
    onSecondary = Color(0xFF1D1206),
    tertiary = PhoenixPalette.Amber,
    secondaryContainer = Color(0xFF122744),
    onSecondaryContainer = PhoenixPalette.SkyIce,
    background = PhoenixPalette.Bg,
    surface = PhoenixPalette.Panel,
    surfaceVariant = PhoenixPalette.Panel2,
    onBackground = PhoenixPalette.TextPrimary,
    onSurface = PhoenixPalette.TextPrimary,
    onSurfaceVariant = PhoenixPalette.TextSecondary,
    outline = PhoenixPalette.Line,
    error = PhoenixPalette.Danger
)

@Composable
internal fun Glyph(data: String, tint: Color, logo: Boolean = false) {
    val path = remember(data) { PathParser().parsePathString(data).toPath() }
    Canvas(Modifier.size(if (logo) 24.dp else 20.dp)) {
        scale(size.width / (if (logo) 32f else 24f), pivot = Offset.Zero) {
            drawPath(
                path,
                tint,
                style = if (logo) Fill else Stroke(1.65f, cap = StrokeCap.Round, join = StrokeJoin.Round)
            )
        }
    }
}
