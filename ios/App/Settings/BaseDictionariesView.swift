import SwiftUI
import UIKit

/// 基础词库: Android's 拼音词库 page, its base half. Large dictionaries are merged into what the keyboard reads beside the
/// built-in one, each turned on and off or deleted; every change compiles them anew here, then tells the keyboard.
struct BaseDictionariesView: View {
    /// A picked file read through, waiting for the user's word.
    private struct Asked {
        let name: String
        let at: URL
        let picked: BasePicked
    }

    @State private var rows: [BaseDictionaryRow] = []
    @State private var note: String? = "读取中…"
    @State private var working: String?
    /// The import under way, shown with its 取消.
    @State private var run: ImportRun?
    @State private var status = "支持 .txt、.dict 和搜狗 .scel 文件"
    @State private var picking = false
    @State private var asked: Asked?
    @State private var acting: BaseDictionaryRow?
    @State private var deleting: BaseDictionaryRow?
    @State private var problem: String?

    var body: some View {
        List {
            Section("基础词库") {
                SettingLabel(title: "内置词库", summary: "常用词和近几年的新词，随应用更新 · 只读")
                if let run {
                    ImportProgress(run: run)
                } else if let working {
                    SettingLabel(title: "正在更新词库", summary: working).accessibilityIdentifier("basesWorking")
                }
                if let note { Text(note).foregroundStyle(.secondary).accessibilityIdentifier("basesNote") }
                ForEach(rows, id: \.name) { r in
                    Button { acting = r } label: { SettingLabel(title: r.name, summary: Self.summary(r)) }
                        .foregroundStyle(Color.primary)
                        .disabled(working != nil)
                        .accessibilityIdentifier("base-\(r.name)")
                }
            }
            Section {
                Button { picking = true } label: { SettingLabel(title: "导入词库", summary: status) }
                    .foregroundStyle(Color.primary)
                    .disabled(working != nil)
                    .accessibilityIdentifier("importBase")
            } header: {
                Text("导入")
            } footer: {
                Text("适合大而杂的词库，比如专业词库：词能打出来，按常用程度排，不会挤掉常用词。")
            }
        }
        .navigationTitle("基础词库")
        .navigationBarTitleDisplayMode(.inline)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { r in
            if case .success(let url) = r { read(url) }
        }
        .alert("并入基础词库", isPresented: Binding(get: { asked != nil }, set: { if !$0 { asked = nil } }), presenting: asked) { a in
            Button("取消", role: .cancel) { try? FileManager.default.removeItem(at: a.at) }
            Button("导入词库") { importing(a) }
        } message: { Text(Self.describe($0.picked) + "\n\n适合大而杂的词库，比如专业词库：词能打出来，按常用程度排，不会挤掉常用词。") }
        .confirmationDialog(acting?.name ?? "", isPresented: Binding(get: { acting != nil }, set: { if !$0 { acting = nil } }),
                            titleVisibility: .visible, presenting: acting) { r in
            Button(r.on ? "关闭" : "开启") { turn(r) }
            // once the dialog is gone: an alert asked for while it leaves may never show
            Button("删除", role: .destructive) { DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { deleting = r } }
        }
        .alert("删除", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), presenting: deleting) { r in
            Button("取消", role: .cancel) {}
            Button("删除", role: .destructive) { delete(r) }
        } message: { Text("删除词库「\($0.name)」？") }
        .telling($problem)
        .onDisappear { run?.pageLeft() }
        .onAppear {
            Self.sweep
            // a new text pack, or a change the app was stopped in: compiled anew where owed
            change("正在更新，完成前打字仍用原来的词库", nil)
            #if DEBUG
            // the tests' path past the picker: `-importBase <file>`
            if let path = UserDefaults.standard.string(forKey: "importBase") { read(URL(fileURLWithPath: path)) }
            #endif
        }
    }

    // MARK: the dictionaries' place and the keyboard's word

    /// Where the keyboard reads them, reloading when this folder's listing changes: no other word to it.
    static var dir: URL? { Shared.dictionariesDir }

    private func change(_ said: String, _ work: ((String) throws -> String?)?) {
        guard let dir = Self.dir else { return note = "App Group 不可用" }
        working = said
        let mine = run
        BaseShelf.change(in: dir, work) { told, listed in
            // a file may be read since the page's own first look
            if run === mine { (working, run) = (nil, nil) }
            switch listed {
            case .success(let v):
                rows = v
                note = nil
            case .failure(let e): note = "读不了：\(LearnedWords.describe(e))"
            }
            guard let told else { return }
            if let mine { mine.tell(told) { problem = $0 } } else { problem = told }
        }
    }

    // MARK: rows

    static func summary(_ r: BaseDictionaryRow) -> String {
        let on = r.on ? "已开启" : "已关闭"
        switch r.missing {
        case .unreadable? where r.words > 0: return on + " · 文件损坏，并入了 \(r.words) 个词，可能不全：删掉后重新导入"
        case .unreadable?: return on + " · 读不了，没有并入：删掉后重新导入"
        case .unconverted?: return on + " · 没转换成（手机空间不够？）：腾出空间后重新打开这一页"
        case nil: return on + (r.on && r.words > 0 ? " · \(r.words) 个词" : "")
        }
    }

    private func turn(_ r: BaseDictionaryRow) {
        change(r.on ? "正在关闭…" : "正在开启…") { dir in
            guard let refused = baseTurn(dir: dir, name: r.name, on: !r.on), refused.refused != "GONE" else { return nil }
            return "修改失败：" + Self.refusal(refused, name: r.name)
        }
    }

    private func delete(_ r: BaseDictionaryRow) {
        change("正在删除…") { dir in try baseDelete(dir: dir, name: r.name) ? nil : "修改失败" }
    }

    // MARK: import

    private static func temporary() -> URL {
        sweep
        return FileManager.default.temporaryDirectory.appendingPathComponent("bases-\(UUID().uuidString)")
    }

    /// Once a process, before its first: what an earlier one was killed over can be as large as the file.
    private static let sweep: Void = {
        let fm = FileManager.default
        let all = (try? fm.contentsOfDirectory(at: fm.temporaryDirectory, includingPropertiesForKeys: nil)) ?? []
        for f in all where f.lastPathComponent.hasPrefix("bases-") { try? fm.removeItem(at: f) }
    }()

    private func read(_ url: URL) {
        let file = url.lastPathComponent
        guard let name = baseName(fileName: file) else { return problem = "文件 \(file) 的拓展名不是词库" }
        // asked before reading the whole file for nothing
        if rows.contains(where: { $0.name == name }) {
            return problem = "基础词库里已有名为「\(name)」的词库。要并入用户词库，在「导入和导出词库」里导入。"
        }
        working = "正在读取词库…"
        let out = Self.temporary()
        let pack = Shared.pack?.path
        let run = ImportRun()
        self.run = run
        PickedFile.run({ try PickedFile.with(url, by: run.file) { at in
            #if DEBUG
            // the tests' import held under way: `-holdImport <file>`, as long as that file is there
            if let hold = UserDefaults.standard.string(forKey: "holdImport") {
                while FileManager.default.fileExists(atPath: hold) { usleep(50_000) }
            }
            #endif
            return basePrepare(path: at.path, name: file, out: out.path, pack: pack, work: run.work)
        } }) { r in
            if self.run === run { (working, self.run) = (nil, nil) }
            switch r {
            case _ where run.cancelled: try? FileManager.default.removeItem(at: out)
            case .success(let p) where p.refused == nil: asked = Asked(name: name, at: out, picked: p)
            case .success(let p):
                try? FileManager.default.removeItem(at: out)
                problem = Self.refusal(p, name: file)
            case .failure(let e):
                try? FileManager.default.removeItem(at: out)
                problem = LearnedWords.describe(e)
            }
        }
    }

    private func importing(_ a: Asked) {
        let run = ImportRun(confirmed: true)
        self.run = run
        change("正在导入…") { dir in
            defer { try? FileManager.default.removeItem(at: a.at) }
            if let refused = baseImport(dir: dir, lines: a.at.path, name: a.name, words: a.picked.words, pack: Shared.pack?.path, ims: Shared.inputMethods,
                                        work: run.work) {
                return Self.notImported(refused, name: a.name)
            }
            DispatchQueue.main.async { status = "导入完成：\(a.name)，\(a.picked.words) 个词" }
            return nil
        }
    }

    /// What to tell of an import into the base that was [refused]: nothing of one cancelled, unless some of it stayed.
    static func notImported(_ refused: BasePicked, name: String) -> String? {
        switch refused.refused {
        case "CANCELLED": return nil
        case "IO": return "没导入成：\(refused.message)"
        default: return refusal(refused, name: name)
        }
    }

    /// Android's words for each refusal.
    static func refusal(_ p: BasePicked, name: String) -> String {
        let reasons = [
            "ENCODING": "文件不是 UTF-8 或 GBK 文本", "BINARY": "这不是文本文件", "NO_WORDS": "里面没有一行是词和拼音",
            "MIXED": "文件里混有不同格式的行", "INITIALS": "只有声母，无法确定读音", "UNREADABLE": "太多行读不出词和拼音",
            "MIXED_WEIGHTS": "第三列的数字不是同一种", "TOO_MANY": "词太多，超过输入法能放下的",
            "NO_PINYIN": "有些行没有拼音；没有拼音的词只能并入用户词库",
            "MISMATCH": "字和读音大多对不上（读音不是普通话拼音，或者文件编码不对）", "TOO_LARGE": "文件太大，导入不了这么大的这类文件",
        ]
        switch p.refused {
        case "OWN": return "这是本输入法导出的用户词库：在「导入和导出词库」里导入"
        case "NAME": return "文件 \(name) 的拓展名不是词库"
        case "TAKEN": return "词库已存在"
        case "EMPTY": return "\(name) 里没有本输入法能读的词"
        case "UNMADE": return "没导入：词库没能更新（手机空间不够？）。打字仍用原来的词库。"
        case "IO": return "读不了：\(p.message)"
        case let r?: return "格式不支持：\(reasons[r] ?? r)"
        case nil: return ""
        }
    }

    /// e.g. `Rime 词库 · 拼音用空格分开 · 第三列是词频 · 1914417 个词` (Android's `describe`).
    static func describe(_ d: BasePicked) -> String {
        var parts = [d.rime ? "Rime 词库" : "词库文本"]
        if let c = d.charset { parts.append("\(c) 编码") }
        if d.pinyinFirst { parts.append("拼音在前") }
        parts.append(["APOSTROPHES": "拼音用 ' 分开", "SPACES": "拼音用空格分开", "RUN_TOGETHER": "拼音连写"][d.reading] ?? "没有拼音")
        parts.append(["PROBABILITY": "第三列是概率", "COUNT": "第三列是词频", "LOG": "第三列是对数概率"][d.weight] ?? "没有词频")
        parts.append("\(d.words) 个词")
        if d.guessed > 0 { parts.append("其中 \(d.guessed) 个词的拼音按词库推出") }
        let textOnly = d.textOnly - d.unguessed
        if textOnly > 0 { parts.append("\(textOnly) 个词没有拼音（只能并入用户词库）") }
        if d.unguessed > 0 { parts.append("\(d.unguessed) 个词推不出拼音（并入基础词库时跳过）") }
        if d.unread > 0 { parts.append("\(d.unread) 行读不懂") }
        return parts.joined(separator: " · ")
    }
}

/// The base's changes, from its page, 导入和导出词库 and a restore: one at a time, each compiled in after.
enum BaseShelf {
    // a turn while a compile reads the files would compile half
    private static let queue = DispatchQueue(label: "io.github.sraw.youmo.bases")

    /// The names of the base's dictionaries in [dir], once the changes asked for before are done; [done] on the main thread.
    static func names(in dir: URL, done: @escaping ([String]) -> Void) {
        queue.async {
            let names = (try? baseDictionaries(dir: dir.path))?.map(\.name) ?? []
            DispatchQueue.main.async { done(names) }
        }
    }

    /// What a new pack or an input method put on leaves to compile or index, done unasked; not where it failed, or ended
    /// the app twice: the page's then.
    static func updateOwed() {
        guard let dir = Shared.dictionariesDir else { return }
        queue.async {
            guard (try? baseOwed(dir: dir.path, pack: Shared.pack?.path, ims: Shared.inputMethods)) == true else { return }
            DispatchQueue.main.async { change(in: dir, nil) { _, _ in } }
        }
    }

    /// [work] on the dictionaries in [dir], then their compile with the text pack at [pack], on the queue and kept running
    /// in the background; [done] with what to tell and the list, on the main thread.
    static func change(in dir: URL, pack: String? = Shared.pack?.path, _ work: ((String) throws -> String?)?,
                       done: @escaping (String?, Result<[BaseDictionaryRow], Error>) -> Void) {
        var task = UIBackgroundTaskIdentifier.invalid
        task = UIApplication.shared.beginBackgroundTask(withName: "base dictionaries") {
            UIApplication.shared.endBackgroundTask(task)
            task = .invalid
        }
        queue.async {
            var told: String?
            var making = false
            do {
                told = try work?(dir.path)
                making = true
                _ = try baseMake(dir: dir.path, pack: pack, ims: Shared.inputMethods)
            } catch {
                // the change's own failure (a lock, a file it could not remove) is not one of room
                told = told ?? (making ? "词库没能更新（手机空间不够？）。打字仍用原来的词库，重新打开这一页会再试。" : LearnedWords.describe(error))
            }
            let listed = Result { try baseDictionaries(dir: dir.path) }
            DispatchQueue.main.async {
                if task != .invalid { UIApplication.shared.endBackgroundTask(task) }
                done(told, listed)
            }
        }
    }
}
