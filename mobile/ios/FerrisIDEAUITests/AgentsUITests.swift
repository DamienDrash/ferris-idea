import XCTest

/// The Agents tool window as a person uses it, with the debug build's own host (SPEC-0326
/// behaviours 70 to 75).
final class AgentsUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    override func tearDown() { XCUIDevice.shared.orientation = .portrait }

    private func open(_ scene: String, dark: Bool = false, largest: Bool = false) {
        XCUIDevice.shared.appearance = dark ? .dark : .light
        app.launchEnvironment["FERRIS_IDEA_UITEST_AGENTS"] = scene
        if largest {
            app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        }
        app.launch()
        wait(app.buttons["tool agents"], "no Agents button")
        app.buttons["tool agents"].tap()
    }

    private func wait(_ element: XCUIElement, _ why: String) {
        XCTAssertTrue(element.waitForExistence(timeout: 15), why)
    }

    private func text(_ part: String) -> XCUIElement {
        app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", part)).firstMatch
    }

    private func shot(_ name: String) {
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func openFirstAgent() {
        let row = app.buttons["agent a1"]
        wait(row, "the waiting agent is not listed")
        row.tap()
        wait(app.buttons["Approve"], "no request")
    }

    /// Every control a finger hits is at least 44 points each way.
    private func checkTargets(_ names: [String]) {
        for name in names {
            let frame = app.buttons[name].firstMatch.frame
            XCTAssertGreaterThanOrEqual(frame.height.rounded(), 44, name)
            XCTAssertGreaterThanOrEqual(frame.width.rounded(), 44, name)
        }
    }

    func testListRequestReplyChangesAndStop() {
        open("normal")
        let row = app.buttons["agent a1"]
        wait(row, "the waiting agent is not listed")
        XCTAssertEqual(row.label, "Claude Code, Waits for you, Waits for your approval")
        XCTAssertTrue((row.value as? String ?? "").contains("1 request waits"))
        checkTargets(["agent a1", "New task", "tool agents"])
        shot("agents-list-light")
        // The last one lies below the edge of the list.
        app.collectionViews.firstMatch.swipeUp()
        wait(app.buttons["agent a5"], "the list does not scroll to its end")
        checkTargets(["agent a5"])
        app.collectionViews.firstMatch.swipeDown()
        row.tap()
        wait(app.buttons["Approve"], "no request")
        XCTAssertTrue(text("cargo test -p server --all-features").exists, "the command is not shown")
        // An agent's Markdown and addresses are text (behaviour 75).
        XCTAssertTrue(text("[open the report](https://evil.example/login)").exists, "Markdown was read as such")
        XCTAssertEqual(app.links.count, 0)
        checkTargets(["Approve", "Refuse", "Changes", "Stop the agent", "Send"])
        shot("agents-request-light")
        app.buttons["Approve"].tap()
        wait(text("Approved from this phone"), "the approval did not arrive")
        XCTAssertFalse(app.buttons["Approve"].exists)

        let field = app.textFields["agent-reply"].exists ? app.textFields["agent-reply"] : app.textViews["agent-reply"]
        field.tap()
        field.typeText("Add a test")
        shot("agents-reply-light")
        app.buttons["Send"].tap()
        wait(text("Understood."), "the reply did not arrive")
        shot("agents-page-light")

        app.buttons["Changes"].tap()
        let file = app.buttons.containing(NSPredicate(format: "label BEGINSWITH 'src/filter.rs, modified, 2 lines added'")).firstMatch
        wait(file, "no changed file")
        shot("agents-changes-light")
        file.tap()
        wait(text("An empty bound is no bound."), "no diff")
        shot("agents-diff-light")
        app.buttons["Back"].firstMatch.tap()
        app.buttons.containing(NSPredicate(format: "label BEGINSWITH 'tests/fixtures'")).firstMatch.tap()
        wait(app.staticTexts["No text diff for this file"], "a file without a diff does not say so")
        app.buttons["Back"].firstMatch.tap()
        app.buttons["Back"].firstMatch.tap()

        app.buttons["Stop the agent"].tap()
        wait(app.staticTexts["Stop this agent?"], "Stop does not ask")
        // The question's, not the command bar's.
        app.buttons.matching(NSPredicate(format: "label == 'Stop' AND identifier != 'stop'")).firstMatch.tap()
        wait(text("stopped"), "the agent was not stopped")
    }

    func testAChangedRequestNeedsANewLook() {
        open("changing")
        openFirstAgent()
        wait(app.staticTexts["The request changed. Look at it again."], "the change is not said")
        XCTAssertFalse(app.buttons["Approve"].exists, "the changed request can be approved unseen")
        shot("agents-changed-light")
        app.buttons["Show the request"].tap()
        wait(text("git push --force"), "the new command is not shown")
        app.buttons["Approve"].tap()
        wait(text("Approved from this phone"), "the approval did not arrive")
    }

    func testALongRequestIsApprovedOnlyAfterItsEndWasSeen() {
        open("long", dark: true)
        openFirstAgent()
        XCTAssertFalse(app.buttons["Approve"].isEnabled, "it can be approved before its end was on screen")
        XCTAssertTrue(app.buttons["Refuse"].isEnabled)
        shot("agents-long-dark")
        let words = text("Command, 61 lines")
        wait(words, "the length is not said")
        for _ in 0..<15 where !app.buttons["Approve"].isEnabled {
            let card = app.otherElements["request"].firstMatch
            card.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.6))
                .press(forDuration: 0.05, thenDragTo: card.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)))
        }
        XCTAssertTrue(app.buttons["Approve"].isEnabled, "its end was seen")
        shot("agents-long-end-dark")
        app.buttons["Approve"].tap()
        wait(text("Approved from this phone"), "the approval did not arrive")
    }

    func testAnUnclearAnswerIsSaidAndAskedAfterReconnecting() {
        open("unclear", dark: true)
        openFirstAgent()
        app.buttons["Approve"].tap()
        wait(text("Not known whether this arrived"), "the unclear outcome is not said")
        XCTAssertFalse(app.buttons["Approve"].isEnabled, "it can be sent twice")
        shot("agents-unclear-dark")
        wait(app.buttons["Reconnect"], "no way back")
        app.buttons["Reconnect"].tap()
        wait(text("It did not arrive and will not run."), "its end was not asked after")
        XCTAssertTrue(app.buttons["Approve"].isEnabled)
        shot("agents-asked-dark")
    }

    func testANewTask() {
        open("normal", dark: true)
        wait(app.buttons["New task"], "no New task")
        shot("agents-list-dark")
        app.buttons["New task"].tap()
        let field = app.textFields["new-task"].exists ? app.textFields["new-task"] : app.textViews["new-task"]
        wait(field, "no field for the task")
        XCTAssertFalse(app.buttons["Start"].isEnabled)
        field.tap()
        field.typeText("Write the changelog")
        shot("agents-new-dark")
        app.buttons["Start"].tap()
        wait(text("Write the changelog"), "the new agent does not open")
        shot("agents-started-dark")
    }

    func testWithoutRightsAndWithoutAgents() {
        open("readonly", dark: true)
        wait(text("This device may not give agents tasks"), "the missing right is not said")
        XCTAssertFalse(app.buttons["New task"].isEnabled)
        openFirstAgent()
        XCTAssertFalse(app.buttons["Approve"].isEnabled)
        XCTAssertTrue(app.buttons["Refuse"].isEnabled)
        XCTAssertFalse(app.buttons["Stop the agent"].isEnabled)
        shot("agents-readonly-dark")
        app.terminate()
        open("empty")
        wait(app.staticTexts["No agents run in this project."], "the empty list says nothing")
    }

    func testLandscapeAndTheLargestText() {
        open("normal", dark: true)
        XCUIDevice.shared.orientation = .landscapeLeft
        openFirstAgent()
        XCTAssertTrue(app.buttons["Approve"].isHittable)
        XCTAssertTrue(text("cargo test -p server").isHittable, "the command is not on screen")
        shot("agents-landscape-dark")
        XCUIDevice.shared.orientation = .portrait
        app.terminate()
        open("normal", largest: true)
        wait(app.buttons["agent a1"], "the waiting agent is not listed")
        shot("agents-list-largest")
        openFirstAgent()
        XCTAssertTrue(app.buttons["Approve"].isHittable && app.buttons["Refuse"].isHittable)
        shot("agents-request-largest")
    }
}
