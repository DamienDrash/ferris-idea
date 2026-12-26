import SwiftUI

extension View {
    /// A page of a tool window: its title row in the desktop's look, with the page's own `actions`.
    func toolPage<Actions: View>(_ title: String, @ViewBuilder actions: () -> Actions) -> some View {
        modifier(ToolPage(title: title, actions: actions()))
    }

    func toolPage(_ title: String) -> some View { toolPage(title) { EmptyView() } }
}

/// A tool window's title row: its name, its actions, and the buttons for its size and to hide it. Beside
/// the code a drag of the row sideways sets the width (SPEC-0382 behaviour 51).
private struct ToolPage<Actions: View>: ViewModifier {
    @EnvironmentObject private var shell: Shell
    @Environment(\.isPresented) private var pushed
    @Environment(\.dismiss) private var dismiss
    let title: String
    let actions: Actions
    @State private var from: Double?

    func body(content: Content) -> some View {
        VStack(spacing: 0) {
            if shell.place.titled {
                row
                Theme.border.frame(height: 1)
            }
            content.frame(maxHeight: .infinity)
        }
        .background(Theme.island)
        .toolbar(.hidden, for: .navigationBar)
    }

    private var row: some View {
        HStack(spacing: 0) {
            if pushed {
                Button { dismiss() } label: { Icon("chevron.down").rotationEffect(.degrees(90)).button() }
                    .accessibilityLabel("Back")
            }
            Text(title).font(.subheadline.weight(.semibold)).lineLimit(1).truncationMode(.middle)
                .accessibilityAddTraits(.isHeader)
                .padding(.leading, pushed ? 0 : 12)
            Spacer(minLength: 4)
            actions
            // Without room for both the core gives it the whole middle: no other size to choose.
            if shell.whole || !shell.place.covers {
                Button { shell.whole.toggle() } label: { Icon(shell.whole ? "down" : "up").button() }
                    .accessibilityLabel(shell.whole ? "Smaller tool window" : "Larger tool window")
            }
            Button { shell.hide() } label: { Icon("hide").button() }.accessibilityLabel("Hide tool window")
        }
        .buttonStyle(.plain)
        .foregroundStyle(Theme.text)
        .padding(.trailing, shell.place.titleEnd)
        .frame(height: shell.place.row)
        .frame(maxWidth: .infinity)
        .dynamicTypeSize(barSizes)
        .background(Theme.window)
        .contentShape(Rectangle())
        .background { GeometryReader { area in Color.clear.preference(key: Width.self, value: area.size.width) } }
        .onPreferenceChange(Width.self) { width = $0 }
        .gesture(drag, including: shell.place.upright || shell.place.covers ? .subviews : .all)
    }

    @State private var width = 0.0

    private var drag: some Gesture {
        DragGesture(minimumDistance: 8, coordinateSpace: .global)
            .onChanged { move in
                if from == nil {
                    from = width
                    shell.dragging = true
                }
                shell.toolWidth = (from ?? width) + move.translation.width
            }
            .onEnded { _ in
                from = nil
                shell.dragging = false
            }
    }

    private struct Width: PreferenceKey {
        static var defaultValue: Double { 0 }
        static func reduce(value: inout Double, nextValue: () -> Double) { value = max(value, nextValue()) }
    }
}
