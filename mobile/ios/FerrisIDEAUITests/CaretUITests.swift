import XCTest

/// The caret stays above the keyboard and its key bar while typing (SPEC-0326 behaviour 86, AK-80).
final class CaretUITests: XCTestCase {
    private var app: XCUIApplication!
    private var editor: XCUIElement { app.textViews["editor"] }

    override func setUp() {
        continueAfterFailure = false
        app = XCUIApplication()
        // The editor's label is then the lower edge of the caret on the screen.
        app.launchEnvironment["FERRIS_IDEA_UITEST_CARET"] = "1"
    }

    private func openNewFile() {
        app.openNewProject("caret")
        app.buttons["New"].tap()
        app.buttons["New file"].tap()
        let answer = app.alerts.textFields.firstMatch
        XCTAssertTrue(answer.waitForExistence(timeout: 10))
        answer.tap()
        answer.typeText("long.txt\n")
        XCTAssertTrue(app.staticTexts["long.txt"].waitForExistence(timeout: 10))
        app.staticTexts["long.txt"].tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 10), "no editor")
        editor.tap()
        app.expectScreenKeyboard()
        XCTAssertTrue(app.buttons["hide-keyboard"].waitForExistence(timeout: 10), "no key bar")
    }

    private func expectCaretInSight(_ when: String) {
        let bar = app.buttons["hide-keyboard"]
        XCTAssertTrue(bar.waitForExistence(timeout: 10), "no key bar \(when)")
        var caret = 0.0
        for _ in 0..<20 {
            caret = Double(editor.label) ?? .infinity
            if caret <= bar.frame.minY, caret > editor.frame.minY { return }
            Thread.sleep(forTimeInterval: 0.2)
        }
        XCTFail("\(when): the caret ends at \(caret), the key bar begins at \(bar.frame.minY)")
    }

    func testTheCaretStaysAboveTheKeyBar() {
        openNewFile()
        editor.typeText((1...40).map { "line \($0)\n" }.joined())
        expectCaretInSight("after typing")
        for i in 41...44 {
            editor.typeText("line \(i)\n")
            expectCaretInSight("after line \(i)")
        }
        // The keyboard goes and comes back: the text is taller for a while, then lower again.
        app.buttons["hide-keyboard"].tap()
        XCTAssertTrue(app.buttons["tool project"].waitForExistence(timeout: 10))
        editor.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.95)).tap()
        expectCaretInSight("after the keyboard came back")
        editor.typeText("end")
        expectCaretInSight("after typing again")
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = "caret"
        shot.lifetime = .keepAlways
        add(shot)
    }
}
