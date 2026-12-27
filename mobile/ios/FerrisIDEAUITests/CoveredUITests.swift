import XCTest

/// What is covered is not in the accessibility tree (SPEC-0326 behaviour 85, AK-79), and the header
/// of a project with long names.
final class CoveredUITests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    private func gone(_ element: XCUIElement, _ why: String) {
        XCTAssertTrue(element.waitForNonExistence(timeout: 5), why)
    }

    private func here(_ element: XCUIElement, _ why: String) {
        XCTAssertTrue(element.waitForExistence(timeout: 10), why)
    }

    private func shot(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func openNewProject() {
        app.openNewProject("covered")
    }

    func testCoveredToolWindowsAndEditorsAreOutOfReach() {
        openNewProject()
        // `New` is in the bar of the Project tool window, the file in its list.
        let (new, editor, find) = (app.buttons["New"], app.textViews["editor"], app.textFields["Text to find"])
        new.tap()
        app.buttons["New file"].tap()
        let answer = app.alerts.textFields.firstMatch
        here(answer, "no question for the name")
        answer.tap()
        answer.typeText("a.txt\n")
        let entry = app.collectionViews.staticTexts["a.txt"]
        here(entry, "the file is not listed")
        entry.tap()

        here(editor, "no editor")
        // A phone's tool window gives way to the file; a tablet's stands beside it until it is hidden.
        if UIDevice.current.userInterfaceIdiom == .pad { app.buttons["Hide tool window"].tap() }
        gone(new, "the hidden Project window's bar is within reach")
        gone(entry, "the hidden Project window's list is within reach")

        // Another tool window at half height lies beside the editor, not over it.
        app.buttons["Search in files"].tap()
        here(find, "the Search window is not there")
        here(editor, "the editor beside the Search window is out of reach")
        gone(entry, "the Project window under Search is within reach")
        app.buttons["Larger tool window"].tap()
        gone(editor, "the editor under the Search window is within reach")
        here(find, "the Search window is not there at full height")

        // Shown again, everything is back.
        app.buttons["tool project"].tap()
        here(new, "the Project window's bar did not come back")
        here(entry, "the Project window's list did not come back")
        gone(find, "the hidden Search window is within reach")
        app.buttons["Hide tool window"].tap()
        here(editor, "the editor did not come back")
        gone(new, "the hidden Project window's bar is within reach")
    }

    /// A database is a list in the editor's place; its console is a text view.
    func testACoveredDatabaseIsOutOfReach() {
        openNewProject()
        app.buttons["New"].tap()
        app.buttons["New database"].tap()
        let answer = app.alerts.textFields.firstMatch
        here(answer, "no question for the name")
        answer.tap()
        answer.typeText("shop.db\n")
        let (entry, console) = (app.collectionViews.staticTexts["shop.db"], app.textViews["console"])
        if !console.waitForExistence(timeout: 3) {
            here(entry, "the database is not listed")
            entry.tap()
        }
        here(console, "no console")
        app.buttons["Search in files"].tap()
        app.buttons["Larger tool window"].tap()
        gone(console, "the console under the Search window is within reach")
        app.buttons["Hide tool window"].tap()
        here(console, "the console did not come back")
    }

    /// What was typed, and the way back from it, are still there after the editor was covered.
    func testACoveredEditorKeepsItsTextAndUndo() {
        openNewProject()
        app.buttons["New"].tap()
        app.buttons["New file"].tap()
        let answer = app.alerts.textFields.firstMatch
        here(answer, "no question for the name")
        answer.tap()
        answer.typeText("b.txt\n")
        let (entry, editor) = (app.collectionViews.staticTexts["b.txt"], app.textViews["editor"])
        here(entry, "the file is not listed")
        entry.tap()
        here(editor, "no editor")
        editor.tap()
        editor.typeText("one two")
        XCTAssertEqual(editor.value as? String, "one two")
        app.buttons["hide-keyboard"].tap()
        app.buttons["Search in files"].tap()
        app.buttons["Larger tool window"].tap()
        gone(editor, "the editor under the Search window is within reach")
        // A tablet has no command bar: there Undo is in the menu of the tab.
        let pad = UIDevice.current.userInterfaceIdiom == .pad
        if !pad { here(app.buttons["Undo"], "Undo left its place in the command bar") }
        app.buttons["Hide tool window"].tap()
        here(editor, "the editor did not come back")
        XCTAssertEqual(editor.value as? String, "one two")
        if pad { app.buttons["tab b.txt"].tap() }
        app.buttons["Undo"].tap()
        let undone = NSPredicate(format: "value != %@", "one two")
        expectation(for: undone, evaluatedWith: editor)
        waitForExpectations(timeout: 10)
    }

    func testTheStartPageInTheDark() {
        XCUIDevice.shared.appearance = .dark
        app.launch()
        here(app.staticTexts["Ferris IDEA"], "no title")
        shot("start-dark")
    }

    func testLongNamesShareTheHeader() {
        app.launchEnvironment["FERRIS_IDEA_UITEST_SHELL"] = "1"
        app.launch()
        let branch = app.buttons["branch-widget"]
        here(branch, "no branch in the header")
        // The icon and the arrow take 46 points: the rest is the name.
        XCTAssertGreaterThan(branch.frame.width, 90, "the branch's name is cut to a letter")
        XCTAssertGreaterThan(app.buttons["project-widget"].frame.width, 90)
        XCTAssertLessThanOrEqual(app.buttons["more"].frame.maxX, app.windows.firstMatch.frame.maxX)
        shot("header")
    }
}
