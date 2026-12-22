import Foundation

/// An editor's text on the screen and how much of it the core has.
///
/// One handover runs at a time, so an older text never arrives after a newer one, and a text counts
/// as handed over only once the core has it: a save that comes meanwhile waits for it.
@MainActor
final class TypedText: ObservableObject {
    @Published var text = ""
    private var sent = ""
    private var running: Task<Bool, Never>?

    /// The core does not have all of the text yet.
    var pending: Bool { text != sent }

    /// Shows a text that came from the core.
    func show(_ now: String) {
        sent = now
        text = now
    }

    /// Hands over what was typed, through `send`: the text it was typed on and the new text; it
    /// returns the text the core has then. `true` when the core has all of it. A handover that has
    /// begun ends, even when the caller is cancelled.
    @discardableResult
    func flush(_ send: @escaping (_ base: String, _ text: String) async -> String?) async -> Bool {
        while let running { _ = await running.value }
        guard pending else { return true }
        let task = Task { () -> Bool in
            defer { running = nil }
            while pending {
                let typed = text
                guard let now = await send(sent, typed) else { return false }
                sent = typed
                if now != typed, text == typed { show(now) }
            }
            return true
        }
        running = task
        return await task.value
    }
}
