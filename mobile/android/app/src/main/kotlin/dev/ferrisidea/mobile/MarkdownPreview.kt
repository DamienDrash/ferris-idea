package dev.ferrisidea.mobile

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.nio.ByteBuffer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.ferris_idea_mobile.LocalProject
import uniffi.ferris_idea_mobile.MarkdownAlign
import uniffi.ferris_idea_mobile.MarkdownBlock
import uniffi.ferris_idea_mobile.MarkdownBlockContent
import uniffi.ferris_idea_mobile.MarkdownLink
import uniffi.ferris_idea_mobile.MarkdownPreview
import uniffi.ferris_idea_mobile.MarkdownStyle
import uniffi.ferris_idea_mobile.MarkdownText
import uniffi.ferris_idea_mobile.MobileException

/** Whether the editor of `path` has a preview (SPEC-0326 behaviour 81). */
internal fun hasPreview(path: String) = path.substringAfterLast('.', "").lowercase() in setOf("md", "markdown")

/** What the question about an address, or the refusal, says below its title (behaviour 79). */
internal fun addressText(link: MarkdownLink): String =
    when (link) {
        is MarkdownLink.Outside ->
            listOfNotNull(
                    link.host?.let { "Host: $it" },
                    "The host has letters that can look like another host's.".takeIf { link.unusualHost },
                    link.address,
                )
                .joinToString("\n")
        is MarkdownLink.Refused -> "${link.reason}\n${link.address}"
        else -> ""
    }

/**
 * A text in its styles. The part styles come from the core in UTF-16 units, as Kotlin counts. A
 * link calls `follow` and holds no address, so the system can open none by itself.
 */
internal fun styled(source: MarkdownText, colours: Tokens.Palette, follow: (MarkdownLink) -> Unit): AnnotatedString =
    buildAnnotatedString {
        append(source.text)
        for (span in source.spans) {
            val (from, to) = span.start.toInt() to (span.start + span.length).toInt()
            when (val style = span.style) {
                is MarkdownStyle.Bold -> addStyle(SpanStyle(fontWeight = FontWeight.Bold), from, to)
                is MarkdownStyle.Italic -> addStyle(SpanStyle(fontStyle = FontStyle.Italic), from, to)
                is MarkdownStyle.Strike -> addStyle(SpanStyle(textDecoration = TextDecoration.LineThrough), from, to)
                is MarkdownStyle.Code ->
                    addStyle(SpanStyle(fontFamily = Mono, fontSize = 13.sp, background = colours.caretRow), from, to)
                is MarkdownStyle.Link -> {
                    val look = SpanStyle(color = colours.link, textDecoration = TextDecoration.Underline)
                    addLink(LinkAnnotation.Clickable("link", TextLinkStyles(look)) { follow(style.link) }, from, to)
                }
            }
        }
    }

/**
 * The preview of a Markdown file of a local project (SPEC-0326 behaviours 76 to 81): the core's
 * blocks as native views. There is no web view, nothing of the file is run, and an address leaves
 * the app only after the question with the whole of it.
 */
@Composable
internal fun MarkdownPage(shell: Shell, project: LocalProject, path: String, text: String) {
    var page by remember(project, path) { mutableStateOf<Result<MarkdownPreview>?>(null) }
    var asked by remember { mutableStateOf<MarkdownLink?>(null) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    LaunchedEffect(project, path, text) {
        page =
            withContext(Dispatchers.Default) {
                try {
                    Result.success(project.markdown(path, text))
                } catch (e: MobileException) {
                    Result.failure(e)
                }
            }
    }
    val blocks = page?.getOrNull()?.blocks.orEmpty()
    fun follow(link: MarkdownLink) {
        when (link) {
            is MarkdownLink.Heading -> {
                val at = blocks.indexOfFirst { it.line >= link.line }
                if (at >= 0) scope.launch { list.animateScrollToItem(at) }
            }
            is MarkdownLink.File ->
                scope.launch {
                    val line =
                        withContext(Dispatchers.IO) { link.heading?.let { project.markdownHeading(link.path, it) } }
                    shell.open(link.path, line)
                }
            else -> asked = link
        }
    }
    Box(Modifier.fillMaxSize().background(Theme.colours.editorBackground), Alignment.TopCenter) {
        LazyColumn(
            Modifier.widthIn(max = 720.dp).fillMaxSize().testTag("markdown-page"),
            list,
            PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            itemsIndexed(blocks) { _, block -> Block(project, block, ::follow) }
            page?.fold(
                {
                    if (it.blocks.isEmpty()) item { Note("This file is empty.") }
                    if (it.cut) item { Note("The preview ends here: the file is longer. Edit shows all of it.") }
                },
                { item { Note(describe(it as MobileException)) } },
            )
        }
    }
    asked?.let { AddressDialog(it) { asked = null } }
}

@Composable
private fun Note(text: String) {
    Text(text, color = Theme.colours.textMuted, style = MaterialTheme.typography.bodySmall)
}

/** Outside the app only with the person's word, the whole address in sight (behaviour 79). */
@Composable
private fun AddressDialog(link: MarkdownLink, onClose: () -> Unit) {
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    var failed by remember(link) { mutableStateOf(false) }
    val outside = link as? MarkdownLink.Outside
    AlertDialog(
        onDismissRequest = onClose,
        title = {
            Text(
                when {
                    outside == null -> "This link is not opened"
                    outside.host == null -> "Write a mail?"
                    else -> "Open this address outside the app?"
                }
            )
        },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                Text(addressText(link), Modifier.testTag("address"))
                if (failed) Text("No app on this phone opens it.", color = Theme.colours.error)
            }
        },
        confirmButton = {
            if (outside != null) {
                Row {
                    TextButton(onClick = { clipboard.setText(AnnotatedString(outside.address)) }) { Text("Copy") }
                    TextButton(onClick = { if (open(context, outside)) onClose() else failed = true }) { Text("Open") }
                }
            }
        },
        dismissButton = { TextButton(onClick = onClose) { Text("Cancel") } },
    )
}

private fun open(context: Context, link: MarkdownLink.Outside): Boolean {
    val mail = link.host == null
    // An intent of the address alone; `intent:` addresses are refused by the core.
    val intent = Intent(if (mail) Intent.ACTION_SENDTO else Intent.ACTION_VIEW, Uri.parse(link.address))
    if (!mail) intent.addCategory(Intent.CATEGORY_BROWSABLE)
    return try {
        context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        true
    } catch (e: ActivityNotFoundException) {
        false
    }
}

@Composable
private fun Block(project: LocalProject, block: MarkdownBlock, follow: (MarkdownLink) -> Unit) {
    // Deeper than this a phone has no room left for the text.
    val (quotes, lists) = minOf(block.quote.toInt(), 6) to minOf(block.indent.toInt(), 6)
    Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min).takeIf { quotes > 0 } ?: Modifier.fillMaxWidth()) {
        repeat(quotes) {
            Box(Modifier.padding(end = 9.dp).width(3.dp).fillMaxHeight().background(Theme.colours.lineNumber))
        }
        if (lists > 0) Marker(block, Modifier.padding(start = (14 * (lists - 1)).dp))
        Column(Modifier.weight(1f)) {
            Content(project, block, follow)
            if (block.cut) Note("Not shown to its end. Edit shows all of it.")
        }
    }
}

@Composable
private fun Marker(block: MarkdownBlock, modifier: Modifier) {
    val (shown, spoken) =
        when (block.task) {
            true -> "☑" to "Done"
            false -> "☐" to "Not done"
            null -> (block.marker ?: "") to null
        }
    Text(
        shown,
        modifier.widthIn(min = 24.dp).padding(end = 6.dp).semantics { spoken?.let { contentDescription = it } },
        color = if (block.task == true) Theme.colours.accent else Theme.colours.textMuted,
        textAlign = TextAlign.End,
    )
}

@Composable
private fun Content(project: LocalProject, block: MarkdownBlock, follow: (MarkdownLink) -> Unit) {
    val colours = Theme.colours
    when (val content = block.content) {
        is MarkdownBlockContent.Heading -> {
            val level = content.level.toInt()
            val type = MaterialTheme.typography
            Column(Modifier.padding(top = if (level < 3) 10.dp else 4.dp)) {
                Text(
                    styled(content.text, colours, follow),
                    Modifier.semantics { heading() },
                    color = colours.editorText,
                    fontWeight = FontWeight.Bold,
                    style =
                        when (level) {
                            1 -> type.headlineMedium
                            2 -> type.headlineSmall
                            3 -> type.titleLarge
                            4 -> type.titleMedium
                            else -> type.titleSmall
                        },
                )
                if (level < 3) HorizontalDivider(Modifier.padding(top = 4.dp))
            }
        }
        is MarkdownBlockContent.Paragraph ->
            Text(styled(content.text, colours, follow), color = colours.editorText, style = MaterialTheme.typography.bodyLarge)
        is MarkdownBlockContent.Code -> {
            val code =
                remember(content, colours) {
                    buildAnnotatedString {
                        append(content.text)
                        for (run in content.runs) {
                            val end = minOf((run.start + run.length).toInt(), content.text.length)
                            addStyle(SpanStyle(color = colours.colour(run.kind)), run.start.toInt(), end)
                        }
                    }
                }
            Source(content.language, code, Modifier.background(colours.window, corners))
        }
        is MarkdownBlockContent.Html ->
            Source("HTML, not run", AnnotatedString(content.text), Modifier.border(1.dp, colours.border, corners))
        is MarkdownBlockContent.Table ->
            Table(content.columns, listOf(content.header) + content.rows.map { it.cells }, follow)
        is MarkdownBlockContent.Image -> ProjectImage(project, content, follow)
        is MarkdownBlockContent.Rule -> HorizontalDivider(Modifier.padding(vertical = 6.dp), thickness = 2.dp)
    }
}

private val corners = RoundedCornerShape(Tokens.radiusSelection)

/** Code or HTML in the code font, scrolled sideways by itself, left to right in every language. */
@Composable
private fun Source(name: String?, text: AnnotatedString, modifier: Modifier) {
    Column(modifier.fillMaxWidth().padding(8.dp)) {
        name?.let { Note(it) }
        Text(
            text,
            Modifier.horizontalScroll(rememberScrollState()),
            color = Theme.colours.editorText,
            softWrap = false,
            style = TextStyle(fontFamily = Mono, fontSize = 13.sp, lineHeight = 19.sp, textDirection = TextDirection.Ltr),
        )
    }
}

/** A table: each column as wide as its widest cell, at most 260 dp; a longer text wraps. */
@Composable
private fun Table(columns: List<MarkdownAlign>, rows: List<List<MarkdownText>>, follow: (MarkdownLink) -> Unit) {
    val colours = Theme.colours
    val widest = with(LocalDensity.current) { 280.dp.roundToPx() }
    if (columns.isEmpty()) return
    Box(Modifier.horizontalScroll(rememberScrollState()).border(1.dp, colours.border)) {
        Layout({
            rows.forEachIndexed { row, cells ->
                cells.forEachIndexed { column, cell ->
                    Text(
                        styled(cell, colours, follow),
                        Modifier.then(if (row == 0) Modifier.background(colours.window) else Modifier)
                            .border(0.5.dp, colours.border)
                            .padding(horizontal = 10.dp, vertical = 6.dp),
                        color = colours.editorText,
                        fontWeight = if (row == 0) FontWeight.SemiBold else null,
                        textAlign =
                            when (columns[column]) {
                                MarkdownAlign.LEFT -> TextAlign.Left
                                MarkdownAlign.CENTER -> TextAlign.Center
                                MarkdownAlign.RIGHT -> TextAlign.Right
                            },
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }) { cells, _ ->
            val count = columns.size
            val widths =
                List(count) { c ->
                    (c until cells.size step count).maxOf { cells[it].maxIntrinsicWidth(Constraints.Infinity) }
                        .coerceAtMost(widest)
                }
            val heights =
                cells.chunked(count) { row -> row.withIndex().maxOf { (c, cell) -> cell.minIntrinsicHeight(widths[c]) } }
            val placed = cells.mapIndexed { i, cell -> cell.measure(Constraints.fixed(widths[i % count], heights[i / count])) }
            layout(widths.sum(), heights.sum()) {
                var y = 0
                for ((row, height) in heights.withIndex()) {
                    var x = 0
                    for (c in 0 until count) {
                        placed[row * count + c].place(x, y)
                        x += widths[c]
                    }
                    y += height
                }
            }
        }
    }
}

/** An image of the project, decoded no larger than the screen needs. */
@Composable
private fun ProjectImage(project: LocalProject, content: MarkdownBlockContent.Image, follow: (MarkdownLink) -> Unit) {
    var image by remember(content.path) { mutableStateOf<ImageBitmap?>(null) }
    var failure by remember(content.path) { mutableStateOf<String?>(null) }
    val widest = with(LocalDensity.current) { 720.dp.roundToPx() }
    LaunchedEffect(project, content.path) {
        withContext(Dispatchers.IO) {
            try {
                image = decode(project.markdownImage(content.path), widest).asImageBitmap()
            } catch (e: MobileException) {
                failure = describe(e)
            } catch (e: java.io.IOException) {
                failure = "damaged image"
            }
        }
    }
    val name = content.description.ifEmpty { "Image ${content.path}" }
    val link = content.link
    val tap = if (link == null) Modifier else Modifier.clickable(onClickLabel = "Follow the link") { follow(link) }
    val shown = image
    if (shown != null) {
        Image(shown, name, tap.heightIn(max = 600.dp))
    } else {
        Box(tap.heightIn(min = 48.dp), Alignment.CenterStart) { Note(failure?.let { "$name ($it)" } ?: name) }
    }
}

private fun decode(bytes: ByteArray, widest: Int): Bitmap =
    ImageDecoder.decodeBitmap(ImageDecoder.createSource(ByteBuffer.wrap(bytes))) { decoder, info, _ ->
        val side = maxOf(info.size.width, info.size.height)
        if (side > widest) decoder.setTargetSampleSize((side + widest - 1) / widest)
    }
