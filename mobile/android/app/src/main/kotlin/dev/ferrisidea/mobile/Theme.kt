package dev.ferrisidea.mobile

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight

/** JetBrains Mono, the desktop's own copy (SPEC-0382 behaviour 3), scaled with the font size. */
internal val Mono =
    FontFamily(
        Font(R.font.jetbrains_mono_regular),
        Font(R.font.jetbrains_mono_bold, FontWeight.Bold),
    )

private val LocalPalette = staticCompositionLocalOf { Tokens.dark }

/**
 * The desktop's colours (SPEC-0382 behaviour 1): `Ferris IDEA Dark` when the phone is dark, `Ferris
 * IDEA Light` when it is light (behaviour 2).
 */
internal object Theme {
    val colours: Tokens.Palette
        @Composable @ReadOnlyComposable get() = LocalPalette.current
}

@Composable
internal fun FerrisTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val palette = if (dark) Tokens.dark else Tokens.light
    CompositionLocalProvider(LocalPalette provides palette) {
        MaterialTheme(colorScheme = scheme(palette, dark), shapes = shapes, content = content)
    }
}

/** The desktop's corners on Material's controls and menus (behaviour 7). */
private val shapes =
    Shapes(
        extraSmall = RoundedCornerShape(Tokens.radiusSelection),
        small = RoundedCornerShape(Tokens.radiusControl),
        medium = RoundedCornerShape(Tokens.radiusPopup),
        large = RoundedCornerShape(Tokens.radiusPopup),
        extraLarge = RoundedCornerShape(Tokens.radiusPopup),
    )

/**
 * Material's roles in the desktop's colours, so no control brings a colour of its own. Dialogs
 * (`surfaceContainerHigh`) lie on the `island`, not the `popup`: they show errors, which reach
 * WCAG AA there only.
 */
private fun scheme(p: Tokens.Palette, dark: Boolean): ColorScheme =
    (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = p.accent,
        onPrimary = p.onAccent,
        primaryContainer = p.selection,
        onPrimaryContainer = p.text,
        inversePrimary = p.accent,
        secondary = p.accent,
        onSecondary = p.onAccent,
        secondaryContainer = p.selection,
        onSecondaryContainer = p.text,
        tertiary = p.accent,
        onTertiary = p.onAccent,
        tertiaryContainer = p.selection,
        onTertiaryContainer = p.text,
        background = p.island,
        onBackground = p.text,
        surface = p.island,
        onSurface = p.text,
        surfaceVariant = p.island,
        onSurfaceVariant = p.textMuted,
        surfaceTint = Color.Transparent,
        inverseSurface = p.popup,
        inverseOnSurface = p.text,
        error = p.error,
        onError = p.island,
        errorContainer = p.island,
        onErrorContainer = p.error,
        outline = p.border,
        outlineVariant = p.border,
        scrim = Color.Black,
        surfaceBright = p.island,
        surfaceDim = p.island,
        surfaceContainerLowest = p.island,
        surfaceContainerLow = p.island,
        surfaceContainer = p.popup,
        surfaceContainerHigh = p.island,
        surfaceContainerHighest = p.island,
    )

/** Material's buttons with the desktop's corners; theirs are pills whatever the theme's shapes. */
@Composable
internal fun Button(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) = androidx.compose.material3.Button(onClick, modifier, enabled, shapes.small, content = content)

@Composable
internal fun OutlinedButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) = androidx.compose.material3.OutlinedButton(onClick, modifier, enabled, shapes.small, content = content)
