import SwiftUI

/// 按键字符和快捷键: Android's PopupOverridesFragment over the shared page (`SwipeEditor`): a tab per keyboard, each
/// key's long press and swipes (left and right a character key's, while on), presets, 翻转, 多选, and the scroll lists; one action is one 撤销, kept past the page.
struct SwipeKeysView: View {
    /// The step 撤销 takes back, kept while the app runs: the user leaves to try the keys and comes back to undo.
    private static var kept: SwipeUndo?

    /// A key's 确定 refused ([SwipeEditor.tooLong]), as Android and HarmonyOS say it.
    static let tooLongSaid = "所有键设的滑动或长按字符加起来太长，备份后恢复不了，这次没有保存。删短一些再试。"

    @State private var editor = SwipeEditor(now: Self.read(), undo: Self.kept, boards: Self.boards(), layouts: Self.layouts())
    @State private var tabs: [SwipeTab] = []
    @State private var scrolls: [ScrollRow] = []
    /// 宠物's gestures set.
    @State private var pets = 0
    /// The chosen card, by its tab's `form`: a keyboard gone takes no other's place. The first where it is none's.
    @State private var form = ""
    @State private var selecting = false
    @State private var selected: Set<String> = []
    @State private var changed = false
    // the last change's: an earlier one's timer leaves its bar
    @State private var changedAt = Date()
    @State private var editing: SwipeCap?
    @State private var scrollEditing: ScrollRow?
    @State private var way: (both: Bool, run: (Bool?) -> Void)?
    @State private var presets = false
    @State private var preset: Bool?
    @State private var resetting = false
    @StateObject private var fates = SwipeFates()
    @Environment(\.colorScheme) private var scheme

    @Environment(\.searchAim) private var aim
    @State private var aimed = false

    private static let scroll = "scroll", pet = "pet"
    private static let scrollRow = "keys/board/scroll"

    /// tabs.count: 滑动列; one past it: 宠物.
    private var tab: Int {
        switch form {
        case Self.scroll: return tabs.count
        case Self.pet: return tabs.count + 1
        default: return tabs.firstIndex { $0.form == form } ?? 0
        }
    }

    /// The chosen card's chip; "" till the tabs are read.
    private var shown: String {
        tab < tabs.count ? tabs[tab].form : tabs.isEmpty ? "" : form
    }

    var body: some View {
        List {
            Section { tabStrip }
            if tab < tabs.count { keyCard(tabs[tab]) } else if tab == tabs.count { scrollCard } else { PetActionsCard(editor: editor, done: reload) }
            Section { if selecting { selectionBar } else { actionBar } }
        }
        .navigationTitle("按键字符和快捷键")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { act { editor.undo() } } label: { Image(systemName: "arrow.uturn.backward") }
                    .disabled(!editor.canUndo())
                    .accessibilityLabel("撤销")
                    .accessibilityIdentifier("swipeUndo")
            }
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    Button("全部恢复默认") { resetting = true }.disabled(!editor.canResetAll())
                } label: { Image(systemName: "ellipsis.circle") }
                    .accessibilityIdentifier("swipeMenu")
            }
        }
        .overlay(alignment: .bottom) { if changed { changedBar } }
        .onAppear {
            reload()
            // a result of settings search on another card than the first
            guard !aimed else { return }
            aimed = true
            if aim.rows.contains(Self.scrollRow) { form = Self.scroll }
            if aim.rows.contains(PetActionsCard.row) { form = Self.pet }
        }
        .sheet(item: Binding(get: { editing.map(Held.init) }, set: { editing = $0?.cap })) { held in
            KeyDialog(editor: editor, cap: held.cap, ways: Self.ways()) { saved in if saved { wrote() } else { reload() } }
        }
        .sheet(item: Binding(get: { scrollEditing.map(HeldScroll.init) }, set: { scrollEditing = $0?.row })) { held in
            ScrollDialog(editor: editor, row: held.row) { reload() }
        }
        .confirmationDialog("设哪个？", isPresented: Binding(get: { way != nil }, set: { if !$0 { way = nil } }),
                            titleVisibility: .visible, presenting: way) { w in
            Button("上滑") { w.run(true) }
            Button("下滑") { w.run(false) }
            if w.both { Button("全部") { w.run(nil) } }
        }
        .confirmationDialog("预设", isPresented: $presets, titleVisibility: .visible) {
            Button("上滑长按首选，下滑快捷键") { later { preset = true } }
            Button("上滑快捷键，下滑长按首选") { later { preset = false } }
        }
        .alert(preset == false ? "上滑快捷键，下滑长按首选" : "上滑长按首选，下滑快捷键",
               isPresented: Binding(get: { preset != nil }, set: { if !$0 { preset = nil } }), presenting: preset) { up in
            Button("取消", role: .cancel) {}
            Button("确定") { act { editor.applyPreset(firstUp: up) } }
        } message: { _ in Text("所有键盘的所有键都回到这个预设。之后可以撤销。") }
        .alert("全部恢复默认", isPresented: $resetting) {
            Button("取消", role: .cancel) {}
            Button("确定", role: .destructive) { act { editor.resetAll() } }
        } message: {
            Text(["scroll_lists": "将所有滑动列恢复为内置默认值？长按字符是新版本的设置，保持不变。",
                  "long_presses": "将所有按键的长按字符恢复为内置默认值？滑动列是新版本的设置，保持不变。"][editor.resetAllSays()]
                ?? "将所有按键的长按字符和滑动列恢复为内置默认值？")
        }
    }

    // once the dialog is gone: an alert asked for while it leaves may never show
    private func later(_ f: @escaping () -> Void) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4, execute: f)
    }

    private struct Held: Identifiable {
        let cap: SwipeCap
        var id: String { cap.slotKey }
    }

    private struct HeldScroll: Identifiable {
        let row: ScrollRow
        var id: String { row.id }
    }

    // MARK: settings

    /// 乱序17 and 笔画 while typed on, a tab each.
    static func boards() -> [String] {
        ownBoards(methods: InputMethod.list(Shared.settings?.string(forKey: InputMethod.listKey)), stored: SettingValues.stored())
    }

    /// The user's layouts typed on now, a tab each.
    static func layouts() -> [String] {
        guard let home = Shared.container else { return [] }
        Schemes.read()
        return layoutsTypedOn(home: home.path, stored: SettingValues.stored())
    }

    static func read() -> SwipeSettings {
        let s = Shared.settings
        let on = { (k: String) in s?.object(forKey: k) as? Bool ?? true }
        return SwipeSettings(swipes: s?.string(forKey: "key_swipes") ?? "", lists: s?.string(forKey: "key_lists"),
                             up: on("swipe_up"), down: on("swipe_down"),
                             upAt: s?.string(forKey: "swipe_up_position") ?? "TopRight",
                             downAt: s?.string(forKey: "swipe_down_position") ?? "TopLeft",
                             scroll: s?.string(forKey: "scroll_lists") ?? "", pet: s?.string(forKey: "pet_actions") ?? "")
    }

    /// Each setting the page changed, alone: the others were perhaps changed elsewhere since.
    private static func write(_ now: SwipeSettings, over was: SwipeSettings) {
        guard let s = Shared.settings else { return }
        if now.swipes != was.swipes { s.set(now.swipes, forKey: "key_swipes") }
        if now.lists != was.lists { s.set(now.lists, forKey: "key_lists") }
        if now.up != was.up { s.set(now.up, forKey: "swipe_up") }
        if now.down != was.down { s.set(now.down, forKey: "swipe_down") }
        if now.upAt != was.upAt { s.set(now.upAt, forKey: "swipe_up_position") }
        if now.downAt != was.downAt { s.set(now.downAt, forKey: "swipe_down_position") }
        if now.scroll != was.scroll { s.set(now.scroll, forKey: "scroll_lists") }
        if now.pet != was.pet { s.set(now.pet, forKey: "pet_actions") }
    }

    static func ways() -> Ways {
        let s = Shared.settings
        let on = { (k: String, none: Bool) in s?.object(forKey: k) as? Bool ?? none }
        return Ways(up: on("swipe_up", true), down: on("swipe_down", true), left: on("swipe_left", false),
                    right: on("swipe_right", false), glide: s?.string(forKey: "key_drawing") == "Glide")
    }

    /// The four switches; `glide`: 按键绘制 is 滑行输入, which takes left and right.
    struct Ways {
        let up, down, left, right, glide: Bool

        /// The ways a key's dialog and card show: a character key's left and right while switched on.
        func shown(sideways: Bool) -> [(name: String, id: String, on: Bool)] {
            [("上滑", "up", up), ("下滑", "down", down)] + (sideways ? [("左滑", "left", left), ("右滑", "right", right)].filter(\.2) : [])
        }
    }

    private func reload() {
        let now = Self.read()
        // another page changed what is stored: the page opened anew on it, a step that would undo that too dropped
        let layouts = Self.layouts(), boards = Self.boards()
        if now != editor.settings() || layouts != editor.layouts() || boards != editor.boards() {
            editor = SwipeEditor(now: now, undo: Self.kept, boards: boards, layouts: layouts)
        }
        tabs = editor.tabs()
        scrolls = editor.scrollRows()
        pets = PetActionsCard.edited(editor)
        fates.ask(editor.settings(), dark: scheme == .dark)
    }

    /// After an action that changed something: written, kept, told (已修改 · 撤销).
    private func wrote() {
        Self.write(editor.settings(), over: Self.read())
        Self.kept = editor.undoStep()
        reload()
        changed = true
        let at = Date()
        changedAt = at
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { if changedAt == at { changed = false } }
    }

    private func act(_ f: () -> Bool) {
        if f() { wrote() } else { reload() }
    }

    private var changedBar: some View {
        HStack {
            Text("已修改")
            Spacer()
            Button("撤销") { changed = false; act { editor.undo() } }.accessibilityIdentifier("swipeChangedUndo")
        }
        .padding()
        .background(.thinMaterial, in: RoundedRectangle(cornerRadius: 12))
        .padding()
    }

    // MARK: tabs

    static func title(_ t: SwipeTab) -> String {
        t.title.isEmpty ? ["full": "全键盘", "t9": "九键", "g14": "14 键", "g18": "18 键", "zy9": "注音九键", "zyfull": "注音全键盘",
         "num": "数字键盘", "fn": "功能键"][t.form] ?? t.form : t.title
    }

    private var tabStrip: some View {
        ScrollViewReader { strip in
            ScrollView(.horizontal, showsIndicators: false) {
                HStack {
                    ForEach(Array(tabs.enumerated()), id: \.offset) { i, t in
                        let picked = selecting ? t.keys.filter(selected.contains).count : 0
                        chip(Self.title(t) + (selecting ? " \(picked)/\(t.keys.count)" : t.edited > 0 ? " · 已改 \(t.edited)" : ""),
                             on: i == tab, id: "swipeTab-\(t.form)") { form = t.form }.id(t.form)
                    }
                    let set = scrolls.filter(\.set).count
                    chip("滑动列" + (set > 0 ? " · 改过 \(set) 类" : ""), on: tab == tabs.count, id: "swipeTab-scroll") { form = Self.scroll }.id(Self.scroll)
                    chip("宠物" + (pets > 0 ? " · 设了 \(pets) 个" : ""), on: tab == tabs.count + 1, id: "swipeTab-pet") { form = Self.pet }.id(Self.pet)
                }
            }
            // a chosen one off the edge comes in sight
            .onAppear { strip.scrollTo(shown, anchor: .center) }
            .onChange(of: shown) { shown in strip.scrollTo(shown, anchor: .center) }
        }
    }

    private func chip(_ text: String, on: Bool, id: String, _ tap: @escaping () -> Void) -> some View {
        Button(action: tap) {
            Text(text).font(.subheadline).padding(.horizontal, 10).padding(.vertical, 6)
                .background(on ? Color.accentColor.opacity(0.2) : Color.secondary.opacity(0.1), in: Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier(id)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    // MARK: keys

    @ViewBuilder
    private func keyCard(_ t: SwipeTab) -> some View {
        Section {
            let ways = Self.ways()
            let named = ways.shown(sideways: t.form != "fn").map(\.name).joined(separator: "、")
            Text(t.form == "full" ? "点一个键，改它长按弹出的字符，和\(named)做什么。" :
                t.form == "fn" ? "点一个键，改它\(named)做什么。" : "点一个键，改它\(named)做什么，和长按弹出的字符。")
                .font(.footnote)
            if editor.listsNewer() { Text("长按字符是新版本的应用设置的：原样保留，这里不能改。").font(.footnote) }
            if editor.swipesNewer() {
                Text("上下左右滑是新版本的应用设置的：原样保留，这里不能改。").font(.footnote).accessibilityIdentifier("swipesNewer")
            }
            VStack(spacing: 6) {
                ForEach(Array(t.rows.enumerated()), id: \.offset) { _, row in
                    HStack(spacing: 4) {
                        ForEach(row, id: \.slotKey) { cap in keyButton(cap, function: t.form == "fn", ways: ways) }
                        if t.leftAligned { Spacer(minLength: 0) }
                    }
                }
            }
            .padding(.vertical, 4)
            ForEach(fateNotes(t), id: \.self) { Text($0).font(.caption).foregroundStyle(.secondary).accessibilityIdentifier("swipeFate") }
            Text("带框的键是改过的；变淡的键长按不弹出字符，滑向长按首选等于点这个键。").font(.caption).foregroundStyle(.secondary)
            ForEach(Array(Set(t.rows.flatMap { $0 }.filter(\.elsewhere).map(\.label))).sorted(), id: \.self) { l in
                Text("这一页的 \(l) 是功能键：长按照常可用，在功能键页改。").font(.caption).foregroundStyle(.secondary)
            }
        } header: { Text(Self.title(t)) }
    }

    /// A line for each way that is not drawn as set: 「j 下滑：画不下，键上显示为图标」.
    private func fateNotes(_ t: SwipeTab) -> [String] {
        guard let seen = fates.seen else { return [] }
        let set = editor.settings()
        return t.rows.flatMap { $0 }.filter { !$0.elsewhere }.flatMap { cap in
            [("上滑", true), ("下滑", false)].filter { SwipeFates.drawn(set, up: $0.1) && editor.isSet(slotKey: cap.slotKey, up: $0.1) }.compactMap { name, up in
                let label = t.form == "fn" ? Self.functionNames[cap.label] ?? cap.label : cap.label
                return seen.note(name: cap.slotKey, up: up).map { "\(label) \(name)：\(SwipeFates.said($0))" }
            }
        }
    }

    private static let functionNames = [
        "space": "空格", "backspace": "退格", "return": "回车", "shift": "大小写", "comma": "，键", "period": "。键",
        "symbols": "符", "numbers": "123", "lang": "切换输入法", "retype": "重输（九键）", "zero": "0（九键）",
        "separator": "分词（14/18/26 键）",
    ]

    private func keyButton(_ cap: SwipeCap, function: Bool, ways: Ways) -> some View {
        let label = function ? Self.functionNames[cap.label] ?? cap.label : cap.label
        let on = selected.contains(cap.slotKey)
        return Button {
            if cap.elsewhere { return }
            if selecting {
                if !selected.insert(cap.slotKey).inserted { selected.remove(cap.slotKey) }
            } else {
                editing = cap
            }
        } label: {
            VStack(spacing: 0) {
                Text(cap.hint).font(.system(size: 9)).foregroundStyle(.secondary).lineLimit(1)
                Text(label).font(function ? .caption : .body).lineLimit(1).minimumScaleFactor(0.5)
            }
            .frame(maxWidth: .infinity, minHeight: 40)
            .background(on ? Color.accentColor.opacity(0.3) : Color.secondary.opacity(0.12), in: RoundedRectangle(cornerRadius: 5))
            .overlay(RoundedRectangle(cornerRadius: 5).stroke(Color.accentColor, lineWidth: cap.marked ? 1.5 : 0))
            .opacity(cap.longOff || cap.elsewhere ? 0.45 : 1)
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("swipeKey-\(cap.slotKey)")
        .accessibilityLabel(label)
        .accessibilityValue([cap.marked ? "已编辑 \(label)" : nil, cap.longOff ? "长按这个键不弹出字符。" : nil,
                             Self.said(cap, ways), cap.elsewhere ? "在功能键页改 \(cap.label)" : nil].compactMap { $0 }.joined(separator: " "))
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// e.g. 上滑 长按首选，下滑 全选; a side 滑行输入 takes left unsaid, as the key draws no mark for it.
    static func said(_ cap: SwipeCap, _ on: Ways) -> String? {
        let slots = ["up": cap.up, "down": cap.down, "left": cap.left, "right": cap.right]
        let ways = on.shown(sideways: cap.sideways).filter { !(on.glide && ["left", "right"].contains($0.id)) }
            .compactMap { w in slots[w.id].flatMap(short).map { "\(w.name) \($0)" } }
        return ways.isEmpty ? nil : ways.joined(separator: "，")
    }

    static func short(_ w: SwipeWay) -> String? {
        switch w.kind {
        case "first": return "长按首选"
        case "text": return w.label ?? w.text
        case "press": return "按键 \(w.key)"
        case "command": return w.label ?? commandNames[w.command] ?? w.command
        default: return nil
        }
    }

    static let commandNames = CommandNames.all

    // MARK: bars

    private var actionBar: some View {
        HStack {
            Button("预设") { presets = true }.accessibilityIdentifier("swipePresets").searched("keys/presets", inList: false)
            Button("翻转上下滑") { act { editor.flipAll() } }.accessibilityIdentifier("swipeFlipAll")
                .searched("keys/flip", inList: false)
            Button("多选") { selecting = true }.accessibilityIdentifier("swipeMulti").disabled(tab >= tabs.count)
                .searched("keys/multi", inList: false)
        }
        .buttonStyle(.bordered)
    }

    private var selectionBar: some View {
        let keys = Array(selected)
        let any = !keys.isEmpty
        return VStack(alignment: .leading) {
            Text(any ? "已选 \(keys.count) 个" : "点键来选中。").font(.footnote).accessibilityIdentifier("swipeSelected")
            ScrollView(.horizontal, showsIndicators: false) {
                HStack {
                    Button("全选") { if tab < tabs.count { selected.formUnion(tabs[tab].keys) } }
                    Button("翻转") { act { editor.flip(slotKeys: keys) } }.disabled(!any)
                    Button("设为长按首选") { way = (false, { up in act { editor.setAll(slotKeys: keys, up: up, first: true) } }) }
                        .disabled(!any)
                    Button("设为空") { way = (true, { up in act { editor.setAll(slotKeys: keys, up: up, first: false) } }) }.disabled(!any)
                    Button("恢复默认") { act { editor.resetKeys(slotKeys: keys) } }.disabled(!any)
                    Button("完成") { selecting = false; selected = [] }.accessibilityIdentifier("swipeDone")
                }
                .buttonStyle(.bordered)
            }
        }
    }

    // MARK: scroll lists

    static let scrollNames = ["nine": "九键", "nine-english": "九键英文", "number": "数字键盘", "url": "网址", "email": "邮箱"]

    private var scrollCard: some View {
        Section {
            Text("九键和数字键盘左边那一列能滑的符号（自定义布局里放的滑动列也用这几类），按键盘和输入框分成几类，每类一行。点一行改它的内容。")
                .font(.footnote)
                .searched(Self.scrollRow)
            ForEach(scrolls, id: \.id) { r in
                Button { scrollEditing = r } label: {
                    SettingLabel(title: Self.scrollNames[r.id] ?? r.id,
                                 summary: editor.scrollNewer() ? "这是新版本的设置" : "共 \(r.count) 项" + (r.set ? " · 已修改" : ""))
                }
                .foregroundStyle(Color.primary)
                .disabled(editor.scrollNewer())
                .accessibilityIdentifier("scrollList-\(r.id)")
            }
        } header: { Text("滑动列") }
    }
}

/// The items of a long press or a scroll list, each tapped to select it, then moved, made first, marked or deleted.
private struct ItemsEditor: View {
    let editor: ListEditor
    /// A long press's key, over which its items pop up; nil for a scroll list.
    let slotKey: String?
    let asIs: Bool
    /// 按键 is offered on the key.
    var offersPress = false
    @Binding var version: Int
    /// Its key is on no board as it stands: the items in their own order then.
    @State private var drawn = true
    @State private var adding = ""
    /// 使用变量 for what is added: the whole text one item.
    @State private var variables = false
    /// What the last add left out, and why.
    @State private var left: String?
    @State private var refused = false
    @Environment(\.colorScheme) private var scheme
    @Environment(\.dynamicTypeSize) private var textSize

    private var long: Bool { slotKey != nil }

    // one read from elsewhere can still be taken off
    private var presses: Bool {
        offersPress || editor.items().contains { $0.mark == "k" }
    }

    private func can(_ toward: Way4) -> Bool { editor.selected().map { editor.canStep(item: $0, toward: toward) } ?? false }

    // any change after a refused drag ends its line
    private func act(_ run: () -> Void) {
        run()
        refused = false
        version += 1
    }

    private func step(_ toward: Way4) {
        guard let at = editor.selected() else { return }
        act { _ = editor.step(item: at, toward: toward) }
    }

    var body: some View {
        let _ = version
        let items = editor.items()
        let at = editor.selected()
        if let slotKey, drawn {
            MenuStage(editor: editor, slotKey: slotKey, dark: scheme == .dark, version: version) { act {} } refused: { refused = true } placed: { version += 1 }
                .listRowSeparator(.hidden)
                .onAppear { drawn = MenuStageView.drawn(slotKey, in: editor.layout(), dark: scheme == .dark) }
            if let at, items[Int(at)].mark == "v" { typedNow(items[Int(at)].text) }
            // the longest words hold its height, so nothing under it moves
            ZStack(alignment: .topLeading) {
                Text("选中了「国国国国国国…」。按住它拖到别的字上，两个字换位置").hidden().accessibilityHidden(true)
                // the one under the finger, selected as it opens: what it is says more than how it is dragged
                Text(MenuStage.line(empty: items.isEmpty, selected: at == editor.under() ? nil : at.map { items[Int($0)].text },
                                    opens: items.contains(where: \.first) ? nil : editor.under().map { items[Int($0)].text }, refused: refused)).accessibilityIdentifier("menuLine")
            }
            .font(.footnote).foregroundStyle(.secondary)
        } else {
            if let at, items[Int(at)].mark == "v" { typedNow(items[Int(at)].text) }
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: 6)], spacing: 6) {
            ForEach(Array(items.enumerated()), id: \.offset) { i, item in
                Button { act { editor.tap(index: UInt32(i)) } } label: {
                    Text(item.command.map { SwipeKeysView.commandNames[$0] ?? $0 } ?? item.text)
                        .lineLimit(1).minimumScaleFactor(0.5)
                        .frame(maxWidth: .infinity, minHeight: 36)
                        .background(at == UInt32(i) ? Color.accentColor.opacity(0.3) : Color.secondary.opacity(0.12),
                                    in: RoundedRectangle(cornerRadius: 5))
                        .overlay(RoundedRectangle(cornerRadius: 5).stroke(Color.primary, lineWidth: item.first ? 1.5 : 0))
                        .overlay(alignment: .topTrailing) {
                            if let m = item.mark { Text(["v": "变量", "k": "按键"][m] ?? "原样").font(.system(size: 8)).foregroundStyle(.secondary) }
                        }
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("item-\(i)")
                .accessibilityValue(item.first ? "首选" : "")
            }
            }
        }
        ScrollView(.horizontal, showsIndicators: false) {
            HStack {
                if long { Button("设为首选") { act { editor.makeFirst() } }.disabled(!editor.canMakeFirst()) }
                Button("左移") { step(.left) }.disabled(!can(.left))
                Button("右移") { step(.right) }.disabled(!can(.right))
                Button("删除") { act { editor.delete() } }.disabled(at == nil).accessibilityIdentifier("itemDelete")
                Toggle("使用变量", isOn: mark("v")).toggleStyle(.button).disabled(!editor.canMark(mark: "v"))
                    .accessibilityIdentifier("itemMarkVariables")
                if long, presses {
                    Toggle("按键", isOn: mark("k")).toggleStyle(.button).disabled(!editor.canMark(mark: "k"))
                        .accessibilityHint("等于点这个键，接着打字")
                }
                if asIs {
                    Toggle("不转中文标点", isOn: mark("r")).toggleStyle(.button).disabled(!editor.canMark(mark: "r"))
                }
            }
            .buttonStyle(.bordered)
        }
        HStack {
            // large text has no room for it all
            TextField(variables ? "整段算一项，比如 $month月$day日" : textSize > .xxLarge ? "添加字符" : "添加字符，空格分隔", text: $adding)
                .accessibilityIdentifier("itemAdd")
            Button("添加", action: add)
            .disabled(adding.trimmingCharacters(in: .whitespaces).isEmpty)
            .accessibilityIdentifier("itemAddButton")
        }
        if let left { Text(left).font(.footnote).accessibilityIdentifier("itemLeft") }
        Toggle("使用变量", isOn: $variables).accessibilityIdentifier("itemVariables")
        if variables { TextVariableHelp(text: $adding, item: true) }
    }

    private func typedNow(_ text: String) -> some View {
        TimelineView(VariableTurns(text: text)) { _ in
            Text(TextVariableHelp.now(textFilledIn(text: text, clock: clockNow(), item: true)))
                .font(.footnote).foregroundStyle(.secondary).accessibilityIdentifier("itemNow")
        }
    }

    private func add() {
        act {
            let added = editor.add(text: adding, mark: variables ? "v" : nil)
            left = Self.said(added, long: long)
            // what was refused stays, to be made shorter
            if added == .added || added == .full { adding = "" }
        }
    }

    private static func said(_ added: ListAdded, long: Bool) -> String? {
        switch added {
        case .added: return nil
        case .full: return long ? "一个键最多 16 个字符，多出的没有加上。" : "一列最多 24 项，多出的没有加上。"
        case .tooLong: return "每项最多 16 个字，没有加上；长的请用滑动的文字。"
        case .keyCode(let code): return "\(code) 是键盘内部用的按键码，不能设成按键字符。"
        }
    }

    private func mark(_ m: String) -> Binding<Bool> {
        Binding(get: {
            guard let at = editor.selected() else { return false }
            return editor.items()[Int(at)].mark == m
        }, set: { _ in act { editor.toggle(mark: m) } })
    }
}

/// A key's dialog: its two ways and its long press; 确定 saves them as one step.
private struct KeyDialog: View {
    let editor: SwipeEditor
    let cap: SwipeCap
    let ways: SwipeKeysView.Ways
    let done: (Bool) -> Void
    @State private var up: SwipeWay
    @State private var down: SwipeWay
    @State private var left: SwipeWay
    @State private var right: SwipeWay
    @State private var list: ListEditor?
    @State private var version = 0
    @State private var tooLong = false
    @StateObject private var fates = SwipeFates()
    @Environment(\.dismiss) private var dismiss
    @Environment(\.colorScheme) private var scheme

    private static func plainKeys() -> Bool {
        let s = Shared.settings
        return s?.string(forKey: "key_drawing") == "StrokeFilter" && s?.object(forKey: "stroke_plain_keys") as? Bool == true
    }

    init(editor: SwipeEditor, cap: SwipeCap, ways: SwipeKeysView.Ways, done: @escaping (Bool) -> Void) {
        (self.editor, self.cap, self.ways, self.done) = (editor, cap, ways, done)
        _up = State(initialValue: cap.up)
        _down = State(initialValue: cap.down)
        _left = State(initialValue: cap.left)
        _right = State(initialValue: cap.right)
        _list = State(initialValue: editor.keyEditor(slotKey: cap.slotKey))
    }

    var body: some View {
        Pages {
            Form {
                ForEach(ways.shown(sideways: cap.sideways), id: \.id) { w in
                    wayEditor(w.name, slot(w.id), on: w.on && !(ways.glide && ["left", "right"].contains(w.id)), id: w.id)
                }
                if let list {
                    Section {
                        if list.off() { Text("这个键的长按已关。添加字符就重新打开。").font(.footnote) }
                        ItemsEditor(editor: list, slotKey: cap.slotKey, asIs: true, offersPress: editor.presses(slotKey: cap.slotKey), version: $version)
                        Text("和键盘上弹出的一样排。手指下的那个是长按后直接松手得到的字符，也是滑动这个键输入的字符，也就是键上的小字。键自己的字母、数字也和别的字符一样能挪、删、设为首选。18 键 L 上的 : 只在微软双拼的 18 键上出现。点一个字符选中它，再用下面的按钮调整；也可以按住它拖到别的字上，两个字换位置。字母和数字在最下面一行，符号在上面。")
                            .font(.caption).foregroundStyle(.secondary)
                    } header: { Text("长按菜单") }
                } else if editor.listsNewer() {
                    Section("长按菜单") { Text("只读").foregroundStyle(.secondary) }
                }
                if editor.canResetKey(slotKey: cap.slotKey) {
                    Section {
                        Button("恢复此键默认", role: .destructive) {
                            let did = editor.resetKey(slotKey: cap.slotKey)
                            dismiss()
                            done(did)
                        }
                        .accessibilityIdentifier("resetKey")
                    }
                }
            }
            .onAppear { ask(after: 0) }
            // once typing stops
            .changed([up, down]) { _ in ask(after: 0.3) }
            .navigationTitle(cap.label)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss(); done(false) } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("确定") {
                        let shown = Set(ways.shown(sideways: cap.sideways).map(\.id))
                        let did = editor.saveKey(slotKey: cap.slotKey, up: up, down: down, left: shown.contains("left") ? left : nil,
                                                 right: shown.contains("right") ? right : nil, editor: list)
                        // the dialog stays open on what was typed
                        if editor.tooLong() {
                            tooLong = true
                            return
                        }
                        dismiss()
                        done(did)
                    }
                    .accessibilityIdentifier("keyOK")
                }
            }
            .alert("没有保存", isPresented: $tooLong) {
                Button("好", role: .cancel) {}
            } message: {
                Text(SwipeKeysView.tooLongSaid)
            }
        }
    }

    /// How the key would draw the way as it is set here, with 这个键以后不能起笔 where that holds too.
    private func fate(_ id: String) -> String? {
        let up = id == "up"
        guard ["up", "down"].contains(id), SwipeFates.drawn(editor.settings(), up: up),
              editor.wouldSet(slotKey: cap.slotKey, up: self.up, down: down)[up ? 0 : 1],
              let n = fates.seen?.note(name: cap.slotKey, up: up) else { return nil }
        let strokes = !up && ["text", "command", "press"].contains(down.kind) && Self.plainKeys()
        return SwipeFates.said(n) + (strokes ? "\n这个键以后不能起笔" : "")
    }

    private func ask(after: Double) {
        fates.ask(editor.settings(), swipes: editor.trying(slotKey: cap.slotKey, up: up, down: down), after: after, dark: scheme == .dark)
    }

    private func slot(_ id: String) -> Binding<SwipeWay> {
        switch id {
        case "down": return $down
        case "left": return $left
        case "right": return $right
        default: return $up
        }
    }

    // the command the way had as the dialog opened, one of another platform's too
    private func stored(_ id: String) -> String? {
        let way = ["down": cap.down, "left": cap.left, "right": cap.right][id] ?? cap.up
        return way.command.isEmpty ? nil : way.command
    }

    private func wayEditor(_ name: String, _ w: Binding<SwipeWay>, on: Bool, id: String) -> some View {
        Section {
            Picker("做什么", selection: w.kind) {
                Text("长按首选").tag("first")
                Text("文字").tag("text")
                Text("命令").tag("command")
                if w.wrappedValue.kind == "press" || editor.presses(slotKey: cap.slotKey) { Text("按键").tag("press") }
                Text("空").tag("empty")
            }
            .pickerStyle(.segmented)
            .accessibilityIdentifier("wayKind-\(id)")
            switch w.wrappedValue.kind {
            case "text":
                TextField("文字", text: w.text).accessibilityIdentifier("wayText-\(id)")
                Toggle("使用变量", isOn: w.variables).accessibilityIdentifier("wayVariables-\(id)")
                if w.wrappedValue.variables { TextVariableHelp(text: w.text, id: "-\(id)") }
                TextField("显示为", text: Binding(get: { w.wrappedValue.label ?? "" }, set: { w.wrappedValue.label = $0.isEmpty ? nil : $0 }))
            case "command":
                let now = w.wrappedValue.command
                CommandLink(title: "命令", value: SwipeKeysView.commandNames[now] ?? now) {
                    CommandPicker(title: "命令", groups: swipeCommandGroups(stored: stored(id)), chosen: now) { w.wrappedValue.command = $0 }
                }
                .accessibilityIdentifier("wayCommand-\(id)")
                Toggle("显示成文字", isOn: w.asText)
                TextField("显示为", text: Binding(get: { w.wrappedValue.label ?? "" }, set: { w.wrappedValue.label = $0.isEmpty ? nil : $0 }))
            case "press":
                Picker("哪个键", selection: w.key) {
                    ForEach(pressOffered(), id: \.self) { Text($0).tag($0) }
                }
                .accessibilityIdentifier("wayPress-\(id)")
            default: EmptyView()
            }
        } header: {
            Text(on ? name : "\(name)（已关闭）")
        } footer: {
            if !on {
                Text(ways.glide && ["left", "right"].contains(id) ? "在键上划选了滑行输入时不能左右滑" : "这个方向现在关着，先到 按键 → 滑动方向 里打开。")
            }
            else if let note = fate(id) {
                Text(note).accessibilityIdentifier("wayFate-\(id)")
            }
            // 只从没有下滑命令的键起笔: left and right count too, shown only while on
            else if id != "up", ["text", "command", "press"].contains(w.wrappedValue.kind), Self.plainKeys() {
                Text("这个键以后不能起笔")
            }
        }
        .changed(w.wrappedValue.kind) { kind in
            if kind == "command", w.wrappedValue.command.isEmpty { w.wrappedValue.command = swipeCommands(stored: nil).first ?? "" }
        }
    }
}

/// A scroll list's dialog: its items edited; 确定 keeps them (no 撤销), 恢复默认 puts the built-in ones back.
private struct ScrollDialog: View {
    let editor: SwipeEditor
    let row: ScrollRow
    let done: () -> Void
    @State private var list: ListEditor
    @State private var version = 0
    @Environment(\.dismiss) private var dismiss

    init(editor: SwipeEditor, row: ScrollRow, done: @escaping () -> Void) {
        (self.editor, self.row, self.done) = (editor, row, done)
        _list = State(initialValue: editor.scrollEditor(id: row.id))
    }

    var body: some View {
        Pages {
            Form {
                Section {
                    ItemsEditor(editor: list, slotKey: nil, asIs: row.keepsAsIs, version: $version)
                    NavigationLink("加命令…") {
                        CommandPicker(title: "加命令…", groups: scrollCommandGroups(), chosen: "") { _ = list.addCommand(key: $0); version += 1 }
                    }
                    .accessibilityIdentifier("scrollAddCommand")
                    Text("点一项选中，再用上面的按钮挪动、删除。").font(.caption).foregroundStyle(.secondary)
                    if list.items().isEmpty { Text("至少留一项").font(.footnote) }
                }
                Section {
                    Button("恢复默认", role: .destructive) {
                        if editor.resetScroll(id: row.id) { Self.write(editor.settings().scroll) }
                        dismiss()
                        done()
                    }
                }
            }
            .navigationTitle(SwipeKeysView.scrollNames[row.id] ?? row.id)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("确定") {
                        if editor.saveScroll(id: row.id, editor: list) {
                            Self.write(editor.settings().scroll)
                        }
                        dismiss()
                        done()
                    }
                    .disabled({ let _ = version; return list.items().isEmpty }())
                    .accessibilityIdentifier("scrollOK")
                }
            }
        }
    }

    static func write(_ scroll: String) {
        Shared.settings?.set(scroll, forKey: "scroll_lists")
    }
}
