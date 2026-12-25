import SwiftUI

/// A file another app opens with this one, by its content then its name: the rule every platform shares
/// (`youmo-backup`'s `opened_file`).
enum OpenedFiles {
    static func kind(of url: URL) -> OpenedFile {
        // one that does not open goes by its name: its own import then says why
        openedFile(head: (try? LayoutModel.read(url, most: Int(openedFileHead()))) ?? Data(), name: url.lastPathComponent)
    }

    static func removeCopy(_ url: URL) {
        if PackImport.isSystemCopy(url, home: URL(fileURLWithPath: NSHomeDirectory())) { try? FileManager.default.removeItem(at: url) }
    }

    private static let keptDir = FileManager.default.temporaryDirectory.appendingPathComponent("opened-words")

    /// What the last process left of the user's words, as this one starts: [kept]'s, and what 导入词库 wrote of a file read
    /// as its page closed ([readThrough]).
    static func dropKept() {
        let fm = FileManager.default
        try? fm.removeItem(at: keptDir)
        let all = (try? fm.contentsOfDirectory(at: fm.temporaryDirectory, includingPropertiesForKeys: nil)) ?? []
        for f in all where f.lastPathComponent.hasPrefix(readPrefix) { try? fm.removeItem(at: f) }
    }

    private static let readPrefix = "words-"

    /// Where 导入词库 writes a file read through, or one to export.
    static func readThrough() -> URL {
        FileManager.default.temporaryDirectory.appendingPathComponent(readPrefix + UUID().uuidString)
    }

    /// [at], the page's own ([kept]): once imported, refused or closed.
    static func drop(_ at: URL) {
        let dir = at.deletingLastPathComponent()
        if dir.deletingLastPathComponent().path == keptDir.path {
            try? FileManager.default.removeItem(at: dir)
        } else {
            removeCopy(at)
        }
    }

    /// The system's copy out of its inbox, which is swept as the app goes to the background: 导入词库's questions read the
    /// file more than once. Another app's file stays where it is.
    static func kept(_ url: URL) -> URL {
        guard PackImport.isSystemCopy(url, home: URL(fileURLWithPath: NSHomeDirectory())) else { return url }
        let fm = FileManager.default
        let dir = keptDir.appendingPathComponent(UUID().uuidString)
        let at = dir.appendingPathComponent(url.lastPathComponent)
        do {
            try fm.createDirectory(at: dir, withIntermediateDirectories: true)
            try fm.moveItem(at: url, to: at)
            return at
        } catch {
            return url
        }
    }
}

/// The files other apps open, asked about over the first page in the order they came: the next once no question, sheet or
/// import is there, this queue's or any page's. SwiftUI does not show an alert or a sheet asked for while another is.
final class OpenedModel: ObservableObject {
    static let shared = OpenedModel()

    struct File: Identifiable {
        let id = UUID()
        let url: URL
    }

    /// The question about a pack, about a dictionary, and one that is nothing the app imports.
    @Published var pack: File?
    @Published var words: File?
    @Published var refused: File?
    /// 导入词库's page with a dictionary said yes to.
    @Published var page: File?
    /// Imports of packs and word lists going on, their page there or not.
    var importing = 0
    @Published private var next: [() -> Void] = []
    private var looking = false

    /// Whether a file still in the system's inbox waits to be read.
    var asking: Bool { pack != nil || words != nil || !next.isEmpty || LayoutModel.shared.busy || SchemeModel.shared.reading }

    /// Whether a file waits for what is there now to close.
    var waiting: Bool { !next.isEmpty }

    func open(_ url: URL, _ kind: OpenedFile) {
        next.append { self.ask(url, kind) }
        look()
    }

    /// [ask] once nothing is there and nothing is read.
    func later(_ ask: @escaping () -> Void) {
        next.append(ask)
        look()
    }

    func show(_ f: File) {
        let kept = File(url: OpenedFiles.kept(f.url))
        next.insert({ self.page = kept }, at: 0)
        look()
    }

    private var busy: Bool {
        importing > 0 || LayoutModel.shared.busy || SchemeModel.shared.reading || ThemeModel.shared.busy || BackupModel.shared.busy
    }

    private static var covered: Bool {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
            .contains { $0.rootViewController?.presentedViewController != nil }
    }

    private func look() {
        guard !looking else { return }
        looking = true
        look(clear: 0)
    }

    /// [clear]: how many looks found nothing there; SwiftUI shows and hears of the end a little after.
    private func look(clear: Int) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
            if self.busy || Self.covered { return self.look(clear: 0) }
            if clear < 3 { return self.look(clear: clear + 1) }
            if let again = self.unshown() {
                self.next.insert(again, at: 0)
            } else if self.next.isEmpty {
                return self.looking = false
            } else {
                self.next.removeFirst()()
            }
            self.look(clear: 0)
        }
    }

    /// A file's question or what is said of it, asked for while another page's sheet was there: taken back, to ask again.
    private func unshown() -> (() -> Void)? {
        let (layout, theme, scheme, backup) = (LayoutModel.shared, ThemeModel.shared, SchemeModel.shared, BackupModel.shared)
        let own = Self.takeBack(self, \.pack) ?? Self.takeBack(self, \.words) ?? Self.takeBack(self, \.page) ?? Self.takeBack(self, \.refused)
        if let own { return own }
        let look = Self.takeBack(layout, \.opened) ?? Self.takeBack(layout, \.asking) ?? Self.takeBack(layout, \.message)
        if let look = look ?? Self.takeBack(theme, \.opened) ?? Self.takeBack(theme, \.message) { return look }
        // one picked on the schemes' page is asked about there
        if scheme.opened?.outside != false {
            let asked = Self.takeBack(scheme, \.opened) ?? Self.takeBack(scheme, \.added) ?? Self.takeBack(scheme, \.message)
            if let asked { return asked }
        }
        return Self.takeBack(backup, \.read) ?? Self.takeBack(backup, \.message)
    }

    private static func takeBack<Model, Value>(_ m: Model, _ at: ReferenceWritableKeyPath<Model, Value?>) -> (() -> Void)? {
        guard let value = m[keyPath: at] else { return nil }
        m[keyPath: at] = nil
        return { m[keyPath: at] = value }
    }

    private func ask(_ url: URL, _ kind: OpenedFile) {
        switch kind {
        case .backup: BackupModel.shared.open(url, given: true)
        case .theme: ThemeModel.shared.open(url, given: true)
        case .scheme: SchemeModel.shared.open(url, given: true)
        case .layout: LayoutModel.shared.open(url, given: true)
        case .pack: pack = File(url: url)
        case .dictionary: words = File(url: url)
        case .other:
            OpenedFiles.removeCopy(url)
            refused = File(url: url)
        }
    }
}

/// The questions about a pack ([importPack] with a yes) and a dictionary opened from another app, 导入词库's page with
/// the latter, and what is said of a file that is nothing the app imports.
struct OpenedQuestions: ViewModifier {
    let importPack: (URL) -> Void
    @ObservedObject private var model = OpenedModel.shared

    func body(content: Content) -> some View {
        content
            .alert("资源包", isPresented: Binding(get: { model.pack != nil }, set: { if !$0 { model.pack = nil } }), presenting: model.pack) { f in
                Button("取消", role: .cancel) { OpenedFiles.removeCopy(f.url) }
                Button("确定") { importPack(f.url) }
            } message: { _ in Text("您想导入这个资源包吗？") }
            .alert("拼音词库", isPresented: Binding(get: { model.words != nil }, set: { if !$0 { model.words = nil } }), presenting: model.words) { f in
                Button("取消", role: .cancel) { OpenedFiles.removeCopy(f.url) }
                Button("确定") { model.show(f) }
            } message: { _ in Text("您想导入这个词库吗？") }
            .alert("不是能导入的文件", isPresented: Binding(get: { model.refused != nil }, set: { if !$0 { model.refused = nil } })) { Button("好") {} }
            .sheet(item: $model.page) { f in
                Pages {
                    WordFilesView(opened: f.url)
                        .toolbar { ToolbarItem(placement: .cancellationAction) { Button("关闭") { model.page = nil } } }
                }
            }
    }
}
