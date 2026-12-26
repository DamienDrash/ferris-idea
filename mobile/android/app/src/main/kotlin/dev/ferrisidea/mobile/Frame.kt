package dev.ferrisidea.mobile

import android.content.res.Configuration
import android.os.Build
import android.view.RoundedCorner
import android.view.View
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.imeAnimationTarget
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.systemBarsIgnoringVisibility
import androidx.compose.foundation.layout.tappableElementIgnoringVisibility
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import kotlin.math.roundToInt
import uniffi.ferris_idea_mobile.FrameControl
import uniffi.ferris_idea_mobile.FrameInsets
import uniffi.ferris_idea_mobile.FramePlatform
import uniffi.ferris_idea_mobile.FrameRect
import uniffi.ferris_idea_mobile.FrameWindow

/** Width and height of the system's gesture handle, with a little room around it. */
private const val HANDLE = 120.0

/**
 * The window as the core wants it (SPEC-0382 behaviour 50), all in dp. `bars` are the insets of system
 * bars and cut-out, also while the status bar hides itself, so hiding it cannot change the size class.
 * `buttons` are those of a bar with buttons at the sides or below (three-button navigation, a taskbar):
 * unlike the cut-out nothing may lie under it, so it is no part of the window handed over. The answer's
 * places then start at `buttons.left`.
 */
internal fun frameWindow(
    width: Double,
    height: Double,
    bars: FrameInsets,
    buttons: FrameInsets,
    cutouts: List<FrameRect>,
    radius: Double,
    keyboard: Double,
    finger: Boolean,
    textScale: Double,
): FrameWindow {
    val inner = width - buttons.left - buttons.right
    val lower = height - buttons.bottom
    val below = maxOf(0.0, bars.bottom - buttons.bottom)
    return FrameWindow(
        platform = FramePlatform.ANDROID,
        width = inner,
        height = lower,
        safe =
            FrameInsets(
                left = maxOf(0.0, bars.left - buttons.left),
                top = bars.top,
                right = maxOf(0.0, bars.right - buttons.right),
                bottom = below,
            ),
        cutout =
            cutouts.filter { it.width > 0 && it.height > 0 }
                .maxByOrNull { it.width * it.height }
                ?.let { FrameRect(it.x - buttons.left, it.y, it.width, it.height) },
        // Beside a bar with buttons the window does not reach the round corners.
        cornerRadius = if (buttons.left + buttons.right + buttons.bottom > 0) 0.0 else radius,
        indicator =
            if (below > 0) FrameRect((inner - HANDLE) / 2, lower - below, HANDLE, below) else null,
        keyboardHeight = maxOf(0.0, keyboard - buttons.bottom),
        finger = finger,
        textScale = textScale,
    )
}

/** What the platform says of the window now, and where the frame starts in it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun currentWindow(width: Dp, height: Dp): Pair<Double, FrameWindow> {
    val density = LocalDensity.current
    val config = LocalConfiguration.current
    val view = LocalView.current
    fun dp(px: Int) = (px / density.density).toDouble()
    fun sides(of: WindowInsets) =
        FrameInsets(
            dp(of.getLeft(density, LayoutDirection.Ltr)),
            dp(of.getTop(density)),
            dp(of.getRight(density, LayoutDirection.Ltr)),
            dp(of.getBottom(density)),
        )
    val buttons = sides(WindowInsets.tappableElementIgnoringVisibility)
    // Read as an inset, so a turn by 180 degrees, which changes no size, is noticed too.
    val bars = sides(WindowInsets.systemBarsIgnoringVisibility.union(WindowInsets.displayCutout))
    val window =
        frameWindow(
            width.value.toDouble(),
            height.value.toDouble(),
            bars,
            buttons,
            view.rootWindowInsets?.displayCutout?.boundingRects.orEmpty()
                .map { FrameRect(dp(it.left), dp(it.top), dp(it.width()), dp(it.height())) },
            dp(cornerRadius(view)),
            // Where the keyboard will stand, not each step of its way there.
            sides(WindowInsets.imeAnimationTarget).bottom,
            config.touchscreen != Configuration.TOUCHSCREEN_NOTOUCH,
            config.fontScale.toDouble(),
        )
    return buttons.left to window
}

private fun cornerRadius(view: View): Int {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return 0
    val insets = view.rootWindowInsets ?: return 0
    return listOf(
            RoundedCorner.POSITION_TOP_LEFT,
            RoundedCorner.POSITION_TOP_RIGHT,
            RoundedCorner.POSITION_BOTTOM_LEFT,
            RoundedCorner.POSITION_BOTTOM_RIGHT,
        )
        .maxOf { insets.getRoundedCorner(it)?.radius ?: 0 }
}

/**
 * The controls whose action this app has (behaviour 16). The list depends only on where the project
 * lies, so it stays the same while it is open: a right this device lacks puts a lock on its control.
 */
internal fun wired(lite: Boolean): List<FrameControl> {
    val both =
        listOf(
            FrameControl.PROJECT_NAME,
            FrameControl.TABS,
            FrameControl.CONNECTION,
            FrameControl.POSITION,
            FrameControl.STATE_CELL,
            FrameControl.MORE,
            FrameControl.KEYBOARD,
            FrameControl.UNDO,
            FrameControl.REDO,
            FrameControl.SEARCH,
            FrameControl.HIDE_KEYBOARD,
            FrameControl.CARET_LEFT,
            FrameControl.CARET_RIGHT,
            FrameControl.TOOL_PROJECT,
            FrameControl.TOOL_COMMIT,
            FrameControl.TOOL_FIND,
            FrameControl.TOOL_RUN,
        )
    if (lite) return both
    return both +
        listOf(
            FrameControl.BRANCH,
            FrameControl.RUN,
            FrameControl.CONFIGURATION,
            FrameControl.DEBUG,
            FrameControl.STOP,
            FrameControl.ESCAPE,
            FrameControl.TAB,
            FrameControl.TOOL_AGENTS,
            FrameControl.TOOL_TERMINAL,
            FrameControl.TOOL_DEBUG,
            FrameControl.MORE_TOOLS,
        )
}

/** The tool window behind a control of the bars. */
internal fun toolOf(control: FrameControl): Tool? =
    when (control) {
        FrameControl.TOOL_PROJECT -> Tool.PROJECT
        FrameControl.TOOL_COMMIT -> Tool.COMMIT
        FrameControl.TOOL_AGENTS -> Tool.AGENTS
        FrameControl.TOOL_TERMINAL -> Tool.TERMINAL
        FrameControl.TOOL_RUN -> Tool.RUN
        FrameControl.TOOL_DEBUG -> Tool.DEBUG
        FrameControl.TOOL_FIND -> Tool.SEARCH
        else -> null
    }

/** Puts a part exactly where the frame has it; neighbours meet without a gap of a pixel. */
internal fun Modifier.at(r: FrameRect) =
    offset { IntOffset((r.x * density).roundToInt(), (r.y * density).roundToInt()) }
        .layout { measurable, _ ->
            val width = ((r.x + r.width) * density).roundToInt() - (r.x * density).roundToInt()
            val height = ((r.y + r.height) * density).roundToInt() - (r.y * density).roundToInt()
            val placeable = measurable.measure(Constraints.fixed(maxOf(0, width), maxOf(0, height)))
            layout(placeable.width, placeable.height) { placeable.place(0, 0) }
        }

/** What a bar's controls leave of it: the place of chips and code keys. */
internal fun rest(area: FrameRect, controls: List<FrameRect>): FrameRect {
    // The turned phone's strip is upright: its one control stands in its lowest row.
    if (area.height > 1.5 * (controls.firstOrNull()?.height ?: area.height)) {
        return FrameRect(area.x, area.y, area.width, area.height - controls.first().height)
    }
    val left = controls.filter { it.x - area.x < area.width / 2 }.maxOfOrNull { it.x + it.width } ?: area.x
    val right = controls.filter { it.x - area.x >= area.width / 2 }.minOfOrNull { it.x } ?: (area.x + area.width)
    return FrameRect(left, area.y, maxOf(0.0, right - left), area.height)
}
