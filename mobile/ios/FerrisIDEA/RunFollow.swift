import Foundation

/// What the Run tool window says of a run whose connection broke (SPEC-0326 behaviour 82).
let runLost = "running on the host; connecting again…"

/// Follows a run to its end and returns how it ended. Without a connection it goes on on the host, so
/// its output is asked for again after each `reconnect`, which gets the seconds to wait after it, more each
/// time, and answers `false` when nobody follows any more. `show` gets the new text and the state.
@MainActor
func followRun(
    read: () async throws -> RunOutput, reconnect: (_ pause: Int) async -> Bool,
    show: (_ text: String, _ state: String) -> Void
) async -> String {
    var pause = 1
    while !Task.isCancelled {
        let now: RunOutput
        do { now = try await read() } catch { return "cannot be followed: \(describe(error))" }
        let end = now.finished ? now.exitCode.map { "exited with \($0)" } ?? "ended" : nil
        show(now.stdout + now.stderr, end ?? (now.lost ? runLost : "running"))
        if let end { return end }
        if now.lost {
            guard await reconnect(pause) else { break }
            pause = min(pause * 2, 16)
        } else {
            pause = 1
        }
    }
    return "not followed any more"
}
