import SwiftUI
import XCTest

@testable import FerrisIDEA

/// A covered editor keeps everything but its place in the accessibility tree (SPEC-0326 behaviour 85, AK-79).
@MainActor
final class CoveredTests: XCTestCase {
    final class Stage: ObservableObject {
        @Published var covered = false
        @Published var open = true
        @Published var text = (1...400).map { "line \($0)" }.joined(separator: "\n")
        var started = 0
        var ended = 0
        @Published var changed = false
        var told: [Bool] = []
    }

    struct Scene: View {
        @ObservedObject var stage: Stage

        var body: some View {
            ZStack {
                if stage.open { Coverable { Inner() }.covered(stage.covered) }
            }
            .environmentObject(stage)
        }
    }

    struct Inner: View {
        @EnvironmentObject var stage: Stage

        var body: some View {
            CodeEditor(text: $stage.text, path: "a.txt")
                .task { stage.started += 1 }
                .onDisappear { stage.ended += 1 }
        }
    }

    /// What the content is told about the phone, read inside a `Coverable`.
    struct Told: View {
        @EnvironmentObject var stage: Stage
        @Environment(\.verticalSizeClass) var height
        @Environment(\.scenePhase) var phase

        var body: some View {
            Color.clear.onChange(of: [height == .compact, phase == .background], initial: true) { _, now in stage.told = now }
        }
    }

    private var window: UIWindow!

    override func tearDown() async throws { window?.isHidden = true }

    private func show(_ stage: Stage) throws { try show(Scene(stage: stage)) }

    private func show(_ view: some View) throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        window = UIWindow(windowScene: scene)
        window.rootViewController = UIHostingController(rootView: view)
        window.makeKeyAndVisible()
        settle()
    }

    private func settle() { RunLoop.main.run(until: Date().addingTimeInterval(0.5)) }

    private func all<V: UIView>(_ type: V.Type, _ view: UIView) -> [V] {
        (view as? V).map { [$0] } ?? view.subviews.flatMap { all(type, $0) }
    }

    /// Hidden itself, or below a hidden view.
    private func hidden(_ view: UIView) -> Bool { sequence(first: view, next: \.superview).contains(where: \.isHidden) }

    /// Its container says that nothing is in it.
    private func outOfReach(_ view: UIView) -> Bool {
        sequence(first: view, next: \.superview).contains { $0.next is CoverController && $0.accessibilityElements?.isEmpty == true }
    }

    func testTextCaretPlaceAndUndoSurviveBeingCovered() throws {
        let stage = Stage()
        try show(stage)
        let editor = try XCTUnwrap(all(CodeTextView.self, window).first, "no editor")
        XCTAssertFalse(hidden(editor))
        let before = stage.text
        editor.selectedRange = NSRange(location: 1200, length: 0)
        editor.becomeFirstResponder()
        editor.insertText("typed")
        settle()
        XCTAssertEqual(stage.text.count, before.count + 5)
        XCTAssertEqual(editor.undoManager?.canUndo, true)
        editor.resignFirstResponder()
        editor.setContentOffset(CGPoint(x: 0, y: 700), animated: false)
        settle()

        stage.covered = true
        settle()
        XCTAssertTrue(hidden(editor), "the covered editor is not hidden")
        XCTAssertTrue(outOfReach(editor), "the covered editor is in the accessibility tree")
        XCTAssertNotNil(editor.window, "a covered editor stays in the window")
        XCTAssertEqual([stage.started, stage.ended], [1, 0], "covering ended the editor's tasks")

        stage.covered = false
        settle()
        XCTAssertTrue(all(CodeTextView.self, window).first === editor, "another editor came back")
        XCTAssertFalse(hidden(editor))
        XCTAssertFalse(outOfReach(editor), "the editor did not come back to the accessibility tree")
        XCTAssertEqual(editor.selectedRange, NSRange(location: 1205, length: 0))
        XCTAssertEqual(editor.contentOffset.y, 700, accuracy: 1)
        XCTAssertEqual([stage.started, stage.ended], [1, 0], "the editor was opened again")
        editor.undoManager?.undo()
        settle()
        XCTAssertEqual(stage.text, before, "undo does not take back what was typed before")

        // Closed, it is gone: the document is closed in `onDisappear`.
        stage.open = false
        settle()
        XCTAssertEqual(stage.ended, 1, "a closed editor did not end")
    }

    /// Something shown inside a covered view must not come back by itself.
    func testInsideACoveredViewEverythingIsCovered() throws {
        struct Nested: View {
            var body: some View { Coverable { CodeEditor(text: .constant("a"), path: "a") }.covered(false).covered(true) }
        }
        try show(Nested())
        let editor = try XCTUnwrap(all(CodeTextView.self, window).first)
        XCTAssertTrue(hidden(editor))
        XCTAssertTrue(outOfReach(editor))
    }

    /// The system's own change, as when the phone is turned: no view around has set the value.
    func testTheContentFollowsAChangeOfTheSystem() throws {
        struct Outer: View {
            let stage: Stage
            var body: some View { Coverable { Told() }.environmentObject(stage) }
        }
        let stage = Stage()
        try show(Outer(stage: stage))
        window.rootViewController?.traitOverrides.verticalSizeClass = .regular
        settle()
        XCTAssertEqual(stage.told.first, false)
        window.rootViewController?.traitOverrides.verticalSizeClass = .compact
        settle()
        XCTAssertEqual(stage.told.first, true, "the content still has the old size class")
    }

    /// A turned phone and an app that goes to the background, where an editor hands over what was typed.
    func testTheContentFollowsTheSizeClassAndThePhase() throws {
        struct Outer: View {
            @ObservedObject var stage: Stage
            var body: some View {
                Coverable { Told() }
                    .environment(\.verticalSizeClass, stage.changed ? .compact : .regular)
                    .environment(\.scenePhase, stage.changed ? .background : .active)
                    .environmentObject(stage)
            }
        }
        let stage = Stage()
        try show(Outer(stage: stage))
        XCTAssertEqual(stage.told, [false, false])
        stage.changed = true
        settle()
        XCTAssertEqual(stage.told, [true, true], "the content was not told of the change")
    }
}
