import XCTest

/// The editor of a local project's file, as a person uses it (SPEC-0382 P1): the caret's place in
/// the status line, the key bar over the keyboard, and find and replace in the open file.
final class EditorUITests: XCTestCase {
    private var app: XCUIApplication!
    private var editor: XCUIElement { app.textViews["editor"] }

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    private func wait(_ element: XCUIElement, _ why: String) {
        XCTAssertTrue(element.waitForExistence(timeout: 10), why)
    }

    private func waitFor(_ format: String, _ argument: String, _ element: XCUIElement, _ why: String) {
        let done = expectation(for: NSPredicate(format: format, argument), evaluatedWith: element)
        XCTAssertEqual(XCTWaiter().wait(for: [done], timeout: 10), .completed, why)
    }

    private func shot(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    /// A new local project with one file, open in the editor.
    private func openNewFile(_ name: String) {
        app.launch()
        let field = app.textFields["new-local-project"]
        XCTAssertTrue(app.staticTexts["On this iPhone"].waitForExistence(timeout: 30), "no start page")
        // Below the projects there are already, however many.
        for _ in 0..<10 where !(field.exists && field.isHittable) { app.swipeUp() }
        wait(field, "no field for a new project")
        field.tap()
        field.typeText("editor\(Int(Date().timeIntervalSince1970))")
        app.buttons["Create"].tap()
        wait(app.buttons["New"], "the project did not open")
        app.buttons["New"].tap()
        app.buttons["New file"].tap()
        let answer = app.alerts.textFields.firstMatch
        wait(answer, "no question for the name")
        answer.tap()
        answer.typeText(name + "\n")
        wait(app.staticTexts[name], "\(name) is not listed")
        app.staticTexts[name].tap()
        wait(editor, "no editor")
        editor.tap()
        wait(app.keyboards.firstMatch, "the editor took no focus")
    }

    func testCaretKeyBarAndFind() {
        openNewFile("main.py")
        editor.typeText("def area(r):\nreturn 3.14 * r")
        // The key bar: a pair of brackets with the caret between them (behaviour 13).
        let brackets = app.buttons["key []"]
        wait(brackets, "no key bar over the keyboard")
        brackets.tap()
        editor.typeText("0")
        waitFor("value CONTAINS %@", "r[0]", editor, "the caret was not put between the brackets")
        shot("editor-keys")
        // Ctrl, then Z: undo, as in the desktop keymap.
        app.buttons["key Ctrl"].tap()
        editor.typeText("z")
        waitFor("NOT (value CONTAINS %@)", "r[0]", editor, "Ctrl+Z did not undo")

        app.buttons["Hide keyboard"].tap()
        // The caret's place in the status line (behaviour 5).
        let caret = app.staticTexts["status-caret"]
        wait(caret, "no caret in the status line")
        XCTAssertTrue(caret.label.hasPrefix("Line 2, column"), caret.label)
        shot("editor")
        // A tap beside a line, in the gutter, places the caret there too (behaviour 10).
        editor.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(dx: 20, dy: 20)).tap()
        wait(app.keyboards.firstMatch, "a tap in the gutter did not reach the text")
        app.buttons["Hide keyboard"].tap()  // the status line gives way to the keyboard
        waitFor("label BEGINSWITH %@", "Line 1, column", caret, "a tap in the gutter did not place the caret")

        // Find and replace in the open file (behaviour 12).
        app.buttons["find"].tap()
        let query = app.textFields["find-query"]
        wait(query, "no find bar")
        query.typeText("R")
        let count = app.staticTexts["find-count"]
        waitFor("label == %@", "1/5", count, "R is not found five times without match case")
        app.buttons["Match case"].tap()
        waitFor("label == %@", "0 results", count, "match case does not narrow the search")
        app.buttons["Match case"].tap()
        app.buttons["Whole words"].tap()
        waitFor("label == %@", "1/2", count, "whole words do not narrow the search")
        app.buttons["Replace"].firstMatch.tap()
        let with = app.textFields["find-replacement"]
        wait(with, "no field for the replacement")
        with.tap()
        with.typeText("radius")
        shot("editor-find")
        app.buttons["Replace all"].tap()
        waitFor("value CONTAINS %@", "3.14 * radius", editor, "Replace all left the text")
        waitFor("value CONTAINS %@", "area(radius)", editor, "Replace all left the text")
    }
}
