import XCTest

@testable import FerrisIDEA

/// What is typed reaches the core before a save, whole and in order.
@MainActor
final class TypedTextTests: XCTestCase {
    /// The core, slow as over a busy connection: a call ends when the test lets it.
    private var core = ""
    private var calls: [(base: String, text: String)] = []
    private var waiting: [CheckedContinuation<Void, Never>] = []
    private var slow = true

    private func send(_ base: String, _ text: String) async -> String? {
        calls.append((base, text))
        if slow { await withCheckedContinuation { waiting.append($0) } }
        core = text
        return text
    }

    private func letGo() {
        waiting.forEach { $0.resume() }
        waiting = []
    }

    private func settle() async {
        for _ in 0..<20 { await Task.yield() }
    }

    /// The pause after typing began the handover; the person taps Save before it ends.
    func testASaveWaitsForTheTextOnItsWay() async {
        let typed = TypedText()
        typed.text = "print(1)"
        let pause = Task { await typed.flush(self.send) }
        await settle()
        var saved: String?
        let save = Task { if await typed.flush(self.send) { saved = self.core } }
        await settle()
        XCTAssertNil(saved, "nothing is saved while the text is on its way")
        letGo()
        _ = await (pause.value, save.value)
        XCTAssertEqual(saved, "print(1)")
    }

    func testAFailedCallIsNoHandover() async {
        let typed = TypedText()
        typed.text = "a"
        let done = await typed.flush { _, _ in nil }
        XCTAssertFalse(done)
        XCTAssertTrue(typed.pending, "a later save hands it over again")
    }

    /// Typing goes on while a change of someone else is merged: the editor never shows the merged
    /// text, so the next handover says what it was typed on.
    func testTextTypedOnIsHandedOverOnTheTextItWasTypedOn() async {
        let typed = TypedText()
        typed.text = "a"
        let first = Task {
            await typed.flush { base, text in _ = await self.send(base, text); return "X" + text }
        }
        await settle()
        typed.text = "ab"
        slow = false
        letGo()
        _ = await first.value
        await typed.flush { base, text in _ = await self.send(base, text); return "X" + text }
        XCTAssertEqual(calls.map(\.base), ["", "a"])
        XCTAssertEqual(calls.map(\.text), ["a", "ab"])
        XCTAssertEqual(typed.text, "Xab", "the other's change is shown in the end")
    }
}
