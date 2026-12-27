package dev.ferrisidea.mobile

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** Signs a phone needs and the desktop has no icon for: drawn here, in the line width of its icons. */
internal object Glyphs {
    val undo = lines("undo", "M7 3.5L3.5 7L7 10.5M3.5 7H12A4.5 4.5 0 0 1 12 16H8")
    val redo = lines("redo", "M13 3.5L16.5 7L13 10.5M16.5 7H8A4.5 4.5 0 0 0 8 16H12")
    val keyboard = lines("keyboard", "M2.5 5H17.5V15H2.5ZM5.5 8H6M8.5 8H9M11.5 8H12M14 8H14.5M6.5 12H13.5")
    val hideKeyboard = lines("hide keyboard", "M2.5 2.5H17.5V11.5H2.5ZM5.5 5.5H6M8.5 5.5H9M11.5 5.5H12M14 5.5H14.5M6.5 8.5H13.5M7 15L10 18L13 15")
    val dots = lines("dots", "M4 10H4.01M10 10H10.01M16 10H16.01", 2.2f)

    private fun lines(name: String, path: String, width: Float = 1.3f) =
        ImageVector.Builder(name, 20.dp, 20.dp, 20f, 20f)
            .addPath(
                addPathNodes(path),
                stroke = SolidColor(Color.Black),
                strokeLineWidth = width,
                strokeLineCap = StrokeCap.Round,
                strokeLineJoin = StrokeJoin.Round,
            )
            .build()
}

@Composable
internal fun Glyph(glyph: ImageVector) = Image(glyph, null, Modifier.fillMaxSize(), colorFilter = ColorFilter.tint(Theme.colours.text))
