import SwiftUI

/// An agent whose page is open.
struct OpenedAgent: Hashable, Identifiable {
    let id: String
    let name: String
}

/// The agents of a project and the orders given to them (SPEC-0326 behaviours 70, 72 and 73). It
/// lives as long as the tool window, so a text, a note or an unclear order survives leaving a page.
@MainActor
final class AgentDesk: ObservableObject {
    /// Something to tell the person about an agent, or about a kind that was to start.
    struct Note: Equatable, Identifiable {
        let target: String
        let text: String
        var id: String { target }
    }

    let project: RemoteProject
    @Published private(set) var overview: AgentOverview?
    @Published private(set) var error: String?
    /// The last answer or failure of the host; `nil` before the first.
    @Published private(set) var connected: Bool?
    @Published private(set) var unclear: [UnclearOrder] = []
    @Published private(set) var notes: [Note] = []
    /// What is typed for each agent and not known to have arrived.
    @Published var drafts: [String: String] = [:]
    @Published var newTask = ""
    @Published private(set) var sending: Set<String> = []
    @Published private(set) var checking: Set<String> = []
    @Published var opened: OpenedAgent?
    /// The agent and the text of each unclear order that carried one.
    private var sent: [String: (agent: String, text: String)] = [:]
    private var reading = false

    init(project: RemoteProject) { self.project = project }

    var mayOrder: Bool { overview?.mayOrder ?? false }
    var mayApprove: Bool { overview?.mayApprove ?? false }

    func name(of target: String) -> String {
        overview?.agents.first { $0.id == target }?.name
            ?? overview?.kinds.first { $0.id == target }?.name ?? target
    }

    /// Nothing more goes to an agent while an order runs or its end is not known.
    func blocked(_ target: String) -> Bool {
        sending.contains(target) || unclear.contains { $0.agent == target }
    }

    /// A call off the main thread; it also tells whether the host is there.
    func ask<T: Sendable>(_ work: @escaping @Sendable (RemoteProject) throws -> T) async throws -> T {
        let project = self.project
        do {
            let value = try await Task.detached(priority: .userInitiated) { try work(project) }.value
            connected = true
            return value
        } catch {
            if case MobileError.Disconnected = error { connected = false }
            throw error
        }
    }

    func refresh() async {
        guard !reading else { return }
        reading = true
        defer { reading = false }
        do {
            let (now, open) = try await ask { (try $0.agents(), $0.unclearOrders()) }
            overview = now
            unclear = open
            error = nil
        } catch {
            self.error = AgentDesk.words(error, reading: true)
        }
    }

    /// The core's own text, but for a lost connection.
    static func words(_ error: Error, reading: Bool = false) -> String {
        guard case MobileError.Disconnected = error else { return describe(error) }
        return reading ? "Not connected." : "Not connected. Nothing was sent."
    }

    func note(_ target: String, _ text: String?) {
        notes.removeAll { $0.target == target }
        if let text { notes.append(Note(target: target, text: text)) }
    }

    // MARK: Orders

    /// Sends one order. A second tap while it runs, or while an earlier one is unclear, sends nothing.
    private func order(
        _ target: String, _ work: @escaping @Sendable (RemoteProject) throws -> OrderOutcome
    ) async -> OrderOutcome? {
        guard !blocked(target) else { return nil }
        sending.insert(target)
        defer { sending.remove(target) }
        note(target, nil)
        do {
            let (outcome, open) = try await ask { (try work($0), $0.unclearOrders()) }
            unclear = open
            if case .unclear = outcome { connected = false }
            return outcome
        } catch {
            note(target, AgentDesk.words(error))
            return nil
        }
    }

    func tell(_ agent: String) async {
        let text = drafts[agent] ?? ""
        guard !text.isBlank else { return }
        switch await order(agent, { try $0.tellAgent(id: agent, text: text) }) {
        case .done: forget(agent, text)
        case .unclear(let key): sent[key] = (agent, text)
        case .startedWithoutTask, nil: break
        }
    }

    /// Starts an agent with its task; `true` once the sheet has nothing more to say.
    func start(_ kind: String) async -> Bool {
        let task = newTask
        guard !task.isBlank else { return false }
        guard let outcome = await order(kind, { try $0.startAgent(kind: kind, task: task) }) else { return false }
        switch outcome {
        case .done(let agent):
            newTask = ""
            open(agent, kind: kind)
        case .startedWithoutTask(let agent, let reason):
            hand(task, to: agent)
            note(agent, "The agent runs, but did not get its task: \(reason)")
            open(agent, kind: kind)
        case .unclear(let key):
            // The start itself is unclear, or the agent runs and only its task is.
            guard let agent = unclear.first(where: { $0.key == key })?.agent, agent != kind else { break }
            hand(task, to: agent)
            sent[key] = (agent, task)
            open(agent, kind: kind)
        }
        return true
    }

    /// `true` when the host carried it out.
    func stop(_ agent: String) async -> Bool {
        if case .done = await order(agent, { try $0.stopAgent(id: agent) }) { return true }
        return false
    }

    /// Answers exactly `request`, with the mark it was shown with. `true` when it was carried out.
    func answer(_ agent: String, _ request: AgentRequest, approve: Bool) async -> Bool {
        guard !approve || (mayApprove && request.complete) else { return false }
        let outcome = await order(agent) {
            try $0.answerRequest(id: agent, request: request.request, seen: request.seen, approve: approve)
        }
        if case .done = outcome { return true }
        return false
    }

    private func open(_ agent: String, kind: String) {
        opened = OpenedAgent(id: agent, name: name(of: kind))
    }

    private func hand(_ task: String, to agent: String) {
        drafts[agent] = task
        newTask = ""
    }

    /// The text arrived; what was typed since stays.
    private func forget(_ agent: String, _ text: String) {
        if drafts[agent] == text { drafts[agent] = nil }
    }

    // MARK: Unclear orders

    /// After a reconnection the host is asked about every one; none is sent again.
    func checkAll() async {
        let open = (try? await ask { $0.unclearOrders() }) ?? []
        unclear = open
        for order in open { await check(order) }
    }

    func check(_ order: UnclearOrder) async {
        guard checking.insert(order.key).inserted else { return }
        defer { checking.remove(order.key) }
        do {
            while true {
                let (fate, open) = try await ask { (try $0.checkOrder(key: order.key), $0.unclearOrders()) }
                unclear = open
                if case .running = fate {
                    note(order.agent, "\(order.what): Still running.")
                    try await Task.sleep(for: .seconds(2))
                    continue
                }
                settled(order, fate)
                return
            }
        } catch is CancellationError {
        } catch {
            note(order.agent, AgentDesk.words(error, reading: true))
        }
    }

    private func settled(_ order: UnclearOrder, _ fate: OrderFate) {
        let was = sent.removeValue(forKey: order.key)
        let said: String
        switch fate {
        case .done:
            if let was { forget(was.agent, was.text) }
            let started = overview?.kinds.contains { $0.id == order.agent } == true
            said = started
                ? "It arrived. Look whether the new agent has its task; your text is kept." : "It arrived."
        case .refused(let reason): said = reason
        case .running: return
        case .neverArrived: said = "It did not arrive and will not run. Send it again?"
        case .unknown: said = "The host was started again. Look at the agent."
        }
        note(order.agent, "\(order.what): \(said)")
    }
}

/// One agent's page: its transcript and the request on screen (behaviour 71).
@MainActor
final class AgentPage: ObservableObject {
    /// Entries kept; older ones are dropped, and the page says so.
    static let kept = 1000

    let desk: AgentDesk
    let id: String
    @Published private(set) var state: AgentState?
    @Published private(set) var detail = ""
    @Published private(set) var entries: [AgentEntry] = []
    @Published private(set) var older = false
    @Published private(set) var error: String?
    /// The request on screen. A poll never puts another in its place: it only closes it.
    @Published private(set) var shown: AgentRequest?
    /// The request that was on screen no longer waits as shown, and another one does.
    @Published private(set) var changed = false
    @Published private(set) var waiting: [AgentRequest] = []
    private var reading = false
    /// Counts answers, so that a poll begun before one does not bring its request back.
    private var answers = 0

    init(desk: AgentDesk, id: String) {
        self.desk = desk
        self.id = id
    }

    func refresh() async {
        guard !reading else { return }
        reading = true
        defer { reading = false }
        let id = self.id
        do {
            var more = true
            while more, !Task.isCancelled {
                // The newest entry is read again: a message grows under its number.
                let since = (entries.last?.seq).map { $0 - 1 } ?? 0
                let before = answers
                let view = try await desk.ask { try $0.agent(id: id, since: since) }
                let last = entries.last?.seq ?? 0
                merge(view.entries)
                state = view.state
                detail = view.detail
                if before == answers { show(view.requests) }
                // Without progress there is nothing more to get.
                more = view.more && (entries.last?.seq ?? 0) > last
            }
            error = nil
        } catch {
            self.error = AgentDesk.words(error, reading: true)
        }
    }

    private func merge(_ new: [AgentEntry]) {
        guard let first = new.first else { return }
        var all = entries
        while let last = all.last, last.seq >= first.seq { all.removeLast() }
        all += new
        if all.count > AgentPage.kept {
            all.removeFirst(all.count - AgentPage.kept)
            older = true
        }
        if all != entries { entries = all }
    }

    private func show(_ requests: [AgentRequest]) {
        waiting = requests
        if let shown {
            // Every word and the mark must still be the same.
            if requests.contains(shown) { return }
            self.shown = nil
            changed = !requests.isEmpty
        } else if changed {
            changed = !requests.isEmpty
        } else {
            shown = requests.first
        }
    }

    /// The person looks at the changed request.
    func look() {
        shown = waiting.first
        changed = false
    }

    /// Answers `request` only while it is the one on screen.
    func answer(_ request: AgentRequest, approve: Bool) async {
        guard request == shown else { return }
        answers += 1
        let done = await desk.answer(id, request, approve: approve)
        answers += 1
        if done { shown = nil }
        await refresh()
    }

    func stop() async {
        if await desk.stop(id) { await refresh() }
    }

    func tell() async {
        await desk.tell(id)
        await refresh()
    }
}

extension AgentState {
    /// What the state is called; its icon goes with it, never a colour alone.
    var said: String {
        switch self {
        case .waitsForYou: "Waits for you"
        case .doneUnseen: "Done, not looked at yet"
        case .failed: "Failed"
        case .working: "Working"
        case .ready: "Ready"
        case .ended: "Ended"
        }
    }

    var icon: String {
        switch self {
        case .waitsForYou: "agent.waits"
        case .doneUnseen: "agent.done"
        case .failed: "agent.failed"
        case .working: "agent.working"
        case .ready: "agent.ready"
        case .ended: "agent.ended"
        }
    }
}

extension String {
    var isBlank: Bool { allSatisfy(\.isWhitespace) }
}
