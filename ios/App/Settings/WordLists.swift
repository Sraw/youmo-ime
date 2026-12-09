import SwiftUI

/// The user's words of one kind: searched, added or blocked, deleted one by one or several.
struct WordListView: View {
    let kind: UserWordKind
    @State private var index = WordIndex()
    /// How many times [index] was listed.
    @State private var listed = 0
    @State private var shown: [UserWord] = []
    @State private var note: String? = "读取中…"
    @State private var query = ""
    @State private var recent = false
    @State private var picked: Set<WordId> = []
    @State private var editing = EditMode.inactive
    @State private var removing: [UserWord]?
    @State private var adding = false

    /// What the engine tells a word apart by: a text may be learned under two readings (多音字).
    struct WordId: Hashable {
        let text, pinyin, table: String

        init(_ w: UserWord) {
            text = w.text
            pinyin = w.pinyin
            table = w.table
        }
    }

    static func title(_ kind: UserWordKind) -> String {
        switch kind {
        case .added: return "手动添加的词"
        case .learned: return "自动学到的词"
        case .blocked: return "屏蔽的词"
        }
    }

    private var removal: String { kind == .blocked ? "恢复显示" : "删除" }

    /// What is shown of [index], asked again as any of it changes.
    private struct Ask: Equatable {
        let query: String, recent: Bool, listed: Int
    }

    var body: some View {
        List(selection: $picked) {
            if let note {
                Text(note).font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("wordsNote")
            } else {
                Text(query.isEmpty ? "共 \(index.words.count) 个" : "找到 \(shown.count) 个，共 \(index.words.count) 个")
                    .font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("wordsCount")
            }
            ForEach(shown, id: \.id) { w in
                let detail = Text(kind == .learned ? "\(w.pinyin) · 打过 \(max(1, Int(w.count.rounded()))) 次" : w.pinyin)
                    .font(.footnote).foregroundStyle(.secondary)
                // under each other where a large type leaves no room beside
                ViewThatFits(in: .horizontal) {
                    HStack {
                        Text(w.text)
                        Spacer()
                        detail
                    }
                    VStack(alignment: .leading) {
                        Text(w.text)
                        detail
                    }
                }
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("word-\(w.text)")
                // asked first, so no destructive role: it takes the row away at the tap
                .swipeActions(allowsFullSwipe: false) {
                    Button(removal) { removing = [w] }.tint(.red).accessibilityIdentifier("delete-\(w.text)")
                }
            }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "搜索词或拼音")
        .environment(\.editMode, $editing)
        .navigationTitle(Self.title(kind))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                if kind == .learned {
                    Toggle("最近学到的在前", systemImage: "clock", isOn: $recent)
                } else {
                    Button(kind == .blocked ? "屏蔽一个词" : "添加词", systemImage: "plus") { adding = true }
                        .accessibilityIdentifier("addWord")
                }
                Button(editing == .active ? "完成" : "选择") {
                    picked = []
                    editing = editing == .active ? .inactive : .active
                }
            }
            if editing == .active {
                ToolbarItem(placement: .bottomBar) {
                    Button("\(removal)（已选 \(picked.count) 个）", role: .destructive) { removing = index.words.filter { picked.contains($0.id) } }
                        .disabled(picked.isEmpty)
                }
            }
        }
        .alert("\(removal)这 \(removing?.count ?? 0) 个词？",
               isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), presenting: removing) { gone in
            Button("取消", role: .cancel) {}
            Button(removal, role: .destructive) {
                remove(gone)
                picked = []
                editing = .inactive
            }
        }
        .task(id: Ask(query: query, recent: recent, listed: listed)) {
            // the next letter may be on its way
            if !query.isEmpty, (try? await Task.sleep(for: .milliseconds(150))) == nil { return }
            let found = await Task.detached { [index, query, recent] in index.found(query, recentFirst: recent) }.value
            if !Task.isCancelled { shown = found }
        }
        .sheet(isPresented: $adding) { AddWord(block: kind == .blocked) { load() } }
        .onAppear { load() }
    }

    private func load() {
        run(failed: "读不了") { _ in }
    }

    private func remove(_ gone: [UserWord]) {
        run(failed: "没做成") { [kind] in _ = try $0.removeWords(kind: kind, words: gone) }
    }

    /// [change], then the words as the store has them.
    private func run(failed: String, _ change: @escaping (Keyboard) throws -> Void) {
        LearnedWords.run({ [kind] engine -> WordIndex in
            try change(engine)
            return WordIndex(try engine.userWords(kind: kind))
        }, waiting: { note = LearnedWords.waiting }) { r in
            switch r {
            case .success(let v):
                index = v
                listed += 1
                note = v.words.isEmpty ? "还没有词" : nil
            case .failure(let e):
                note = "\(failed)：\(LearnedWords.describe(e))"
            }
        }
    }
}

private extension UserWord {
    var id: WordListView.WordId { WordListView.WordId(self) }
}

/// Android's 添加词 and 屏蔽一个词 dialog.
private struct AddWord: View {
    let block: Bool
    let added: () -> Void
    @State private var text = ""
    @State private var pinyin = ""
    @State private var problem: String?
    @State private var busy = false
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        EditSheet(title: block ? "屏蔽一个词" : "添加词", busy: busy, problem: problem, done: add) {
            TextField("词", text: $text).accessibilityIdentifier("wordText")
            TextField("拼音，如 you mo（留空自动填）", text: $pinyin).plainTyping().accessibilityIdentifier("wordPinyin")
        }
    }

    private func add() {
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            problem = "词不能为空"
            return
        }
        busy = true
        LearnedWords.run({ [text, pinyin, block] in try $0.putWord(text: text, pinyin: pinyin, block: block) }) { r in
            busy = false
            switch r {
            case .success(.done):
                added()
                dismiss()
            case .success(.unknown): problem = "找不到读音，请填写拼音"
            case .success(.invalid): problem = "拼音和词对不上：每个字一个音节"
            case .failure(let e): problem = LearnedWords.describe(e)
            }
        }
    }
}

/// A dialog's fields with 取消 and 确定, and what is wrong with them.
struct EditSheet<Fields: View>: View {
    let title: String
    var busy = false
    let problem: String?
    let done: () -> Void
    @ViewBuilder let fields: () -> Fields
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                fields()
                if let problem { Text(problem).foregroundStyle(.red).accessibilityIdentifier("editProblem") }
            }
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("确定", action: done).disabled(busy).accessibilityIdentifier("editDone")
                }
            }
        }
        .interactiveDismissDisabled()
    }
}

extension View {
    /// A field of pinyin or codes: typed as it is.
    func plainTyping() -> some View {
        autocorrectionDisabled().textInputAutocapitalization(.never)
    }

    /// [problem] told once, till it is put away.
    func telling(_ problem: Binding<String?>) -> some View {
        alert(problem.wrappedValue ?? "", isPresented: Binding(get: { problem.wrappedValue != nil },
                                                               set: { if !$0 { problem.wrappedValue = nil } })) {}
    }
}

/// What the user set on words: pinned, put back, not predicted.
struct LearnedItemsView: View {
    let list: LearnedList
    @State private var items: [LearnedItem] = []
    @State private var note: String? = "读取中…"
    @State private var removing: LearnedItem?

    static func title(_ list: LearnedList) -> String {
        switch list {
        case .noPredict: return "不再联想的搭配"
        case .pins: return "固定的词"
        case .demoted: return "往后排的词"
        case .tableBlocks: return "码表里按码屏蔽的"
        }
    }

    private var removal: String {
        switch list {
        case .noPredict: return "恢复联想"
        case .pins: return "取消固定"
        case .demoted: return "取消往后排"
        case .tableBlocks: return "恢复显示"
        }
    }

    private static let forms = [
        "full": "全拼", "shuangpin": "双拼", "nine_keys": "拼音九键", "keys14": "拼音 14 键", "keys18": "拼音 18 键",
        "keys_own": "拼音 自己的分组", "shuangpin_keys14": "双拼 14 键", "shuangpin_keys18": "双拼 18 键",
        "shuangpin_nine": "双拼九键", "handwriting": "手写", "strokes": "笔画查字", "zhuyin_nine": "注音九键",
        "zhuyin_full": "注音", "table": "码表",
    ]

    private func detail(_ i: LearnedItem) -> String {
        if list == .noPredict { return i.prev.isEmpty ? "整段：哪里都不再联想" : "不再跟在「\(i.prev)」后面联想" }
        let form = Self.forms[i.form] ?? "码表"
        switch list {
        case .demoted: return "在 \(i.shown) 下排到第一页后面 · \(form)"
        case .tableBlocks: return "在 \(i.shown) 下不显示 · \(form)"
        default: return i.old ? "旧记录，已不起作用 · \(i.shown) · \(form)" : "在 \(i.shown) 下第一 · \(form)"
        }
    }

    var body: some View {
        List {
            if let note { Text(note).font(.footnote).foregroundStyle(.secondary) }
            ForEach(items, id: \.self) { i in
                SettingLabel(title: i.text, summary: detail(i))
                    .swipeActions(allowsFullSwipe: false) { Button(removal) { removing = i }.tint(.red) }
            }
        }
        .navigationTitle(Self.title(list))
        .navigationBarTitleDisplayMode(.inline)
        .alert(removing?.text ?? "", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
               presenting: removing) { i in
            Button("取消", role: .cancel) {}
            Button(removal) { run(failed: "没做成") { [list] in _ = try $0.removeItems(list: list, items: [i]) } }
        } message: { Text(detail($0)) }
        .onAppear { run(failed: "读不了") { _ in } }
    }

    /// [change], then the items as the store has them.
    private func run(failed: String, _ change: @escaping (Keyboard) throws -> Void) {
        LearnedWords.run({ [list] engine -> [LearnedItem] in
            try change(engine)
            return try engine.learnedItems(list: list)
        }, waiting: { note = LearnedWords.waiting }) { r in
            switch r {
            case .success(let v):
                items = v
                note = v.isEmpty ? "还没有词" : nil
            case .failure(let e): note = "\(failed)：\(LearnedWords.describe(e))"
            }
        }
    }
}
