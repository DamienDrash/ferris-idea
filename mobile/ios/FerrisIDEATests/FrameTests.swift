import UIKit
import XCTest

@testable import FerrisIDEA

/// What the app hands to the core's layout, and what the bars offer (SPEC-0382 behaviours 16, 50, 51).
final class FrameTests: XCTestCase {
    /// An iPhone 17 turned, its lower end at the left or at the right.
    private func turned(_ orientation: UIInterfaceOrientation) -> Glass {
        Glass(
            size: CGSize(width: 874, height: 402), safe: UIEdgeInsets(top: 0, left: 62, bottom: 20, right: 62),
            orientation: orientation)
    }

    private func work(_ tool: ToolSize? = nil, focus: FrameFocus = .code, lite: Bool = false) -> FrameWork {
        FrameWork(
            focus: focus, tool: tool, stripOffers: false, debugging: false, lite: lite, wired: wiredControls(lite: lite))
    }

    func testTheIslandIsAtTheSideTheInterfaceStandsFor() throws {
        // The insets are the same on both sides: only the orientation tells.
        XCTAssertEqual(frameWindow(turned(.landscapeRight)).cutout, FrameRect(x: 14, y: 138.5, width: 37, height: 125))
        XCTAssertEqual(frameWindow(turned(.landscapeLeft)).cutout, FrameRect(x: 823, y: 138.5, width: 37, height: 125))
        let upright = frameWindow(
            Glass(size: CGSize(width: 402, height: 874), safe: UIEdgeInsets(top: 62, left: 0, bottom: 34, right: 0)))
        XCTAssertEqual(upright.cutout, FrameRect(x: 138.5, y: 14, width: 125, height: 37))
        XCTAssertEqual(upright.cornerRadius, 62)
        let bar = try XCTUnwrap(upright.indicator)
        XCTAssertEqual(bar.x + bar.width / 2, 201, accuracy: 0.1)
        XCTAssertGreaterThan(bar.y, 840)
    }

    func testAnUnknownDepthTakesTheWidestCutOut() throws {
        let cut = try XCTUnwrap(CutOut.of(inset: 80))
        XCTAssertEqual([cut.edge, cut.depth], [0, 80])
        for known in CutOut.table {
            XCTAssertLessThanOrEqual(known.length, cut.length)
            XCTAssertLessThanOrEqual(known.radius, cut.radius)
            XCTAssertLessThanOrEqual(known.edge + known.depth, known.inset, "the cut-out lies inside its inset")
        }
        XCTAssertNil(CutOut.of(inset: 20), "a home button's status bar is no cut-out")
    }

    func testAWindowThatDoesNotFillTheGlassHasNoCorners() {
        var glass = Glass(
            size: CGSize(width: 1210, height: 834), safe: UIEdgeInsets(top: 24, left: 0, bottom: 20, right: 0),
            orientation: .landscapeLeft, pad: true)
        XCTAssertNil(frameWindow(glass).cutout, "a tablet has none")
        XCTAssertGreaterThan(frameWindow(glass).cornerRadius, 0)
        glass.fills = false
        XCTAssertEqual(frameWindow(glass).cornerRadius, 0)
    }

    func testOnlyWhatHasAnActionIsOffered() {
        let lite = wiredControls(lite: true)
        for control: FrameControl in [.run, .stop, .branch, .configuration, .toolTerminal, .toolAgents] {
            XCTAssertFalse(lite.contains(control), "\(control)")
        }
        for lite in [true, false] {
            let wired = wiredControls(lite: lite)
            XCTAssertEqual(wired.count, Set(wired).count, "each once")
            // The state cell and the way out of the keyboard are never missing.
            for control: FrameControl in [.stateCell, .hideKeyboard, .more] { XCTAssertTrue(wired.contains(control)) }
            for control in wired where "\(control)".hasPrefix("tool") { XCTAssertNotNil(toolOf(control), "\(control)") }
        }
    }

    /// A project on the phone has the tool windows that work without a host, Commit among them, on every glass.
    func testAProjectOnThePhoneHasItsCommitWindowOnEveryGlass() {
        let own: Set<Tool> = [.project, .search, .run, .commit]
        XCTAssertEqual(Set(wiredControls(lite: true).compactMap(toolOf)), own)
        let upright = Glass(
            size: CGSize(width: 402, height: 874), safe: UIEdgeInsets(top: 62, left: 0, bottom: 34, right: 0),
            orientation: .portrait, pad: false)
        let pad = Glass(
            size: CGSize(width: 834, height: 1210), safe: UIEdgeInsets(top: 24, left: 0, bottom: 20, right: 0),
            orientation: .portrait, pad: true)
        for glass in [upright, turned(.landscapeLeft), turned(.landscapeRight), pad] {
            let shown = Placed(frameWindow(glass), work(lite: true)).bars.flatMap(\.controls).compactMap { toolOf($0.control) }
            XCTAssertTrue(shown.contains(.commit), "\(glass.size)")
            XCTAssertTrue(own.isSuperset(of: shown), "\(glass.size): \(shown)")
        }
    }

    /// AK-33 and AK-34 on the values of real phones: this app's table, the core's layout.
    func testNoControlLiesUnderTheIslandAndNoneChangesItsSide() {
        for focus in [FrameFocus.code, .toolField, .terminal] {
            for tool: ToolSize? in [nil, .beside(width: nil), .whole] where focus == .code || tool != nil {
                for keyboard in [CGFloat(0), 200] where focus == .code || keyboard > 0 {
                    var orders: [[FrameControl]] = []
                    for orientation in [UIInterfaceOrientation.landscapeLeft, .landscapeRight] {
                        var glass = turned(orientation)
                        glass.keyboard = keyboard
                        let placed = Placed(frameWindow(glass), work(tool, focus: focus))
                        let places = placed.bars.flatMap(\.controls)
                        orders.append(places.map(\.control))
                        for place in places {
                            for forbidden in [placed.window.cutout, placed.window.indicator].compactMap({ $0 }) {
                                let (a, b) = (place.touch.cg, forbidden.cg)
                                XCTAssertTrue(a.intersection(b).isEmpty, "\(place.control) lies under \(b)")
                            }
                            XCTAssertGreaterThanOrEqual(min(place.touch.width, place.touch.height), 44, "\(place.control)")
                        }
                    }
                    XCTAssertEqual(orders[0], orders[1])
                }
            }
        }
    }

    func testChipsAndKeysFillWhatTheControlsLeave() {
        let bar = FrameRect(x: 0, y: 700, width: 412, height: 44)
        let hide = FrameRect(x: 0, y: 700, width: 44, height: 44)
        let cell = FrameRect(x: 316, y: 700, width: 96, height: 44)
        XCTAssertEqual(rest(of: bar, controls: [hide]), FrameRect(x: 44, y: 700, width: 368, height: 44))
        XCTAssertEqual(rest(of: bar, controls: [cell]), FrameRect(x: 0, y: 700, width: 316, height: 44))
        XCTAssertEqual(rest(of: bar, controls: []), bar)
        let upright = FrameRect(x: 600, y: 0, width: 176, height: 88)
        XCTAssertEqual(
            rest(of: upright, controls: [FrameRect(x: 732, y: 44, width: 44, height: 44)]),
            FrameRect(x: 600, y: 0, width: 176, height: 44))
    }

    func testATabletsToolWindowStandsBesideTheTabsAndTheCode() throws {
        let glass = Glass(
            size: CGSize(width: 1210, height: 834), safe: UIEdgeInsets(top: 24, left: 0, bottom: 20, right: 0),
            orientation: .landscapeLeft, pad: true)
        let beside = Placed(frameWindow(glass), work(.beside(width: nil)))
        let (tool, code) = (try XCTUnwrap(beside.tool), try XCTUnwrap(beside.code))
        XCTAssertEqual(tool.right, code.x)
        XCTAssertEqual(beside.bars.first { $0.bar == .tabRow }?.area.x, code.x)
        let whole = Placed(frameWindow(glass), work(.whole))
        XCTAssertNil(whole.code)
        XCTAssertFalse(whole.bars.contains { $0.bar == .tabRow })
    }
}
