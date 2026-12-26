import SwiftUI
import UniformTypeIdentifiers

enum PhraseWords {
    // QuickPhraseBook's and QuickPhraseStore's
    static let maxKey = 30, maxNote = 30, maxContent = 5000, maxFolder = 20, maxEntries = 5000

    static let tables = [("emoji.mb", "颜文字（yawn、happy 这些词）"), ("emoji-eac.mb", "表情代码（:smile: 这样）"),
                         ("latex.mb", "LaTeX 符号（\\alpha 这样）")]

    /// QuickPhraseFragment.save's, for what wrongPhrase names.
    static func wrong(_ what: String, _ p: QuickPhrase) -> String {
        switch what {
        case "key":
            return p.key.isEmpty ? "关键词不能为空" : "关键词只能是英文字母、数字和符号（中文写在注释里），不能有空格，最多 \(maxKey) 个"
        case "content": return p.content.isEmpty ? "内容不能为空" : "内容最多 \(maxContent) 字"
        default: return "注释只能一行，最多 \(maxNote) 个字"
        }
    }

    /// quickPhraseImportToast.
    static func imported(_ r: ImportedPhrases) -> String {
        let bad = r.badKey == 0 ? "" :
            "；另跳过 \(r.badKey) 条没有关键词或关键词、注释太长的（关键词最多 \(maxKey) 个字符，注释最多 \(maxNote) 个字）"
        if r.added + r.duplicates + r.tooLong + r.overLimit == 0 {
            return r.badKey == 0 ? "这个文件里没有快速输入：每行是关键词、空格、内容" : "导入 0 条，跳过 0 条重复" + bad
        }
        var said = "导入 \(r.added) 条，跳过 \(r.duplicates) 条重复"
        if r.tooLong > 0 { said += "、\(r.tooLong) 条超过 \(maxContent) 字" }
        said += bad
        if r.overLimit > 0 { said += "；另有 \(r.overLimit) 条没导入：最多 \(maxEntries) 条" }
        if r.keyless > 0 { said += "；其中 \(r.keyless) 条没有英文关键词（原来用中文的，旧关键词在注释里），在「待补关键词」里补上" }
        return said
    }

    /// quick_phrase_keyless_banner; nil: every phrase has its keyword.
    static func keyless(_ list: QuickPhraseList) -> String? {
        let n = list.entries.filter(\.key.isEmpty).count
        return n == 0 ? nil : "有 \(n) 条没有关键词，打字找不到，条目都还在。原来用中文关键词的，旧关键词在注释里。点「待补关键词」给它们补上。"
    }
}

/// What the page lists of the phrases.
enum PhraseShelf: Hashable {
    case all, unfiled, keyless
    case folder(String)

    func holds(_ p: QuickPhrase) -> Bool {
        switch self {
        case .all: return true
        case .unfiled: return p.folder.isEmpty
        case .keyless: return p.key.isEmpty
        case .folder(let f): return p.folder == f
        }
    }

    /// All where [self] is gone.
    func kept(in list: QuickPhraseList) -> PhraseShelf {
        switch self {
        case .keyless where !list.entries.contains(where: { $0.key.isEmpty }): return .all
        case .folder(let f) where !list.folders.contains(f): return .all
        default: return self
        }
    }

    func shows(_ list: QuickPhraseList, _ query: String) -> [QuickPhrase] {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        return list.entries.filter { p in
            holds(p) && (q.isEmpty || [p.key, p.note, p.content].contains { $0.lowercased().contains(q) })
        }
    }
}

/// 快速输入, as Android's page: the user's phrases by folder, searched, edited, imported and exported, and the built-in
/// tables' switches. Each change is made to the files as they are then, which the keyboard writes too.
struct QuickPhrasesView: View {
    private struct Editing: Identifiable {
        let id = UUID()
        let old: QuickPhrase?
        let phrase: QuickPhrase
    }

    private struct MbFile: FileDocument {
        static let readableContentTypes = [UTType.data]
        let data: Data
        init(_ text: String) { data = Data(text.utf8) }
        init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
        func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: data) }
    }

    @State private var list = QuickPhraseList(entries: [], folders: [], off: [])
    /// Not read, so neither shown nor saved over.
    @State private var unread = false
    @State private var shelf = PhraseShelf.all
    @State private var listShown = Shared.settings?.bool(forKey: "quick_phrase_list") == true
    @State private var query = ""
    @State private var editing: Editing?
    /// A folder's name being typed: its old one, empty for a new folder.
    @State private var naming: String?
    @State private var name = ""
    @State private var deleting: String?
    @State private var importing = false
    @State private var exported: MbFile?
    @State private var said: Said?
    @Environment(\.scenePhase) private var phase
    // a picked file past it is none of ours
    private static let maxFile = 32 << 20

    var body: some View {
        List {
            Section {
                if unread {
                    Text("没能读出快速输入，这里先不显示也不保存，免得盖掉原来的。稍后重新打开这一页。").foregroundStyle(.red)
                        .accessibilityIdentifier("quickUnread")
                } else {
                    if let banner = PhraseWords.keyless(list) {
                        Text(banner).font(.footnote).accessibilityIdentifier("quickKeyless")
                    }
                    shelves
                }
            } footer: {
                Text("在键盘上点「快速输入」，打关键词的开头挑一段存好的文字；什么都不打时列出全部，像翻笔记本。打拼音时顺手出的缩写，用「自定义短语」。")
            }
            if !unread {
                Section {
                    ForEach(Array(shelf.shows(list, query).enumerated()), id: \.element) { i, p in
                        Button { editing = Editing(old: p, phrase: p) } label: { row(p) }
                            .buttonStyle(.plain)
                            .accessibilityHint("编辑")
                            .accessibilityIdentifier("quick-\(i)")
                            .swipeActions { Button("删除", role: .destructive) { remove(p) } }
                    }
                }
                Section("自带的") {
                    ForEach(PhraseWords.tables, id: \.0) { t in
                        Toggle(t.1, isOn: Binding(get: { !list.off.contains(t.0) }, set: { on in
                            change { try $0.setBuiltIn(name: t.0, on: on) }
                        }))
                        .accessibilityIdentifier("quickTable-\(t.0)")
                    }
                }
                Section("显示") {
                    Toggle("列表：在键盘的位置一条条列出", isOn: Binding(get: { listShown }, set: { on in
                        listShown = on
                        Shared.settings?.set(on, forKey: "quick_phrase_list")
                    }))
                    .accessibilityIdentifier("quickList")
                    .searched("quick_phrase_list")
                }
            }
        }
        .searchable(text: $query, prompt: "搜索关键词、注释或内容")
        .navigationTitle("快速输入")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                Button("添加", systemImage: "plus") {
                    var p = QuickPhrase(key: "", content: "", note: "", folder: "", variables: false)
                    if case .folder(let f) = shelf { p.folder = f }
                    editing = Editing(old: nil, phrase: p)
                }
                .disabled(unread)
                .accessibilityIdentifier("quickAdd")
                Menu("更多", systemImage: "ellipsis.circle") {
                    Button("新建目录") { ask("") }
                    if case .folder(let f) = shelf {
                        Button("目录「\(f)」改名") { ask(f) }
                        Button("删除目录「\(f)」", role: .destructive) { deleting = f }
                    }
                    Button("导入") { importing = true }
                    Button("导出") {
                        change { exported = MbFile(try $0.exportFile()) }
                    }
                }
                .disabled(unread)
                .accessibilityIdentifier("quickMore")
            }
        }
        .sheet(item: $editing, onDismiss: load) { e in
            QuickPhraseEditor(old: e.old, phrase: e.phrase, folders: list.folders) {}
        }
        .askingText(naming == "" ? "新建目录" : "改名", isPresented: Binding(get: { naming != nil }, set: { if !$0 { naming = nil } })) {
            TextField("目录名", text: $name).accessibilityIdentifier("quickFolderName")
        } choices: {
            [AskChoice(title: "确定") { saveName() }, AskChoice(title: "取消", role: .cancel)]
        }
        .confirmationDialog(deleting.map { f in
            "删除目录「\(f)」？里面的 \(list.entries.filter { $0.folder == f }.count) 条移到「未分类」，不会删掉。"
        } ?? "", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible) {
            if let f = deleting { Button("删除目录", role: .destructive) { change { _ = try $0.deleteFolder(name: f) } } }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.data]) { r in
            if case .success(let url) = r { importFile(url) }
        }
        .fileExporter(isPresented: Binding(get: { exported != nil }, set: { if !$0 { exported = nil } }), document: exported,
                      contentType: .data, defaultFilename: "QuickPhrase.mb") { r in
            if case .failure(let e) = r { said = Said(text: "没能导出：\(e.localizedDescription)") }
        }
        .saying($said)
        .onAppear(perform: load)
        // what the keyboard used meanwhile
        .changed(phase) { p in if p == .active { load() } }
    }

    private var shelves: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack {
                chip("全部", .all)
                chip("未分类", .unfiled)
                ForEach(list.folders, id: \.self) { chip($0, .folder($0)) }
                let keyless = list.entries.filter(\.key.isEmpty).count
                if keyless > 0 { chip("待补关键词 (\(keyless))", .keyless) }
            }
        }
    }

    private func chip(_ title: String, _ to: PhraseShelf) -> some View {
        Button(title) { shelf = to }
            .buttonStyle(.bordered)
            .tint(shelf == to ? .accentColor : .secondary)
            .accessibilityAddTraits(shelf == to ? .isSelected : [])
            .accessibilityIdentifier("quickShelf-\(title)")
    }

    private func row(_ p: QuickPhrase) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack {
                Text(p.key.isEmpty ? "（没有关键词）" : p.key).foregroundStyle(p.key.isEmpty ? Color.red : .primary)
                Text(p.note).foregroundStyle(.secondary)
                if p.variables { Text("变量").font(.footnote).foregroundStyle(Color.accentColor) }
            }
            Text(p.content).font(.footnote).foregroundStyle(.secondary).lineLimit(2)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(Rectangle())
    }

    private func load() {
        do {
            guard let host = ClipStore.host else { throw CocoaError(.fileReadNoPermission) }
            list = try QuickPhrases(host: host).list()
            shelf = shelf.kept(in: list)
            unread = false
        } catch {
            unread = true
        }
    }

    /// Read back whether or not it failed: the files are the one truth.
    private func change(_ f: (QuickPhrases) throws -> Void) {
        do {
            guard let host = ClipStore.host else { throw CocoaError(.fileReadNoPermission) }
            try ClipStore.change { try f(QuickPhrases(host: host)) }
        } catch {
            said = Said(text: "没能保存：\(panelError(error))")
        }
        load()
    }

    private func remove(_ p: QuickPhrase) {
        change {
            guard let gone = try $0.remove(phrase: p) else { return }
            said = Said(text: "已删除") { change { _ = try $0.restore(removed: gone) } }
        }
    }

    private func ask(_ old: String) {
        name = old
        naming = old
    }

    private func saveName() {
        let old = naming ?? "", new = phraseNote(text: name)
        if let wrong = wrongFolder(name: new) {
            said = Said(text: wrong == "reserved" ? "「\(new)」是固定的分类，换个名字" : "目录名不能为空，最多 \(PhraseWords.maxFolder) 个字")
            return
        }
        change {
            let done = try old.isEmpty ? $0.addFolder(name: new) : $0.renameFolder(old: old, name: new)
            if done || old == new { shelf = .folder(new) } else { said = Said(text: "已经有这个目录了") }
        }
    }

    private func importFile(_ url: URL) {
        PickedFile.run({ try PickedFile.data(url, max: Self.maxFile) }) { r in
            switch r {
            case let .success(bytes):
                change { said = Said(text: PhraseWords.imported(try $0.importFile(bytes: bytes))) }
            case let .failure(error):
                said = Said(text: "没能导入：\(panelError(error))")
            }
        }
    }
}

/// [folders] nil: as the file has them. [saved] once it is.
struct QuickPhraseEditor: View {
    let old: QuickPhrase?
    let was: QuickPhrase
    @State private var phrase: QuickPhrase
    @State private var folders: [String]
    @State private var problem: String?
    private let saved: () -> Void
    @Environment(\.dismiss) private var dismiss

    init(old: QuickPhrase?, phrase: QuickPhrase, folders: [String]?, saved: @escaping () -> Void) {
        self.old = old
        was = phrase
        _phrase = State(initialValue: phrase)
        _folders = State(initialValue: folders ?? ClipStore.host.flatMap { try? QuickPhrases(host: $0).list().folders } ?? [])
        self.saved = saved
    }

    var body: some View {
        PanelEditor(title: old == nil ? "新加快速输入" : "改快速输入", changed: phrase != was, problem: problem, save: save) {
            Section("关键词") {
                TextField("英文字母、数字或符号", text: $phrase.key)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .changed(phrase.key) { typed in phrase.key = typed.filter { !$0.isWhitespace } }
                    .accessibilityIdentifier("quickKey")
            }
            Section("内容") {
                GrowingField("内容", text: $phrase.content).lines(3...10).accessibilityIdentifier("quickContent")
                Toggle("使用变量", isOn: $phrase.variables).accessibilityIdentifier("quickVariables")
                if phrase.variables { TextVariableHelp(text: $phrase.content) }
            }
            Section("注释（可空，显示在候选里内容旁边）") {
                TextField("注释", text: $phrase.note).accessibilityIdentifier("quickNote")
            }
            if !folders.isEmpty {
                Picker("放进目录", selection: $phrase.folder) {
                    Text("未分类").tag("")
                    ForEach(folders, id: \.self) { Text($0).tag($0) }
                }
            }
        }
    }

    private func save() {
        var p = phrase
        p.note = phraseNote(text: p.note)
        if let wrong = wrongPhrase(phrase: p) {
            problem = PhraseWords.wrong(wrong, p)
            return
        }
        do {
            guard let host = ClipStore.host else { throw CocoaError(.fileReadNoPermission) }
            if try ClipStore.change({ try QuickPhrases(host: host).put(old: old, phrase: p, now: ClipStore.now) }) {
                saved()
                dismiss()
            } else {
                problem = "已经有一条关键词和内容都一样的"
            }
        } catch {
            problem = "没能保存：\(panelError(error))"
        }
    }
}
