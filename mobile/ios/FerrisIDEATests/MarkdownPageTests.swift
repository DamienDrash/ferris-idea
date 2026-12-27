import XCTest

@testable import FerrisIDEA

/// The texts the Markdown preview draws (SPEC-0326 behaviours 79 and 81).
final class MarkdownPageTests: XCTestCase {
    private var folder: URL!
    private var project: LocalProject!

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: folder.appending(path: "p"), withIntermediateDirectories: true)
        project = try openLocalProject(
            root: folder.appending(path: "p").path(percentEncoded: false),
            stateDir: folder.appending(path: "s").path(percentEncoded: false))
    }

    override func tearDownWithError() throws { try FileManager.default.removeItem(at: folder) }

    private func page(_ text: String) throws -> MarkdownPage {
        MarkdownPage(try project.markdown(path: "a.md", text: text))
    }

    func testALinkIsANumberAndNeverTheAddressOfTheFile() throws {
        let page = try page("😀 [**web**](https://example.org/a) and [bad](javascript:alert)")
        let runs = page.texts[0][0].runs.filter { $0.link != nil }
        XCTAssertEqual(runs.map { String(page.texts[0][0][$0.range].characters) }, ["web", "bad"])
        XCTAssertEqual(runs.map { $0.link?.scheme }, [MarkdownPage.scheme, MarkdownPage.scheme])
        XCTAssertEqual(runs[0].inlinePresentationIntent, .stronglyEmphasized)
        guard case .outside(let address, let host, _)? = page.link(runs[0].link!) else { return XCTFail("no web link") }
        XCTAssertEqual([address, host], ["https://example.org/a", "example.org"])
        guard case .refused? = page.link(runs[1].link!) else { return XCTFail("not refused") }
        XCTAssertNil(page.link(URL(string: "https://example.org/a")!))
        XCTAssertNil(page.link(URL(string: "\(MarkdownPage.scheme)://7")!))
    }

    func testCodeKeepsEveryCharacterAcrossItsParts() throws {
        let code = (1...250).map { "x\($0) = \"é😀\"  # \($0)" }.joined(separator: "\n")
        let parts = try page("```python\n\(code)\n```").texts[0]
        XCTAssertEqual(parts.count, 3)
        XCTAssertEqual(parts.map { String($0.characters) }.joined(separator: "\n"), code)
        XCTAssertTrue(parts[2].runs.contains { $0.foregroundColor != nil }, "no colours")
    }

    func testAnUnusualHostIsPointedOut() {
        let text = MarkdownPreviewView.message(.outside(address: "https://exаmple.org/", host: "exаmple.org", unusualHost: true))
        XCTAssertTrue(text.contains("look like another") && text.hasSuffix("https://exаmple.org/"))
    }
}
