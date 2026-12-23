package com.oustery.terract.ui.theme

import android.os.Build
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/**
 * Material 3 theme for Terract.
 *
 * Uses Dynamic Color (Material You) on Android 12+ and falls back to a
 * custom earthy green palette. Corner radii are pushed past the M3
 * defaults towards the "expressive" look (large, soft corners).
 */
@Composable
fun TerractTheme(
    darkTheme: Boolean = androidx.compose.foundation.isSystemInDarkTheme(),
    dynamicColor: Boolean = true,
    content: @Composable () -> Unit
) {
    val colorScheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val context = LocalContext.current
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        darkTheme -> DarkColors
        else -> LightColors
    }
    MaterialTheme(
        colorScheme = colorScheme,
        shapes = TerractShapes,
        content = content
    )
}

private val TerractShapes = Shapes(
    extraLarge = RoundedCornerShape(28.dp),
    large = RoundedCornerShape(20.dp),
    medium = RoundedCornerShape(14.dp),
    small = RoundedCornerShape(10.dp)
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF7BE0AD),
    onPrimary = Color(0xFF003821),
    primaryContainer = Color(0xFF11573A),
    onPrimaryContainer = Color(0xFFD2F8E2),
    secondary = Color(0xFFA7D4BC),
    onSecondary = Color(0xFF0C2015),
    background = Color(0xFF0F1412),
    onBackground = Color(0xFFE2E3DD),
    surface = Color(0xFF131A17),
    onSurface = Color(0xFFE2E3DD),
    surfaceVariant = Color(0xFF29332F),
    onSurfaceVariant = Color(0xFFC0C9C3),
    outline = Color(0xFF8B958F)
)

private val LightColors = lightColorScheme(
    primary = Color(0xFF006A44),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFF9FF8C8),
    onPrimaryContainer = Color(0xFF002114),
    secondary = Color(0xFF4C6355),
    onSecondary = Color(0xFFFFFFFF),
    background = Color(0xFFF7FBF4),
    onBackground = Color(0xFF181D1A),
    surface = Color(0xFFF7FBF4),
    onSurface = Color(0xFF181D1A),
    surfaceVariant = Color(0xFFDCE5DF),
    onSurfaceVariant = Color(0xFF404945),
    outline = Color(0xFF707974)
)
