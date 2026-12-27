import XCTest

/// The Markdown preview of a local project (SPEC-0326 AK-74): the text as it is in the editor, the
/// question before an address leaves the app, a refused address, and a link to another file.
final class MarkdownUITests: XCTestCase {
    private var app: XCUIApplication!
    private var editor: XCUIElement { app.textViews["editor"] }

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
    }

    private func wait(_ element: XCUIElement, _ why: String) {
        XCTAssertTrue(element.waitForExistence(timeout: 10), why)
    }

    private func newFile(_ name: String) {
        wait(app.buttons["New"], "no New")
        app.buttons["New"].tap()
        app.buttons["New file"].tap()
        let answer = app.alerts.textFields.firstMatch
        wait(answer, "no question for the name")
        answer.tap()
        answer.typeText(name + "\n")
        wait(app.staticTexts[name], "\(name) is not listed")
    }

    /// An entry of the menu of the selected tab.
    private func page(_ file: String, _ entry: String) {
        if app.buttons["hide-keyboard"].exists { app.buttons["hide-keyboard"].tap() }
        app.buttons["tab \(file)"].tap()
        app.buttons[entry].tap()
    }

    func testPreviewShowsUnsavedTextAndAsksBeforeAnAddressOpens() {
        app.openNewProject("markdown")
        newFile("other.txt")
        newFile("a.md")
        app.staticTexts["a.md"].tap()
        wait(editor, "no editor")
        editor.tap()
        editor.typeText(
            "# Guide\n\n[web](https://example.org/a?b=1)\n\n[bad](javascript:alert)\n\n[file](other.txt)\n\n<b>raw</b>\n")

        page("a.md", "Preview")
        let title = app.staticTexts["Guide"]
        wait(title, "no heading in the preview")
        XCTAssertTrue(editor.waitForNonExistence(timeout: 5), "the editor under the preview is within reach")
        XCTAssertEqual(app.keyboards.count, 0, "the keyboard stayed over the preview")
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.lifetime = .keepAlways
        add(shot)

        app.links["web"].tap()
        let question = app.alerts["Open this address outside the app?"]
        wait(question, "no question before the address opens")
        XCTAssertTrue(
            question.staticTexts["Host: example.org\nhttps://example.org/a?b=1"].exists, "the address is not shown whole")
        question.buttons["Cancel"].tap()
        XCTAssertEqual(app.state, .runningForeground)

        app.links["bad"].tap()
        let refused = app.alerts["This link is not opened"]
        wait(refused, "a refused address says nothing")
        XCTAssertFalse(refused.buttons["Open"].exists)
        refused.buttons["Cancel"].tap()

        page("a.md", "Edit")
        wait(editor, "Edit did not bring the editor back")
        XCTAssertTrue((editor.value as? String ?? "").hasPrefix("# Guide"), "the text is gone")
        XCTAssertEqual(app.staticTexts["status-caret"].label, "Line 10, column 1", "the caret is not at its place any more")
        page("a.md", "Preview")
        wait(app.links["file"], "no preview the second time")
        app.links["file"].tap()
        wait(app.buttons["tab other.txt"], "the file did not open")
    }
}
