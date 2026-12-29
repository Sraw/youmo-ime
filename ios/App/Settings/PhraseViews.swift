import SwiftUI
import UniformTypeIdentifiers

/// A file the app hands to 存储到文件.
struct DataFile: FileDocument {
    static let readableContentTypes = [UTType.data]
    let data: Data

    init(_ data: Data) { self.data = data }

    init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }

    /// youmo-<what>-2026-12-08.<type>, as Android names its exports.
    static func name(_ what: String, _ type: String, at date: Date = Date()) -> String {
        let d = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: date)
        return String(format: "youmo-%@-%04d-%02d-%02d.%@", what, d.year ?? 0, d.month ?? 0, d.day ?? 0, type)
    }
}

enum PhraseEdits {
    /// Where [order] puts a phrase, on or off; not abs, which traps on the least Int32.
    static func place(_ order: Int32) -> Int32 { Int32(clamping: order.magnitude) }

    /// Where the phrases at the places [picked] of [old] are in [new], the nth of several alike the nth still.
    static func followed(_ picked: Set<Int>, from old: [CustomPhrase], to new: [CustomPhrase]) -> Set<Int> {
        guard !picked.isEmpty, old != new else { return picked }
        let now = Dictionary(grouping: new.indices) { new[$0] }
        let was = Dictionary(grouping: old.indices) { old[$0] }
        return Set(was.flatMap { p, at in zip(at, now[p] ?? []).filter { picked.contains($0.0) }.map(\.1) })
    }
}

struct PhrasesView: View {
    private struct Editing: Identifiable {
        let id = UUID()
        let isNew: Bool
        let phrase: CustomPhrase
    }

    @State private var page = TextPage(.phrases)
    @State private var list: [CustomPhrase] = []
    /// Not read, so neither shown nor saved over.
    @State private var unread = false
    @State private var busy = false
    @State private var undo: Undo?
    @State private var editing: Editing?
    @State private var picking = EditMode.inactive
    /// By place in [list].
    @State private var picked: Set<Int> = []
    @State private var problem: String?
    @State private var importing = false
    @State private var exported: DataFile?

    var body: some View {
        List(selection: $picked) {
            Section {
                ForEach(Array(list.enumerated()), id: \.offset) { at, p in
                    let form = phraseForm(value: p.value)
                    // beside the switch, not its label: VoiceOver reads a Toggle with its label as the switch alone
                    HStack {
                        Button { editing = Editing(isNew: false, phrase: p) } label: {
                            SettingLabel(title: form.text, summary: "\(p.key) · 第 \(PhraseEdits.place(p.order)) 位\(form.ticked ? " · 变量" : "")").lineLimit(2)
                                .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        // a tap picks the row then
                        .allowsHitTesting(picking != .active)
                        .accessibilityHint("编辑")
                        .accessibilityIdentifier("phrase-\(p.key)")
                        Toggle("启用「\(form.text)」", isOn: Binding(get: { p.order > 0 }, set: { on in
                            var next = list
                            next[at].order = (on ? 1 : -1) * PhraseEdits.place(p.order)
                            problem = save(next)
                        }))
                        .labelsHidden()
                        .disabled(picking == .active)
                        .accessibilityIdentifier("phraseOn-\(p.key)")
                    }
                    .swipeActions {
                        Button("删除", role: .destructive) {
                            problem = save(list.enumerated().filter { $0.offset != at }.map(\.element), said: "已移除 \(form.text)")
                        }
                    }
                }
            } footer: {
                Text(unread ? "没能读出自定义短语，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。" :
                    "打拼音时打一个缩写出一段话，比如 dz 出你的地址；长的、多行的、偶尔用的，存到「快速输入」。改动在下次打开键盘时生效。")
            }
        }
        .environment(\.editMode, $picking)
        .navigationTitle(picking == .active && !picked.isEmpty ? "已选 \(picked.count) 个" : "自定义短语")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            PickBar(editing: $picking, picked: $picked, all: Array(list.indices), removal: "删除", busy: busy) {
                let left = list.enumerated().filter { !picked.contains($0.offset) }.map(\.element)
                problem = save(left, said: "已移除 \(picked.count) 个项目")
                (picking, picked) = (.inactive, [])
            } more: {
                Button("添加", systemImage: "plus") {
                    editing = Editing(isNew: true, phrase: CustomPhrase(key: "", order: 1, value: ""))
                }
                .disabled(unread)
                .accessibilityIdentifier("addPhrase")
                Menu("更多", systemImage: "ellipsis.circle") {
                    Button("导入") { importing = true }
                    Button("导出") { exported = DataFile(Data(phrasesText(list: list).utf8)) }.disabled(list.isEmpty)
                }
                .disabled(unread || busy)
            }
        }
        .overlay { if busy { ProgressView() } }
        .offering($undo, busy: busy) { u in
            (undo, problem) = page.takeBack(u)
            load()
        }
        .sheet(item: $editing) { e in
            PhraseEditor(phrase: e.phrase, isNew: e.isNew) { p in
                var next = list
                if !e.isNew, let at = next.firstIndex(of: e.phrase) { next[at] = p } else { next.append(p) }
                return save(next, said: "\(e.isNew ? "已添加" : "已编辑") \(phraseForm(value: p.value).text)")
            }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { r in
            if case .success(let url) = r { importFile(url) }
        }
        .fileExporter(isPresented: Binding(get: { exported != nil }, set: { if !$0 { exported = nil } }), document: exported,
                      contentType: .data, defaultFilename: DataFile.name("phrases", "txt")) { r in
            if case .failure(let e) = r { problem = "没能导出：\(e.localizedDescription)" }
        }
        .telling($problem)
        .onAppear { load() }
    }

    private func load() {
        let before = list
        defer { picked = PhraseEdits.followed(picked, from: before, to: list) }
        do {
            list = try phrasesOf(text: try page.read())
            unread = false
        } catch {
            list = []
            unread = true
        }
    }

    /// What went wrong, nil once it is saved; [said] offers it taken back.
    private func save(_ next: [CustomPhrase], said: String? = nil) -> String? {
        save(text: next.isEmpty ? "" : phrasesText(list: next), said: said)
    }

    /// The file holds each key's phrases in order: shown as read back.
    private func save(text: String, said: String? = nil) -> String? {
        let before = page.text
        defer { load() }
        do {
            try page.write(text)
            undo = said.flatMap { said in before.map { Undo(said: said, text: $0, over: text) } }
            return nil
        } catch {
            return "没能保存：\(LearnedWords.describe(error))"
        }
    }

    private func importFile(_ url: URL) {
        let before = list
        busy = true
        // thousands of phrases would hold the main thread for seconds
        PickedFile.run({ try importPhrases(list: before, bytes: try PickedFile.data(url)) }) { r in
            busy = false
            switch r {
            case .success(let made):
                guard !unread, list == before else {
                    problem = "没能导入：短语刚改过，再导入一次"
                    return
                }
                let said = "导入了 \(made.added) 条短语" +
                    (made.over == 0 ? "" : "；另有 \(made.over) 条没导入：导入最多加到 \(maxPhrases()) 条")
                problem = made.added == 0 ? said : save(made.list, said: said)
            case .failure(let e): problem = "没能导入：\(LearnedWords.describe(e))"
            }
        }
    }
}

private struct PhraseEditor: View {
    @State var phrase: CustomPhrase
    let isNew: Bool
    /// What went wrong, nil once it is saved: what was typed stays till then.
    let done: (CustomPhrase) -> String?
    // the value as it is read and typed, and whether it uses variables
    @State private var form: PhraseForm
    @State private var problem: String?
    @Environment(\.dismiss) private var dismiss

    init(phrase: CustomPhrase, isNew: Bool, done: @escaping (CustomPhrase) -> String?) {
        _phrase = State(initialValue: phrase)
        (self.isNew, self.done) = (isNew, done)
        _form = State(initialValue: phraseForm(value: phrase.value))
    }

    var body: some View {
        EditSheet(title: isNew ? "添加" : "编辑", problem: problem, done: save) {
            Section("输入码") {
                TextField("只用字母", text: $phrase.key).plainTyping().accessibilityIdentifier("phraseKey")
                    .changed(phrase.key) { typed in phrase.key = phraseKeyTyped(typed: typed) }
            }
            Section("候选位置") {
                Stepper("第 \(PhraseEdits.place(phrase.order)) 位", value: Binding(get: { Int(PhraseEdits.place(phrase.order)) }, set: {
                    phrase.order = (phrase.order < 0 ? -1 : 1) * Int32($0)
                }), in: 1...Int(Int32.max))
            }
            Section("短语") {
                GrowingField("短语", text: $form.text).accessibilityIdentifier("phraseValue")
                Toggle("使用变量", isOn: $form.ticked).accessibilityIdentifier("phraseVariables")
                if form.ticked { TextVariableHelp(text: $form.text) }
            }
        }
    }

    private func save() {
        if phrase.key.isEmpty {
            problem = "输入码不能为空"
        } else if form.text.isEmpty {
            problem = "短语不能为空"
        } else {
            phrase.value = phraseValue(text: form.text, ticked: form.ticked)
            problem = done(phrase)
            if problem == nil { dismiss() }
        }
    }
}

/// 常用词: a word's pinyin or initials give the user's replacements first.
struct CommonWordsView: View {
    private struct Editing: Identifiable {
        let id = UUID()
        let word: CommonWordRow?
    }

    @State private var page = TextPage(.commonWords)
    @State private var list: [CommonWordRow] = []
    @State private var busy = false
    @State private var undo: Undo?
    /// Why the list is neither shown nor saved over.
    @State private var closed: String?
    @State private var editing: Editing?
    @State private var choosing = EditMode.inactive
    /// By text.
    @State private var picked: Set<String> = []
    @State private var problem: String?
    @State private var picking = false
    @State private var made: CommonWordsImport?
    @State private var exported: DataFile?
    @State private var deletingAll = false

    static let problems = [
        "NO_REPLACEMENT": "至少填一个替换项", "NO_PINYIN": "找不到读音，请填写拼音", "BAD_PINYIN": "拼音和词对不上：每个字一个音节",
        "TOO_LONG": "原词最多 16 个字，替换项最多 32 个字", "TOO_MANY": "常用词最多 2000 个",
        "BLANK_IN_REPLACEMENT": "替换项里不能有空格，一行一个", "NEWER": "是新版本的输入法写的，这个版本读不了",
    ]

    /// What an import would do, asked before anything changes.
    static func said(_ m: CommonWordsImport) -> String {
        let reasons = m.skipped.map { "第 \($0.line) 行「\($0.text.prefix(24))」：\(problems[$0.problem] ?? $0.problem)" } +
            m.full.map { "「\($0)」：常用词已满 2000 个" }
        return (["新增 \(m.added) 个，更新 \(m.updated) 个，跳过 \(m.passed) 行"] + reasons.prefix(8) + (m.passed > 8 ? ["…"] : []))
            .joined(separator: "\n")
    }

    var body: some View {
        List(selection: $picked) {
            Section {
                ForEach(list, id: \.text) { w in
                    Button { editing = Editing(word: w) } label: {
                        SettingLabel(title: "\(w.text) → \(w.replacements.joined(separator: "、"))", summary: keys(w))
                            .foregroundStyle(Color.primary)
                    }
                    // a tap picks the row then
                    .allowsHitTesting(choosing != .active)
                    .accessibilityIdentifier("common-\(w.text)")
                    .swipeActions {
                        Button("删除", role: .destructive) {
                            problem = save(list.filter { $0.text != w.text }, said: "已移除 \(w.text)")
                        }
                    }
                }
            } footer: {
                Text(closed ?? "打一个词的拼音或首字母，先出你定的替换项，比如 mzp 出「米」「糸」。改动在下次打开键盘时生效。")
            }
        }
        .environment(\.editMode, $choosing)
        .navigationTitle(choosing == .active && !picked.isEmpty ? "已选 \(picked.count) 个" : "常用词")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            PickBar(editing: $choosing, picked: $picked, all: list.map(\.text), removal: "删除", busy: busy) {
                problem = save(list.filter { !picked.contains($0.text) }, said: "已移除 \(picked.count) 个项目")
                (choosing, picked) = (.inactive, [])
            } more: {
                Button("添加", systemImage: "plus") { editing = Editing(word: nil) }
                    .disabled(closed != nil)
                    .accessibilityIdentifier("addCommon")
                Menu("更多", systemImage: "ellipsis.circle") {
                    Button("导入") { picking = true }
                    Button("导出") { exported = page.text.map { DataFile(Data($0.utf8)) } }
                        .disabled(list.isEmpty)
                    Button("全部删除", role: .destructive) { deletingAll = true }.disabled(list.isEmpty)
                }
                .disabled(closed != nil || busy)
            }
        }
        .overlay { if busy { ProgressView() } }
        .offering($undo, busy: busy) { u in
            (undo, problem) = page.takeBack(u)
            load()
        }
        .confirmationDialog("删除全部 \(list.count) 个常用词？", isPresented: $deletingAll, titleVisibility: .visible) {
            Button("全部删除", role: .destructive) { problem = save([], said: "已移除 \(list.count) 个项目") }
        }
        .sheet(item: $editing) { e in CommonWordEditor(was: e.word, list: list) { save($0, said: "\(e.word == nil ? "已添加" : "已编辑") \($1)") } }
        .fileImporter(isPresented: $picking, allowedContentTypes: [.data]) { r in
            if case .success(let url) = r { importFile(url) }
        }
        .fileExporter(isPresented: Binding(get: { exported != nil }, set: { if !$0 { exported = nil } }), document: exported,
                      contentType: .data, defaultFilename: DataFile.name("common-words", "txt")) { r in
            if case .failure(let e) = r { problem = "没能导出：\(e.localizedDescription)" }
        }
        .alert("导入", isPresented: Binding(get: { made != nil }, set: { if !$0 { made = nil } }), presenting: made) { m in
            Button("取消", role: .cancel) {}
            Button("确定") { problem = save(m.list, said: "新增 \(m.added) 个，更新 \(m.updated) 个") }
        } message: { Text(Self.said($0)) }
        .telling($problem)
        .onAppear { load() }
    }

    private func keys(_ w: CommonWordRow) -> String {
        w.keys.enumerated().map { w.fullOnly && $0 == w.keys.count - 1 ? "\($1)（只在全拼 26 键）" : $1 }.joined(separator: " · ")
    }

    private func load() {
        defer { picked.formIntersection(list.map(\.text)) }
        do {
            let read = try commonWordsOf(text: try page.read())
            list = read ?? []
            closed = read == nil ? "常用词是新版本的输入法存的，这个版本读不了，也不会改动它" : nil
        } catch {
            list = []
            closed = "没能读出常用词，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。"
        }
    }

    /// What went wrong, nil once it is saved; [said] offers it taken back.
    private func save(_ next: [CommonWordRow], said: String? = nil) -> String? {
        // over the file as it was read: its lines that are no words stay
        guard let file = page.text else { return "没能保存：没读出原来的" }
        do {
            return save(text: try commonWordsText(list: next, file: file), said: said)
        } catch {
            return "没能保存：\(LearnedWords.describe(error))"
        }
    }

    private func save(text: String, said: String? = nil) -> String? {
        let before = page.text
        defer { load() }
        do {
            try page.write(text)
            undo = said.flatMap { said in before.map { Undo(said: said, text: $0, over: text) } }
            return nil
        } catch {
            return "没能保存：\(LearnedWords.describe(error))"
        }
    }

    private func importFile(_ url: URL) {
        let before = list
        busy = true
        func done(_ r: Result<CommonWordsImport, Error>) {
            busy = false
            switch r {
            case .success(let m):
                if closed == nil, list == before { made = m } else { problem = "没能导入：常用词刚改过，再导入一次" }
            case .failure(let e): problem = "没能导入：\(LearnedWords.describe(e))"
            }
        }
        PickedFile.run({ try PickedFile.data(url) }) { r in
            switch r {
            case .success(let data): LearnedWords.dictionary({ try $0.importCommonWords(list: before, bytes: data) }, done: done)
            case .failure(let e): done(.failure(e))
            }
        }
    }
}

private struct CommonWordEditor: View {
    let was: CommonWordRow?
    let list: [CommonWordRow]
    /// The list with the word named; what went wrong, nil once it is saved.
    let done: ([CommonWordRow], String) -> String?
    @State private var text: String
    @State private var pinyin: String
    @State private var replacements: String
    @State private var problem: String?
    @State private var busy = false
    @Environment(\.dismiss) private var dismiss

    init(was: CommonWordRow?, list: [CommonWordRow], done: @escaping ([CommonWordRow], String) -> String?) {
        self.was = was
        self.list = list
        self.done = done
        _text = State(initialValue: was?.text ?? "")
        _pinyin = State(initialValue: was?.pinyin ?? "")
        _replacements = State(initialValue: was?.replacements.joined(separator: "\n") ?? "")
    }

    var body: some View {
        EditSheet(title: was == nil ? "添加" : "编辑", busy: busy, problem: problem, done: save) {
            Section("原词") { TextField("原词", text: $text).accessibilityIdentifier("commonText") }
            Section("拼音，如 you mo（留空自动填）") {
                TextField("拼音", text: $pinyin).plainTyping().accessibilityIdentifier("commonPinyin")
            }
            Section("替换项，一行一个，按这个顺序排在最前") {
                GrowingField("替换项", text: $replacements).accessibilityIdentifier("commonReplacements")
            }
        }
    }

    private func save() {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty {
            problem = "原词不能为空"
        } else if list.contains(where: { $0.text == text && text != was?.text }) {
            problem = "这个词已经在列表里，点它编辑"
        } else if pinyin.trimmingCharacters(in: .whitespaces).isEmpty {
            busy = true
            LearnedWords.dictionary({ try $0.pinyinOf(text: text) }) { r in
                busy = false
                switch r {
                // filled in, not saved: a polyphone's word may read otherwise, for the user to check
                case .success(let found?): (pinyin, problem) = (found, nil)
                case .success(nil): problem = Self.unknown
                case .failure(let e): problem = LearnedWords.describe(e)
                }
            }
        } else {
            put(text)
        }
    }

    private static let unknown = "找不到读音，请填写拼音"

    private func put(_ text: String) {
        do {
            let word = try commonWord(text: text, pinyin: pinyin,
                                      replacements: replacements.components(separatedBy: .newlines))
            var next = list
            if let at = next.firstIndex(where: { $0.text == was?.text }) { next[at] = word } else { next.append(word) }
            problem = done(next, text)
            if problem == nil { dismiss() }
        } catch TypingError.Failed(let why) {
            // a pinyin was given: none read is one that does not fit
            problem = CommonWordsView.problems[why == "NO_PINYIN" ? "BAD_PINYIN" : why] ?? why
        } catch {
            problem = error.localizedDescription
        }
    }
}
