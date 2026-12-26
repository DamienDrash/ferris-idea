import SwiftUI
import UIKit

extension EnvironmentValues {
    /// Whether something lies over this view, or a view it is in is hidden.
    var covered: Bool {
        get { self[Covered.self] }
        set { self[Covered.self] = newValue }
    }

    private struct Covered: EnvironmentKey { static let defaultValue = false }
}

extension View {
    /// Out of reach for the screen reader while `on`; what is inside keeps its state. UIKit views
    /// under it (a `NavigationStack`, a list, a text view) need a `Coverable` around them.
    func covered(_ on: Bool) -> some View { modifier(Cover(on: on)) }
}

private struct Cover: ViewModifier {
    @Environment(\.covered) private var above
    let on: Bool

    func body(content: Content) -> some View {
        // Never `accessibilityHidden(false)` inside a covered view: it would bring this part back.
        content.accessibilityHidden(on || above).environment(\.covered, on || above)
    }
}

/// A tool window or an editor in a view controller of its own, which is not there for the screen
/// reader while it is covered (SPEC-0326 behaviour 85).
///
/// SwiftUI hands its UIKit views to the accessibility tree by a list of its own, which keeps a view
/// that is hidden and even one that has left the window. So its list gets only an empty UIKit view
/// here, which says itself what is in it: nothing while it is covered. The content stays in the
/// window: leaving it would end the content's tasks and open an editor's file again, without what
/// was typed.
struct Coverable<Content: View>: View {
    @Environment(\.self) private var values
    /// The part of the project's screen it is, for the keyboard.
    var zone: Zone?
    @ViewBuilder let content: () -> Content

    var body: some View {
        CoverHost(root: AnyView(told), covered: values.covered, zone: zone)
    }

    /// The content with everything the views around it have put into the environment. `values` alone is
    /// not renewed when the phone is turned: what changes from outside is read, and handed on, by name.
    private var told: some View {
        content()
            .environment(\.covered, false)
            .environment(\.verticalSizeClass, values.verticalSizeClass)
            .environment(\.horizontalSizeClass, values.horizontalSizeClass)
            .environment(\.dynamicTypeSize, values.dynamicTypeSize)
            .environment(\.colorScheme, values.colorScheme)
            .environment(\.scenePhase, values.scenePhase)
            .environment(\.isEnabled, values.isEnabled)
            .environment(\.self, values)
    }
}

private struct CoverHost: UIViewControllerRepresentable {
    let root: AnyView
    let covered: Bool
    let zone: Zone?

    func makeUIViewController(context: Context) -> CoverController { CoverController(root, covered: covered, zone: zone) }

    func updateUIViewController(_ controller: CoverController, context: Context) {
        controller.host.rootView = root
        controller.covered = covered
    }

    /// The content goes once. Left to the two controllers it would disappear twice, and an editor
    /// closes its document then.
    static func dismantleUIViewController(_ controller: CoverController, coordinator: ()) {
        controller.host.rootView = AnyView(EmptyView())
    }
}

final class CoverController: UIViewController {
    let host: UIHostingController<AnyView>
    let zone: Zone?
    var covered: Bool { didSet { if covered != oldValue { cover() } } }

    init(_ root: AnyView, covered: Bool, zone: Zone? = nil) {
        host = UIHostingController(rootView: root)
        self.covered = covered
        self.zone = zone
        // The text runs to the glass; it insets itself above the home indicator.
        if zone == .editor { host.safeAreaRegions = [] }
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("not from a storyboard") }

    override func viewDidLoad() {
        super.viewDidLoad()
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        host.view.backgroundColor = .clear
        view.addSubview(host.view)
        host.didMove(toParent: self)
        cover()
    }

    /// The frame has kept what is inside clear of the glass's edges (SPEC-0382 behaviour 51).
    override func loadView() { view = zone == nil ? UIView() : EdgeView() }

    private func cover() {
        guard isViewLoaded else { return }
        // What is hidden takes no keys.
        if covered, zone != nil { view.endEditing(true) }
        host.view.isHidden = covered
        view.accessibilityElements = covered ? [] : nil
    }
}

/// Nothing in it is inset again at the sides. The lower inset stays, so that a list scrolls clear of the
/// home indicator.
private final class EdgeView: UIView {
    override var safeAreaInsets: UIEdgeInsets {
        UIEdgeInsets(top: 0, left: 0, bottom: super.safeAreaInsets.bottom, right: 0)
    }
}
