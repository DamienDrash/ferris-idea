import XCTest

@testable import FerrisIDEA

/// What the editor draws for the host's problems (SPEC-0382 behaviours 10 and 14). A UI test has
/// no host to report any, so the text view is given them here and its pixels are read.
@MainActor
final class ProblemMarksTests: XCTestCase {
    private var window: UIWindow!
    private var view: CodeTextView!

    override func setUp() async throws {
        view = CodeTextView()
        view.frame = CGRect(x: 0, y: 0, width: 390, height: 300)
        window = UIWindow(frame: view.frame)
        window.overrideUserInterfaceStyle = .light
        window.addSubview(view)
        window.isHidden = false
        view.text = "import os\nprint(missing)\nx = 1\n"
        view.textChanged()
    }

    private func give(_ severity: ProblemSeverity, line: UInt32, column: UInt32) {
        view.problems = [Problem(severity: severity, message: "m", line: line, column: column, source: "test")]
        view.layoutIfNeeded()
    }

    /// The place, in points, and the strongest colour of what a view draws, straight into an sRGB
    /// bitmap: a layer's backing store has a colour space of its own.
    private func drawn(_ part: UIView) -> (box: CGRect, colour: UInt32)? {
        let (scale, size) = (CGFloat(2), part.bounds.size)
        let (w, h) = (Int(size.width * scale), Int(size.height * scale))
        var pixels = [UInt8](repeating: 0, count: w * h * 4)
        let context = CGContext(
            data: &pixels, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.translateBy(x: 0, y: CGFloat(h))
        context.scaleBy(x: scale, y: -scale)
        UIGraphicsPushContext(context)
        part.traitCollection.performAsCurrent { part.draw(part.bounds) }
        UIGraphicsPopContext()
        context.flush()
        var (box, colour, strongest) = (CGRect.null, UInt32(0), UInt8(0))
        for y in 0..<h {
            for x in 0..<w {
                let i = (y * w + x) * 4
                guard pixels[i + 3] > 40 else { continue }
                box = box.union(CGRect(x: CGFloat(x) / scale, y: CGFloat(y) / scale, width: 1 / scale, height: 1 / scale))
                if pixels[i + 3] > strongest {
                    strongest = pixels[i + 3]
                    // Premultiplied: back to the colour itself.
                    let plain = { (c: UInt8) in UInt32((Double(c) * 255 / Double(strongest)).rounded()) }
                    colour = plain(pixels[i]) << 16 | plain(pixels[i + 1]) << 8 | plain(pixels[i + 2])
                }
            }
        }
        return box.isNull ? nil : (box, colour)
    }

    private func assertColour(_ got: UInt32, _ want: UInt32, line: UInt = #line) {
        for shift in [16, 8, 0] {
            XCTAssertEqual(Double((got >> shift) & 0xFF), Double((want >> shift) & 0xFF), accuracy: 6, line: line)
        }
    }

    func testAWavyLineRunsUnderTheWordInTheColourOfItsSeverity() throws {
        view.layoutIfNeeded()
        XCTAssertNil(drawn(view.wavyLines), "something is drawn without a problem")
        let word = (view.text as NSString).range(of: "missing")
        let from = try XCTUnwrap(view.position(from: view.beginningOfDocument, offset: word.location))
        let to = try XCTUnwrap(view.position(from: from, offset: word.length))
        let place = view.firstRect(for: try XCTUnwrap(view.textRange(from: from, to: to)))

        for (severity, colour) in [(ProblemSeverity.error, Tokens.light.error), (.warning, Tokens.light.warning)] {
            give(severity, line: 2, column: 7)
            let mark = try XCTUnwrap(drawn(view.wavyLines), "no line for \(severity)")
            XCTAssertEqual(mark.box.minX, place.minX, accuracy: 2)
            XCTAssertEqual(mark.box.maxX, place.maxX, accuracy: 3)
            XCTAssertGreaterThan(mark.box.minY, place.midY, "not under the word")
            XCTAssertLessThan(mark.box.maxY, place.maxY + 2, "in the next line")
            assertColour(mark.colour, colour)
        }
    }

    func testAWeakProblemAndAClearedOneDrawNothing() {
        give(.weak, line: 2, column: 7)
        XCTAssertNil(drawn(view.wavyLines))
        give(.error, line: 2, column: 7)
        XCTAssertNotNil(drawn(view.wavyLines))
        view.problems = []
        XCTAssertNil(drawn(view.wavyLines))
    }

    /// The icon takes a tap on its own line only; elsewhere the gutter leaves it to the text, which
    /// places the caret.
    func testOnlyAProblemsLineTakesATapInTheGutter() {
        give(.error, line: 2, column: 7)
        let middle = { (line: Int) in CGPoint(x: 8, y: self.view.rect(ofLine: line).midY) }
        XCTAssertTrue(view.hitTest(middle(1), with: nil) is GutterView)
        XCTAssertFalse(view.hitTest(middle(0), with: nil) is GutterView)
        XCTAssertFalse(view.hitTest(middle(2), with: nil) is GutterView)
        XCTAssertEqual(view.problemLine(atY: middle(1).y), 1)
    }
}
