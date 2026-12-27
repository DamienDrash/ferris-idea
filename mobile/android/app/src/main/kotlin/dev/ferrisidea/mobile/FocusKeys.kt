package dev.ferrisidea.mobile

import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager

/** Tab leaves a text of several lines, which would keep it as a character: no field holds the keyboard. */
internal fun Modifier.tabMoves() = composed {
    val focus = LocalFocusManager.current
    onPreviewKeyEvent {
        if (it.key == Key.Tab && it.type == KeyEventType.KeyDown) {
            focus.moveFocus(if (it.isShiftPressed) FocusDirection.Previous else FocusDirection.Next)
        }
        it.key == Key.Tab
    }
}
