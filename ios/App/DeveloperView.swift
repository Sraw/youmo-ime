import SwiftUI

/// 开发者: Android's DeveloperFragment, what of it an iPhone has. The clipboard is emptied on its own page.
struct DeveloperView: View {
    @State private var verbose = Shared.settings?.bool(forKey: Journal.verboseKey) ?? false
    @State private var inspector = Shared.settings?.bool(forKey: Journal.inspectorKey) ?? false
    @State private var panics: UInt32 = 0

    var body: some View {
        Form {
            Section {
                NavigationLink { LogsView() } label: { Text("实时日志") }.accessibilityIdentifier("dev-logs").searched("real_time_logs")
                Toggle("详细记录日志", isOn: $verbose)
                    .accessibilityIdentifier("setting-\(Journal.verboseKey)")
                    .searched(Journal.verboseKey)
                    .changed(verbose) {
                        Shared.settings?.set($0, forKey: Journal.verboseKey)
                        Journal.open(keyboard: false)
                    }
            } footer: {
                Text("出了什么事、什么时候：没有你打的字、词和剪贴板内容，可以导出发给我们。键盘的那些，允许完全访问才记得下。")
            }
            Section {
                Toggle("编辑器信息检查器", isOn: $inspector)
                    .accessibilityIdentifier("setting-\(Journal.inspectorKey)")
                    .searched(Journal.inspectorKey)
                    .changed(inspector) { Shared.settings?.set($0, forKey: Journal.inspectorKey) }
            } footer: {
                Text("打开后，键盘的 ⋯ 面板里多一个 ⓘ：点它看现在的输入框说自己是什么框。")
            }
            Section { Text("引擎出错（panic）\(panics) 次").accessibilityIdentifier("dev-panics") }
        }
        .navigationTitle("开发者")
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { panics = Journal.dir.map { journalPanics(dir: $0.path) } ?? 0 }
    }
}

/// 实时日志: Android's LogActivity, over the log the app and the keyboard keep.
struct LogsView: View {
    private struct Line: Identifiable {
        let id: Int
        let text: String
        // after the time: "2026-12-25T01:02:03.004Z E keyboard: …"
        var plain: Bool { text.dropFirst(24).hasPrefix(" I ") }
    }

    @State private var text = ""
    @State private var lines: [Line] = []
    @State private var exported: URL?
    @State private var failed: String?
    private let every = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    var body: some View {
        ScrollViewReader { at in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 4) {
                    ForEach(lines) { l in
                        Text(l.text)
                            .font(.caption.monospaced())
                            .foregroundStyle(l.plain ? Color.secondary : Color.primary)
                            .textSelection(.enabled)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 12)
                .accessibilityIdentifier("log-lines")
            }
            .changed(lines.last?.id ?? -1) { at.scrollTo($0, anchor: .bottom) }
        }
        .navigationTitle("实时日志")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .navigationBarTrailing) {
                Button("清空", action: clear).disabled(lines.isEmpty).accessibilityIdentifier("log-clear")
                Button("导出", action: export).accessibilityIdentifier("log-export")
            }
        }
        .onAppear(perform: read)
        .onReceive(every) { _ in read() }
        .sheet(isPresented: Binding(get: { exported != nil }, set: { if !$0 { exported = nil } })) {
            if let exported { ShareSheet(url: exported) }
        }
        .alert("实时日志", isPresented: Binding(get: { failed != nil }, set: { if !$0 { failed = nil } })) {
            Button("好") {}
        } message: { Text(failed ?? "") }
    }

    private func read() {
        let now = Journal.dir.map { journalRead(dir: $0.path) } ?? ""
        guard now != text else { return }
        text = now
        lines = now.split(separator: "\n").enumerated().map { Line(id: $0.offset, text: String($0.element)) }
    }

    func clear() {
        if let dir = Journal.dir { journalClear(dir: dir.path) }
        try? FileManager.default.removeItem(at: Self.exports)
        read()
    }

    /// The last export alone is in it, until the next or 清空.
    static let exports = FileManager.default.temporaryDirectory.appendingPathComponent("log-export", isDirectory: true)

    static func write(_ text: String) throws -> URL {
        let time = ISO8601DateFormatter().string(from: Date()).replacingOccurrences(of: ":", with: "-")
        try? FileManager.default.removeItem(at: exports)
        try FileManager.default.createDirectory(at: exports, withIntermediateDirectories: true)
        let out = exports.appendingPathComponent("youmo-log-\(time).txt")
        try Data((header() + text).utf8).write(to: out)
        return out
    }

    /// Android's DeviceInfo: what the log is of, nothing of the user's.
    static func header() -> String {
        var u = utsname()
        uname(&u)
        let model = withUnsafeBytes(of: &u.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        let system = ProcessInfo.processInfo.operatingSystemVersion
        return ["--------- Device Info", "OS: iOS \(system.majorVersion).\(system.minorVersion).\(system.patchVersion)", "Device: \(model)",
                "--------- Build Info", "Version: \(AboutView.version)", "Commit Time: \(ISO8601DateFormatter().string(from: AboutView.committed))",
                "Build Git Hash: \(AboutView.commit)", "Data: \(AboutView.data)", "--------- Packs", "Text pack: \(PackImport.status())",
                "Engine panics: \(Journal.dir.map { journalPanics(dir: $0.path) } ?? 0)", "--------- Log", ""].joined(separator: "\n")
    }

    private func export() {
        do { exported = try Self.write(text) } catch {
            failed = "导出失败：\(PackImport.said(error))"
        }
    }
}
