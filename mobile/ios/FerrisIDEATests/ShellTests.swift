import XCTest

@testable import FerrisIDEA

/// The state behind the bars (SPEC-0382 behaviours 17, 20, 21 and 51).
@MainActor
final class ShellTests: XCTestCase {
    func testAToolWindowKeepsItsWidthAndItsSizePerKindOfWindow() {
        let shell = Shell(project: nil, name: "demo")
        XCTAssertEqual(shell.work(.code).tool, .whole, "a phone upright opens it at full height")
        shell.place.upright = false
        XCTAssertEqual(shell.work(.code).tool, .beside(width: nil), "beside the code it opens beside it")
        shell.toolWidth = 300
        shell.whole = true
        XCTAssertEqual(shell.work(.code).tool, .whole)
        shell.whole = false
        shell.place.upright = true
        shell.place.upright = false
        XCTAssertEqual(shell.work(.code).tool, .beside(width: 300), "the width is there again after a turn")
        shell.open("a.py")
        XCTAssertEqual(shell.tool, .project, "a tool window beside the code stays")
        shell.place.covers = true
        shell.open("b.py")
        XCTAssertNil(shell.tool, "one in the code's place gives way")
    }

    func testTheSizeButtonNoticesThatATurnUncoversTheCode() {
        let shell = Shell(project: nil, name: "demo")
        var told = 0
        let watch = shell.objectWillChange.sink { told += 1 }
        shell.place.covers = true
        XCTAssertEqual(told, 1, "what is drawn from it is drawn again when it changes")
        watch.cancel()
    }

    func testWhatRunsIsCountedAndRunSaysWhyItCannot() {
        let shell = Shell(project: nil, name: "demo")
        XCTAssertTrue(shell.running.isEmpty)
        shell.runs = Running(name: "main", tool: .run)
        shell.debugging = Running(name: "tests", tool: .debug)
        XCTAssertEqual(shell.running.map(\.name), ["main", "tests"])
        XCTAssertTrue(shell.work(.code).debugging)
        XCTAssertEqual(stateName(running: 2, problems: 1), "2 running, 1 problem")
        XCTAssertEqual(stateName(running: 0, problems: 0), "Nothing runs, no problems")
        XCTAssertTrue(shell.runRefusal?.contains("the right “run”") == true)
    }

    func testWhatTheHostListsIsCountedOnceAndStoppedOnlyWhereItSaysSo() {
        let shell = Shell(project: nil, name: "demo")
        let work = { (kind: RunningKind, id: String, own: Bool, stop: Bool) in
            Running(RunningWork(
                kind: kind, id: id, name: "/p/\(id)", own: own, by: own ? nil : "vera", seconds: kind == .terminal ? nil : 60,
                canStop: stop), project: nil, now: Date(timeIntervalSince1970: 100))
        }
        shell.runs = Running(name: "main", tool: .run, id: "r1", stop: {})
        shell.listed = [
            work(.run, "r1", true, true), work(.run, "r2", false, true), work(.run, "r3", false, false),
            work(.terminal, "t1", true, true),
        ]
        XCTAssertEqual(shell.running.map(\.id), ["r1", "r2", "r3", "t1"], "its own run counts once")
        XCTAssertEqual(shell.running.map { $0.stop != nil }, [true, true, false, true], "no Stop without the host's word")
        XCTAssertEqual(shell.running.map(\.byKey), [true, false, false, false], "the key ends only this device's runs")
        XCTAssertEqual(shell.running[1].by, "vera")
        XCTAssertEqual(shell.running[1].since, Date(timeIntervalSince1970: 40))
        XCTAssertEqual(shell.running[3].name, "t1")
        shell.runs = nil
        XCTAssertEqual(shell.running.map(\.id), ["r2", "r3", "t1"], "an ended run is gone before the host is asked again")
    }

    func testTheTabsGoRound() {
        let shell = Shell(project: nil, name: "demo")
        ["a", "b", "c"].forEach { shell.open($0) }
        shell.step(tab: 1)
        XCTAssertEqual(shell.selected, "a")
        shell.step(tab: -1)
        XCTAssertEqual(shell.selected, "c")
    }
}
