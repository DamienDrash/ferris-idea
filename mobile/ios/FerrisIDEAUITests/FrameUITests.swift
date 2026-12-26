import XCTest

/// The frame of the mobile IDE as it is really drawn (SPEC-0382 behaviours 16 to 21, 50 and 51), on whatever
/// device the test runs: a phone upright and turned both ways, or a tablet.
final class FrameUITests: XCTestCase {
    private var app: XCUIApplication!
    private var editor: XCUIElement { app.textViews["editor"] }
    private var window: CGRect { app.windows.firstMatch.frame }

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
        XCUIDevice.shared.orientation = .portrait
    }

    override func tearDown() {
        XCUIDevice.shared.orientation = .portrait
        XCUIDevice.shared.appearance = .light
    }

    private func here(_ element: XCUIElement, _ why: String) {
        XCTAssertTrue(element.waitForExistence(timeout: 15), why)
    }

    private func open(_ how: String = "1") {
        app.launchEnvironment["FERRIS_IDEA_UITEST_SHELL"] = how
        app.launch()
        here(app.buttons["project-widget"], "no project")
    }

    private func openFile() {
        let file = app.staticTexts["import_orders.py"].firstMatch
        here(file, "the file is not listed")
        file.tap()
        here(editor, "no editor")
        here(app.buttons["tab import_orders.py"], "no tab")
    }

    /// Everything the frame draws that takes a tap.
    private static let names: Set<String> = [
        "project-widget", "branch-widget", "more", "Keyboard", "Undo", "Redo", "Search in files", "run", "stop",
        "configuration", "Debug", "hide-keyboard", "Esc", "Tab", "Caret left", "Caret right", "more-tools", "state",
        "tool project", "tool commit", "tool agents", "tool terminal", "tool run", "tool debug", "tool search",
    ]

    /// The controls with their places, read in one snapshot.
    private func controls() throws -> [(name: String, label: String, frame: CGRect)] {
        var found: [(String, String, CGRect)] = []
        func walk(_ at: XCUIElementSnapshot) {
            if Self.names.contains(at.identifier), at.elementType == .button { found.append((at.identifier, at.label, at.frame)) }
            at.children.forEach(walk)
        }
        walk(try app.snapshot())
        return found
    }

    /// AK-33 of what is really drawn: a finger wide and high, inside the window, named, none over another,
    /// none under the island.
    @discardableResult
    private func check(_ state: String, island: CGRect? = nil) throws -> [String: CGRect] {
        let (all, window) = (try controls(), self.window)
        XCTAssertTrue(all.contains { $0.name == "state" }, "\(state): no state cell")
        for (i, one) in all.enumerated() {
            XCTAssertGreaterThanOrEqual(min(one.frame.width, one.frame.height).rounded(), 44, "\(state): \(one.name)")
            XCTAssertTrue(window.insetBy(dx: -1, dy: -1).contains(one.frame), "\(state): \(one.name) leaves the window")
            XCTAssertFalse(one.label.isEmpty, "\(state): \(one.name) has no spoken name")
            for other in all[(i + 1)...] {
                let both = one.frame.intersection(other.frame)
                XCTAssertTrue(both.isNull || both.width < 1 || both.height < 1, "\(state): \(one.name) lies over \(other.name)")
            }
            if let island {
                let both = one.frame.intersection(island)
                XCTAssertTrue(both.isNull || both.width < 1 || both.height < 1, "\(state): \(one.name) lies under the island")
            }
        }
        shot(state)
        return Dictionary(all.map { ($0.name, $0.frame) }, uniquingKeysWith: { a, _ in a })
    }

    private func shot(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func turn(_ to: UIDeviceOrientation) {
        XCUIDevice.shared.orientation = to
        let wide = NSPredicate { [self] _, _ in (window.width > window.height) == to.isLandscape }
        XCTAssertEqual(XCTWaiter().wait(for: [expectation(for: wide, evaluatedWith: nil)], timeout: 10), .completed, "no turn")
        Thread.sleep(forTimeInterval: 1)
    }

    private func views(_ look: String) throws {
        open()
        try check("\(look) upright project")
        openFile()
        try check("\(look) upright reading")
        editor.tap()
        here(app.buttons["hide-keyboard"], "no key hides the keyboard")
        editor.typeText("# typed\n")
        try check("\(look) upright typing")
        app.buttons["hide-keyboard"].tap()
        XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 5), "one tap does not hide the keyboard")
        app.buttons["tool terminal"].tap()
        try check("\(look) upright terminal")
        app.buttons["tool terminal"].tap()

        var sides: [[String: CGRect]] = []
        for (side, to) in [("left", UIDeviceOrientation.landscapeLeft), ("right", .landscapeRight)] {
            turn(to)
            let island = window.height < 480 ? CGRect(x: side == "left" ? 14 : window.width - 51, y: window.midY - 62, width: 37, height: 124) : nil
            XCTAssertTrue((editor.value as? String ?? "").contains("# typed"), "the turn lost what was typed")
            sides.append(try check("\(look) turned \(side) reading", island: island))
            app.buttons["tool project"].tap()
            here(app.buttons["Hide tool window"], "no tool window")
            try check("\(look) turned \(side) project", island: island)
            app.buttons["Larger tool window"].tap()
            try check("\(look) turned \(side) whole", island: island)
            app.buttons["Smaller tool window"].tap()
            app.buttons["Hide tool window"].tap()
            editor.tap()
            here(app.buttons["hide-keyboard"], "no key hides the keyboard")
            try check("\(look) turned \(side) typing", island: island)
            app.buttons["hide-keyboard"].tap()
            XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 5), "one tap does not hide the keyboard")
        }
        // AK-34: turned the other way each control is on the same side and in the same order.
        let order = sides.map { side in
            [true, false].map { left in
                side.filter { ($0.value.midX < window.midX) == left && $0.value.minY > 44 }.sorted { $0.value.midY < $1.value.midY }.map(\.key)
            }
        }
        XCTAssertEqual(order[0], order[1])
        XCTAssertEqual(Set(sides[0].keys), Set(sides[1].keys))
    }

    func testEveryViewInTheLight() throws { try views("light") }

    func testEveryViewInTheDark() throws {
        XCUIDevice.shared.appearance = .dark
        try views("dark")
    }

    /// AK-8 and AK-9: nothing moves when a run starts and ends; Run stays Run; Stop ends it from the cell's sheet.
    func testARunMovesNothingAndIsStoppedFromTheStateCell() throws {
        open()
        openFile()
        let before = try check("before the run")
        app.buttons["run"].tap()
        let runs = NSPredicate(format: "label BEGINSWITH %@", "1 running")
        XCTAssertEqual(XCTWaiter().wait(for: [expectation(for: runs, evaluatedWith: app.buttons["state"])], timeout: 10), .completed)
        app.buttons["Hide tool window"].tap()
        let during = try check("during the run")
        XCTAssertEqual(before.keys.sorted(), during.keys.sorted())
        for (name, at) in before { XCTAssertEqual(at.midX, during[name]!.midX, accuracy: 1, "\(name) moved") }
        XCTAssertEqual(app.buttons["run"].label, "Run warehouse import")
        app.buttons["state"].tap()
        let stop = app.buttons["Stop warehouse import"]
        here(stop, "no Stop in the sheet")
        shot("state sheet")
        stop.tap()
        XCTAssertTrue(stop.waitForNonExistence(timeout: 10), "the run did not end")
        app.buttons["Done"].tap()
        here(app.buttons["state"], "the sheet did not close")
        XCTAssertTrue(app.buttons["state"].label.hasPrefix("Nothing runs"), app.buttons["state"].label)
    }

    /// AK-8: what the room shares is counted; Stop stands only where the host lets this device stop it.
    func testTheRoomsRunsAreCountedAndStoppedOnlyWithTheRight() throws {
        open("room")
        let state = app.buttons["state"]
        XCTAssertEqual(
            XCTWaiter().wait(
                for: [expectation(for: NSPredicate(format: "label BEGINSWITH %@", "3 running"), evaluatedWith: state)],
                timeout: 10), .completed)
        // The bars' own key would end it at once: it is for this device's own runs.
        if app.buttons["stop"].exists { XCTAssertFalse(app.buttons["stop"].isEnabled) }
        state.tap()
        here(app.buttons["Stop nightly report"], "no Stop with the right")
        XCTAssertTrue(app.staticTexts["price check"].exists)
        XCTAssertFalse(app.buttons["Stop price check"].exists, "Stop without the right")
        XCTAssertFalse(app.buttons["Show price check"].exists)
        here(app.buttons["Close warehouse-reports"], "a terminal is closed, not stopped")
        shot("state sheet room")
        app.buttons["Stop nightly report"].tap()
        XCTAssertTrue(app.staticTexts["nightly report"].waitForNonExistence(timeout: 10), "it is still listed")
        XCTAssertTrue(app.staticTexts["price check"].exists)
    }

    func testRunWithoutTheRightSaysWhichOne() throws {
        open("read")
        app.buttons["run"].tap()
        here(app.alerts.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "the right “run”")).firstMatch, "not said")
    }

    /// A shell that has ended leaves its text, and another one can be opened (SPEC-0326 behaviours 29 and 39).
    func testAnotherTerminalCanBeOpenedAfterAShellHasEnded() throws {
        open()
        app.buttons["tool terminal"].tap()
        let (again, text) = (app.buttons["Open a terminal on the host"], app.staticTexts["terminal-text"])
        func says(_ part: String) {
            let has = NSPredicate(format: "label CONTAINS %@", part)
            XCTAssertEqual(XCTWaiter().wait(for: [expectation(for: has, evaluatedWith: text)], timeout: 10), .completed, "not “\(part)”")
        }
        func type(_ line: String) {
            let field = app.textFields["terminal-input"]
            here(field, "no field for a command")
            field.tap()
            field.typeText(line + "\n")
        }
        here(again, "no terminal is offered")
        again.tap()
        type("first")
        type("exit")
        here(app.staticTexts["The shell exited with 0."], "the end is not said")
        here(again, "no other terminal is offered")
        says("first")
        XCTAssertFalse(app.textFields["terminal-input"].exists, "an ended shell takes commands")
        shot("terminal ended")
        again.tap()
        type("second")
        says("second")
        XCTAssertFalse(text.label.contains("first"), "the old text is in the new terminal")
        XCTAssertFalse(again.exists)
        shot("terminal again")
    }

    /// The desktop's shortcuts, with no tap from the open file on (AK-29).
    func testAHardwareKeyboardReachesFilesToolWindowsAndRuns() throws {
        open()
        openFile()
        let project = app.buttons["Hide tool window"]
        // Beside a tablet's code it is still open: the same key closes it.
        if project.exists {
            app.typeKey("1", modifierFlags: .command)
            XCTAssertTrue(project.waitForNonExistence(timeout: 5), "⌘1 does not close Project")
        }
        app.typeKey("1", modifierFlags: .command)
        here(project, "⌘1 does not open Project")
        app.typeKey("1", modifierFlags: .command)
        XCTAssertTrue(project.waitForNonExistence(timeout: 5), "⌘1 does not close it again")
        app.typeKey("f", modifierFlags: [.command, .shift])
        here(app.textFields["Text to find"], "⇧⌘F does not open Search")
        app.typeKey(XCUIKeyboardKey.downArrow.rawValue, modifierFlags: .command)
        app.typeText("# by keys")
        XCTAssertTrue((editor.value as? String ?? "").contains("# by keys"), "⌘↓ does not go into the text")
        app.typeKey("r", modifierFlags: .control)
        let runs = NSPredicate(format: "label BEGINSWITH %@", "1 running")
        XCTAssertEqual(XCTWaiter().wait(for: [expectation(for: runs, evaluatedWith: app.buttons["state"])], timeout: 10), .completed)
        app.typeKey("w", modifierFlags: .command)
        here(app.buttons["Close without saving"], "⌘W does not ask about the unsaved file")
    }

    /// A project on the phone has Commit (SPEC-0326 behaviour 97), by touch on every side and by its shortcut;
    /// a tool window that needs a host does not come.
    func testAProjectOnThePhoneHasCommitByTouchAndByKeys() throws {
        app.openNewProject("own")
        let (commit, says) = (app.buttons["tool commit"], app.staticTexts["This project has no Git repository. Clone one on the start page."])
        for (side, to) in [("upright", UIDeviceOrientation.portrait), ("turned", .landscapeLeft)] {
            if to != .portrait { turn(to) }
            commit.tap()
            here(says, "\(side): no Commit window")
            XCTAssertTrue(commit.isSelected, "\(side): not marked as open")
            try check("own \(side) commit")
            app.buttons["Hide tool window"].tap()
            XCTAssertTrue(says.waitForNonExistence(timeout: 5), "\(side): it stays open")
        }
        app.typeKey("0", modifierFlags: .command)
        here(says, "⌘0 does not open Commit")
        app.typeKey(XCUIKeyboardKey.F12.rawValue, modifierFlags: .option)
        app.typeKey("5", modifierFlags: .command)
        XCTAssertTrue(says.exists && commit.isSelected, "a window that needs a host opened")
        app.typeKey("0", modifierFlags: .command)
        XCTAssertTrue(says.waitForNonExistence(timeout: 5), "⌘0 does not close it")
    }
}
