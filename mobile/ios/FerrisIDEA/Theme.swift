import CoreText
import SwiftUI
import UIKit

/// The desktop's colours (SPEC-0382 behaviour 1) as SwiftUI colours that follow the phone's
/// appearance: `Ferris IDEA Dark` when it is dark, `Ferris IDEA Light` when it is light (behaviour 2).
enum Theme {
    static let window = token(\.window)
    static let island = token(\.island)
    static let popup = token(\.popup)
    static let border = token(\.border)
    static let text = token(\.text)
    static let textMuted = token(\.textMuted)
    static let link = token(\.link)
    static let accent = token(\.accent)
    static let onAccent = token(\.onAccent)
    static let selection = token(\.selection)
    static let selectionInactive = token(\.selectionInactive)
    static let tabSelected = token(\.tabSelected)
    static let tabUnderline = token(\.tabUnderline)
    static let error = token(\.error)
    static let warning = token(\.warning)
    static let success = token(\.success)
    static let editorBackground = token(\.editorBackground)
    static let editorText = token(\.editorText)
    static let caretRow = token(\.caretRow)
    static let editorSelection = token(\.editorSelection)
    static let lineNumber = token(\.lineNumber)

    static func token(_ key: KeyPath<Tokens.Palette, UInt32>) -> Color {
        Color(uiColor: uiToken(key))
    }

    static func uiToken(_ key: KeyPath<Tokens.Palette, UInt32>) -> UIColor {
        UIColor { traits in
            let rgb = (traits.userInterfaceStyle == .dark ? Tokens.dark : Tokens.light)[keyPath: key]
            return UIColor(
                red: CGFloat((rgb >> 16) & 0xFF) / 255, green: CGFloat((rgb >> 8) & 0xFF) / 255,
                blue: CGFloat(rgb & 0xFF) / 255, alpha: 1)
        }
    }

    /// JetBrains Mono, shipped with the app (behaviour 3), at the size of a text style and
    /// scaled with Dynamic Type.
    static func mono(_ style: Font.TextStyle) -> Font {
        let size: CGFloat =
            switch style {
            case .caption: 12
            case .footnote: 13
            default: 17
            }
        return .custom("JetBrainsMono-Regular", size: size, relativeTo: style)
    }

    /// Registers the app's copy of JetBrains Mono for this process (no Info.plist list needed).
    static func registerFonts() {
        for name in ["jetbrains_mono_regular", "jetbrains_mono_bold"] {
            if let url = Bundle.main.url(forResource: name, withExtension: "ttf") {
                CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil)
            }
        }
    }

    /// The bars and the tab bar in the desktop's colours, set once at start (behaviours 5, 6).
    @MainActor static func applyToBars() {
        registerFonts()
        let bar = UINavigationBarAppearance()
        bar.configureWithOpaqueBackground()
        bar.backgroundColor = uiToken(\.window)
        bar.shadowColor = uiToken(\.border)
        bar.titleTextAttributes = [.foregroundColor: uiToken(\.text)]
        bar.largeTitleTextAttributes = [.foregroundColor: uiToken(\.text)]
        UINavigationBar.appearance().standardAppearance = bar
        UINavigationBar.appearance().scrollEdgeAppearance = bar
        let tabs = UITabBarAppearance()
        tabs.configureWithOpaqueBackground()
        tabs.backgroundColor = uiToken(\.island)
        tabs.shadowColor = uiToken(\.border)
        for item in [tabs.stackedLayoutAppearance, tabs.inlineLayoutAppearance, tabs.compactInlineLayoutAppearance] {
            item.normal.iconColor = uiToken(\.textMuted)
            item.normal.titleTextAttributes = [.foregroundColor: uiToken(\.textMuted)]
            item.selected.iconColor = uiToken(\.accent)
            item.selected.titleTextAttributes = [.foregroundColor: uiToken(\.text)]
        }
        UITabBar.appearance().standardAppearance = tabs
        UITabBar.appearance().scrollEdgeAppearance = tabs
    }
}

/// A list as a desktop tool window: plain rows on the `island` panel, `border` separators,
/// no inset-grouped cards (SPEC-0382 behaviour 6). Every row gets the island's background.
struct PanelList<Content: View>: View {
    @ViewBuilder let content: () -> Content

    var body: some View {
        List {
            Group { content() }
                .listRowBackground(Theme.island)
                .listRowSeparatorTint(Theme.border)
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Theme.island)
    }
}
