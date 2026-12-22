package dev.ferrisidea.mobile

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * One of the desktop's icons (SPEC-0382 behaviour 4), written by scripts/mobile-icons.py. It grows
 * with the font size and says nothing to TalkBack: the text or the button beside it does.
 */
@Composable
internal fun Icon(@DrawableRes id: Int, modifier: Modifier = Modifier, size: Dp = 18.dp) {
    Image(painterResource(id), null, modifier.size(size * LocalDensity.current.fontScale))
}

/** The icon of a file's type, from the desktop's own table. */
@DrawableRes
internal fun fileIcon(path: String): Int {
    val name = path.substringAfterLast('/').lowercase()
    // Like the desktop, the part after the last dot, also of a name that starts with one.
    val extension = name.substringAfterLast('.', "")
    return FileIcons.byName[name] ?: FileIcons.byExtension[extension] ?: FileIcons.other
}

/** A file or folder in a list with its icon, at least a finger high; TalkBack says "folder" too. */
@Composable
internal fun EntryRow(name: String, modifier: Modifier = Modifier, folder: Boolean = false, muted: Boolean = false) {
    Row(
        modifier.heightIn(min = 48.dp).padding(horizontal = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(if (folder) R.drawable.folder else fileIcon(name))
        Text(
            name,
            Modifier.semantics { if (folder) contentDescription = "$name, folder" },
            color = if (muted) Theme.colours.textMuted else Theme.colours.text,
        )
    }
}
