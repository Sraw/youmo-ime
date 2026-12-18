import SwiftUI

/// 导入辅助码码表: a `字=码` file read by the engine's own rules into the App Group's learning directory, which the
/// keyboard reads as an input starts (with 完全访问; without it the keyboard sees none).
struct AuxCodeView: View {
    @State private var kept = AuxKept(chars: 0, onLuan17: false)
    @State private var picking = false
    @State private var said: String?

    nonisolated static func imported() -> AuxKept {
        Shared.learningDir().map { auxCodeImported(userDir: $0.path) } ?? AuxKept(chars: 0, onLuan17: false)
    }

    /// [luan17]: whether 双拼 is set to 乱序17, the only one told why it has no 形 with the table.
    static func summary(_ kept: AuxKept, luan17: Bool) -> String {
        if kept.chars == 0 { return "还没有导入：选一个每行一个「字=码」的文本文件，替换上次导入的" }
        let count = "已导入 \(kept.chars) 个字；再导入一个文件就替换"
        return kept.onLuan17 || !luan17 ? count : count + "\n乱序17 上用不了：这份码表的字母不是按声母编的（自然码、鹤形、墨奇的是）"
    }

    var body: some View {
        Form {
            Section {
                Button { picking = true } label: { SettingLabel(title: "导入辅助码码表", summary: Self.summary(kept, luan17: Shared.settings?.string(forKey: EngineOptions.scheme) == "Luan17")) }
                    .foregroundStyle(Color.primary)
                    .accessibilityIdentifier("auxImport")
                if let said { Text(said).foregroundStyle(.secondary).accessibilityIdentifier("auxSaid") }
                Text("键盘要开「完全访问」才读得到导入的码表；内置的自然码不用。").font(.subheadline).foregroundStyle(.secondary)
            }
        }
        // the saved table read off the main thread: up to 8 MB to parse
        .task { kept = await Task.detached { Self.imported() }.value }
        .navigationTitle("辅助码码表")
        .navigationBarTitleDisplayMode(.inline)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.plainText, .data]) { r in
            guard case .success(let url) = r else { return }
            Task {
                // up to 8 MB read, parsed, sorted and synced to disk: off the main thread
                let (text, now) = await Task.detached { Self.read(url) }.value
                said = text
                if let now { kept = now }
            }
        }
    }

    /// What the import says, and the table kept where it was done.
    private nonisolated static func read(_ url: URL) -> (String, AuxKept?) {
        let opened = url.startAccessingSecurityScopedResource()
        defer { if opened { url.stopAccessingSecurityScopedResource() } }
        guard let dir = Shared.learningDir() else { return ("没有导入：App Group 不可用", nil) }
        // a byte past the engine's most (8 MB), so a big file picked by mistake is not read whole: Rust says too_large
        guard let head = try? FileHandle(forReadingFrom: url) else { return ("没有导入：读不出这个文件", nil) }
        defer { try? head.close() }
        let bytes: Data
        do { bytes = try head.read(upToCount: (8 << 20) + 1) ?? Data() } catch { return ("没有导入：读不出这个文件", nil) }
        let done = auxCodeImport(userDir: dir.path, bytes: bytes)
        switch done.failure {
        case nil: return ("导入了 \(done.chars) 个字（\(done.codes) 个码），\(done.skipped) 行读不懂跳过了",
                          AuxKept(chars: done.chars, onLuan17: done.onLuan17))
        case "too_large": return ("没有导入：文件太大", nil)
        case "empty": return ("没有导入：没有一行是「字=码」", nil)
        case "not_text": return ("没有导入：不是 UTF-8 文本文件", nil)
        default: return ("没有导入：存不下", nil)
        }
    }
}
