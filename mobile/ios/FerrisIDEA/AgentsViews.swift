import SwiftUI

// Every word of an agent goes through `Text(verbatim:)`: no Markdown, no link (SPEC-0326
// behaviour 75).

/// The Agents tool window with the project's one list, which the state cell counts from too.
struct AgentsHost: View {
    @EnvironmentObject private var shell: Shell

    var body: some View { if let agents = shell.agents { AgentsView(desk: agents) } }
}

/// The Agents tool window: who runs, who waits for the person, and a new task (behaviour 70).
struct AgentsView: View {
    @ObservedObject var desk: AgentDesk
    @State private var starting = false

    var body: some View {
        PanelList {
            if desk.connected == false || desk.error != nil { AgentLinkRow(desk: desk) }
            ForEach(desk.unclear, id: \.key) { UnclearBanner(desk: desk, order: $0) }
            ForEach(desk.notes) { AgentNote(desk: desk, note: $0) }
            if let overview = desk.overview {
                newTask(overview)
                if overview.agents.isEmpty {
                    Text("No agents run in this project.").foregroundStyle(Theme.textMuted)
                }
                ForEach(overview.agents, id: \.id) { agent in
                    Button { desk.opened = OpenedAgent(id: agent.id, name: agent.name) } label: { AgentRow(agent: agent) }
                        .buttonStyle(.plain)
                        .accessibilityIdentifier("agent \(agent.id)")
                }
                ForEach(overview.problems, id: \.self) { problem in
                    Label { Text(verbatim: problem) } icon: { Icon("problem.warning") }.font(.footnote)
                }
            } else if desk.error == nil {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .toolPage("Agents")
        .refreshable { await desk.refresh() }
        .agentPoll(desk, every: 5) { await desk.refresh() }
        .navigationDestination(item: $desk.opened) { AgentPageView(desk: desk, agent: $0) }
        .sheet(isPresented: $starting) { NewTaskView(desk: desk) }
    }

    @ViewBuilder private func newTask(_ overview: AgentOverview) -> some View {
        if overview.kinds.isEmpty {
            Text("No agent is set up on the host. Add one in Ferris IDEA there.")
        } else {
            VStack(alignment: .leading, spacing: 4) {
                Button { starting = true } label: {
                    HStack(spacing: 8) {
                        Icon("add")
                        Text("New task")
                    }
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(!overview.mayOrder)
                .opacity(overview.mayOrder ? 1 : 0.4)
                if !overview.mayOrder { MayNotOrder() }
            }
        }
    }
}

private struct MayNotOrder: View {
    var body: some View {
        Text("This device may not give agents tasks: it needs the right run.")
            .font(.footnote).foregroundStyle(Theme.textMuted)
    }
}

private struct AgentRow: View {
    let agent: AgentInfo

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(agent.state.icon, size: 20)
            VStack(alignment: .leading, spacing: 3) {
                HStack(alignment: .firstTextBaseline) {
                    Text(verbatim: agent.name).bold()
                    Spacer(minLength: 8)
                    if agent.waitingRequests > 0 {
                        Text(verbatim: "\(agent.waitingRequests)")
                            .font(.caption.bold()).foregroundStyle(Theme.onAccent)
                            .padding(.horizontal, 8).padding(.vertical, 2)
                            .background(Theme.accent, in: Capsule())
                    }
                }
                Text(agent.state.said).font(.subheadline).bold(agent.state == .waitsForYou || agent.state == .failed)
                if let title = agent.title { Text(verbatim: title).font(.subheadline) }
                if !agent.sentence.isEmpty {
                    Text(verbatim: agent.sentence).font(.footnote).foregroundStyle(Theme.textMuted)
                }
                if let last = agent.lastMessage {
                    Text(verbatim: last).font(.footnote).foregroundStyle(Theme.textMuted).lineLimit(2)
                }
            }
        }
        .frame(maxWidth: .infinity, minHeight: 44, alignment: .topLeading)
        .contentShape(Rectangle())
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(agent.name), \(agent.state.said), \(agent.sentence)"))
        .accessibilityValue(Text(verbatim: spoken))
        .accessibilityAddTraits(.isButton)
    }

    private var spoken: String {
        let waiting = switch agent.waitingRequests {
        case 0: ""
        case 1: "1 request waits"
        default: "\(agent.waitingRequests) requests wait"
        }
        return [waiting, agent.title ?? "", agent.lastMessage ?? ""].filter { !$0.isEmpty }.joined(separator: ". ")
    }
}

/// Lost, too old or refusing: what the host last said, and Reconnect where that helps.
private struct AgentLinkRow: View {
    @EnvironmentObject private var model: AppModel
    @ObservedObject var desk: AgentDesk
    var error: String?

    var body: some View {
        if desk.connected == false {
            HStack {
                Icon("offline")
                Text("Not connected.")
                Spacer(minLength: 8)
                Button("Reconnect") { Task { await model.reconnect() } }
                    .buttonStyle(PanelButton()).disabled(model.busy)
            }
        } else if let error = error ?? desk.error {
            Text(verbatim: error).foregroundStyle(Theme.error)
        }
    }
}

/// An order whose end is not known (behaviour 73).
private struct UnclearBanner: View {
    @ObservedObject var desk: AgentDesk
    let order: UnclearOrder

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Icon("problem.warning")
            Text(verbatim: "Not known whether this arrived: \(order.what)").font(.footnote)
            Spacer(minLength: 8)
            if desk.checking.contains(order.key) {
                ProgressView().frame(minWidth: 44, minHeight: 44).accessibilityLabel("Asking the host")
            } else {
                Button("Check") { Task { await desk.check(order) } }.buttonStyle(PanelButton())
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("unclear")
    }
}

private struct AgentNote: View {
    @ObservedObject var desk: AgentDesk
    let note: AgentDesk.Note

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Icon("problem.info")
            Text(verbatim: note.text).font(.footnote).accessibilityIdentifier("agent-note")
            Spacer(minLength: 8)
            Button { desk.note(note.target, nil) } label: { Icon("close").button() }
                .buttonStyle(.plain).accessibilityLabel("Dismiss")
        }
    }
}

private struct NewTaskView: View {
    @ObservedObject var desk: AgentDesk
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: String?
    @FocusState private var typing: Bool

    private var kinds: [AgentKind] { desk.overview?.kinds ?? [] }
    private var kind: String? { chosen ?? kinds.first?.id }

    var body: some View {
        NavigationStack {
            PanelList {
                Picker("Agent", selection: Binding(get: { kind }, set: { chosen = $0 })) {
                    ForEach(kinds, id: \.id) { Text(verbatim: $0.name).tag(Optional($0.id)) }
                }
                TextField("What is to be done?", text: $desk.newTask, axis: .vertical)
                    .lineLimit(4...12).focused($typing)
                    .accessibilityIdentifier("new-task")
                if let kind {
                    ForEach(desk.unclear.filter { $0.agent == kind }, id: \.key) { UnclearBanner(desk: desk, order: $0) }
                    ForEach(desk.notes.filter { $0.target == kind }) { AgentNote(desk: desk, note: $0) }
                    let runs = desk.sending.contains(kind)
                    Button(runs ? "Starting…" : "Start") {
                        typing = false
                        Task { if await desk.start(kind) { dismiss() } }
                    }
                    .buttonStyle(PanelButton(primary: true))
                    .disabled(desk.blocked(kind) || desk.newTask.isBlank)
                }
            }
            .navigationTitle("New task")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
        }
    }
}

/// One agent: the request that waits on top, the transcript, and a field for a reply.
private struct AgentPageView: View {
    @EnvironmentObject private var shell: Shell
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.dynamicTypeSize) private var typeSize
    @ObservedObject var desk: AgentDesk
    let agent: OpenedAgent
    @StateObject private var page: AgentPage
    @State private var stopping = false
    @State private var showingChanges = false
    @FocusState private var typing: Bool

    init(desk: AgentDesk, agent: OpenedAgent) {
        self.desk = desk
        self.agent = agent
        _page = StateObject(wrappedValue: AgentPage(desk: desk, id: agent.id))
    }

    var body: some View {
        GeometryReader { area in
            VStack(spacing: 0) {
                // Little room: the request has it alone, so that it can be read before the answer.
                let half = shell.place.upright && !shell.whole
                let alone = page.shown != nil && !typing && (height == .compact || typeSize.isAccessibilitySize || half)
                if !(alone && height == .compact) { status }
                banners
                if let request = page.shown, !typing {
                    AtMost(limit: alone ? .infinity : area.size.height * 0.6) {
                        RequestCard(
                            request: request, count: page.waiting.count, mayApprove: desk.mayApprove,
                            locked: desk.blocked(agent.id)
                        ) { approve in Task { await page.answer(request, approve: approve) } }
                        .id(request.seen)
                    }
                    .layoutPriority(1)
                    if alone { Spacer(minLength: 0) }
                } else if page.changed {
                    changedRequest
                }
                if !alone {
                    transcript
                    reply
                }
            }
        }
        .background(Theme.island)
        .toolPage(agent.name)
        .agentPoll(desk, every: 2) { await page.refresh() }
        .navigationDestination(isPresented: $showingChanges) { AgentChangesView(desk: desk, agent: agent.id) }
        .confirmationDialog("Stop this agent?", isPresented: $stopping, titleVisibility: .visible) {
            Button("Stop", role: .destructive) { Task { await page.stop() } }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var status: some View {
        HStack(spacing: 8) {
            if let state = page.state {
                HStack(spacing: 8) {
                    Icon(state.icon)
                    VStack(alignment: .leading) {
                        Text(state.said).font(.subheadline)
                        if !page.detail.isEmpty {
                            Text(verbatim: page.detail).font(.caption).foregroundStyle(Theme.textMuted).lineLimit(2)
                        }
                    }
                }
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("agent-state")
            }
            Spacer(minLength: 0)
            Button("Changes") { showingChanges = true }.buttonStyle(PanelButton())
            let may = desk.mayOrder && !desk.blocked(agent.id) && page.state != .ended
            Button { stopping = true } label: { Icon("stop").button() }
                .buttonStyle(.plain).accessibilityLabel("Stop the agent")
                .disabled(!may).opacity(may ? 1 : 0.4)
        }
        .padding(.leading, 12).padding(.trailing, 4)
        .frame(minHeight: 48)
        .fixedSize(horizontal: false, vertical: true)
        .layoutPriority(2)
        .dynamicTypeSize(barSizes)
        .overlay(alignment: .bottom) { Theme.border.frame(height: 1) }
    }

    @ViewBuilder private var banners: some View {
        VStack(alignment: .leading, spacing: 4) {
            AgentLinkRow(desk: desk, error: page.error)
            ForEach(desk.unclear.filter { $0.agent == agent.id }, id: \.key) { UnclearBanner(desk: desk, order: $0) }
            ForEach(desk.notes.filter { $0.target == agent.id }) { AgentNote(desk: desk, note: $0) }
        }
        .padding(.horizontal, 12)
        .fixedSize(horizontal: false, vertical: true)
        .layoutPriority(2)
        .dynamicTypeSize(barSizes)
    }

    private var changedRequest: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top, spacing: 8) {
                Icon("problem.warning")
                Text("The request changed. Look at it again.").bold()
            }
            Button("Show the request") { page.look() }.buttonStyle(PanelButton())
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .overlay(alignment: .bottom) { Theme.border.frame(height: 1) }
    }

    private var transcript: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 12) {
                if page.older {
                    Text("Older entries are not shown.").font(.caption).foregroundStyle(Theme.textMuted)
                }
                ForEach(page.entries, id: \.seq) { EntryView(entry: $0) }
            }
            .padding(12)
        }
        .defaultScrollAnchor(.bottom)
        .scrollDismissesKeyboard(.interactively)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    @ViewBuilder private var reply: some View {
        Group {
            if desk.mayOrder {
                HStack(alignment: .bottom, spacing: 8) {
                    TextField(
                        "Task or reply", text: Binding(get: { desk.drafts[agent.id] ?? "" }, set: { desk.drafts[agent.id] = $0 }),
                        axis: .vertical
                    )
                    .lineLimit(1...4)
                    .focused($typing)
                    .padding(.horizontal, 10).padding(.vertical, 8)
                    .frame(minHeight: 44)
                    .background(Theme.editorBackground, in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
                    .overlay { RoundedRectangle(cornerRadius: Tokens.radiusControl).stroke(Theme.border) }
                    .accessibilityIdentifier("agent-reply")
                    Button(desk.sending.contains(agent.id) ? "Sending…" : "Send") {
                        typing = false
                        Task { await page.tell() }
                    }
                    .buttonStyle(PanelButton(primary: true))
                    .disabled(desk.blocked(agent.id) || (desk.drafts[agent.id] ?? "").isBlank)
                }
            } else {
                MayNotOrder().frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 8)
        .background(Theme.window)
        .overlay(alignment: .top) { Theme.border.frame(height: 1) }
    }
}

/// One entry of the transcript, as text.
private struct EntryView: View {
    let entry: AgentEntry

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let who { Text(verbatim: who).font(.caption).foregroundStyle(Theme.textMuted) }
            Text(verbatim: entry.text)
                .font(entry.kind == "message" || entry.kind == "prompt" ? .body : .footnote)
                .foregroundStyle(entry.kind == "message" || entry.kind == "prompt" ? Theme.text : Theme.textMuted)
                .textSelection(.enabled)
        }
        .padding(entry.kind == "prompt" ? 10 : 0)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            entry.kind == "prompt" ? Theme.selectionInactive : .clear,
            in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
        .accessibilityElement(children: .combine)
    }

    private var who: String? {
        switch entry.kind {
        case "message": nil
        case "prompt": "Task"
        case "tool_call": "Tool"
        default: entry.kind.prefix(1).uppercased() + entry.kind.dropFirst().replacingOccurrences(of: "_", with: " ")
        }
    }
}

/// The request as it is, whole: what is approved is what stands here (behaviours 71, 72, 75).
struct RequestCard: View {
    let request: AgentRequest
    let count: Int
    let mayApprove: Bool
    let locked: Bool
    let answer: (Bool) -> Void

    @Environment(\.verticalSizeClass) private var height
    /// All of it has been on screen; until then it cannot be approved.
    @State private var read = false

    var body: some View {
        // Beside the words when the phone lies on its side: they need the height.
        let layout = height == .compact
            ? AnyLayout(HStackLayout(alignment: .top, spacing: 12)) : AnyLayout(VStackLayout(alignment: .leading, spacing: 10))
        layout {
            // As high as its words, and scrolled when they need more room than there is.
            ViewThatFits(in: .vertical) {
                words.onAppear { read = true }
                scrolled
            }
            VStack(alignment: .leading, spacing: 10) {
                if let why { Text(why).font(.footnote) }
                HStack(spacing: 10) {
                    Button("Refuse") { answer(false) }.buttonStyle(PanelButton(wide: true)).disabled(locked)
                    Button("Approve") { answer(true) }
                        .buttonStyle(PanelButton(primary: true, wide: true))
                        .disabled(locked || why != nil)
                }
            }
            .dynamicTypeSize(barSizes)
            .frame(maxWidth: height == .compact ? 300 : nil)
        }
        .padding(12)
        .background(Theme.popup)
        .overlay(alignment: .bottom) { Theme.border.frame(height: 1) }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("request")
    }

    /// Why it cannot be approved now.
    private var why: String? {
        if !request.complete { return "Not shown in full here. Approve it in the Ferris IDEA window, or refuse it." }
        if !mayApprove { return "This device may not approve: it needs the rights edit and run." }
        return read ? nil : "Scroll to its end to approve."
    }

    private var scrolled: some View {
        GeometryReader { room in
            ScrollView {
                words.background {
                    GeometryReader { all in
                        // Its lower edge has come into the room there is.
                        let end = all.frame(in: .named("request")).maxY <= room.size.height + 4
                        Color.clear.onChange(of: end, initial: true) { if end { read = true } }
                    }
                }
            }
            .coordinateSpace(.named("request"))
            .scrollIndicatorsFlash(onAppear: true)
        }
        .accessibilityIdentifier("request-words")
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 8) {
            if count > 1 { Text("1 of \(count) requests").font(.caption).foregroundStyle(Theme.textMuted) }
            Text(verbatim: request.title).bold()
            if !request.kind.isEmpty { Text(verbatim: "Kind: \(request.kind)").font(.footnote).foregroundStyle(Theme.textMuted) }
            if let command = request.command { block("Command", command) }
            if let folder = request.folder { block("Folder", folder) }
            ForEach(Array(request.edits.enumerated()), id: \.offset) { _, edit in
                block("File", edit.path)
                if let old = edit.oldText { block("Old text", old) }
                block(edit.oldText == nil ? "Text" : "New text", edit.newText)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func block(_ title: String, _ text: String) -> some View {
        let lines = text.split(separator: "\n", omittingEmptySubsequences: false).count
        return VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: lines > 1 ? "\(title), \(lines) lines" : title).font(.caption).foregroundStyle(Theme.textMuted)
            Text(verbatim: text)
                .font(Theme.mono(.footnote)).foregroundStyle(Theme.editorText)
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Theme.editorBackground, in: RoundedRectangle(cornerRadius: Tokens.radiusSelection))
        }
        .accessibilityElement(children: .combine)
    }
}

/// As high as its content, but never higher than `limit`.
private struct AtMost: Layout {
    let limit: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let ideal = subviews[0].sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
        return CGSize(width: proposal.width ?? ideal.width, height: min(ideal.height, limit, proposal.height ?? limit))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

/// A button as the desktop's: filled with the accent when it is the first choice, else outlined.
struct PanelButton: ButtonStyle {
    @Environment(\.isEnabled) private var enabled
    var primary = false
    var wide = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.subheadline.weight(primary ? .semibold : .regular))
            .foregroundStyle(primary ? Theme.onAccent : Theme.text)
            .padding(.horizontal, 14).padding(.vertical, 8)
            .frame(maxWidth: wide ? .infinity : nil, minHeight: 44)
            .background(primary ? Theme.accent : .clear, in: RoundedRectangle(cornerRadius: Tokens.radiusControl))
            .overlay { if !primary { RoundedRectangle(cornerRadius: Tokens.radiusControl).stroke(Theme.textMuted.opacity(0.5)) } }
            .contentShape(Rectangle())
            .opacity(enabled ? (configuration.isPressed ? 0.7 : 1) : 0.4)
    }
}

extension View {
    /// Reads again every few seconds while the Agents window is on screen and the app in front;
    /// after a reconnection it asks what became of the unclear orders.
    fileprivate func agentPoll(_ desk: AgentDesk, every seconds: Int, _ read: @escaping () async -> Void) -> some View {
        modifier(AgentPoll(desk: desk, seconds: seconds, read: read))
    }
}

private struct AgentPoll: ViewModifier {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @Environment(\.scenePhase) private var phase
    let desk: AgentDesk
    let seconds: Int
    let read: () async -> Void

    func body(content: Content) -> some View {
        content
            .task(id: shell.tool == .agents && phase == .active) {
                guard shell.tool == .agents, phase == .active else { return }
                while !Task.isCancelled {
                    await read()
                    try? await Task.sleep(for: .seconds(seconds))
                }
            }
            .onReceive(desk.$connected) { now in
                if let now, now != model.connected { model.connected = now }
            }
            .onChange(of: model.reconnects) {
                Task {
                    await desk.checkAll()
                    await read()
                }
            }
    }
}
