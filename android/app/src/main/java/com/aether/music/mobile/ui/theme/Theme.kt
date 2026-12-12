package com.aether.music.mobile.ui.theme

import android.content.Context
import android.graphics.drawable.BitmapDrawable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.palette.graphics.Palette
import coil.imageLoader
import coil.request.ImageRequest
import coil.request.SuccessResult
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

object AetherColors {
    val BgVoid = Color(0xFF0E0E11)
    val BgShell = Color(0xFF141418)
    val BgSurface = Color(0xFF1C1C22)
    val BgElevated = Color(0xFF25252E)
    val BgCardHover = Color(0xFF2F2F3B)
    val AccentViolet = Color(0xFF7C5CFF)
    val AccentVioletBright = Color(0xFFA78BFA)
    val AccentGreen = Color(0xFF1ED760)
    val AccentCyan = Color(0xFF38BDF8)
    val TextPrimary = Color(0xFFFFFFFF)
    val TextSecondary = Color(0xFFB3B3BC)
    val TextMuted = Color(0xFF7A7A86)
    val BorderSubtle = Color(0x18FFFFFF)
    val Danger = Color(0xFFF43F5E)
}

private val DarkScheme = darkColorScheme(
    primary = AetherColors.AccentViolet,
    onPrimary = Color.White,
    secondary = AetherColors.AccentGreen,
    onSecondary = Color.Black,
    tertiary = AetherColors.AccentCyan,
    background = AetherColors.BgVoid,
    onBackground = AetherColors.TextPrimary,
    surface = AetherColors.BgSurface,
    onSurface = AetherColors.TextPrimary,
    surfaceVariant = AetherColors.BgElevated,
    onSurfaceVariant = AetherColors.TextSecondary,
    error = AetherColors.Danger
)

private val AppTypography = Typography(
    headlineLarge = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.ExtraBold,
        fontSize = 25.sp,
        letterSpacing = (-0.6).sp,
        color = AetherColors.TextPrimary
    ),
    headlineMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 20.sp,
        letterSpacing = (-0.4).sp,
        color = AetherColors.TextPrimary
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 15.5.sp,
        color = AetherColors.TextPrimary
    ),
    bodyMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        color = AetherColors.TextPrimary
    ),
    bodySmall = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        color = AetherColors.TextSecondary
    ),
    labelMedium = TextStyle(
        fontFamily = FontFamily.SansSerif,
        fontWeight = FontWeight.SemiBold,
        fontSize = 12.sp,
        color = AetherColors.TextSecondary
    )
)

@Composable
fun AetherMobileTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = DarkScheme,
        typography = AppTypography,
        content = content
    )
}

suspend fun extractAccentFromArtwork(
    context: Context,
    imageUrl: String?,
    fallback: Color = Color(0xFF3E2D6B)
): Color = withContext(Dispatchers.IO) {
    if (imageUrl.isNullOrBlank()) return@withContext fallback
    runCatching {
        val req = ImageRequest.Builder(context)
            .data(imageUrl)
            .allowHardware(false)
            .size(96)
            .build()
        val result = context.imageLoader.execute(req)
        if (result is SuccessResult) {
            val bmp = (result.drawable as? BitmapDrawable)?.bitmap ?: return@runCatching fallback
            val palette = Palette.from(bmp).generate()
            val rgb = palette.getDarkVibrantColor(
                palette.getVibrantColor(
                    palette.getMutedColor(palette.getDominantColor(0))
                )
            )
            if (rgb != 0) {
                val c = Color(rgb)
                // Keep luminance controlled so white foreground text stays crisp
                val factor = 0.78f
                Color(
                    red = (c.red * factor).coerceIn(0.08f, 0.72f),
                    green = (c.green * factor).coerceIn(0.08f, 0.72f),
                    blue = (c.blue * factor).coerceIn(0.10f, 0.76f),
                    alpha = 1f
                )
            } else fallback
        } else {
            fallback
        }
    }.getOrDefault(fallback)
}

fun formatMillis(ms: Long): String {
    val totalSec = (ms / 1000L).coerceAtLeast(0L)
    val mins = totalSec / 60L
    val secs = totalSec % 60L
    return "%d:%02d".format(mins, secs)
}

fun formatBytesHuman(bytes: Long): String {
    if (bytes <= 0L) return "0 MB"
    val mb = bytes / (1024.0 * 1024.0)
    return if (mb >= 1024.0) {
        String.format("%.2f GB", mb / 1024.0)
    } else {
        String.format("%.0f MB", mb)
    }
}
