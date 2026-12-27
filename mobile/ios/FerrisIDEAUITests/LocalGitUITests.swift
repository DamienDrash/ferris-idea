import XCTest

/// Git of a project on the phone, tapped as a person taps it (SPEC-0326 v15 AK-93): clone with a
/// sign-in, commit, push, fetch, pull and the errors, against `scripts/mobile-git-server.py` over
/// TLS. The simulator trusts that server's authority; `TEST_RUNNER_FERRIS_IDEA_GIT_SERVER` names
/// its `server.json`. Without it the test is skipped.
final class LocalGitUITests: XCTestCase {
    private var app: XCUIApplication!
    private var server: [String: Any] = [:]
    private var token: String { server["token"] as? String ?? "" }

    override func setUpWithError() throws {
        continueAfterFailure = false
        guard let path = ProcessInfo.processInfo.environment["FERRIS_IDEA_GIT_SERVER"] else {
            throw XCTSkip("no test Git server")
        }
        let data = try Data(contentsOf: URL(fileURLWithPath: path))
        server = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        app = XCUIApplication()
        app.launch()
    }

    /// Changes the server's side and answers the messages on its `main`, newest first.
    private func control(_ what: String) throws -> [String] {
        let url = try XCTUnwrap(URL(string: "\(server["control"] ?? "")/\(what)"))
        var answer: Data?
        let done = expectation(description: what)
        URLSession.shared.dataTask(with: url) { data, _, _ in
            answer = data
            done.fulfill()
        }.resume()
        wait(for: [done], timeout: 30)
        return String(decoding: try XCTUnwrap(answer, what), as: UTF8.self)
            .split(separator: "\n").map(String.init)
    }

    private func type(_ text: String, into field: XCUIElement) {
        XCTAssertTrue(field.waitForExistence(timeout: 10), "no field \(field)")
        field.tap()
        field.typeText(text)
    }

    private func expectResult(_ part: String) {
        let result = app.staticTexts["git-result"]
        let says = NSPredicate(format: "exists == true AND label CONTAINS %@", part)
        let wait = expectation(for: says, evaluatedWith: result)
        let met = XCTWaiter().wait(for: [wait], timeout: 60)
        XCTAssertEqual(met, .completed, "not \"\(part)\" but \(result.exists ? result.label : "nothing")")
        XCTAssertFalse(result.label.contains(token), "the token is in a message")
    }

    private func expectHead(_ text: String) {
        let says = NSPredicate(format: "label == %@", text)
        let head = app.staticTexts["git-branch"]
        let wait = expectation(for: says, evaluatedWith: head)
        let met = XCTWaiter().wait(for: [wait], timeout: 30)
        XCTAssertEqual(met, .completed, "not \"\(text)\" but \(head.exists ? head.label : "nothing")")
    }

    private func signIn(_ typed: String) {
        let user = app.textFields["git-user"]
        type("ada", into: user)
        type(typed, into: app.secureTextFields["git-token"])
        app.navigationBars["Sign in"].buttons["Sign in"].tap()
    }

    private func newFile(_ name: String) {
        // The button of the open tool window closes it.
        let project = app.buttons["tool project"]
        XCTAssertTrue(project.waitForExistence(timeout: 10))
        if !project.isSelected { project.tap() }
        XCTAssertTrue(app.buttons["New"].waitForExistence(timeout: 10))
        app.buttons["New"].tap()
        app.buttons["New file"].tap()
        let field = app.alerts.textFields.firstMatch
        type(name + "\n", into: field)
        XCTAssertTrue(app.staticTexts[name].waitForExistence(timeout: 10))
        app.buttons["tool commit"].tap()
    }

    private func commit(_ file: String, _ message: String) {
        let row = app.buttons["git-file-" + file]
        XCTAssertTrue(row.waitForExistence(timeout: 20), "\(file) is no change")
        row.tap()
        type(message, into: app.descendants(matching: .any)["git-message"].firstMatch)
        for (id, text) in [("git-name", "Ada"), ("git-email", "ada@example.invalid")] {
            let field = app.textFields[id]
            // Kept from the last commit; an empty field answers its placeholder.
            if field.value as? String == field.placeholderValue { type(text, into: field) }
        }
        // The keyboard may cover the button; a swipe brings it up.
        let button = app.buttons["git-commit"]
        for _ in 0..<3 where !button.isHittable { app.swipeUp() }
        button.tap()
        expectResult("Committed")
    }

    private func shot(_ name: String) {
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = name
        shot.lifetime = .keepAlways
        add(shot)
    }

    private func openClone(_ key: String, _ name: String) throws {
        let clone = app.buttons["clone"]
        XCTAssertTrue(clone.waitForExistence(timeout: 30))
        clone.tap()
        type(try XCTUnwrap(server[key] as? String), into: app.textFields["clone-address"])
        let field = app.textFields["clone-name"]
        XCTAssertEqual(field.value as? String, "demo")
        type(name, into: field)
        app.navigationBars["Clone"].buttons["Clone"].tap()
    }

    func testAServerTheSystemDoesNotTrustGetsNothing() throws {
        for key in ["untrusted", "expired"] {
            try openClone(key, key)
            expectResult("certificate")
            XCTAssertFalse(app.secureTextFields["git-token"].exists, "asked for a token")
            shot("refused-\(key)")
            app.buttons["Close"].tap()
        }
    }

    func testCloneCommitPushFetchAndPull() throws {
        _ = try control("accept")
        let name = "-ui\(Int(Date().timeIntervalSince1970))"
        try openClone("url", name)
        signIn("wrong")
        // The host refuses it, and the app asks again.
        let again = app.staticTexts.containing(NSPredicate(format: "label CONTAINS 'refused'")).firstMatch
        XCTAssertTrue(again.waitForExistence(timeout: 30), "a wrong token is not named")
        signIn(token)

        XCTAssertTrue(app.buttons["tool commit"].waitForExistence(timeout: 60), "the clone did not open")
        XCTAssertTrue(app.staticTexts["README.md"].waitForExistence(timeout: 10))
        app.buttons["tool commit"].tap()
        expectHead("main")

        let stamp = "phone\(Int(Date().timeIntervalSince1970))"
        newFile("\(stamp).txt")
        commit("\(stamp).txt", stamp)
        expectHead("main, 1 to push")
        app.buttons["Push"].tap()
        expectResult("sent to origin/main")
        expectHead("main")
        XCTAssertEqual(try control("log").first, stamp)

        XCTAssertEqual(try control("commit").first, "from the server")
        app.buttons["Fetch"].tap()
        expectResult("new or moved")
        expectHead("main, 1 to pull")
        shot("git-to-pull")
        app.buttons["Pull"].tap()
        expectResult("from origin/main")
        expectHead("main")

        // Commits on both sides: nothing is merged, and the message says so.
        _ = try control("commit")
        newFile("\(stamp)b.txt")
        commit("\(stamp)b.txt", "\(stamp)b")
        app.buttons["Push"].tap()
        expectResult("pull first")
        app.buttons["Pull"].tap()
        expectResult("commits of their own")
        shot("git-both-sides")

        XCTAssertFalse(app.debugDescription.contains(token), "the token is on the screen")
        forget()
        app.buttons["Fetch"].tap()
        XCTAssertTrue(app.textFields["git-user"].waitForExistence(timeout: 30), "a forgotten token still signs in")
    }

    private func forget() {
        let forget = app.buttons["Forget the token of this host"]
        for _ in 0..<3 where !forget.isHittable { app.swipeUp() }
        forget.tap()
        XCTAssertTrue(forget.waitForNonExistence(timeout: 10))
    }

    /// The server's hook declines and repeats the token; its words are shown without it.
    func testADeclinedPushShowsTheServersWordsWithoutTheToken() throws {
        _ = try control("accept")
        // A port of its own: no sign-in of another test is stored for it.
        try openClone("second", "-d\(Int(Date().timeIntervalSince1970))")
        signIn(token)
        XCTAssertTrue(app.buttons["tool commit"].waitForExistence(timeout: 60), "the clone did not open")
        let stamp = "declined\(Int(Date().timeIntervalSince1970))"
        newFile("\(stamp).txt")
        commit("\(stamp).txt", stamp)
        _ = try control("decline")
        app.buttons["Push"].tap()
        expectResult("not today")
        shot("git-declined")
        XCTAssertNotEqual(try control("accept").first, stamp)
        forget()
    }
}
