// SPEC-0281 v5 behaviour 10: checks what a screen reader gets from a system alert of Ferris IDEA on
// macOS, through the public accessibility API that VoiceOver itself uses. It does not replace a
// person listening to VoiceOver (hand test 206 step 2); it shows whether the alert reaches the
// accessibility clients the same way as a plain AppKit alert does.
//
// Usage (the calling terminal needs Accessibility access in System Settings):
//   swift scripts/macos-alert-ax-check.swift watch <pid> <seconds>
//       Observes the running Ferris IDEA <pid> for <seconds>; open a system alert meanwhile (Delete in
//       the project tree, or `ferris-idea quit` with MCP over HTTP on). Prints every notification and
//       the state once a sheet is open, then PASS or FAIL.
//   swift scripts/macos-alert-ax-check.swift reference
//       Shows a plain AppKit alert sheet in a window of this script and checks it the same way: the
//       baseline the result of `watch` is compared with.
//
// PASS needs: the sheet is announced (AXSheetCreated) and focused (AXFocusedUIElementChanged ending
// inside the sheet); every notification names an element of known role; the application's focused
// element is the sheet itself or, with keyboard navigation on, a button of the sheet; the sheet
// holds a static text with the question and at least one button.
import AppKit
import ApplicationServices

func attr(_ e: AXUIElement, _ a: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, a as CFString, &v) == .success ? v : nil
}
func role(_ e: AXUIElement) -> String { attr(e, "AXRole") as? String ?? "?" }
func desc(_ e: AXUIElement) -> String {
    let text = (attr(e, "AXTitle") as? String) ?? (attr(e, "AXValue") as? String) ?? ""
    return "\(role(e)) '\(text.prefix(50))'"
}
func inSheet(_ e: AXUIElement) -> Bool {
    if role(e) == "AXSheet" { return true }
    if let top = attr(e, "AXTopLevelUIElement"), role(top as! AXUIElement) == "AXSheet" { return true }
    return false
}

final class Watch {
    var notes: [(String, AXUIElement)] = []
    let start = Date()
}

func observe(pid: pid_t, seconds: Double) -> Bool {
    guard AXIsProcessTrusted() else {
        print("FAIL: this process has no Accessibility access (System Settings › Privacy & Security › Accessibility)")
        return false
    }
    let app = AXUIElementCreateApplication(pid)
    let watch = Watch()
    var observer: AXObserver?
    let made = AXObserverCreate(pid, { _, element, note, refcon in
        let watch = Unmanaged<Watch>.fromOpaque(refcon!).takeUnretainedValue()
        watch.notes.append((note as String, element))
        print(String(format: "%6.2f", Date().timeIntervalSince(watch.start)), note as String, desc(element))
        fflush(stdout)
    }, &observer)
    guard made == .success, let observer = observer else { print("FAIL: no observer for pid \(pid)"); return false }
    let refcon = Unmanaged.passUnretained(watch).toOpaque()
    // A starting application answers only once its run loop runs.
    while AXObserverAddNotification(observer, app, "AXSheetCreated" as CFString, refcon) != .success {
        if Date().timeIntervalSince(watch.start) > 20 { print("FAIL: pid \(pid) does not answer"); return false }
        usleep(100_000)
    }
    for note in ["AXWindowCreated", "AXFocusedWindowChanged", "AXFocusedUIElementChanged", "AXAnnouncementRequested"] {
        let r = AXObserverAddNotification(observer, app, note as CFString, refcon)
        if r != .success && r != .notificationAlreadyRegistered { print("FAIL: cannot observe \(note) (\(r.rawValue))"); return false }
    }
    CFRunLoopAddSource(CFRunLoopGetCurrent(), AXObserverGetRunLoopSource(observer), .defaultMode)
    print("observing pid \(pid) for \(Int(seconds)) s")
    var sheetSeen: AXUIElement?
    let end = Date().addingTimeInterval(seconds)
    while Date() < end {
        CFRunLoopRunInMode(.defaultMode, 0.25, false)
        if let w = attr(app, "AXFocusedWindow"), role(w as! AXUIElement) == "AXSheet" { sheetSeen = (w as! AXUIElement) }
        if sheetSeen != nil && watch.notes.contains(where: { $0.0 == "AXFocusedUIElementChanged" }) {
            CFRunLoopRunInMode(.defaultMode, 0.5, false)
            break
        }
    }
    guard let sheet = sheetSeen else { print("FAIL: no sheet became the focused window"); return false }
    var problems: [String] = []
    if !watch.notes.contains(where: { $0.0 == "AXSheetCreated" }) { problems.append("no AXSheetCreated") }
    let focusNotes = watch.notes.filter { $0.0 == "AXFocusedUIElementChanged" }
    if let last = focusNotes.last { if !inSheet(last.1) { problems.append("the last focus change is outside the sheet: \(desc(last.1))") } }
    else { problems.append("no AXFocusedUIElementChanged") }
    for (note, element) in watch.notes where ["AXUnknown", "?"].contains(role(element)) && note != "AXAnnouncementRequested" {
        problems.append("\(note) names an element of unknown role")
    }
    let keyboardNavigation = NSApplication.shared.isFullKeyboardAccessEnabled
    if let focused = attr(app, "AXFocusedUIElement") {
        let f = focused as! AXUIElement
        let ok = role(f) == "AXSheet" || (keyboardNavigation && role(f) == "AXButton" && inSheet(f))
        print("focused element: \(desc(f)) (keyboard navigation \(keyboardNavigation ? "on" : "off"))")
        if !ok { problems.append("focused element \(desc(f)) is not the sheet\(keyboardNavigation ? " or a button of it" : "")") }
    } else { problems.append("no focused element") }
    let children = (attr(sheet, "AXChildren") as? [AXUIElement]) ?? []
    print("sheet: " + children.map(desc).joined(separator: ", "))
    if !children.contains(where: { role($0) == "AXStaticText" }) { problems.append("the sheet has no static text") }
    if !children.contains(where: { role($0) == "AXButton" }) { problems.append("the sheet has no button") }
    if problems.isEmpty { print("PASS"); return true }
    print("FAIL: " + problems.joined(separator: "; "))
    return false
}

let args = CommandLine.arguments
switch args.count > 1 ? args[1] : "" {
case "watch" where args.count == 4:
    exit(observe(pid: pid_t(args[2])!, seconds: Double(args[3])!) ? 0 : 1)
case "reference":
    // The reference runs in a child process of this script: an application can observe only
    // another process's notifications reliably.
    if args.count == 3 && args[2] == "--child" {
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        let window = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 500, height: 400),
                              styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.title = "Alert reference"
        window.orderFront(nil)
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
            let alert = NSAlert()
            alert.messageText = "Delete file \"a.txt\"?"
            alert.informativeText = "Deleted files stay in Local History."
            alert.addButton(withTitle: "Delete")
            alert.addButton(withTitle: "Cancel")
            alert.beginSheetModal(for: window) { _ in app.terminate(nil) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 15) { app.terminate(nil) }
        app.run()
        exit(0)
    }
    // Compiled first, so that the observed process is the one that shows the alert.
    let binary = FileManager.default.temporaryDirectory.appendingPathComponent("macos-alert-ax-check-\(getpid())")
    let compile = Process()
    compile.executableURL = URL(fileURLWithPath: "/usr/bin/swiftc")
    compile.arguments = ["-O", #filePath, "-o", binary.path]
    try! compile.run()
    compile.waitUntilExit()
    defer { try? FileManager.default.removeItem(at: binary) }
    let child = Process()
    child.executableURL = binary
    child.arguments = ["reference", "--child"]
    try! child.run()
    let ok = observe(pid: child.processIdentifier, seconds: 60)
    child.terminate()
    try? FileManager.default.removeItem(at: binary)
    exit(ok ? 0 : 1)
default:
    print("usage: swift scripts/macos-alert-ax-check.swift watch <pid> <seconds> | reference")
    exit(2)
}
