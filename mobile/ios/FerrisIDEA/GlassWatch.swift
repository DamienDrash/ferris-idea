import SwiftUI
import UIKit

/// Where a view that takes text stands: the frame lays itself out for it.
enum Zone: Equatable {
    case editor
    case tool(Tool)
}

extension UIResponder {
    @MainActor private static weak var found: UIResponder?

    /// What takes the keys now.
    @MainActor static var current: UIResponder? {
        found = nil
        UIApplication.shared.sendAction(#selector(tellCurrent), to: nil, from: nil, for: nil)
        return found
    }

    @MainActor @objc private func tellCurrent() { UIResponder.found = self }

    /// The part of the project's screen it is in; `nil` in a sheet or a question over it.
    @MainActor var frameZone: Zone? {
        var at: UIResponder? = self
        while let here = at {
            if let zone = (here as? CoverController)?.zone { return zone }
            at = here.next
        }
        return nil
    }

    @MainActor static func hideKeyboard() {
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }

    /// Moves the caret of the field that has the keyboard.
    @MainActor static func moveCaret(_ by: Int) {
        guard let field = current as? UITextInput, let range = field.selectedTextRange,
            let to = field.position(from: by < 0 ? range.start : range.end, offset: by)
        else { return }
        field.selectedTextRange = field.textRange(from: to, to: to)
    }
}

/// What SwiftUI does not say of the window: how the interface stands (also after a turn by 180 degrees,
/// which changes no size), the keyboard, whether a finger is down, and where the keys go.
@MainActor
final class GlassWatch: ObservableObject {
    @Published private(set) var orientation = UIInterfaceOrientation.portrait
    @Published private(set) var fills = true
    @Published private(set) var keyboard: CGFloat = 0
    @Published private(set) var focus = FrameFocus.code
    /// A finger is down. Not published: a new drawing at each touch would rebuild an open menu under the finger.
    fileprivate var pressed = false {
        didSet {
            guard !pressed, held else { return }
            held = false
            objectWillChange.send()
        }
    }
    /// A change waits for the finger to lift.
    private var held = false
    /// The layout on the glass now; it stays while a finger is down.
    private var last: Placed?
    private weak var window: UIWindow?
    private var scene: NSKeyValueObservation?
    private var keys = CGRect.null

    init() {
        let center = NotificationCenter.default
        for name in [UIResponder.keyboardWillShowNotification, UIResponder.keyboardWillChangeFrameNotification] {
            center.addObserver(self, selector: #selector(keyboardMoves), name: name, object: nil)
        }
        center.addObserver(self, selector: #selector(keyboardHides), name: UIResponder.keyboardWillHideNotification, object: nil)
        for name in [UITextField.textDidBeginEditingNotification, UITextView.textDidBeginEditingNotification] {
            center.addObserver(self, selector: #selector(began), name: name, object: nil)
        }
    }

    @objc private func keyboardMoves(_ note: Notification) {
        keys = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect ?? .null
        look()
    }

    @objc private func keyboardHides() {
        keys = .null
        look()
    }

    @objc private func began() { look() }

    /// The keyboard counts when the project's own fields have it, and when it stands at the lower edge:
    /// a tablet's small one floats, and only the suggestions' bar goes with a hardware keyboard.
    private func look() {
        guard let window else { return }
        let zone = UIResponder.current?.frameZone
        var height: CGFloat = 0
        if !keys.isNull, zone != nil || (keyboard > 0 && UIResponder.current == nil) {
            let covered = window.convert(keys, from: window.screen.coordinateSpace)
            if covered.maxY >= window.bounds.maxY - 1, covered.height > 100 { height = max(0, window.bounds.maxY - covered.minY) }
        }
        let now: FrameFocus =
            switch zone {
            case .tool(.terminal): .terminal
            case .tool: .toolField
            case .editor, nil: .code
            }
        if keyboard != height { keyboard = height }
        if focus != now, zone != nil || height == 0 { focus = now }
    }

    fileprivate func attach(_ window: UIWindow?) {
        guard let window, window !== self.window else { return }
        self.window = window
        window.addGestureRecognizer(FingerWatch(self))
        // UIKit says every turn here, also one that changes no size.
        scene = window.windowScene?.observe(\.effectiveGeometry, options: [.initial]) { [weak self] scene, _ in
            Task { @MainActor in self?.turned(scene) }
        }
    }

    fileprivate func resized() {
        guard let scene = window?.windowScene else { return }
        Task { @MainActor [weak self] in self?.turned(scene) }
    }

    private func turned(_ scene: UIWindowScene) {
        let now = scene.effectiveGeometry.interfaceOrientation
        if orientation != now, now != .unknown { orientation = now }
        let whole = window.map { $0.bounds.size == $0.screen.bounds.size } ?? true
        if fills != whole { fills = whole }
    }

    /// The layout for what is there now. While a finger is down nothing moves under it, but a turn and
    /// the drag of a tool window (behaviour 16).
    func placed(_ glass: Glass, _ work: FrameWork, dragging: Bool) -> Placed {
        let window = frameWindow(glass)
        let now = Placed(window, work)
        if let last, pressed, !dragging, last.window.width == window.width, last.window.height == window.height {
            held = last != now
            return last
        }
        last = now
        return now
    }
}

/// Sees every finger and takes none from the views.
private final class FingerWatch: UIGestureRecognizer, UIGestureRecognizerDelegate {
    private weak var watch: GlassWatch?
    private var down: Set<UITouch> = []

    init(_ watch: GlassWatch) {
        self.watch = watch
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesEnded = false
        delegate = self
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        down.formUnion(touches)
        tell(true)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { lift(touches) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { lift(touches) }

    private func lift(_ touches: Set<UITouch>) {
        down.subtract(touches)
        if down.isEmpty { state = .failed }
    }

    override func reset() {
        down = []
        tell(false)
    }

    private func tell(_ now: Bool) {
        if watch?.pressed != now { watch?.pressed = now }
    }

    func gestureRecognizer(_ a: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith b: UIGestureRecognizer) -> Bool { true }
    override func canPrevent(_ other: UIGestureRecognizer) -> Bool { false }
    override func canBePrevented(by other: UIGestureRecognizer) -> Bool { false }
}

/// Hands the window to the watch.
struct GlassProbe: UIViewRepresentable {
    let watch: GlassWatch

    func makeUIView(context: Context) -> ProbeView {
        let view = ProbeView()
        view.watch = watch
        view.isUserInteractionEnabled = false
        view.isAccessibilityElement = false
        return view
    }

    func updateUIView(_ view: ProbeView, context: Context) {}

    final class ProbeView: UIView {
        weak var watch: GlassWatch?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            watch?.attach(window)
        }

        override func layoutSubviews() {
            super.layoutSubviews()
            watch?.resized()
        }
    }
}
