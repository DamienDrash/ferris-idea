import XCTest

/// The dialogs of a local project, tapped as a person taps them (SPEC-0326 behaviour 55): New
/// file, New folder, New database, Rename, Copy, Delete and Replace all. Each step checks the
/// folder's list, which the app reads from the project folder on the phone; at the end the app is
/// started again and the files must still be there. Before the fix of 2026-12-16, OK and Delete
/// did nothing: SwiftUI had cleared the question before the button's task read it. Hand test 225
/// (2026-12-16) added Return in the name field, the keyboard on Run and the spinner while typing.
/// The project opens in the desktop's shell (SPEC-0382 behaviour 5): files open in tabs, the
/// Project and Search tool windows open from the bar at the bottom.
final class LocalDialogsUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    private func entry(_ name: String) -> XCUIElement { app.staticTexts[name] }

    private func expect(_ name: String, exists: Bool = true) {
        let element = entry(name)
        if exists {
            XCTAssertTrue(element.waitForExistence(timeout: 10), "\(name) is not listed")
        } else {
            let gone = NSPredicate(format: "exists == false")
            let wait = expectation(for: gone, evaluatedWith: element)
            XCTAssertEqual(XCTWaiter().wait(for: [wait], timeout: 10), .completed, "\(name) is still listed")
        }
    }

    private func new(_ item: String, _ name: String) {
        app.buttons["New"].tap()
        app.buttons[item].tap()
        answer(name, clear: false)
    }

    private func answer(_ name: String, clear: Bool) {
        let field = app.alerts.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        // A tap into a filled field opens the edit menu, which can swallow the tap on OK; the
        // proposed name is kept without touching the field.
        if !name.isEmpty || clear { field.tap() }
        if clear {
            let old = field.value as? String ?? ""
            field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: old.count + 2))
        }
        if !name.isEmpty { field.typeText(name) }
        // The alert moves up while the keyboard comes in; a tap during that move misses OK.
        let ok = app.alerts.buttons["OK"]
        var frame = CGRect.null
        for _ in 0..<20 where ok.frame != frame {
            frame = ok.frame
            Thread.sleep(forTimeInterval: 0.3)
        }
        ok.tap()
        let gone = expectation(for: NSPredicate(format: "count == 0"), evaluatedWith: app.alerts)
        XCTAssertEqual(XCTWaiter().wait(for: [gone], timeout: 5), .completed, "the dialog stayed open")
    }

    /// Opens Project; beside a tablet's code it is open already.
    private func openProject() {
        if !app.buttons["New"].exists { tool("project") }
    }

    /// A button of the tool-window bar.
    private func tool(_ name: String) {
        let button = app.buttons["tool \(name)"]
        XCTAssertTrue(button.waitForExistence(timeout: 5), "no \(name) in the tool-window bar")
        button.tap()
    }

    private func swipe(_ name: String, _ action: String) {
        entry(name).swipeLeft()
        app.buttons[action].tap()
    }

    func testDialogsChangeTheFilesOnThePhone() {
        let project = app.openNewProject("uitest")
        XCTAssertTrue(app.buttons["project-widget"].exists, "no project widget in the header")
        XCTAssertEqual(app.buttons["status-host"].label, "On this iPhone", "no status line")

        new("New file", "main.py")
        expect("main.py")
        // Return in the name field submits the dialog, without a tap on OK (hand test 225).
        app.buttons["New"].tap()
        app.buttons["New folder"].tap()
        let name = app.alerts.textFields.firstMatch
        XCTAssertTrue(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("src\n")
        expect("src, folder")
        new("New database", "data")
        expect("data.db")

        // Run hides the keyboard, so the result is not covered (hand test 225).
        entry("data.db").tap()
        let console = app.textViews["console"]
        XCTAssertTrue(console.waitForExistence(timeout: 10))
        console.tap()
        console.typeText("select 1;")
        app.buttons["run-sql"].tap()
        let summary = app.staticTexts["1 statement · 1 row"]
        XCTAssertTrue(summary.waitForExistence(timeout: 10))
        XCTAssertEqual(app.keyboards.count, 0, "the keyboard stayed over the result")
        XCTAssertTrue(summary.isHittable, "the result is covered")
        XCTAssertTrue(app.buttons["tab data.db"].exists, "the database has no tab")
        openProject()

        swipe("main.py", "Rename")
        answer("app.py", clear: true)
        expect("app.py")
        expect("main.py", exists: false)

        swipe("app.py", "Copy")
        answer("", clear: false)  // keeps the proposed name "Copy of app.py"
        expect("Copy of app.py")

        swipe("Copy of app.py", "Delete")
        let confirm = app.buttons.matching(identifier: "Delete").firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 5))
        confirm.tap()
        expect("Copy of app.py", exists: false)

        // Replace all, asked first, in a file that holds the text.
        entry("app.py").tap()
        let editor = app.textViews["editor"]
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        editor.tap()
        editor.typeText("print('hello')\n")
        // Typing does not leave a spinner over the text (hand test 225).
        Thread.sleep(forTimeInterval: 1.5)
        XCTAssertEqual(app.activityIndicators.count, 0, "a spinner stayed over the editor")
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = "shell-editor"
        shot.lifetime = .keepAlways
        add(shot)
        // Hiding the keyboard brings the bars back; Save is in the menu of the tab.
        app.buttons["hide-keyboard"].tap()
        app.buttons["tab app.py"].tap()
        app.buttons["Save"].tap()
        app.buttons["Search in files"].tap()
        let query = app.textFields["Text to find"]
        XCTAssertTrue(query.waitForExistence(timeout: 5))
        query.tap()
        query.typeText("hello\n")
        XCTAssertTrue(app.staticTexts["1 matches"].waitForExistence(timeout: 10), "the text is not found")
        // Below the matches: at half height a phone's Search window has no room for it.
        let with = app.textFields["Replace with"]
        if !with.exists { app.buttons["Larger tool window"].tap() }
        XCTAssertTrue(with.waitForExistence(timeout: 10))
        with.tap()
        with.typeText("bye")
        app.buttons["Replace all"].tap()
        let replace = app.buttons["Replace"]
        XCTAssertTrue(replace.waitForExistence(timeout: 5))
        replace.tap()
        XCTAssertTrue(app.staticTexts["Replaced 1 in 1 files"].waitForExistence(timeout: 10))
        let bars = XCTAttachment(screenshot: app.screenshot())
        bars.name = "shell-search"
        bars.lifetime = .keepAlways
        add(bars)
        // The open editor shows the replaced text, not the one it had loaded (SPEC-0382 P1).
        app.buttons["Hide tool window"].tap()
        let shown = NSPredicate(format: "value CONTAINS %@", "print('bye')")
        let fresh = expectation(for: shown, evaluatedWith: editor)
        XCTAssertEqual(XCTWaiter().wait(for: [fresh], timeout: 10), .completed, "the editor still shows the old text")

        // Started again, the project still holds what the dialogs made.
        app.terminate()
        app.launch()
        let listed = app.buttons[project]
        XCTAssertTrue(app.staticTexts["On this iPhone"].waitForExistence(timeout: 30), "no start page")
        for _ in 0..<10 where !(listed.exists && listed.isHittable) { app.swipeUp() }
        listed.tap()
        expect("app.py")
        expect("src, folder")
        expect("data.db")
        expect("Copy of app.py", exists: false)
    }
}
