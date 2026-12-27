import XCTest

@testable import FerrisIDEA

final class ShellTextTests: XCTestCase {
    func testOneFileIsCountedAsOne() {
        XCTAssertEqual(unsavedChanges(1), "1 file has unsaved changes")
        XCTAssertEqual(unsavedChanges(2), "2 files have unsaved changes")
    }
}
