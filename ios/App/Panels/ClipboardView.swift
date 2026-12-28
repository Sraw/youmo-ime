import SwiftUI

/// 剪贴板: Android's settings of it, and the clips themselves, since a keyboard may not open its app to edit one. They are
/// read and written as the keyboard does ([ClipStore]).
struct ClipboardView: View {
    private struct Editing: Identifiable {
        let id = UUID()
        /// nil for a new one.
        var clip: Int64?
        var text = ""
    }

    private struct Sharing: Identifiable {
        let id = UUID()
        let clip: Clip
    }

    private struct Phrase: Identifiable {
        let id = UUID()
        let content: String
    }

    /// A folder's name being typed: [old] for a new one is empty, [clip] then goes into it.
    private struct Naming {
        var old = ""
        var clip: Int64?
        /// Why the name just typed is not taken.
        var problem = ""
    }

    @State private var settings = ClipSettings()
    @State private var limit = ""
    @State private var favorites = false
    @State private var cards: [ClipCard] = []
    @State private var folders: [String] = []
    /// 收藏's shown alone, "" for all.
    @State private var folder = ""
    @State private var naming: Naming?
    @State private var name = ""
    /// The folder just made, for the row to show.
    @State private var made: String?
    /// Not read, so neither shown nor saved over.
    @State private var unread: Error?
    @State private var editing: Editing?
    @State private var phrase: Phrase?
    @State private var sharing: Sharing?
    /// How many a smaller limit deletes, and the limit.
    @State private var trimming: (over: Int, limit: Int)?
    @State private var clearing = false
    @State private var said: Said?
    @FocusState private var typingLimit: Bool
    @Environment(\.scenePhase) private var phase

    var body: some View {
        List {
            Section {
                flag("记录剪贴板历史", "打开键盘的剪贴板面板时，把刚复制的文字记进「最近」", ClipSettings.onKey, settings.on)
                HStack {
                    SettingLabel(title: "剪贴板历史记录上限", summary: settings.limit == ClipSettings.unlimited ?
                        "无上限。条数太多可能会影响性能" : "留空是无上限，0 是不留")
                    TextField("无上限", text: $limit)
                        .keyboardType(.numberPad)
                        .multilineTextAlignment(.trailing)
                        .frame(width: 80)
                        .focused($typingLimit)
                        .accessibilityIdentifier("clipLimit")
                    if typingLimit { Button("设定") { setLimit() }.accessibilityIdentifier("clipLimitSet") }
                }
                .disabled(!settings.on)
                .searched("clipboard_limit")
                flag("点过的条目移到最前", "在「最近」里点了粘贴的条目（切词上屏也算）排到最前。关掉后只按复制的先后排", ClipSettings.usedFirstKey, settings.usedFirst)
                    .disabled(!settings.on)
                flag("显示剪贴板提示", "刚复制的在候选栏上提示 30 秒，点一下就粘贴。点了才读内容，所以提示只说是号码、链接还是别的", ClipSettings.offersKey, settings.offers)
                    .disabled(!settings.on)
                flag("粘贴后回到键盘", "", ClipSettings.returnsKey, settings.returns)
                flag("隐藏敏感信息（如密码）", "密码管理器标了保密的内容画成圆点", ClipSettings.masksKey, settings.masks)
                flag("去除链接中的跟踪参数", "复制的链接存入剪贴板历史前，去掉常见的跟踪参数（utm_ 开头的，和一些大网站的），不保证去全。不改动系统剪贴板。",
                     ClipSettings.cleansKey, settings.cleans)
                    .disabled(!settings.on)
            } footer: {
                Text("""
                    iOS 不让键盘自己盯着剪贴板：只在你打开键盘的剪贴板面板、点面板上的「粘贴」或栏上的提示时读。读别的 App 复制的内容时系统会问「允许粘贴」；\
                    不想每次问，在系统设置里找到幽默输入法，把「从其他 App 粘贴」改成「允许」。密码框里不提示、不读也不记。\
                    内容只存在这台手机上，不进 iCloud 和电脑备份。一条最多 10 万字，一共最多约 70 万字，超过时先删「最近」里最旧的。
                    """)
            }
            Section {
                Picker("", selection: $favorites) {
                    Text("最近").tag(false)
                    Text("收藏").tag(true)
                }
                .pickerStyle(.segmented)
                .accessibilityIdentifier("clipPage")
                if let unread {
                    let words = ClipStore.words(unread)
                    Text(ClipStore.trouble(unread) == .unread ? "没能读出剪贴板，这里先不显示。稍后重新打开这一页；一直这样的话，用「全部清空」。" :
                        "\(words.title)，这里先不显示：\(words.hint)").foregroundStyle(.red)
                        .accessibilityIdentifier("clipsUnread")
                } else {
                    if favorites { chips }
                    if shown.isEmpty {
                        Text(empty).foregroundStyle(.secondary).accessibilityIdentifier("clipsEmpty")
                    }
                }
                ForEach(Array(shown.enumerated()), id: \.element.id) { i, c in row(i, c) }
            }
            Section {
                Button("全部清空", role: .destructive) { clearing = true }.accessibilityIdentifier("clipClearAll")
            } footer: { Text("最近、收藏和分类都删掉") }
        }
        .navigationTitle("剪贴板")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            Button("添加一条", systemImage: "plus") { editing = Editing() }
                .disabled(!settings.keeps || unread != nil)
                .accessibilityIdentifier("clipAdd")
        }
        .sheet(item: $editing, onDismiss: { load() }) { e in ClipEditor(id: e.clip, text: e.text) { said = Said(text: $0) } }
        .sheet(item: $phrase) { p in
            QuickPhraseEditor(old: nil, phrase: QuickPhrase(key: "", content: p.content, note: "", folder: "", variables: false), folders: nil) {
                said = Said(text: "已存为快速输入")
            }
        }
        .sheet(item: $sharing) { ShareClip(clip: $0.clip) }
        .askingText(naming?.old.isEmpty == false ? "改名" : ClipWords.new,
                    isPresented: Binding(get: { naming != nil }, set: { if !$0 { naming = nil } }),
                    message: naming?.problem ?? "") {
            TextField("分类名", text: $name).accessibilityIdentifier("clipFolderName")
        } choices: {
            [AskChoice(title: "确定") { saveName() }, AskChoice(title: "取消", role: .cancel)]
        }
        .confirmationDialog("将删除 \(trimming?.over ?? 0) 条，收藏的不受影响",
                            isPresented: Binding(get: { trimming != nil }, set: { if !$0 { trimming = nil } }), titleVisibility: .visible) {
            if let t = trimming { Button("删除", role: .destructive) { keep(limit: t.limit) } }
            Button("取消", role: .cancel) { showLimit() }
        }
        .confirmationDialog("删除剪贴板的全部内容，收藏和分类也在内？删了不能恢复。", isPresented: $clearing, titleVisibility: .visible) {
            Button("全部清空", role: .destructive) {
                change {
                    try $0.clear(now: ClipStore.now)
                    said = Said(text: "已清空")
                    // an undo of a restore would bring back what was cleared
                    BackupModel.shared.dropUndo()
                }
            }
            .accessibilityIdentifier("clipClearNow")
        }
        .saying($said)
        .onAppear {
            settings = ClipSettings()
            showLimit()
            load()
        }
        .changed(favorites) {
            folder = ""
            load(favorites: $0)
        }
        // what the keyboard kept meanwhile
        .changed(phase) { p in if p == .active { load() } }
    }

    private var shown: [ClipCard] { folder.isEmpty ? cards : cards.filter { $0.folder == folder } }

    /// 「全部 工作 ＋」, ＋ kept at the end as the others scroll.
    private var chips: some View {
        HStack {
            ScrollViewReader { row in ScrollView(.horizontal, showsIndicators: false) {
                HStack {
                    chip("全部", "") { l in Button { folder = "" } label: { l } }
                    ForEach(folders, id: \.self) { f in
                        // not a contextMenu: a List's row has one alone, the first folder's
                        chip(f, f) { l in
                            Menu {
                                ForEach(clipFolderMenu(folders: folders, name: f), id: \.self) { a in
                                    Button(ClipWords.folderLines[a] ?? "", role: a == "Delete" ? .destructive : nil) { act(a, folder: f) }
                                        .accessibilityIdentifier("clipFolderAct-\(a)")
                                }
                            } label: { l } primaryAction: { folder = f }
                        }
                    }
                }
            }
            // once it is in the row
            .changed(made) { f in
                // an optional is no row's id
                if let f { DispatchQueue.main.async { row.scrollTo(f) } }
            }
            }
            Button(ClipWords.new, systemImage: "plus") { ask(Naming()) }
                .labelStyle(.iconOnly)
                .buttonStyle(.bordered)
                .accessibilityIdentifier("clipFolderNew")
        }
    }

    private func chip<Tapped: View>(_ title: String, _ to: String, _ button: (Text) -> Tapped) -> some View {
        // cut here: a frame at most so wide is always so wide in a row that scrolls
        button(Text(title.count > 12 ? title.prefix(11) + "…" : title))
            .buttonStyle(.bordered)
            .tint(folder == to ? .accentColor : .secondary)
            .accessibilityLabel("筛选：\(title)")
            .accessibilityAddTraits(folder == to ? .isSelected : [])
            .accessibilityIdentifier("clipFolder-\(title)")
    }

    private var empty: String {
        if !folder.isEmpty { return ClipWords.emptyFolder }
        if favorites { return ClipWords.noFavorites[clipFavoritesEmpty(listening: settings.on, limit: Int32(settings.limit))] ?? "" }
        return settings.keeps ? "还没有记录" : "「最近」现在不留内容"
    }

    private func flag(_ title: String, _ summary: String, _ key: String, _ on: Bool) -> some View {
        Toggle(isOn: Binding(get: { on }, set: {
            if key == ClipSettings.onKey { ClipSettings.turn(on: $0) } else { Shared.settings?.set($0, forKey: key) }
            settings = ClipSettings()
            // the dots
            load()
        })) { SettingLabel(title: title, summary: summary) }
        .accessibilityIdentifier("setting-\(key)")
        .searched(key)
    }

    private func row(_ i: Int, _ c: ClipCard) -> some View {
        Button { open(c.id) } label: {
            Text(c.shown).lineLimit(4).accessibilityLabel(c.masked ? ClipWords.hidden : c.shown).frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint("编辑")
        .accessibilityIdentifier("clipRow-\(i)")
        .swipeActions {
            if favorites {
                Button("取消收藏") { unfavorite(c.id) }
            } else {
                Button("删除", role: .destructive) { remove(c.id) }
            }
        }
        .contextMenu {
            ForEach(clipActions(favorites: favorites, card: c, first: c.id == cards.first?.id).filter { $0 != "Split" && ClipWords.lines[$0] != nil }, id: \.self) { a in
                if a == "FavoriteTo" || a == "MoveTo" {
                    targets(a, c)
                } else {
                    Button(ClipWords.lines[a] ?? "") { act(a, c.id) }.accessibilityIdentifier("clipAct-\(a)")
                }
            }
        }
    }

    /// The second menu, of 收藏到… or 移到分类.
    private func targets(_ action: String, _ c: ClipCard) -> some View {
        Menu(ClipWords.lines[action] ?? "") {
            ForEach(Array(clipTargets(folders: folders, now: action == "MoveTo" ? c.folder : nil).enumerated()), id: \.offset) { _, t in
                Button {
                    if t.what == "New" { ask(Naming(clip: c.id)) } else { put(c.id, in: t.folder, isKept: action == "MoveTo") }
                } label: {
                    let title = ["Out": ClipWords.out, "New": ClipWords.new][t.what] ?? t.folder
                    if t.on { Label(title, systemImage: "checkmark") } else { Text(title) }
                }
                .accessibilityIdentifier("clipTo-\(t.what == "Folder" ? t.folder : t.what)")
            }
        }
        .accessibilityIdentifier("clipAct-\(action)")
    }

    private func put(_ id: Int64, in folder: String, isKept: Bool) {
        change {
            let done = try isKept ? $0.setFolder(id: id, folder: folder) : $0.favoriteTo(id: id, folder: folder, now: ClipStore.now)
            if let text = ClipWords.put(done, folder) { said = Said(text: text) }
        }
    }

    private func ask(_ of: Naming) {
        name = of.old
        made = nil
        naming = of
    }

    private func saveName() {
        guard let of = naming else { return }
        do {
            guard let clips = ClipStore.clips else { throw CocoaError(.fileReadNoPermission) }
            let done = try ClipStore.change {
                try of.old.isEmpty ? clips.newFolder(name: name, keep: of.clip, now: ClipStore.now) : clips.renameFolder(old: of.old, name: name)
            }
            if let wrong = ClipWords.folderNotNamed(done) { return askAgain(of, wrong) }
            if of.old.isEmpty { made = done.name }
            if done.said == "made" || (done.said == "renamed" && folder == of.old) {
                folder = done.name
            } else if !of.old.isEmpty {
                if done.said == "gone" { said = Said(text: ClipWords.noFolder) }
            } else {
                said = ClipWords.put(done.said, done.name).map { Said(text: $0) }
            }
        } catch {
            return askAgain(of, "没能保存：\(panelError(error))")
        }
        load()
    }

    /// With what was typed, and the clip it is for.
    private func askAgain(_ of: Naming, _ problem: String) {
        var of = of
        of.problem = problem
        // asked while the last is still leaving, it is not shown
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) { naming = of }
    }

    private func act(_ action: String, folder name: String) {
        switch action {
        case "Rename": ask(Naming(old: name))
        case "Left", "Right":
            change {
                let moved = try $0.moveFolder(name: name, by: action == "Left" ? -1 : 1)
                // at the end already it only stays
                if !moved, try !$0.folders().contains(name) { said = Said(text: ClipWords.noFolder) }
            }
        case "Delete":
            change {
                guard let undo = try $0.deleteFolder(name: name) else {
                    said = Said(text: ClipWords.noFolder)
                    return
                }
                said = Said(text: ClipWords.deletedFolder(name)) { change { if try !$0.undoFolder(undo: undo) { said = Said(text: ClipWords.folderNotBack) } } }
            }
        default: break
        }
    }

    /// [favorites] as the picker turned it: before iOS 17 the change's action sees the state before it
    private func load(favorites: Bool? = nil) {
        do {
            guard let (clips, waits, lost) = ClipStore.opened() else { throw CocoaError(.fileReadNoPermission) }
            let page = try clips.page(favorites: favorites ?? self.favorites, mask: ClipSettings().masks)
            (cards, folders) = (page.cards, page.folders)
            if !folders.contains(folder) { folder = "" }
            unread = nil
            let left = (try? ClipStore.change { try clips.leftOut() }).flatMap {
                $0 > 0 ? "恢复的收藏里有 \($0) 条没放进来：放不下或太长" : nil
            }
            // these are told once; why the others wait is told at each load, and not over what the user's own act came to
            let once = [lost, left].compactMap { $0 }.joined(separator: "；")
            if !once.isEmpty {
                said = Said(text: once)
            } else if said == nil, let waits {
                said = Said(text: waits)
            }
        } catch {
            (cards, folders) = ([], [])
            unread = error
        }
    }

    /// Read back whether or not it failed: the file is the one truth.
    private func change(_ f: (Clips) throws -> Void) {
        do {
            guard let clips = ClipStore.clips else { throw CocoaError(.fileReadNoPermission) }
            try ClipStore.change { try f(clips) }
        } catch {
            said = Said(text: "没能保存：\(panelError(error))")
        }
        load()
    }

    private func clip(_ id: Int64) -> Clip? {
        if let clip = try? ClipStore.clips?.get(id: id) { return clip }
        said = Said(text: "这一条已经删除，或现在读不出")
        load()
        return nil
    }

    private func open(_ id: Int64) {
        if let clip = clip(id) { editing = Editing(clip: id, text: clip.text) }
    }

    private func act(_ name: String, _ id: Int64) {
        switch name {
        case "Edit": open(id)
        case "SaveQuickPhrase": if let clip = clip(id) { phrase = Phrase(content: clip.text) }
        case "Share": if let clip = clip(id) { sharing = Sharing(clip: clip) }
        case "Favorite": change { said = Said(text: ClipWords.favorited[try $0.favorite(id: id, now: ClipStore.now)] ?? "") }
        case "Unfavorite": unfavorite(id)
        case "MoveFirst": change { try $0.moveFirst(id: id, now: ClipStore.now) }
        case "Delete": remove(id)
        default: break
        }
    }

    private func unfavorite(_ id: Int64) {
        change {
            guard let done = try $0.unfavorite(id: id, now: ClipStore.now, keeps: ClipSettings().keeps) else { return }
            said = Said(text: ClipWords.unfavorited[done.said] ?? "") { undo(done.undo) }
        }
    }

    private func remove(_ id: Int64) {
        change {
            let gone = try $0.deleteRecent(id: id)
            if !gone.clips.isEmpty { said = Said(text: "已删除 \(gone.clips.count) 项") { undo(gone) } }
        }
    }

    private func undo(_ undo: ClipUndo) {
        change { if try !$0.undo(undo: undo) { said = Said(text: ClipWords.noRoom) } }
    }

    private func showLimit() {
        limit = settings.limit == ClipSettings.unlimited ? "" : String(settings.limit)
    }

    private func setLimit() {
        typingLimit = false
        let wanted = limit.isEmpty ? ClipSettings.unlimited : min(Int(limit) ?? settings.limit, ClipSettings.unlimited)
        do {
            let over = try (ClipStore.clips?.list(favorites: false, mask: true).count ?? 0) - wanted
            if over > 0 { trimming = (over, wanted) } else { keep(limit: wanted) }
        } catch {
            said = Said(text: "没能读出：\(panelError(error))")
            showLimit()
        }
    }

    private func keep(limit wanted: Int) {
        change {
            _ = try $0.trim(limit: Int32(wanted))
            Shared.settings?.set(wanted, forKey: ClipSettings.limitKey)
        }
        settings = ClipSettings()
        showLimit()
    }
}

/// Shared as the keyboard shares it.
private struct ShareClip: UIViewControllerRepresentable {
    let clip: Clip

    func makeUIViewController(context: Context) -> UIActivityViewController { MarkedCopy.sheet(clip.text, sensitive: clip.sensitive) }
    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}

/// One clip added or edited, as Android's ClipboardEditActivity.
private struct ClipEditor: View {
    let id: Int64?
    let was: String
    @State private var text: String
    @State private var problem: String?
    /// Said on the page once this is gone.
    let told: (String) -> Void
    @Environment(\.dismiss) private var dismiss

    init(id: Int64?, text: String, told: @escaping (String) -> Void) {
        self.id = id
        was = text
        _text = State(initialValue: text)
        self.told = told
    }

    var body: some View {
        PanelEditor(title: id == nil ? "添加一条" : "编辑剪贴板", changed: text != was, problem: problem, save: save) {
            GrowingField("剪贴板内容", text: $text).lines(5...14).accessibilityIdentifier("clipText")
        }
    }

    private func save() {
        // by the limit as it is now: an older one would delete what a newer one keeps
        let settings = ClipSettings()
        if id == nil, !settings.keeps {
            problem = "没存下：「最近」现在不留内容"
            return
        }
        do {
            guard let clips = ClipStore.clips else { throw CocoaError(.fileReadNoPermission) }
            let done = try ClipStore.change {
                if let id { return try clips.setText(id: id, text: text) }
                let kept = try clips.add(text: text, now: ClipStore.now, limit: Int32(settings.limit))
                return kept ? "saved" : text.allSatisfy(\.isWhitespace) ? "blank" : "long"
            }
            if done == "saved" || done == "trimmed" {
                if done == "trimmed" { told(ClipWords.trimmed) }
                dismiss()
            } else {
                problem = ClipWords.unsaved[done]
            }
        } catch {
            problem = "没能保存：\(panelError(error))"
        }
    }
}
