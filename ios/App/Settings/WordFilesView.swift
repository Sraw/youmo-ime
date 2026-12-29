import SwiftUI

/// 导入和导出词库: word lists and this input method's own exports into the user's words, each list taken back as one.
struct WordFilesView: View {
    /// A picked file read through, waiting for the user's word.
    private struct Asked {
        let name: String
        let at: URL
        let file: WordFile
    }

    /// A file the base takes too, read through for it: 并入哪个词库？
    private struct Targets {
        let url: URL
        let name: String
        let at: URL
        let picked: BasePicked
    }

    /// The base has a dictionary of the file's name: only the user dictionary is offered.
    private struct Clash {
        let url: URL
        let name: String
    }

    /// A file another app opened with this one, its import asked for already.
    var opened: URL?
    @ObservedObject private var queue = OpenedModel.shared
    @State private var started = false
    @State private var batches: [WordBatch] = []
    @State private var note: String? = "读取中…"
    @State private var status = "支持 .txt、.dict 和搜狗 .scel 文件，和本输入法导出的 .fxlb"
    @State private var busy = false
    /// The import under way, shown with its 取消.
    @State private var importing: ImportRun?
    @State private var undo: Undo?
    @State private var picking = false
    @State private var asked: Asked?
    @State private var targets: Targets?
    @State private var clash: Clash?
    @State private var warning = false
    @State private var exported: DataFile?
    @State private var dropping: WordBatch?
    @State private var problem: String?

    var body: some View {
        List {
            if opened != nil, queue.waiting {
                Text("还有文件等着导入，关闭这页后继续").foregroundStyle(.secondary).accessibilityIdentifier("wordsWaiting")
            }
            if let importing { Section { ImportProgress(run: importing) } }
            Section {
                Button { picking = true } label: { SettingLabel(title: busy ? "请稍等…" : "导入词库", summary: status) }
                    .accessibilityIdentifier("importWords")
                    .searched("import_dict")
                Button { warning = true } label: {
                    SettingLabel(title: "导出", summary: "整个用户词库存成一个文件：你的词、导入的词、固定、屏蔽、学到的顺序；要导回或在别的手机上用，在「导入词库」里选它。")
                }
                .accessibilityIdentifier("exportWords")
                .searched("export_words")
            }
            .foregroundStyle(Color.primary)
            .disabled(busy)
            Section("导入的词") {
                if let note { Text(note).foregroundStyle(.secondary).accessibilityIdentifier("batchesNote") }
                ForEach(batches, id: \.id) { b in
                    HStack {
                        SettingLabel(title: Self.named(b), summary: "\(Self.day(b.day)) · \(b.left) 个词还不是你的")
                        Spacer()
                        Button("撤掉这批", role: .destructive) { dropping = b }
                            .buttonStyle(.borderless)
                            .disabled(busy)
                            .accessibilityIdentifier("drop-\(b.file)")
                    }
                }
            }
        }
        .navigationTitle("导入和导出词库")
        .navigationBarTitleDisplayMode(.inline)
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { r in
            if case .success(let url) = r { read(url) }
        }
        .alert(asked?.file.words == nil ? "恢复学到的词" : "并入用户词库",
               isPresented: Binding(get: { asked != nil }, set: { if !$0 { asked = nil } }), presenting: asked) { a in
            Button("取消", role: .cancel) { try? FileManager.default.removeItem(at: a.at) }
            Button(a.file.words == nil ? "恢复" : "导入词库") { run(a) }
        } message: { Text(Self.question($0.file)) }
        .alert("并入哪个词库？", isPresented: Binding(get: { targets != nil }, set: { if !$0 { targets = nil } }),
               presenting: targets) { t in
            Button("并入基础词库（推荐）") { intoBase(t) }
            Button("并入用户词库") {
                try? FileManager.default.removeItem(at: t.at)
                readWords(t.url, asking: false)
            }
            Button("取消", role: .cancel) { try? FileManager.default.removeItem(at: t.at) }
        } message: { Text(BaseDictionariesView.describe($0.picked) + "\n\n基础词库（推荐）：" + Self.intoBase + "\n\n用户词库：" + Self.intoUser) }
        .alert("导入词库", isPresented: Binding(get: { clash != nil }, set: { if !$0 { clash = nil } }), presenting: clash) { c in
            Button("取消", role: .cancel) {}
            Button("并入用户词库") { readWords(c.url, asking: false) }
        } message: { Text("基础词库里已有名为「\($0.name)」的词库。改为并入用户词库吗？") }
        .alert("另存的文件，用这台手机的人都能拷走，里面有你常打的字。继续吗？", isPresented: $warning) {
            Button("取消", role: .cancel) {}
            Button("继续") { export() }
        }
        .alert("撤掉这批", isPresented: Binding(get: { dropping != nil }, set: { if !$0 { dropping = nil } }),
               presenting: dropping) { b in
            Button("取消", role: .cancel) {}
            Button("撤掉这批", role: .destructive) { drop(b) }
        } message: { Text("撤掉 \(Self.named($0)) 里还不是你的 \($0.left) 个词？你已经在用的词会留下。") }
        .fileExporter(isPresented: Binding(get: { exported != nil }, set: { if !$0 { exported = nil } }), document: exported,
                      contentType: .data, defaultFilename: DataFile.name("words", "fxlb")) { r in
            if case .failure(let e) = r { problem = "没能导出：\(e.localizedDescription)" }
        }
        .offering($undo, busy: busy) { u in takeBack(u) }
        .telling($problem)
        // closed over a question, by another file opened: its copy of the words
        .onDisappear {
            importing?.pageLeft()
            for at in [targets?.at, asked?.at].compactMap({ $0 }) { try? FileManager.default.removeItem(at: at) }
            dropOpened()
        }
        .onAppear {
            load()
            if let opened, !started {
                started = true
                read(opened)
            }
            #if DEBUG
            // the tests' path past the picker: `-importWords <file>`
            if let path = UserDefaults.standard.string(forKey: "importWords"), !busy { read(URL(fileURLWithPath: path)) }
            #endif
        }
    }

    private static func named(_ b: WordBatch) -> String { b.file.isEmpty ? "（没有名字）" : b.file }

    /// [days] since the epoch, a local day already.
    private static func day(_ days: Int32) -> String {
        Date(timeIntervalSince1970: Double(days) * 86400).formatted(.iso8601.year().month().day())
    }

    private static func question(_ f: WordFile) -> String {
        guard let words = f.words else {
            let which = f.made == 0 ? "这份备份（旧版本的）" :
                " \(Date(timeIntervalSince1970: Double(f.made) / 1000).formatted(date: .numeric, time: .shortened)) 的备份"
            return "把\(which)和手机上学到的合并？次数取两边较大的；固定、屏蔽、首选冲突时以手机上的为准。"
        }
        // the user's own export counts none
        let found = words == 0 ? "" : "\(words) 个词" + (f.unread > 0 ? "，\(f.unread) 行读不懂" : "") + "。\n\n"
        return found + intoUser
    }

    // Android's import_into_base and import_into_user
    private static let intoBase = "适合大而杂的词库，比如专业词库：词能打出来，按常用程度排，不会挤掉常用词。"
    private static let intoUser = "别的输入法的词表作为导入的词：排在你的词后面、词库自带的同音词前面，不进整句，选过两次就成了你的词。整批可以在「导入的词」里撤掉。用户词库导出的文件也从这里原样导回。"

    /// Nothing the user has to be told of once the page was left.
    private static func whole(_ done: WordsImported) -> Bool {
        switch done {
        case .words, .cancelled: return true
        case .restored(let dropped): return dropped == 0
        case .unsaved, .undropped, .full, .gone: return false
        }
    }

    static func said(_ done: WordsImported) -> String {
        switch done {
        case .words(let imported, let added, let blocked, let unread):
            return "导入完成：导入 \(imported) 个词，添加 \(added) 个，屏蔽 \(blocked) 个，\(unread) 行没能读懂"
        case .restored(let dropped):
            return dropped == 0 ? "已恢复" : "已恢复；备份里导入的词太多，键盘的内存放不下，其中 \(dropped) 个没有并进来"
        case .unsaved: return "没全存下：腾出空间，再导入一次"
        case .undropped: return "已恢复；备份里导入的词太多，键盘的内存放不下，现在又存不下改动，没能撤掉：腾出空间后到「导入的词」里撤掉几批"
        case .full: return "没导入：用户词库里导入的词一共最多 10 万个，放不下这些词；请到「基础词库」里并入，或先撤掉以前导入的"
        case .gone: return "没导入：文件不见了，再导入一次"
        case .cancelled: return ""
        }
    }

    private func load() {
        LearnedWords.run({ try $0.importBatches() }) { r in
            switch r {
            case .success(let v):
                batches = v
                note = v.isEmpty ? "还没有导入过词表。" : nil
            case .failure(let e): note = "读不了：\(LearnedWords.describe(e))"
            }
        }
    }

    /// A file the base takes is offered both, as Android's; one of a name the base has, the user dictionary alone.
    private func read(_ url: URL) {
        let name = url.lastPathComponent
        guard let kept = baseName(fileName: name), let dir = BaseDictionariesView.dir else { return readWords(url) }
        busy = true
        // asked before reading the whole file for nothing
        BaseShelf.names(in: dir) { names in
            if names.contains(kept) {
                busy = false
                return clash = Clash(url: url, name: kept)
            }
            let out = OpenedFiles.readThrough()
            let pack = Shared.pack?.path
            let run = ImportRun()
            importing = run
            PickedFile.run({ try PickedFile.with(url, by: run.file) { basePrepare(path: $0.path, name: name, out: out.path, pack: pack, work: run.work) } }) { r in
                if importing === run { importing = nil }
                switch r {
                case _ where run.cancelled: cancelled(out)
                case .success(let p) where p.refused == nil:
                    busy = false
                    targets = Targets(url: url, name: kept, at: out, picked: p)
                // one the base refuses (this input method's own export among them) is the user dictionary's alone
                default:
                    // a copy of the user's words, perhaps as large as the file
                    try? FileManager.default.removeItem(at: out)
                    readWords(url)
                }
            }
        }
    }

    private func readWords(_ url: URL, asking: Bool = true) {
        busy = true
        let out = OpenedFiles.readThrough()
        let name = url.lastPathComponent
        let work = ImportRun()
        importing = work
        PickedFile.run({ try PickedFile.with(url, by: work.file) { try prepareWords(path: $0.path, name: name, out: out.path, work: work.work) } }) { r in
            if importing === work { importing = nil }
            busy = false
            switch r {
            case _ where work.cancelled: cancelled(out)
            case .success(nil): break
            // the target picked already: no second question, but a backup's restore is asked about
            case .success(let f?) where !asking && f.words != nil: run(Asked(name: name, at: out, file: f))
            case .success(let f?): asked = Asked(name: name, at: out, file: f)
            case .failure(let e):
                dropOpened()
                problem = LearnedWords.describe(e)
            }
        }
    }

    /// Nothing of the file at [out], read through, stays.
    private func cancelled(_ out: URL) {
        busy = false
        try? FileManager.default.removeItem(at: out)
        dropOpened()
    }

    /// 并入基础词库 from here, as the 基础词库 page does it.
    private func intoBase(_ t: Targets) {
        guard let dir = BaseDictionariesView.dir else { return problem = "App Group 不可用" }
        busy = true
        OpenedModel.shared.importing += 1
        let run = ImportRun(confirmed: true)
        (importing, undo) = (run, nil)
        BaseShelf.change(in: dir, { dir in
            defer { try? FileManager.default.removeItem(at: t.at) }
            if let refused = baseImport(dir: dir, lines: t.at.path, name: t.name, words: t.picked.words, pack: Shared.pack?.path, ims: Shared.inputMethods,
                                        work: run.work) {
                return BaseDictionariesView.notImported(refused, name: t.name)
            }
            return nil
        }) { told, _ in
            dropOpened()
            busy = false
            if importing === run { importing = nil }
            OpenedModel.shared.importing -= 1
            if let told { return run.tell(told) { problem = $0 } }
            if !run.cancelled { status = "已并入基础词库：\(t.name)，\(t.picked.words) 个词" }
        }
    }

    private func dropOpened() {
        if let opened { OpenedFiles.drop(opened) }
    }

    private func run(_ a: Asked) {
        busy = true
        OpenedModel.shared.importing += 1
        let run = ImportRun(confirmed: true)
        // the batch it is of may no longer fit beside these words
        (importing, undo) = (run, nil)
        LearnedWords.run({ try $0.importWords(path: a.at.path, name: a.name, words: a.file.words, work: run.work) }) { r in
            if importing === run { importing = nil }
            try? FileManager.default.removeItem(at: a.at)
            dropOpened()
            busy = false
            OpenedModel.shared.importing -= 1
            switch r {
            case _ where run.cancelled: break
            case .success(let done) where Self.whole(done): status = Self.said(done)
            case .success(let done): run.tell(Self.said(done)) { status = $0 }
            case .failure(let e): run.tell("没导入完，可以再导入一次：\(LearnedWords.describe(e))") { status = $0 }
            }
            load()
        }
    }

    private func export() {
        busy = true
        let out = OpenedFiles.readThrough()
        LearnedWords.run({ engine -> Data? in
            defer { try? FileManager.default.removeItem(at: out) }
            return try engine.exportWords(to: out.path) ? Data(contentsOf: out) : nil
        }) { r in
            busy = false
            switch r {
            case .success(let data?): exported = DataFile(data)
            case .success(nil): problem = "用户词库是空的，没有要导出的"
            case .failure(let e): problem = "没能导出：\(LearnedWords.describe(e))"
            }
        }
    }

    private func drop(_ b: WordBatch) {
        busy = true
        LearnedWords.run({ try $0.dropImport(batch: b) }) { r in
            busy = false
            switch r {
            case .success(let gone): undo = gone.undo.map { Undo(said: "撤掉了 \(gone.count) 个导入的词", text: $0) }
            case .failure(let e): problem = "没做成：\(LearnedWords.describe(e))"
            }
            load()
        }
    }

    private func takeBack(_ batch: Undo) {
        busy = true
        LearnedWords.run({ try batch.takeBack($0, gone: "没能撤销，这批词没有恢复") }) { r in
            busy = false
            switch r {
            case .success(let left): (undo, problem) = left
            case .failure(let e): undo = batch.again("没撤销成：\(LearnedWords.describe(e))")
            }
            load()
        }
    }
}
