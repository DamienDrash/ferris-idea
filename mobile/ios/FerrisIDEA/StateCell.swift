import SwiftUI
import UIKit

/// What the state cell says to VoiceOver: what runs, then the problems of the open file.
func stateName(running: Int, problems: Int) -> String {
    let bad = problems == 0 ? "no problems" : problems == 1 ? "1 problem" : "\(problems) problems"
    return (running == 0 ? "Nothing runs" : "\(running) running") + ", " + bad
}

/// What runs and the open file's problems, always on screen in the same place and width (SPEC-0382
/// behaviour 20). One finger wide it shows the more urgent of the two: the problems.
struct StateCell: View {
    @EnvironmentObject private var shell: Shell
    @Environment(\.accessibilityReduceMotion) private var still
    let narrow: Bool
    @State private var open = false

    var body: some View {
        let running = shell.running.count
        let problems = shell.selected.flatMap { shell.problems[$0] } ?? 0
        Button { open = true } label: {
            HStack(spacing: 4) {
                if running > 0, !(narrow && problems > 0) {
                    if !still { Turning() } else if !narrow { Text("runs") }
                    Text("\(running)")
                }
                if problems > 0 || running == 0 || !narrow {
                    Icon(problems > 0 ? "problem.warning" : "test.passed", size: 14)
                    if problems > 0 { Text("\(problems)") }
                }
            }
            .font(.caption).foregroundStyle(Theme.text).lineLimit(1)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(Rectangle())
        }
        .accessibilityLabel(stateName(running: running, problems: problems))
        .accessibilityHint("Shows what runs")
        .accessibilityIdentifier("state")
        .sheet(isPresented: $open) { StateSheet() }
    }
}

/// The moving mark of something that runs.
private struct Turning: View {
    var body: some View {
        TimelineView(.animation) { time in
            Circle().trim(from: 0, to: 0.7).stroke(Theme.success, style: StrokeStyle(lineWidth: 2, lineCap: .round))
                .frame(width: 11, height: 11)
                .rotationEffect(.degrees(time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1) * 360))
        }
        .accessibilityHidden(true)
    }
}

/// What runs, each with its way there and Stop, then the problems.
private struct StateSheet: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var shell: Shell
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            PanelList {
                ErrorRow()
                if shell.running.isEmpty {
                    Text("Nothing runs here, and no agent works.").foregroundStyle(Theme.textMuted)
                }
                ForEach(Array(shell.running.enumerated()), id: \.offset) { _, one in row(one) }
                if let path = shell.selected {
                    let problems = shell.problems[path] ?? 0
                    Section("Problems") {
                        HStack {
                            Text("\((path as NSString).lastPathComponent): \(problems == 0 ? "none" : "\(problems)")")
                            Spacer()
                            if let show = shell.actions[path]?.more.first(where: { $0.name == problemsEntry })?.act {
                                Button("Show") { go(show) }
                            }
                        }
                    }
                }
            }
            .buttonStyle(PanelButton())
            .navigationTitle("What runs")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { dismiss() } } }
        }
        .task {
            while !Task.isCancelled {
                await shell.countRunning()
                try? await Task.sleep(for: .seconds(2))
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func row(_ one: Running) -> some View {
        HStack {
            VStack(alignment: .leading) {
                Text(one.name)
                Text(details(one))
                    .font(.caption).foregroundStyle(Theme.textMuted)
            }
            Spacer()
            if let stop = one.stop {
                // A terminal ends with its shell, not only the program in it.
                let word = one.tool == .terminal ? "Close" : "Stop"
                Button(word) { Task { _ = await model.run { try stop() } } }.accessibilityLabel("\(word) \(one.name)")
            }
            // The tool windows show this device's own work.
            if one.by == nil { Button("Show") { go { shell.show(one.tool) } }.accessibilityLabel("Show \(one.name)") }
        }
    }

    private func details(_ one: Running) -> String {
        [one.tool.title, one.by.map { "by \($0)" }, one.since.map { "since \($0.formatted(date: .omitted, time: .shortened))" }]
            .compactMap { $0 }.joined(separator: ", ")
    }

    /// Another sheet can come only after this one has gone.
    private func go(_ there: @escaping () -> Void) {
        dismiss()
        Task {
            try? await Task.sleep(for: .milliseconds(600))
            there()
        }
    }
}

/// Time and battery, in the turned phone's free rail: the system shows neither there (behaviour 51).
struct ClockView: View {
    @State private var battery: Int?

    var body: some View {
        TimelineView(.everyMinute) { time in
            VStack(spacing: 2) {
                Text(time.date.formatted(.dateTime.hour(.defaultDigits(amPM: .omitted)).minute()))
                if let battery { Text("\(battery) %") }
            }
            .font(.caption2).foregroundStyle(Theme.textMuted).lineLimit(1).fixedSize()
            .dynamicTypeSize(...DynamicTypeSize.xLarge)
        }
        .accessibilityElement(children: .combine)
        .onAppear {
            UIDevice.current.isBatteryMonitoringEnabled = true
            read()
        }
        .onDisappear { UIDevice.current.isBatteryMonitoringEnabled = false }
        .onReceive(NotificationCenter.default.publisher(for: UIDevice.batteryLevelDidChangeNotification)) { _ in read() }
    }

    private func read() {
        let level = UIDevice.current.batteryLevel
        battery = level < 0 ? nil : Int((level * 100).rounded())
    }
}
