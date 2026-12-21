import SwiftUI

/// One of the desktop's icons (SPEC-0382 behaviour 4), by its name in scripts/mobile-icons.py.
/// It grows with Dynamic Type and says nothing to VoiceOver: the text or the button beside it does.
struct Icon: View {
    let name: String
    @ScaledMetric private var size: CGFloat

    init(_ name: String, size: CGFloat = 18) {
        self.name = name
        _size = ScaledMetric(wrappedValue: size)
    }

    /// The icon of a file's type, from the desktop's own table.
    static func of(file name: String) -> String {
        let name = (name.lowercased() as NSString).lastPathComponent
        // Like the desktop, the part after the last dot, also of a name that starts with one.
        let ext = name.contains(".") ? String(name.split(separator: ".", omittingEmptySubsequences: false).last ?? "") : ""
        return FileIcons.byName[name] ?? FileIcons.byExtension[ext] ?? FileIcons.other
    }

    var body: some View {
        Image(name).resizable().scaledToFit().frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// A file or folder in a list, with its icon.
struct EntryLabel: View {
    let name: String
    var folder = false

    var body: some View {
        HStack(spacing: 8) {
            Icon(folder ? "folder" : Icon.of(file: name))
            Text(name).accessibilityLabel(folder ? "\(name), folder" : name)
        }
    }
}
