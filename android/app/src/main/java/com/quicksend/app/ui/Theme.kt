package com.quicksend.app.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Same palette as the desktop app (desktop/src/app.css).
private val Light = lightColorScheme(
    primary = Color(0xFF0A7A53), onPrimary = Color.White,
    primaryContainer = Color(0xFFE0F3EA), onPrimaryContainer = Color(0xFF07573B),
    secondary = Color(0xFF5A6862), onSecondary = Color.White,
    secondaryContainer = Color(0xFFE4EAE7), onSecondaryContainer = Color(0xFF0F1714),
    tertiary = Color(0xFF8A5A00), tertiaryContainer = Color(0xFFFBEFD8), onTertiaryContainer = Color(0xFF4A3000),
    background = Color(0xFFF5F7F6), onBackground = Color(0xFF0F1714),
    surface = Color(0xFFF5F7F6), onSurface = Color(0xFF0F1714),
    surfaceVariant = Color(0xFFEEF2F0), onSurfaceVariant = Color(0xFF5A6862),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color.White, surfaceContainer = Color.White,
    surfaceContainerHigh = Color.White, surfaceContainerHighest = Color(0xFFEEF2F0),
    outline = Color(0xFF8E9D96), outlineVariant = Color(0xFFDFE5E2),
    error = Color(0xFFB93226), errorContainer = Color(0xFFFBE9E7), onErrorContainer = Color(0xFFB93226),
)
private val Dark = darkColorScheme(
    primary = Color(0xFF3DDC97), onPrimary = Color(0xFF05251A),
    primaryContainer = Color(0xFF163328), onPrimaryContainer = Color(0xFF3DDC97),
    secondary = Color(0xFF8E9D96), onSecondary = Color(0xFF0D1210),
    secondaryContainer = Color(0xFF1E2622), onSecondaryContainer = Color(0xFFECF2EF),
    tertiary = Color(0xFFF0C063), tertiaryContainer = Color(0xFF33290F), onTertiaryContainer = Color(0xFFF5DDA6),
    background = Color(0xFF0D1210), onBackground = Color(0xFFECF2EF),
    surface = Color(0xFF0D1210), onSurface = Color(0xFFECF2EF),
    surfaceVariant = Color(0xFF1E2622), onSurfaceVariant = Color(0xFF8E9D96),
    surfaceContainerLowest = Color(0xFF0D1210), surfaceContainerLow = Color(0xFF151B18), surfaceContainer = Color(0xFF151B18),
    surfaceContainerHigh = Color(0xFF1A211E), surfaceContainerHighest = Color(0xFF1E2622),
    outline = Color(0xFF5A6862), outlineVariant = Color(0xFF26302B),
    error = Color(0xFFFF8F80), errorContainer = Color(0xFF3A1D1A), onErrorContainer = Color(0xFFFF8F80),
)

private val AppTypography = Typography().run {
    copy(
        headlineMedium = headlineMedium.copy(fontWeight = FontWeight.SemiBold, letterSpacing = (-0.5).sp),
        headlineSmall = headlineSmall.copy(fontWeight = FontWeight.SemiBold, letterSpacing = (-0.3).sp),
        titleLarge = titleLarge.copy(fontWeight = FontWeight.SemiBold),
        titleMedium = titleMedium.copy(fontWeight = FontWeight.SemiBold),
        titleSmall = titleSmall.copy(fontWeight = FontWeight.Medium),
        labelLarge = labelLarge.copy(fontWeight = FontWeight.SemiBold),
    )
}

@Composable
fun QuickSendTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (isSystemInDarkTheme()) Dark else Light, typography = AppTypography, content = content)
}

val MonoStyle = TextStyle(fontFamily = FontFamily.Monospace, fontWeight = FontWeight.SemiBold)

/** The app mark without its tile: two opposite arrows. */
@Composable
fun Logo(size: Dp = 24.dp) {
    val top = MaterialTheme.colorScheme.primary
    val bottom = MaterialTheme.colorScheme.onSurface
    Canvas(Modifier.size(size)) {
        val u = this.size.minDimension / 156f // drawn on the grid of app-icon.svg, from 50 to 206
        fun arrow(color: Color, vararg points: Pair<Float, Float>) {
            val path = Path()
            points.forEachIndexed { i, (x, y) ->
                if (i == 0) path.moveTo((x - 50f) * u, (y - 50f) * u) else path.lineTo((x - 50f) * u, (y - 50f) * u)
            }
            drawPath(path, color, style = Stroke(28f * u, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
        arrow(top, 70f to 104f, 186f to 104f, 146f to 64f)
        arrow(bottom, 186f to 152f, 70f to 152f, 110f to 192f)
    }
}
