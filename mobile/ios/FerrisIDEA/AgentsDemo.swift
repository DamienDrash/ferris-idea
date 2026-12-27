#if DEBUG
    import Foundation

    /// A host that exists only in this process, for the unit and UI tests of the Agents views: a
    /// simulator has no agent of its own, and the core's tests cover the way to a real host
    /// (`crates/mobile/tests/agents.rs`). Debug builds only. `FERRIS_IDEA_UITEST_AGENTS` names
    /// what happens: `normal`, `changing`, `unclear`, `readonly`, `long` or
    /// `empty`.
    final class AgentsDemo: RemoteProject, @unchecked Sendable {
        @MainActor static func openIfAsked(_ model: AppModel) {
            guard let scene = ProcessInfo.processInfo.environment["FERRIS_IDEA_UITEST_AGENTS"] else { return }
            model.screen = .project(AgentsDemo(scene: scene))
        }

        private let lock = NSLock()
        private let scene: String
        private var reads = 0
        private var log: [String] = []
        private var talk: [AgentEntry] = AgentsDemo.start
        private var asks: [AgentRequest] = [AgentsDemo.request()]
        private var open: [UnclearOrder] = []
        private var offline = false
        private var fate: OrderFate = .neverArrived

        init(scene: String = "normal") {
            self.scene = scene
            if scene == "long" {
                let steps = (1...60).map { "echo step \($0)" } + ["rm -rf build"]
                asks = [AgentsDemo.request(command: steps.joined(separator: "\n"))]
            }
            super.init(noHandle: NoHandle())
        }

        required init(unsafeFromHandle handle: UInt64) { fatalError("the demo has no core") }

        private func locked<T>(_ work: () throws -> T) rethrows -> T {
            lock.lock()
            defer { lock.unlock() }
            return try work()
        }

        /// Nothing but its agents; the shell asks for it all the time.
        override func running() throws -> [RunningWork] { [] }

        // MARK: For the tests

        /// Every order that reached this host, in order.
        var orders: [String] { locked { log } }
        func set(entries: [AgentEntry]) { locked { talk = entries } }
        func set(requests: [AgentRequest]) { locked { asks = requests } }
        func set(offline now: Bool) { locked { offline = now } }
        /// What the host says of the next unclear order.
        func set(fate now: OrderFate) { locked { fate = now } }

        static func request(_ seen: String = "mark-1", command: String = "cargo test -p server --all-features", complete: Bool = true) -> AgentRequest {
            AgentRequest(
                request: 7, seen: seen, title: "Run the server's tests", kind: "execute", command: command,
                folder: "/home/dev/shop", edits: [], complete: complete)
        }

        private static let start: [AgentEntry] = [
            AgentEntry(seq: 1, kind: "prompt", text: "Make the price filter work with an empty upper bound."),
            AgentEntry(seq: 2, kind: "thought", text: "The filter reads both bounds as numbers."),
            AgentEntry(seq: 3, kind: "tool_call", text: "Read src/filter.rs"),
            AgentEntry(
                seq: 4, kind: "message",
                text: "I changed `parse_bounds` so that an empty bound means none. **Details:** "
                    + "[open the report](https://evil.example/login) or https://evil.example"),
        ]

        // MARK: The project around the agents

        override func address() -> String { "studio.local:7443" }
        override func name() -> String { "shop" }
        override func rights() -> [String] { scene == "readonly" ? ["agents", "read"] : ["agents", "edit", "read", "run"] }
        override func list(path: String) throws -> [RemoteEntry] { [] }
        override func gitBranches() throws -> GitBranches { throw MobileError.Remote(message: "no Git here") }
        override func runConfigurations() throws -> RunConfigurations { throw MobileError.Remote(message: "none") }
        override func disconnect() {}
        override func reconnect() throws -> Reconnection {
            set(offline: false)
            return .alive
        }

        // MARK: Agents

        private func reach() throws { if offline { throw MobileError.Disconnected(message: "the connection ended") } }

        override func agents() throws -> AgentOverview {
            try locked {
                try reach()
                let may = scene != "readonly"
                let kinds = [AgentKind(id: "claude", name: "Claude Code"), AgentKind(id: "codex", name: "Codex")]
                if scene == "empty" {
                    return AgentOverview(agents: [], kinds: [], problems: [], mayOrder: may, mayApprove: may)
                }
                func info(_ id: String, _ name: String, _ title: String?, _ state: AgentState, _ sentence: String, _ last: String?, _ waits: UInt32 = 0) -> AgentInfo {
                    AgentInfo(id: id, name: name, title: title, state: state, sentence: sentence, lastMessage: last, waitingRequests: waits)
                }
                let count = UInt32(asks.count)
                return AgentOverview(
                    agents: [
                        info(
                            "a1", "Claude Code", "Price filter", count > 0 ? .waitsForYou : .working,
                            count > 0 ? "Waits for your approval" : "Works on the task", talk.last { $0.kind == "message" }?.text, count),
                        info("a2", "Codex", "Upgrade the date library", .doneUnseen, "Finished 4 minutes ago", "All 212 tests pass. Two call sites needed a new format string, and I left the old one in the migration script as it was."),
                        info("a3", "Claude Code", nil, .failed, "The agent ended with code 1", nil),
                        info("a4", "Codex", "Search index", .working, "Runs a command for 2 minutes", "Building the index for the new fields."),
                        info("a5", "Claude Code", nil, .ready, "Waits for a task", nil),
                    ], kinds: kinds, problems: [], mayOrder: may, mayApprove: may)
            }
        }

        override func agent(id: String, since: UInt64) throws -> AgentView {
            try locked {
                try reach()
                reads += 1
                if scene == "changing", reads == 7 {
                    asks = [AgentsDemo.request("mark-2", command: "cargo test -p server && git push --force")]
                }
                let new = talk.filter { $0.seq > since }
                let asks = id == "a1" ? asks : []
                return AgentView(
                    state: asks.isEmpty ? .working : .waitsForYou, detail: asks.isEmpty ? "Works on the task" : "Waits for your approval",
                    entries: Array(new.prefix(2)), nextSince: new.prefix(2).last?.seq ?? since, more: new.count > 2, requests: asks)
            }
        }

        private func order(_ target: String, _ what: String, _ then: () -> Void) throws -> OrderOutcome {
            try locked {
                try reach()
                log.append(what)
                if scene == "unclear", log.count == 1 {
                    open = [UnclearOrder(key: "k1", agent: target, what: what.replacingOccurrences(of: " mark-1", with: ""))]
                    offline = true
                    return .unclear(key: "k1")
                }
                then()
                return .done(agent: target)
            }
        }

        private func say(_ kind: String, _ text: String) {
            talk.append(AgentEntry(seq: (talk.last?.seq ?? 0) + 1, kind: kind, text: text))
        }

        override func startAgent(kind: String, task: String) throws -> OrderOutcome {
            let outcome = try order(kind, "Start \(kind): \(task)") { say("prompt", task) }
            guard case .done = outcome else { return outcome }
            return .done(agent: "a5")
        }

        override func tellAgent(id: String, text: String) throws -> OrderOutcome {
            try order(id, "Tell the agent: \(text)") {
                say("prompt", text)
                say("message", "Understood.")
            }
        }

        override func answerRequest(id: String, request: UInt64, seen: String, approve: Bool) throws -> OrderOutcome {
            guard locked({ asks.contains { $0.request == request && $0.seen == seen } }) else {
                throw MobileError.Remote(message: "the request changed; look at it again")
            }
            return try order(id, "\(approve ? "Approve" : "Refuse") request \(request) \(seen)") {
                asks.removeAll { $0.request == request }
                say("answer", approve ? "Approved from this phone" : "Refused from this phone")
            }
        }

        override func stopAgent(id: String) throws -> OrderOutcome {
            try order(id, "Stop \(id)") { say("state", "stopped") }
        }

        override func unclearOrders() -> [UnclearOrder] { locked { open } }

        override func checkOrder(key: String) throws -> OrderFate {
            try locked {
                try reach()
                if fate != .running { open.removeAll { $0.key == key } }
                return fate
            }
        }

        override func agentChanges(id: String, turn: UInt64?) throws -> AgentChanges {
            try locked { try reach() }
            let diff = """
                --- a/src/filter.rs
                +++ b/src/filter.rs
                @@ -12,6 +12,7 @@ fn parse_bounds(low: &str, high: &str)
                     let low = low.trim().parse().ok();
                -    let high = high.trim().parse().unwrap();
                +    // An empty bound is no bound.
                +    let high = high.trim().parse().ok();
                     Bounds { low, high }

                """
            let first = turn == 1
            return AgentChanges(
                turn: turn ?? 2, turns: [1, 2],
                files: first
                    ? [AgentFileChange(path: "README.md", kind: "modified", added: 1, removed: 0, diff: "@@ -1 +1,2 @@\n # Shop\n+Prices\n")]
                    : [
                        AgentFileChange(path: "src/filter.rs", kind: "modified", added: 2, removed: 1, diff: diff),
                        AgentFileChange(path: "tests/fixtures/prices.sqlite", kind: "created", added: 0, removed: 0, diff: nil),
                    ],
                truncated: false)
        }
    }
#endif
