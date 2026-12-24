import SwiftUI

/// The user's words of one kind, as Android's page of them: searched, sorted, added or blocked, changed, and deleted one
/// by one or several, with 撤销. What is listed and what a row says are the engine's ([WordRows]).
struct WordListView: View {
    let kind: UserWordKind
    @State private var rows: WordRows?
    /// How many times [rows] was listed.
    @State private var listed = 0
    @State private var shown: [UInt32] = []
    @State private var said = "读取中…"
    @State private var query = ""
    @State private var recent = false
    @State private var unused = false
    @State private var rare: RareChars?
    /// By place in [rows].
    @State private var picked: Set<UInt32> = []
    @State private var editing = EditMode.inactive
    @State private var acting: Acting?
    @State private var removing: [UserWord]?
    @State private var form: Form?
    @State private var undo: Undo?
    @State private var problem: String?

    /// A row tapped, its characters held back.
    private struct Acting {
        let word: UserWord
        let held: [String]
        let editable: Bool
    }

    private struct Form: Identifiable {
        let word: UserWord?
        var id: String { word.map { $0.text + $0.pinyin } ?? "" }
    }

    static func title(_ kind: UserWordKind) -> String {
        switch kind {
        case .added: return "手动添加的词"
        case .learned: return "自动学到的词"
        case .blocked: return "屏蔽的词"
        }
    }

    private var removal: String { kind == .blocked ? "恢复显示" : "删除" }

    /// What is shown of [rows], asked again as any of it changes.
    private struct Ask: Equatable {
        let query: String, recent: Bool, unused: Bool, listed: Int
    }

    var body: some View {
        List(selection: $picked) {
            KeptAsideNote()
            Text(said).font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier(shown.isEmpty ? "wordsNote" : "wordsCount")
            ForEach(shown, id: \.self) { row($0) }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: "搜索词或拼音")
        .environment(\.editMode, $editing)
        .navigationTitle(editing == .active && !picked.isEmpty ? "已选 \(picked.count) 个" : Self.title(kind))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { bar }
        .confirmationDialog(acting.map { "\($0.word.text)  \($0.word.pinyin)" } ?? "",
                            isPresented: Binding(get: { acting != nil }, set: { if !$0 { acting = nil } }),
                            titleVisibility: .visible, presenting: acting) { a in
            if !a.held.isEmpty {
                Button(a.held.count == 1 ? "放行 \(a.held[0])" : "放行这几个字") { letThrough(a.held) }
            }
            if a.editable { Button("编辑") { form = Form(word: a.word) } }
            Button(removal, role: .destructive) { remove([a.word]) }
        }
        .alert("\(removal)这 \(removing?.count ?? 0) 个词？",
               isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }), presenting: removing) { gone in
            Button("取消", role: .cancel) {}
            Button(removal, role: .destructive) { remove(gone) }
        }
        .task(id: Ask(query: query, recent: recent, unused: unused, listed: listed)) {
            guard let rows else { return }
            // the next letter may be on its way
            if !query.isEmpty, (try? await Task.sleep(nanoseconds: 150_000_000)) == nil { return }
            let found = await Task.detached { [query, recent, unused] in
                rows.listed(query: query, recentFirst: recent, unusedOnly: unused)
            }.value
            // the places are of the rows searched, not of those shown since
            if !Task.isCancelled, rows === self.rows {
                shown = found.places
                said = found.said
            }
        }
        .sheet(item: $form) { f in WordForm(kind: kind, word: f.word, rare: rare) { run() } }
        .offering($undo) { u in takeBack(u) }
        .telling($problem)
        .onAppear { run() }
    }

    private func row(_ place: UInt32) -> some View {
        let w = rows?.row(place: place) ?? UserWord(text: "", pinyin: "", count: 0, lastUsed: 0, idle: 0, order: 0, table: "")
        let held = held(w)
        // under each other where a large type leaves no room beside
        let label = BesideOrUnder(text: Text(w.text),
                                  detail: Text(rows?.detail(place: place, held: held) ?? "").font(.footnote).foregroundColor(.secondary))
        // one container a row: with an `if` straight in it the list makes every row to count them
        return HStack(spacing: 0) {
            if editing == .active {
                label.accessibilityElement(children: .combine)
            } else {
                Button {
                    acting = Acting(word: w, held: held, editable: rows?.editable(place: place) ?? false)
                } label: {
                    label.contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            }
        }
        .accessibilityIdentifier("word-\(w.text)")
        // asked first, so no destructive role: it takes the row away at the tap
        .swipeActions(allowsFullSwipe: false) {
            Button(removal) { removing = [w] }.tint(.red).accessibilityIdentifier("delete-\(w.text)")
        }
    }

    @ToolbarContentBuilder private var bar: some ToolbarContent {
        ToolbarItemGroup(placement: .primaryAction) {
            if editing == .active {
                Button("全选") { picked.formUnion(shown) }.accessibilityIdentifier("selectAll")
            } else {
                if kind != .blocked {
                    Menu {
                        Toggle("最近学到的在前", isOn: $recent)
                        Toggle("只看很久没用的", isOn: $unused)
                    } label: {
                        Label("排序和筛选", systemImage: "line.3.horizontal.decrease.circle")
                    }
                    .accessibilityIdentifier("arrangeWords")
                }
                if kind != .learned {
                    Button(kind == .blocked ? "屏蔽一个词" : "添加词", systemImage: "plus") { form = Form(word: nil) }
                        .accessibilityIdentifier("addWord")
                }
            }
            Button(editing == .active ? "完成" : "选择") {
                picked = []
                editing = editing == .active ? .inactive : .active
            }
            .accessibilityIdentifier("selectWords")
        }
        ToolbarItemGroup(placement: .bottomBar) {
            if editing == .active {
                Button(removal, role: .destructive) { removing = rows?.picked(places: Array(picked)) }
                    .disabled(picked.isEmpty).accessibilityIdentifier("deleteSelected")
            }
        }
    }

    private func held(_ w: UserWord) -> [String] { kind == .blocked ? [] : (try? rare?.heldIn(text: w.text)) ?? [] }

    private func remove(_ gone: [UserWord]) {
        run(failed: "没做成") { [kind] engine in
            let removed = try engine.removeWords(kind: kind, words: gone)
            return {
                editing = .inactive
                picked = []
                undo = removed.undo.map { Undo(said: "已删掉 \(removed.count) 个", text: $0) }
            }
        }
    }

    private func takeBack(_ removal: Undo) {
        run(failed: "没撤销成", refused: { undo = removal.again($0) }) { engine in
            let undone = try engine.undoRemoval(undo: removal.text)
            return {
                switch undone {
                case .done: break
                case .gone: problem = "已经撤销不了了"
                case .failed: undo = removal.again("没撤销成：学到的词现在存不下")
                }
            }
        }
    }

    private func letThrough(_ chars: [String]) {
        do { try rare?.letThrough(chars) } catch { problem = "没能保存：\(LearnedWords.describe(error))" }
        run()
    }

    /// [change], what it gives run on the main thread; then the words as the store has them, and after them why some
    /// cannot be typed, which takes longer.
    private func run(failed: String = "读不了", refused: ((String) -> Void)? = nil, _ change: @escaping (Keyboard) throws -> () -> Void = { _ in {} }) {
        LearnedWords.run({ [kind] engine -> RareChars? in
            // a list that then does not read takes no 撤销 with it
            DispatchQueue.main.async(execute: try change(engine))
            let now = try engine.wordRows(kind: kind)
            DispatchQueue.main.async { show(now) }
            guard kind != .blocked else { return nil }
            // the words are listed whether these read or not
            let file = (try? WordText.rareChars.read()) ?? ""
            try? engine.setAdditions(phrases: "", commonWords: "", rareChars: file)
            try? engine.findCutShort(rows: now, ims: Shared.inputMethods)
            return file.isEmpty ? nil : (try? engine.rareChars(file: file)) ?? nil
        }, waiting: { said = LearnedWords.waiting }) { r in
            switch r {
            case .success(let marks):
                rare = marks
                listed += 1
            case .failure(let e):
                let why = "\(failed)：\(LearnedWords.describe(e))"
                if let refused { refused(why) } else if rows == nil { said = why } else { problem = why }
            }
        }
    }

    private func show(_ now: WordRows) {
        if let rows { picked = Set(now.followed(before: rows, places: Array(picked))) }
        // the places are the new list's from here on: shown at once, not after the next search
        let found = now.listed(query: query, recentFirst: recent, unusedOnly: unused)
        rows = now
        shown = found.places
        said = found.said
    }
}

extension RareChars {
    /// 放行: [chars] let through, in the file too.
    func letThrough(_ chars: [String]) throws {
        try allow(chars: chars)
        guard let new = try unsaved(file: try WordText.rareChars.read()) else { return }
        try WordText.rareChars.write(new.text)
        try saved(text: new.text, sent: new.sent)
    }
}

/// Android's 添加词, 屏蔽一个词 and 编辑 dialog.
private struct WordForm: View {
    let kind: UserWordKind
    /// The word changed; nil: a new one.
    let word: UserWord?
    let rare: RareChars?
    let done: () -> Void
    @State private var text: String
    @State private var pinyin: String
    @State private var problem: String?
    @State private var busy = false
    /// Counts what was let through, for the characters held to be asked again.
    @State private var allowed = 0
    @Environment(\.dismiss) private var dismiss

    init(kind: UserWordKind, word: UserWord?, rare: RareChars?, done: @escaping () -> Void) {
        self.kind = kind
        self.word = word
        self.rare = rare
        self.done = done
        _text = State(initialValue: word?.text ?? "")
        _pinyin = State(initialValue: word?.pinyin ?? "")
    }

    private var held: [String] { kind == .blocked ? [] : (try? rare?.heldIn(text: text)) ?? [] }

    var body: some View {
        EditSheet(title: word != nil ? "编辑" : kind == .blocked ? "屏蔽一个词" : "添加词", busy: busy, problem: problem, done: save) {
            Section {
                TextField("词", text: $text).accessibilityIdentifier("wordText")
                let held = held
                if !held.isEmpty {
                    Text(heldSaid(held: held)).font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("wordHeld")
                    Button(held.count > 1 ? "放行这几个字" : "放行这个字") {
                        do { try rare?.letThrough(held) } catch { problem = "没能保存：\(LearnedWords.describe(error))" }
                        allowed += 1
                        // the list behind says so too
                        done()
                    }
                    .accessibilityIdentifier("wordAllow")
                }
                TextField("拼音，如 you mo（留空自动填）", text: $pinyin).plainTyping().accessibilityIdentifier("wordPinyin")
            } footer: {
                Text("码表里也能打这个词，编码按组词规则自动算，不用填")
            }
            .id(allowed)
        }
    }

    private func save() {
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            problem = "词不能为空"
            return
        }
        busy = true
        // filled in, not saved: a polyphone's word may read otherwise, for the user to check
        guard !pinyin.trimmingCharacters(in: .whitespaces).isEmpty else {
            LearnedWords.dictionary({ [text] in try $0.pinyinOf(text: text) }) { r in
                busy = false
                switch r {
                case .success(let read?): (pinyin, problem) = (read, nil)
                case .success(nil): problem = "找不到读音，请填写拼音"
                case .failure(let e): problem = LearnedWords.describe(e)
                }
            }
            return
        }
        LearnedWords.run({ [text, pinyin, kind, word] engine in
            if let word { return try engine.editWord(kind: kind, word: word, text: text, pinyin: pinyin) }
            return try engine.putWord(text: text, pinyin: pinyin, block: kind == .blocked)
        }) { r in
            busy = false
            switch r {
            case .success(.done):
                done()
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
        Pages {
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
        "keys_own": "拼音 自己的分组", "shuangpin_keys_own": "双拼 自己的分组", "shuangpin_keys14": "双拼 14 键", "shuangpin_keys18": "双拼 18 键",
        "shuangpin_nine": "双拼九键", "handwriting": "手写", "strokes": "笔画查字", "zhuyin_nine": "注音九键",
        "zhuyin_full": "注音", "table": "码表",
        "table_keys18": "18 键", "table_keys14": "14 键", "table_nine": "九键", "table_keys_own": "自己的分组",
    ]

    private func detail(_ i: LearnedItem) -> String {
        if list == .noPredict { return i.prev.isEmpty ? "整段：哪里都不再联想" : "不再跟在「\(i.prev)」后面联想" }
        let named = Self.forms[i.form] ?? "码表"
        // a table's keyboard comes with the table's name
        let table = i.form.hasPrefix("table_")
        let scheme = i.scheme.isEmpty || table ? "" : schemeName(userDir: Schemes.dir, stored: i.scheme)
        let form = table ? "\(i.scheme) · \(named)" : named + (scheme.isEmpty ? "" : " · \(scheme)")
        switch list {
        case .demoted: return "在 \(i.shown) 下排到第一页后面 · \(form)"
        case .tableBlocks: return "在 \(i.shown) 下不显示 · \(form)"
        default: return i.old ? "旧记录，已不起作用 · \(i.shown) · \(form)" : "在 \(i.shown) 下第一 · \(form)"
        }
    }

    var body: some View {
        List {
            KeptAsideNote()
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
