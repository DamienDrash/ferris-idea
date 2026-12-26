import XCTest

@testable import FerrisIDEA

/// A host lost while pairing is said on the start page (SPEC-0326 behaviours 14 and 24).
@MainActor
final class PairingTests: XCTestCase {
    private final class Pairing: PairingInProgress, @unchecked Sendable {
        private let lost: Bool

        init(lost: Bool) {
            self.lost = lost
            super.init(noHandle: NoHandle())
        }

        required init(unsafeFromHandle handle: UInt64) { fatalError("only in tests") }

        override func confirm() throws -> String {
            if lost { throw MobileError.Disconnected(message: "The host went away.") }
            return address()
        }
        // Nothing of this name was ever paired.
        override func address() -> String { "127.0.0.1:1" }
    }

    private func confirmed(lost: Bool) async -> AppModel {
        let model = AppModel()
        let pairing = Pairing(lost: lost)
        model.screen = .digits(pairing)
        await model.confirm(pairing)
        return model
    }

    func testAHostLostBeforeTheProjectOpensLeavesTheDigits() async {
        let model = await confirmed(lost: false)
        guard case .pair = model.screen else { return XCTFail("the digits are asked for again") }
        XCTAssertNotNil(model.error, "nobody says why the project did not open")
    }

    func testAHostLostWhileConfirmingIsSaid() async {
        let model = await confirmed(lost: true)
        guard case .pair = model.screen else { return XCTFail("still at the digits") }
        XCTAssertEqual(model.error, "The host went away.")
    }

    /// VoiceOver says the digits one by one, not as one number (SPEC-0378, hand test 226).
    func testAScreenReaderSaysTheDigitsOneByOne() {
        XCTAssertEqual(DigitsView.oneByOne("042117"), "0, 4, 2, 1, 1, 7")
    }
}
