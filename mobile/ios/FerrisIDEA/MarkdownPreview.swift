import ImageIO
import SwiftUI

/// Whether a file has the preview of a Markdown file of a local project (SPEC-0326 behaviours 76 to 81): the
/// core's blocks as native views. There is no web view, nothing of the file is run, and an address leaves
/// the app only after the question with the whole of it.
func offersMarkdownPreview(_ path: String) -> Bool {
    ["md", "markdown"].contains((path as NSString).pathExtension.lowercased())
}

extension View {
    /// Lays the preview over the editor, which keeps its place, its caret and its text and is out of
    /// VoiceOver's reach meanwhile (`Coverable`).
    func markdownPreview(
        _ on: Binding<Bool>, finding: Binding<Bool>, project: LocalProject, file: OpenFile, text: String
    ) -> some View {
        Coverable { self }
            .covered(on.wrappedValue)
            .overlay {
                if on.wrappedValue { MarkdownPreviewView(project: project, path: file.path, text: text) }
            }
            .onChange(of: on.wrappedValue) { _, now in
                guard now else { return }
                finding.wrappedValue = false
                UIApplication.shared.sendAction(
                    #selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
            }
            // Find and a jump to a line are the editor's.
            .onChange(of: finding.wrappedValue) { _, now in if now { on.wrappedValue = false } }
            .onChange(of: file.line) { _, line in if line != nil { on.wrappedValue = false } }
    }
}

/// The core's document with its texts ready to draw. Links are numbers in the texts, so nothing the
/// file says is ever an address the system could open by itself.
struct MarkdownPage {
    let blocks: [MarkdownBlock]
    let cut: Bool
    private(set) var links: [MarkdownLink] = []
    /// The texts of each block: one, or the header and the cells of a table.
    private(set) var texts: [[AttributedString]] = []

    static let scheme = "ferris-idea-link"

    init(_ preview: MarkdownPreview) {
        blocks = preview.blocks
        cut = preview.cut
        for block in blocks {
            let shown: [AttributedString] =
                switch block.content {
                case .heading(_, let text), .paragraph(let text): [styled(text)]
                case .code(_, let text, let runs): Self.coloured(text, runs)
                case .table(_, let header, let rows): (header + rows.flatMap(\.cells)).map { styled($0) }
                case .html(let text): [AttributedString(text)]
                case .image, .rule: []
                }
            texts.append(shown)
        }
    }

    func link(_ url: URL) -> MarkdownLink? {
        guard url.scheme == Self.scheme, let i = url.host().flatMap({ Int($0) }), links.indices.contains(i)
        else { return nil }
        return links[i]
    }

    private mutating func styled(_ source: MarkdownText) -> AttributedString {
        let units = Array(source.text.utf16)
        // Between two of these the style does not change.
        let ends = Set(source.spans.flatMap { [Int($0.start), Int($0.start + $0.length)] } + [0, units.count])
        let cuts = ends.filter { $0 <= units.count }.sorted()
        let first = links.count
        var numbers: [Int: Int] = [:]
        for (i, span) in source.spans.enumerated() {
            if case .link(let link) = span.style {
                numbers[i] = first + numbers.count
                links.append(link)
            }
        }
        var out = AttributedString()
        for (from, to) in zip(cuts, cuts.dropFirst()) {
            var part = AttributedString(String(decoding: units[from..<to], as: UTF16.self))
            var intent: InlinePresentationIntent = []
            for (i, span) in source.spans.enumerated()
            where Int(span.start) <= from && to <= Int(span.start + span.length) {
                switch span.style {
                case .bold: intent.insert(.stronglyEmphasized)
                case .italic: intent.insert(.emphasized)
                case .strike: part.strikethroughStyle = .single
                case .code:
                    part.font = Theme.mono(.footnote)
                    part.backgroundColor = Theme.caretRow
                case .link:
                    part.link = numbers[i].flatMap { URL(string: "\(Self.scheme)://\($0)") }
                    part.foregroundColor = Theme.link
                    part.underlineStyle = .single
                }
            }
            if !intent.isEmpty { part.inlinePresentationIntent = intent }
            out += part
        }
        return out
    }

    /// Code in its colours, in parts of 100 lines: a single text that is very high is not drawn.
    private static func coloured(_ text: String, _ runs: [HighlightRun]) -> [AttributedString] {
        let units = Array(text.utf16)
        var parts: [AttributedString] = []
        var part = AttributedString()
        var at = 0
        var lines = 0
        func add(_ to: Int, _ colour: Color?) {
            var from = at
            while from < to {
                let end = units[from..<to].firstIndex(of: 10) ?? to
                var piece = AttributedString(String(decoding: units[from..<end], as: UTF16.self))
                if let colour { piece.foregroundColor = colour }
                part += piece
                from = end
                if from < to {
                    from += 1
                    lines += 1
                    if lines % 100 == 0 {
                        parts.append(part)
                        part = AttributedString()
                    } else {
                        part += AttributedString("\n")
                    }
                }
            }
            at = max(at, to)
        }
        for run in runs {
            let (start, end) = (Int(run.start), min(Int(run.start + run.length), units.count))
            guard start >= at, start < end else { continue }
            add(start, nil)
            add(end, Color(uiColor: CodeTextView.colour(run.kind)))
        }
        add(units.count, nil)
        return parts + [part]
    }
}

struct MarkdownPreviewView: View {
    @EnvironmentObject private var shell: Shell
    let project: LocalProject
    let path: String
    let text: String
    @State private var page: MarkdownPage?
    @State private var failure: String?
    @State private var asked: MarkdownLink?

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 10) {
                    if let page {
                        ForEach(page.blocks.indices, id: \.self) { i in
                            MarkdownBlockView(
                                project: project, block: page.blocks[i], texts: page.texts[i],
                                follow: { follow($0, scroll) })
                        }
                        if page.blocks.isEmpty { note("This file is empty.") }
                        if page.cut { note("The preview ends here: the file is longer. Edit shows all of it.") }
                    } else if let failure {
                        note(failure)
                    }
                }
                .padding(16)
                .frame(maxWidth: 720, alignment: .leading)
                .frame(maxWidth: .infinity)
            }
            .environment(
                \.openURL,
                OpenURLAction { url in
                    if let link = page?.link(url) { follow(link, scroll) }
                    return .handled
                })
        }
        .foregroundStyle(Theme.editorText)
        .background(Theme.editorBackground)
        .accessibilityIdentifier("markdown-page")
        .task(id: text) { await load() }
        .alert(
            title, isPresented: Binding { asked != nil } set: { if !$0 { asked = nil } }, presenting: asked
        ) { link in
            if case .outside(let address, _, _) = link {
                Button("Open") { if let url = URL(string: address) { UIApplication.shared.open(url) } }
                Button("Copy") { UIPasteboard.general.string = address }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(verbatim: Self.message($0))
        }
    }

    private var title: String {
        switch asked {
        case .outside(_, nil, _): "Write a mail?"
        case .outside: "Open this address outside the app?"
        default: "This link is not opened"
        }
    }

    static func message(_ link: MarkdownLink) -> String {
        switch link {
        case .outside(let address, let host, let unusual):
            (host.map { "Host: \($0)\n" } ?? "")
                + (unusual ? "The host has letters that can look like another host's.\n" : "") + address
        case .refused(let address, let reason): "\(reason)\n\(address)"
        default: ""
        }
    }

    private func note(_ text: String) -> some View {
        Text(text).font(.footnote).foregroundStyle(Theme.textMuted)
    }

    private func load() async {
        let (project, path, text) = (self.project, self.path, self.text)
        let result = await Task.detached { Result { MarkdownPage(try project.markdown(path: path, text: text)) } }.value
        if Task.isCancelled { return }
        switch result {
        case .success(let now): (page, failure) = (now, nil)
        case .failure(let error): (page, failure) = (nil, describe(error))
        }
    }

    private func follow(_ link: MarkdownLink, _ scroll: ScrollViewProxy) {
        switch link {
        case .heading(let line):
            if let i = page?.blocks.firstIndex(where: { $0.line >= line }) {
                withAnimation { scroll.scrollTo(i, anchor: .top) }
            }
        case .file(let path, let heading):
            Task {
                let project = self.project
                let line = await Task.detached {
                    heading.flatMap { project.markdownHeading(path: path, heading: $0) }
                }.value
                shell.open(path, line: line)
            }
        case .outside, .refused:
            asked = link
        }
    }
}

private struct MarkdownBlockView: View {
    let project: LocalProject
    let block: MarkdownBlock
    let texts: [AttributedString]
    let follow: (MarkdownLink) -> Void

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            if block.indent > 0 { marker }
            VStack(alignment: .leading, spacing: 4) {
                content
                if block.cut {
                    Text("Not shown to its end. Edit shows all of it.")
                        .font(.footnote).foregroundStyle(Theme.textMuted)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        // Deeper than this a phone has no room left for the text.
        .padding(.leading, CGFloat(min(block.indent, 6)) * 14)
        .padding(.leading, CGFloat(min(block.quote, 6)) * 12)
        .overlay(alignment: .leading) {
            HStack(spacing: 9) {
                ForEach(0..<Int(min(block.quote, 6)), id: \.self) { _ in Theme.lineNumber.frame(width: 3) }
            }
            .accessibilityHidden(true)
        }
    }

    @ViewBuilder private var marker: some View {
        Group {
            if let task = block.task {
                Image(systemName: task ? "checkmark.square.fill" : "square")
                    .foregroundStyle(task ? Theme.accent : Theme.textMuted)
                    .accessibilityLabel(task ? "Done" : "Not done")
            } else {
                Text(block.marker ?? "").foregroundStyle(Theme.textMuted)
            }
        }
        .frame(minWidth: 18, alignment: .trailing)
    }

    @ViewBuilder private var content: some View {
        switch block.content {
        case .heading(let level, _):
            VStack(alignment: .leading, spacing: 4) {
                Text(texts[0])
                    .font([.title, .title2, .title3, .headline, .subheadline, .footnote][Int(min(max(level, 1), 6)) - 1])
                    .bold()
                if level < 3 { Theme.border.frame(height: 1) }
            }
            .padding(.top, level < 3 ? 10 : 4)
            .accessibilityAddTraits(.isHeader)
        case .paragraph:
            Text(texts[0])
        case .code(let language, _, _):
            VStack(alignment: .leading, spacing: 0) {
                if let language { Text(language).font(.caption).foregroundStyle(Theme.textMuted).padding([.top, .horizontal], 8) }
                source.padding(8)
            }
            .background(Theme.window, in: RoundedRectangle(cornerRadius: 6))
        case .html:
            VStack(alignment: .leading, spacing: 0) {
                Text("HTML, not run").font(.caption).foregroundStyle(Theme.textMuted).padding([.top, .horizontal], 8)
                source.foregroundStyle(Theme.textMuted).padding(8)
            }
            .overlay { RoundedRectangle(cornerRadius: 6).stroke(Theme.border) }
        case .table(let columns, _, let rows):
            table(columns, rows: rows.count)
        case .image(let path, let description, let link):
            MarkdownImage(project: project, path: path, description: description)
                .onTapGesture { if let link { follow(link) } }
                .accessibilityAddTraits(link == nil ? [] : .isLink)
        case .rule:
            Theme.border.frame(height: 2).padding(.vertical, 6).accessibilityHidden(true)
        }
    }

    private var source: some View {
        ScrollView(.horizontal) {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(texts.indices, id: \.self) { Text(texts[$0]) }
            }
            .font(Theme.mono(.footnote))
            .fixedSize()
        }
        .environment(\.layoutDirection, .leftToRight)
    }

    private func table(_ columns: [MarkdownAlign], rows: Int) -> some View {
        ScrollView(.horizontal) {
            Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
                ForEach(0...rows, id: \.self) { row in
                    GridRow {
                        ForEach(columns.indices, id: \.self) { column in
                            let align: HorizontalAlignment =
                                switch columns[column] {
                                case .left: .leading
                                case .center: .center
                                case .right: .trailing
                                }
                            CellWidth {
                                Text(texts[row * columns.count + column])
                                    .fontWeight(row == 0 ? .semibold : .regular)
                                    .multilineTextAlignment(align == .center ? .center : align == .trailing ? .trailing : .leading)
                            }
                            .padding(.horizontal, 10).padding(.vertical, 6)
                            .frame(maxWidth: .infinity, alignment: Alignment(horizontal: align, vertical: .top))
                            .gridColumnAlignment(align)
                        }
                    }
                    .background(row == 0 ? Theme.window : .clear)
                    Theme.border.frame(height: 1).gridCellUnsizedAxes(.horizontal)
                }
            }
            .overlay { Rectangle().stroke(Theme.border) }
        }
    }
}

/// A table cell as wide as its text, at most 260 points; a longer text wraps.
private struct CellWidth: Layout {
    private static let widest: CGFloat = 260

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let wide = subviews[0].sizeThatFits(.unspecified)
        return wide.width <= Self.widest ? wide : subviews[0].sizeThatFits(.init(width: Self.widest, height: nil))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews[0].place(at: bounds.origin, proposal: .init(bounds.size))
    }
}

/// An image of the project, decoded no larger than the screen needs.
private struct MarkdownImage: View {
    @Environment(\.displayScale) private var scale
    let project: LocalProject
    let path: String
    let description: String
    @State private var image: CGImage?
    @State private var failure: String?

    var body: some View {
        Group {
            if let image {
                Image(decorative: image, scale: scale).resizable().scaledToFit()
                    .frame(maxWidth: CGFloat(image.width) / scale, maxHeight: 600, alignment: .leading)
            } else {
                Text(failure.map { "\(description.isEmpty ? path : description) (\($0))" } ?? description)
                    .font(.footnote).foregroundStyle(Theme.textMuted)
                    .frame(minHeight: 44)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(description.isEmpty ? "Image \(path)" : description)
        .accessibilityAddTraits(.isImage)
        .task(id: path) {
            let (project, path, side) = (project, path, 720 * scale)
            let result = await Task.detached { Result { try Self.decode(project.markdownImage(path: path), side) } }.value
            switch result {
            case .success(let now): (image, failure) = (now, now == nil ? "damaged image" : nil)
            case .failure(let error): failure = describe(error)
            }
        }
    }

    private nonisolated static func decode(_ data: Data, _ side: CGFloat) -> CGImage? {
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true, kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: side,
        ]
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
    }
}
