// The accessibility tree of a running Ferris IDEA as macOS shows it to a screen reader, read through
// the public accessibility API (SPEC-0319 AK-13; scripts/ax-conformance.py compares it with the UI
// driver's tree). One JSON line per element: role, name, value, identifier and actions. It sends no
// input and starts no screen reader. The calling program needs Accessibility access in System
// Settings; without it this ends with 3.
//
//   swift scripts/ax-tree.swift <pid>
import ApplicationServices
import Foundation

func fail(_ text: String, _ code: Int32) -> Never {
    FileHandle.standardError.write((text + "\n").data(using: .utf8)!)
    exit(code)
}
guard CommandLine.arguments.count == 2, let pid = Int32(CommandLine.arguments[1]) else {
    fail("usage: ax-tree <pid>", 2)
}
guard AXIsProcessTrusted() else { fail("this program has no Accessibility access", 3) }

func attr(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}

var count = 0
func walk(_ e: AXUIElement, _ depth: Int) {
    count += 1
    guard count < 20000, depth < 60 else { return }
    var line: [String: Any] = ["depth": depth]
    for (key, name) in [("role", kAXRoleAttribute), ("title", kAXTitleAttribute),
                        ("description", kAXDescriptionAttribute), ("value", kAXValueAttribute),
                        ("id", "AXIdentifier")] {
        if let s = attr(e, name) as? String, !s.isEmpty { line[key] = s }
    }
    var names: CFArray?
    if AXUIElementCopyActionNames(e, &names) == .success, let list = names as? [String] {
        line["actions"] = list
    }
    let data = try! JSONSerialization.data(withJSONObject: line, options: [.sortedKeys])
    print(String(data: data, encoding: .utf8)!)
    for c in attr(e, kAXChildrenAttribute) as? [AXUIElement] ?? [] { walk(c, depth + 1) }
}

let app = AXUIElementCreateApplication(pid)
// The first question switches the window's accessibility on; the tree comes with its next frames.
func windows() -> [AXUIElement] { attr(app, kAXWindowsAttribute) as? [AXUIElement] ?? [] }
for w in windows() { _ = attr(w, kAXChildrenAttribute) }
Thread.sleep(forTimeInterval: 2)
for w in windows() { walk(w, 0) }
