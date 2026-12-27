import XCTest

extension XCUIApplication {
    /// Starts the app and makes a project on the phone, as a person does on the start page; returns its name.
    @discardableResult
    func openNewProject(_ prefix: String) -> String {
        launch()
        XCTAssertTrue(staticTexts["On this iPhone"].waitForExistence(timeout: 30), "no start page")
        // Below the projects there are already, however many.
        let field = textFields["new-local-project"]
        for _ in 0..<10 where !(field.exists && field.isHittable) { swipeUp() }
        XCTAssertTrue(field.waitForExistence(timeout: 10), "no field for a new project")
        field.tap()
        let name = "\(prefix)\(Int(Date().timeIntervalSince1970))"
        field.typeText(name)
        // The list moves its row up out of the coming keyboard: a tap during that move meets the keyboard.
        let create = buttons["Create"]
        var frame = CGRect.null
        for _ in 0..<20 where create.frame != frame {
            frame = create.frame
            Thread.sleep(forTimeInterval: 0.3)
        }
        create.tap()
        XCTAssertTrue(buttons["New"].waitForExistence(timeout: 10), "the project did not open")
        return name
    }

    /// The keyboard is on the glass. A simulator that has seen a hardware keyboard keeps it below the edge,
    /// also in later runs (docs/ops/MOBILE_TESTS.md).
    func expectScreenKeyboard() {
        let keyboard = keyboards.firstMatch
        XCTAssertTrue(keyboard.waitForExistence(timeout: 10), "the text took no focus")
        for _ in 0..<20 where keyboard.frame.minY >= windows.firstMatch.frame.maxY { Thread.sleep(forTimeInterval: 0.3) }
        XCTAssertLessThan(
            keyboard.frame.minY, windows.firstMatch.frame.maxY,
            "the keyboard stays below the edge: the simulator remembers a hardware keyboard")
    }
}
