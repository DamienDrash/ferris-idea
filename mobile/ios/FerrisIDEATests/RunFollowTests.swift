import XCTest

@testable import FerrisIDEA

@MainActor
final class RunFollowTests: XCTestCase {
    private func out(_ text: String = "", finished: Bool = false, lost: Bool = false) -> RunOutput {
        RunOutput(stdout: text, stderr: "", finished: finished, exitCode: finished ? 0 : nil, lost: lost)
    }

    /// SPEC-0326 AK-76: a broken connection ends neither the run nor its view.
    func testALostConnectionIsConnectedAgainAndTheRunGoesOn() async {
        var answers = [out("1\n"), out("2\n", lost: true), out(lost: true), out("3\n"), out("4\n", finished: true)]
        var (text, states, pauses) = ("", [String](), [Int]())
        let end = await followRun {
            answers.removeFirst()
        } reconnect: {
            pauses.append($0)
            return true
        } show: {
            text += $0
            states.append($1)
        }
        XCTAssertEqual(text, "1\n2\n3\n4\n")
        XCTAssertEqual(states, ["running", runLost, runLost, "running", "exited with 0"])
        XCTAssertEqual(pauses, [1, 2])
        XCTAssertEqual(end, "exited with 0")
    }

    func testAClosedProjectEndsTheFollowing() async {
        var reads = 0
        _ = await followRun { reads += 1; return out(lost: true) } reconnect: { _ in false } show: { _, _ in }
        XCTAssertEqual(reads, 1)
    }

    /// SPEC-0326 AK-77: only a broken connection offers Reconnect, and only in a host's project.
    func testAnAnswerOfTheHostIsNoLostConnection() async {
        let model = AppModel()
        model.screen = .project(AgentsDemo())
        let _: Int? = await model.run { throw MobileError.Disconnected(message: "gone") }
        XCTAssertTrue(model.offersReconnect)
        let _: Int? = await model.run { throw MobileError.Remote(message: "debugpy is not installed on the host") }
        XCTAssertEqual(model.error, "debugpy is not installed on the host")
        XCTAssertFalse(model.offersReconnect)
        let _: Int? = await model.run { throw MobileError.Disconnected(message: "gone") }
        model.screen = .pair
        XCTAssertFalse(model.offersReconnect)
    }
}
