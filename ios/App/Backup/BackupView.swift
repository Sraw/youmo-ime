import SwiftUI

/// The backup page's work and what it asks and says, which a `.youmobackup` opened from elsewhere does over any page.
/// Main thread.
final class BackupModel: ObservableObject {
    static let shared = BackupModel(Shared.container.flatMap { dir in
        Shared.settings.flatMap { try? Restores(dir: dir, settings: $0, settingsFile: Shared.settingsFile) }
    })

    @Published private(set) var works = 0
    var busy: Bool { works > 0 }
    @Published private(set) var pending: BackupPending?
    @Published private(set) var undo: BackupUndoInfo?
    @Published private(set) var kept = false
    /// A backup read, asked about.
    @Published var read: Restores.Read?
    @Published var message: String?
    /// A file made, to be shared, and what to say once it was.
    @Published private(set) var made: (url: URL, lacks: String)?
    @Published var sharing = false
    /// Another home page, with none over it, each time a file is opened from elsewhere.
    @Published private(set) var homes = 0
    // the question answered 恢复: done once its sheet is gone, which an alert would not show over
    private var confirmed: Restores.Read?

    let restores: Restores?
    // a file of the app's own, not the group's: what an app ended before left there goes as this one starts
    private let temp = FileManager.default.temporaryDirectory.appendingPathComponent("backup", isDirectory: true)
    private var started = false

    init(_ restores: Restores?) { self.restores = restores }

    /// The last process may have ended with a restore committed, or a backup made.
    func start() {
        guard !started else { return }
        started = true
        try? FileManager.default.removeItem(at: temp)
        goOn()
    }

    func goOn() {
        work({ r in
            r.recover()
            return (r.merge(), r.undone())
        }, failed: BackupTexts.failed) { (words, undone) in
            if let undone {
                self.message = BackupTexts.restored(tooMany: words, undone: undone)
            } else if words != 0 {
                self.message = BackupTexts.tooMany(words)
            }
        }
    }

    /// [f] in turn with the word pages' work, kept running in the background: one suspended with the learning or a
    /// restore's lock held is ended by the system, and a restore committed then is gone on with at the next start.
    private func work<T>(_ f: @escaping (Restores) throws -> T, failed: @escaping (Error) -> String, done: @escaping (T) -> Void = { (_: T) in }) {
        guard let restores else { return message = "App Group 不可用" }
        works += 1
        LearnedWords.inTurn("backup") {
            let result = Result { try f(restores) }
            defer { restores.changed = false }
            return (result, restores.pending, restores.undoInfo(), restores.kept != nil, restores.changed)
        } done: { (result, pending, undo, kept, changed) in
            self.works -= 1
            (self.pending, self.undo, self.kept) = (pending, undo, kept)
            if changed {
                Shared.themeChanged()
                ThemeModel.shared.refresh()
            }
            switch result {
            case .success(let r): done(r)
            case .failure(let e): self.message = failed(e)
            }
        }
    }

    private func file(_ name: String) throws -> URL {
        try? FileManager.default.removeItem(at: temp)
        // the system's default class, as the App Group's own files: with .complete an export still running when the phone locks fails
        try FileManager.default.createDirectory(at: temp, withIntermediateDirectories: true)
        return temp.appendingPathComponent(name)
    }

    func export() {
        work({ r -> (URL, String) in
            let now = Date()
            let out = try self.file(BackupTexts.fileName(now))
            return (out, BackupTexts.lacks(try r.export(to: out, now: now)))
        }, failed: BackupTexts.notExported) { self.share($0.0, lacks: $0.1) }
    }

    func exportKept() {
        work({ r -> URL in
            let out = try self.file("youmo-kept.zip")
            try r.exportKept(to: out)
            return out
        }, failed: BackupTexts.notExported) { self.share($0) }
    }

    private func share(_ url: URL, lacks: String = "") {
        #if DEBUG
        if let path = UserDefaults.standard.string(forKey: "testBackup") {
            try? FileManager.default.copyItem(at: url, to: URL(fileURLWithPath: path))
        }
        #endif
        made = (url: url, lacks: lacks)
        sharing = true
    }

    /// The share sheet is gone, the file taken or not.
    func shared() {
        guard let made else { return }
        self.made = nil
        try? FileManager.default.removeItem(at: temp)
        if !made.lacks.isEmpty { message = made.lacks }
    }

    /// [given]: the system's copy of a file opened from elsewhere, removed once read.
    func open(_ url: URL, given: Bool = false) {
        cancel()
        if given { homes += 1 }
        work({ r -> Restores.Read in
            defer { if given { OpenedFiles.removeCopy(url) } }
            return try PickedFile.with(url) { try r.inspect($0) }
        }, failed: BackupTexts.failed) { self.read = $0 }
    }

    func cancel() {
        guard let read else { return }
        self.read = nil
        work({ $0.discard(read.id) }, failed: BackupTexts.failed)
    }

    func restore(_ asked: Restores.Read) {
        confirmed = asked
        read = nil
    }

    /// The question's sheet is gone.
    func answered() {
        guard let read = confirmed else { return }
        confirmed = nil
        work({ (try $0.restore(read.id, from: read.preview.platform), $0.undone()) }, failed: BackupTexts.failed) { (words, undone) in
            self.message = self.pending.map(BackupTexts.waiting) ?? BackupTexts.restored(tooMany: words, undone: undone)
        }
    }

    func undoLast() {
        work({ try $0.undo() }, failed: BackupTexts.failed) {
            self.message = self.pending.map(BackupTexts.waiting) ?? "已撤销，键盘下次打开时生效"
        }
    }

    func abandon() {
        work({ try $0.abandon() }, failed: BackupTexts.failed) { self.message = BackupTexts.abandoned($0) }
    }

    func dropKept() { work({ try $0.dropKept() }, failed: { _ in "没删掉，再试一次" }) }

    /// The learning was cleared.
    func dropUndo() { work({ $0.dropUndo() }, failed: BackupTexts.failed) }
}

/// 备份与恢复: Android's BackupFragment.
struct BackupView: View {
    @ObservedObject private var model = BackupModel.shared
    @State private var picking = false
    @State private var undoing = false
    @State private var abandoning = false
    @State private var keptAsked = false
    @State private var dropping = false

    var body: some View {
        Form {
            KeptAsideNote()
            row("备份全部", BackupTexts.exportSummary, id: "backup-export", searched: "export_user_data", on: model.pending == nil) { model.export() }
            row(model.pending == nil ? "从备份恢复" : "接着做上次恢复", model.pending.map(BackupTexts.waiting) ?? "", id: "backup-import", searched: "import_user_data") {
                #if DEBUG
                // the tests' path past the picker, and the share sheet: `-testBackup <file>`
                if model.pending == nil, let path = UserDefaults.standard.string(forKey: "testBackup") { return model.open(URL(fileURLWithPath: path)) }
                #endif
                if model.pending == nil { picking = true } else { model.goOn() }
            }
            row("撤销上次恢复", model.pending.map(BackupTexts.waiting) ?? BackupTexts.undoSummary(model.undo), id: "backup-undo", searched: "restore_undo",
                on: model.undo != nil) { undoing = true }
            if model.pending?.canAbandon == true {
                row("放弃这次恢复，退回恢复前", "", id: "backup-abandon") { abandoning = true }
            }
            if model.kept {
                row("上次恢复留下的旧文件", "上次恢复没做完、放弃时留下的，可以导出成 zip，或删除", id: "backup-kept") { keptAsked = true }
            }
            if model.busy { ProgressView().frame(maxWidth: .infinity).accessibilityIdentifier("backup-busy") }
        }
        .navigationTitle("备份与恢复")
        .navigationBarTitleDisplayMode(.inline)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { if case .success(let url) = $0 { model.open(url) } }
        .alert("撤销上次恢复", isPresented: $undoing, presenting: model.undo) { _ in
            Button("取消", role: .cancel) {}
            Button("撤销") { model.undoLast() }
        } message: { Text(BackupTexts.undoAsk($0)) }
        .alert("放弃这次恢复，退回恢复前", isPresented: $abandoning, presenting: model.pending) { _ in
            Button("取消", role: .cancel) {}
            Button("放弃", role: .destructive) { model.abandon() }
        } message: { Text(BackupTexts.abandonAsk($0)) }
        .alert("上次恢复留下的旧文件", isPresented: $keptAsked) {
            Button("导出") { model.exportKept() }
            Button("删除", role: .destructive) { dropping = true }
            Button("取消", role: .cancel) {}
        }
        .alert("删除后找不回来。继续吗？", isPresented: $dropping) {
            Button("删除", role: .destructive) { model.dropKept() }
            Button("取消", role: .cancel) {}
        }
    }

    private func row(_ title: String, _ summary: String, id: String, searched: String = "", on: Bool = true,
                     tapped: @escaping () -> Void) -> some View {
        Button(action: tapped) { SettingLabel(title: title, summary: summary) }
            .foregroundStyle(on && !model.busy ? Color.primary : Color.secondary)
            .disabled(!on || model.busy)
            .accessibilityIdentifier(id)
            .searched(searched.isEmpty ? id : searched)
    }
}

/// On the app's first page, over any other: a backup's question, its file to share and what is said of it.
struct BackupNotices: ViewModifier {
    @ObservedObject private var model = BackupModel.shared

    func body(content: Content) -> some View {
        content
            .onAppear { model.start() }
            .sheet(item: Binding(get: { model.read }, set: { if $0 == nil { model.cancel() } }), onDismiss: model.answered) { BackupQuestion(read: $0) }
            .background {
                // a view has one sheet
                Color.clear.sheet(isPresented: $model.sharing, onDismiss: model.shared) {
                    if let made = model.made { ShareSheet(url: made.url) }
                }
            }
            .alert("备份与恢复", isPresented: Binding(get: { model.message != nil }, set: { if !$0 { model.message = nil } })) {
                Button("好") {}
            } message: { Text(model.message ?? "") }
    }
}

private struct BackupQuestion: View {
    let read: Restores.Read

    var body: some View {
        let preview = read.preview
        Pages {
            Form {
                Text(BackupTexts.confirm(preview)).accessibilityIdentifier("backup-question")
                if !preview.skip.isEmpty {
                    DisclosureGroup("详情") { Text(BackupTexts.skipped(preview.skip)).font(.footnote) }
                        .accessibilityIdentifier("backup-details")
                }
                Text("恢复后键盘要接着学词，在 设置 → 通用 → 键盘 里打开「允许完全访问」。").font(.footnote).foregroundStyle(.secondary)
            }
            .navigationTitle("从备份恢复")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { BackupModel.shared.cancel() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("恢复") { BackupModel.shared.restore(read) }.accessibilityIdentifier("backup-restore")
                }
            }
        }
    }
}
