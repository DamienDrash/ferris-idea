import XCTest

@testable import FerrisIDEA

/// What the Agents views send and what they show, against a host in this process (SPEC-0326
/// behaviours 70 to 75).
@MainActor
final class AgentsTests: XCTestCase {
    private func desk(_ host: AgentsDemo) async -> AgentDesk {
        let desk = AgentDesk(project: host)
        await desk.refresh()
        return desk
    }

    func testAPollNeverPutsAnotherRequestInPlaceOfTheOneShown() async throws {
        let host = AgentsDemo()
        let page = AgentPage(desk: await desk(host), id: "a1")
        await page.refresh()
        let first = try XCTUnwrap(page.shown)
        // The same number and command, another mark.
        host.set(requests: [AgentsDemo.request("mark-2")])
        await page.refresh()
        XCTAssertNil(page.shown, "the card must close")
        XCTAssertTrue(page.changed)
        // A tap that was under way on the old card, and polls after it.
        await page.answer(first, approve: true)
        await page.refresh()
        XCTAssertEqual(host.orders, [])
        XCTAssertNil(page.shown, "only the person opens the changed one")
        page.look()
        let second = try XCTUnwrap(page.shown)
        XCTAssertEqual(second.seen, "mark-2")
        await page.answer(second, approve: true)
        XCTAssertEqual(host.orders, ["Approve request 7 mark-2"])
        XCTAssertNil(page.shown)
        XCTAssertFalse(page.changed)
    }

    func testARequestChangedOnTheHostAloneIsNotAnswered() async throws {
        let host = AgentsDemo()
        let page = AgentPage(desk: await desk(host), id: "a1")
        await page.refresh()
        let shown = try XCTUnwrap(page.shown)
        host.set(requests: [AgentsDemo.request("mark-2", command: "rm -rf .")])
        await page.answer(shown, approve: true)
        XCTAssertEqual(host.orders, [])
        XCTAssertNil(page.shown)
        XCTAssertTrue(page.changed, "the new one needs a look of its own")
    }

    func testAnIncompleteRequestIsOnlyRefused() async throws {
        let host = AgentsDemo()
        host.set(requests: [AgentsDemo.request(complete: false)])
        let page = AgentPage(desk: await desk(host), id: "a1")
        await page.refresh()
        let shown = try XCTUnwrap(page.shown)
        await page.answer(shown, approve: true)
        XCTAssertEqual(host.orders, [])
        await page.answer(shown, approve: false)
        XCTAssertEqual(host.orders, ["Refuse request 7 mark-1"])
    }

    func testWithoutTheRightsNothingIsApproved() async throws {
        let host = AgentsDemo(scene: "readonly")
        let desk = await desk(host)
        let page = AgentPage(desk: desk, id: "a1")
        await page.refresh()
        XCTAssertFalse(desk.mayOrder)
        await page.answer(try XCTUnwrap(page.shown), approve: true)
        XCTAssertEqual(host.orders, [])
    }

    func testAnUnclearOrderIsSaidAndNotSentAgain() async throws {
        let host = AgentsDemo(scene: "unclear")
        let desk = await desk(host)
        desk.drafts["a1"] = "Add a test"
        await desk.tell("a1")
        XCTAssertEqual(desk.unclear.map(\.what), ["Tell the agent: Add a test"])
        XCTAssertTrue(desk.blocked("a1"))
        // Tapping again, answering and stopping send nothing while it is unclear.
        await desk.tell("a1")
        _ = await desk.stop("a1")
        _ = await desk.answer("a1", AgentsDemo.request(), approve: true)
        XCTAssertEqual(host.orders.count, 1)
        // Offline the question fails and the order stays unclear.
        await desk.checkAll()
        XCTAssertEqual(desk.unclear.count, 1)
        _ = try host.reconnect()
        await desk.checkAll()
        XCTAssertEqual(desk.unclear, [])
        XCTAssertEqual(host.orders.count, 1, "asking must not send")
        XCTAssertEqual(desk.notes.first?.text.hasSuffix("It did not arrive and will not run. Send it again?"), true)
        XCTAssertEqual(desk.drafts["a1"], "Add a test", "the text is kept")
        await desk.tell("a1")
        XCTAssertEqual(host.orders.count, 2)
        XCTAssertNil(desk.drafts["a1"])
    }

    func testAnUnclearOrderThatArrivedClearsItsTextOnly() async throws {
        let host = AgentsDemo(scene: "unclear")
        let desk = await desk(host)
        desk.drafts["a1"] = "Add a test"
        desk.drafts["a2"] = "Other"
        await desk.tell("a1")
        _ = try host.reconnect()
        host.set(fate: .done)
        await desk.checkAll()
        XCTAssertNil(desk.drafts["a1"])
        XCTAssertEqual(desk.drafts["a2"], "Other")
    }

    func testAnUnclearStartKeepsTheTask() async throws {
        let host = AgentsDemo(scene: "unclear")
        let desk = await desk(host)
        desk.newTask = "Write the changelog"
        let closed = await desk.start("codex")
        XCTAssertTrue(closed)
        XCTAssertNil(desk.opened)
        _ = try host.reconnect()
        host.set(fate: .done)
        await desk.checkAll()
        XCTAssertEqual(desk.newTask, "Write the changelog")
        XCTAssertEqual(host.orders.count, 1)
    }

    func testTwoTapsAtOnceSendOnce() async {
        let host = AgentsDemo()
        let desk = await desk(host)
        desk.drafts["a1"] = "Go on"
        async let one: Void = desk.tell("a1")
        async let two: Void = desk.tell("a1")
        _ = await (one, two)
        XCTAssertEqual(host.orders, ["Tell the agent: Go on"])
    }

    func testOfflineNothingIsSentAndTheTextStays() async {
        let host = AgentsDemo()
        let desk = await desk(host)
        host.set(offline: true)
        desk.drafts["a1"] = "Go on"
        await desk.tell("a1")
        XCTAssertEqual(host.orders, [])
        XCTAssertEqual(desk.notes.first?.text, "Not connected. Nothing was sent.")
        XCTAssertEqual(desk.drafts["a1"], "Go on")
    }

    func testAMessageThatGrowsUnderItsNumberIsShownWhole() async {
        let host = AgentsDemo()
        let page = AgentPage(desk: await desk(host), id: "a1")
        host.set(entries: [
            AgentEntry(seq: 1, kind: "prompt", text: "Hi"), AgentEntry(seq: 2, kind: "message", text: "Hel"),
        ])
        await page.refresh()
        host.set(entries: [
            AgentEntry(seq: 1, kind: "prompt", text: "Hi"), AgentEntry(seq: 2, kind: "message", text: "Hello"),
            AgentEntry(seq: 3, kind: "tool_call", text: "Read a"), AgentEntry(seq: 4, kind: "tool_call", text: "Read b"),
        ])
        await page.refresh()
        XCTAssertEqual(page.entries.map(\.text), ["Hi", "Hello", "Read a", "Read b"])
    }

    func testDiffLinesAreMarked() {
        let lines = DiffLine.lines(of: "--- a/x\n+++ b/x\n@@ -1 +1 @@\n---i;\n+++i;\n same\n")
        XCTAssertEqual(lines.map(\.kind), [.head, .head, .head, .removed, .added, .same])
        XCTAssertEqual(lines[4].spoken, "added: ++i;")
        let long = DiffLine.lines(of: "@@ -1 +1 @@\n+" + String(repeating: "x", count: 5000))
        XCTAssertTrue(long[1].text.hasSuffix("… (cut)"))
    }
}
