import SwiftUI

/// The settings' home rows, in the order and words of Android's MainFragment; a page is there once the keyboard does
/// what it sets.
struct SettingsHome: View {
    var body: some View {
        Section("设置") {
            link("输入法", "添加、排序，每种输入法自己的选项", id: "inputMethods") { InputMethodsView() }
            link("通用输入", "各输入法共用：联想、表情、滑行、模糊音", id: "settings-shared") {
                SettingsPage(title: "通用输入", sections: SettingTexts.shared)
            }
            link("词库与短语", "你的词、导入的词库、自定义短语", id: "settings-words") { WordsHome() }
            link("外观", "主题、键盘大小、按键样式", id: "themes") { ThemesView() }
            link("布局", "导入自己的键盘布局，选用在哪里", id: "layouts") { LayoutsView() }
            link("按键", "长按、划动、空格键、键上的字符", id: "settings-keys") { SettingsPage(title: "按键", sections: SettingTexts.keys) }
            link("声音与振动", "按键音、振动", id: "settings-sound") {
                SettingsPage(title: "声音与振动", sections: SettingTexts.sound)
            }
            link("剪贴板与表情", "剪贴板历史、表情肤色", id: "settings-clipboard") {
                SettingsPage(title: "剪贴板与表情", sections: SettingTexts.clipboard)
            }
            link("备份与恢复", "设置、词、主题和剪贴板存成一个文件", id: "settings-backup") { BackupView() }
            link("关于", "版本、使用说明、隐私政策、许可、反馈", id: "about") { AboutView() }
        }
    }

    private func link<V: View>(_ title: String, _ summary: String, id: String, @ViewBuilder to: @escaping () -> V) -> some View {
        NavigationLink { to() } label: { SettingLabel(title: title, summary: summary) }
            .accessibilityIdentifier(id)
    }
}

struct SettingLabel: View {
    let title: String
    var summary = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(title)
            if !summary.isEmpty { Text(summary).font(.footnote).foregroundStyle(.secondary) }
        }
    }
}

/// A row of a settings page by its key in the shared table, which says what it holds; its words are Android's.
struct SettingItem: Identifiable {
    enum Look {
        /// As the table has it: a switch, a stepper, or the choices in [names]' order (those the keyboard can do).
        case plain(names: [(value: String, name: String)])
        /// A number set by its named levels.
        case levels([(number: Int64, name: String)])
        /// Switches under one row, opened to choose.
        case flags(none: String, [(key: String, name: String)])
        /// The same, each switch with a note under its name.
        case noted(none: String, [(key: String, name: String, note: String)])
        /// A row stored nowhere that writes several settings at once, its levels named in order (the door's).
        case level([String])
        /// A page of its own.
        case link(() -> AnyView)
        /// 键盘底部边距, with 自己调's sliders.
        case bottom
        /// 键盘样式 of the screen's way up stored under this key.
        case style(key: String)
    }

    let id: String
    let title: String
    var summary = ""
    var look = Look.plain(names: [])
    /// A [Look.flags]' switches greyed while setting [key] is [value], [note] said under them.
    var held: (flags: [String], key: String, value: String, note: String)?
    /// Settings search's name for the row, where it is not [id].
    var searchedAs: String?

    /// The choice shown for [stored]: itself, or the first for one this platform does not offer (it stays stored).
    static func offered(_ stored: String, _ names: [(value: String, name: String)]) -> String {
        names.contains { $0.value == stored } ? stored : names.first?.value ?? stored
    }
}

struct SettingSection: Identifiable {
    let title: String
    let items: [SettingItem]
    var footer = ""
    var id: String { title }
}

enum SettingTexts {
    // without 魔然, whose table is not in the iPhone's pack
    private static let auxCodes: [(value: String, name: String)] = [
        ("Off", "关"), ("Ziranma", "自然码"), ("Moqi", "墨奇码"), ("Hexing", "鹤形"), ("Huma", "虎码首末"),
        ("Wubi86", "五笔 86 前两码"), ("Wubi98", "五笔 98 前两码"), ("Imported", "导入的码表"),
    ]
    // each filter's own: strokes, tones, aux letters
    private static let filterWays: [(value: String, name: String)] = [("Head", "首字"), ("PerChar", "逐字"), ("Any", "任意字")]

    static var shared: [SettingSection] {
        let all = [
            SettingItem(id: "key_drawing", title: "在键上划", summary: "不适用：笔画。",
                        look: .plain(names: [("Glide", "滑行输入"), ("StrokeFilter", "笔画/声调筛选"), ("Off", "关")])),
            SettingItem(id: "stroke_lift", title: "筛选灵敏度",
                        summary: "手指划多远才算一笔（笔画或声调）、不算点按这个键，按按下的那个键的高度算。高：短的一笔也能认出；低：点按时手指滑一点也还是点按。滑行输入不用这一项。不适用：笔画。",
                        look: .plain(names: [("High", "高（0.32 个键高）"), ("Medium", "中（0.48 个键高）"), ("Low", "低（0.8 个键高）")])),
            SettingItem(id: "stroke_plain_keys", title: "只从没有下滑命令的键起笔",
                        summary: "开了以后，a、c、x、v、z、y 这类设了下滑、左滑或右滑命令的键上不画笔画、声调，只用它的命令；从其他键起笔。不适用：笔画。"),
            SettingItem(id: "StrokeSingles", title: "首页至少几个单字", summary: "画笔画、声调或打辅助码后，紧跟在第一个候选后面放几个单字",
                        look: .levels([(0, "关")] + (1...5).map { (Int64($0), "\($0)") })),
            SettingItem(id: "StrokeMode", title: "笔画筛选方式", summary: "画的笔画给哪个字。例：逐字画「丿丶」，第一个字丿起笔、第二个字丶起笔",
                        look: .plain(names: filterWays)),
            SettingItem(id: "ToneMode", title: "声调筛选方式", summary: "选的声调给哪个字。例：任意字选「ˊ」，有一个字是二声就留下",
                        look: .plain(names: filterWays)),
            SettingItem(id: "auto_pairs", title: "括号和引号成对输入，光标停在中间"),
            SettingItem(id: "addresses", title: "网址和邮箱", summary: "网址框、邮箱框里候选栏给的建议",
                        look: .link { AnyView(AddressesView()) }),
        ]
        var chinese = [
            SettingItem(id: "Prediction", title: "联想下一个词", summary: "打完一个词，接着给出可能要打的下一个词"),
            SettingItem(id: "SpacePicksPrediction", title: "空格上屏联想词",
                        summary: "联想词显示时，按空格上屏第一个联想词。码表自动上屏后紧接的空格、刚上屏后马上按的空格，仍是空格"),
            SettingItem(id: "double_space", title: "连按两下空格打出",
                        summary: "很快地连按两下空格，打出选的标点；第一下打出的空格换成它。英文一直是句号",
                        look: .plain(names: [("Off", "关"), ("FullStop", "。"), ("Comma", "，"), ("Pause", "、"),
                                             ("Exclamation", "！"), ("Question", "？")])),
            SettingItem(id: "Symbols", title: "符号候选", summary: "打出符号的名称时，一并给出这个符号：加号 +、摄氏度 ℃、平方 ²、约等于 ≈"),
            SettingItem(id: "BuiltInPhrases", title: "自带的日期时间",
                        summary: "日期、时间、星期这几个词后面给出今天的日期、现在的时间、星期几；全拼里打 rq、sj、xq 也行"),
            SettingItem(id: Shared.modelLevelKey, title: "性能档位", summary: "档位越高越准，也越费电", look: .plain(names: [
                ("Auto", "自动（本机：高档）"), ("Low", "低档：只按词频和搭配，最省电"), ("Medium", "中档：每次按键按整句通顺程度重排"),
                ("High", "高档：拿不准时用大模型复核，最准"),
            ])),
            SettingItem(id: "CandidateReading", title: "候选词注音", summary: "在候选词的每个字上标出读音和声调；候选栏会变高、候选词变宽",
                        look: .plain(names: [("Off", "关闭"), ("Pinyin", "拼音"), ("Zhuyin", "注音符号")])),
            SettingItem(id: "PageSize", title: "每页候选数", summary: "长按候选的「往后排」把词排到第一页后面，这里定第一页算几个；候选栏左右滑，不分页"),
        ]
        // their data is in the keyboard only when the build put it there
        if EngineFiles.has("emoji") {
            chinese.insert(SettingItem(id: "Emoji", title: "表情候选", summary: "打的词有对应的表情时，一并给出：哈哈 😄、点赞 👍"), at: 2)
        }
        var pinyin = [
            SettingItem(id: "Corrections", title: "纠错", look: .noted(none: "未开启", [
                ("Fuzzy/NG_GN", "错拼和按偏的键", "按在键的边上、靠着旁边哪个键，也按那个键读；全拼还认 gn 当成 ng 这类错拼"),
                ("Fuzzy/KEY_TWICE", "连按了两下的键", "多出来的一下当没按：nnihao → 你好"),
                ("Fuzzy/KEY_MISSED", "漏按的键", "少按了一个键也猜得出：zhogguo → 中国"),
                ("Fuzzy/KEYS_SWAPPED", "按反的键", "挨着的两个键按反了也读得出：zhidoa → 知道"),
            ])),
            SettingItem(id: "LatinWords", title: "中英混输", summary: "全拼和双拼里直接打英文单词，比如 iphone 出 iPhone；九键、14 键、18 键上也能打"),
            SettingItem(id: "Abbreviations", title: "简拼",
                        summary: "只打声母出词：zg 中国、wsm 为什么。关掉后只按完整拼音和最后没打完的拼音出词，双拼、九键、注音也一样"),
            SettingItem(id: "AuxCode", title: "辅助码",
                        summary: "打完拼音点候选栏的「形」再打一两个字母，只留辅助码对得上的候选。全拼、双拼的 26 键、14 键、18 键、九键，和乱序17（照候选上方写的键按）。虎码首末和五笔在乱序17 上用不了",
                        look: .plain(names: auxCodes)),
            SettingItem(id: "AuxCodeButton", title: "候选栏显示「形」", summary: "所有能用辅助码的键盘都管"),
            SettingItem(id: "AuxCodeMode", title: "辅助码方式", summary: "打的字母给哪个字。例：逐字打「jb」，j 给第一个字、b 给第二个字，留下「镇定」",
                        look: .plain(names: filterWays)),
            SettingItem(id: "AuxCodeDirect", title: "辅助码直接接着打",
                        summary: "打完拼音，接着打一两个字母，就是最后一个字的辅助码，不用点「形」。全拼、双拼的 26 键、18 键、14 键、九键和乱序17 都能用；「辅助码方式」只管「形」"),
            SettingItem(id: "aux_code_import", title: "导入辅助码码表", summary: "选一个文本文件，每行一个字和它的码（「字=码」，或用制表符、空格隔开）",
                        look: .link { AnyView(AuxCodeView()) }),
            SettingItem(id: "Fuzzy", title: "模糊音", look: .flags(none: "未开启", [
                ("Fuzzy/V_U", "u ↔ v"), ("Fuzzy/AN_ANG", "an ↔ ang"), ("Fuzzy/EN_ENG", "en ↔ eng"),
                ("Fuzzy/IAN_IANG", "ian ↔ iang"), ("Fuzzy/IN_ING", "in ↔ ing"), ("Fuzzy/U_OU", "u ↔ ou"),
                ("Fuzzy/UAN_UANG", "uan ↔ uang"), ("Fuzzy/C_CH", "c ↔ ch"), ("Fuzzy/F_H", "f ↔ h"), ("Fuzzy/L_N", "l ↔ n"),
                ("Fuzzy/L_R", "l ↔ r"), ("Fuzzy/S_SH", "s ↔ sh"), ("Fuzzy/Z_ZH", "z ↔ zh"),
            ])),
            SettingItem(id: "FuzzyEven", title: "模糊音和精确的一起排", summary: "模糊读出的字词不再排在后面"),
        ]
        if EngineFiles.has("chaizi") {
            pinyin.insert(SettingItem(id: "Chaizi", title: "拆字",
                                      summary: "不会读的字按它的几个部分打：长按带 U 的键选 U（全键盘全拼直接打 u，双拼按 ⇧U），再打各部分的拼音：U niu niu niu 犇。关掉后双拼 U 后的笔画查字也关"), at: 2)
        }
        return [SettingSection(title: "所有输入法", items: all), SettingSection(title: "中文输入法", items: chinese),
                SettingSection(title: "拼音（全拼、双拼、九键）", items: pinyin)]
    }
}

/// The engine's files in the keyboard's bundle rather than the text pack (build.sh's ENGINE_FILES).
enum EngineFiles {
    static let directory = Bundle.main.builtInPlugInsURL?.appendingPathComponent("YoumoKeyboard.appex/engine", isDirectory: true)

    static func has(_ name: String) -> Bool {
        directory.map { FileManager.default.fileExists(atPath: $0.appendingPathComponent("\(name).data").path) } ?? false
    }
}

/// A page of [sections], each row drawn by what the shared table says of its setting now; the keyboard reads them at
/// its next showing.
struct SettingsPage: View {
    let title: String
    let sections: [SettingSection]
    /// The keyboard drawn over the page as its settings leave it.
    var preview = false
    @Environment(\.colorScheme) private var scheme
    @Environment(\.verticalSizeClass) private var room
    @State private var source: ThemeSource?
    // 自己调's sliders while they are dragged
    @State private var tried: [LevelWrite]?
    @State private var rows = SettingsPage.read([])
    @State private var picks = 0
    // 辅助码's schemes the text pack has no table for: shown, not taken
    @State private var auxLacking: [String] = []
    @State private var needsPack = false

    private static func read(_ sections: [SettingSection]) -> [String: SettingRow] {
        // the user's layouts are read for it: only where a row goes by it
        let split = sections.contains { $0.items.contains { $0.id == SizeStyle.dockKey } }
        return settingRows(stored: SettingValues.stored(), facts: split ? KeyboardStyleRow.facts : [])
    }

    private var sizeStyle: SizeStyle { SizeStyle(Shared.settings) }

    private var theme: SceneTheme? { source.map(SizePreview.theme) }

    private func readSource() {
        if preview { source = ThemeSource.shown(systemDark: scheme == .dark, packs: ThemeDrawing.packs) }
    }

    var body: some View {
        // turned, over the rows it would leave them no room; the form the one view either way, its place in it kept
        VStack(spacing: 0) {
            if preview, room != .compact { look.frame(maxWidth: .infinity).background(Color(.systemGroupedBackground)) }
            HStack(spacing: 0) {
                if preview, room == .compact {
                    look.padding(.horizontal, 12).frame(maxHeight: .infinity, alignment: .top).background(Color(.systemGroupedBackground))
                }
                form
            }
        }
        .onAppear(perform: readSource)
        .changed(scheme) { _ in readSource() }
    }

    private var look: some View {
        let _ = picks
        return SizePreview(source: source, style: sizeStyle.trying(tried)).padding(.vertical, 8)
    }

    private var form: some View {
        Form {
            ForEach(sections) { s in
                Section {
                    ForEach(s.items) { item in
                        if (rows[item.id]?.shown ?? true) && appShows(item) {
                            row(item).disabled(rows[item.id]?.enabled == false).searched(item.searchedAs ?? item.id)
                        }
                    }
                } header: {
                    if !s.title.isEmpty { Text(s.title) }
                } footer: {
                    if !s.footer.isEmpty { Text(s.footer) }
                }
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .onAppear {
            rows = Self.read(sections)
            if rows["AuxCode"] != nil { auxLacking = packAuxCodesLacking(path: Shared.pack?.path ?? "") }
        }
        .alert("这份码表需要文字包 v5", isPresented: $needsPack) { Button("好", role: .cancel) {} }
    }

    private func lacks(_ item: SettingItem, _ value: String) -> Bool { item.id == "AuxCode" && auxLacking.contains(value) }

    // the import row is the app's, not the schema's: shown while the imported table is the one used, as on Android
    private func appShows(_ item: SettingItem) -> Bool {
        item.id != "aux_code_import" || rows["AuxCode"]?.value == .text(text: "Imported")
    }

    private func pick(_ row: String, _ index: Int) { put(levelPicked(row: row, index: UInt32(index))) }

    private func put(_ writes: [LevelWrite]) {
        for w in writes {
            if let v = w.value { SettingValues.put(w.key, v) } else { Shared.settings?.removeObject(forKey: w.key) }
        }
        rows = Self.read(sections)
        picks += 1
    }

    private func put(_ key: String, _ value: SettingValue) {
        SettingValues.put(key, value)
        rows = Self.read(sections)
        picks += 1
    }

    private func flag(_ key: String) -> Binding<Bool> {
        Binding(get: { rows[key]?.value == .bool(on: true) }, set: { put(key, .bool(on: $0)) })
    }

    private func text(_ key: String) -> String {
        if case .text(let t)? = rows[key]?.value { return t }
        return ""
    }

    private func number(_ key: String) -> Int64 {
        if case .int(let n)? = rows[key]?.value { return n }
        return 0
    }

    @ViewBuilder
    private func row(_ item: SettingItem) -> some View {
        if case .flags(let none, let flags) = item.look {
            flagRows(item, none, flags.map { ($0.key, $0.name, "") })
        } else if case .noted(let none, let flags) = item.look {
            flagRows(item, none, flags)
        } else if case .bottom = item.look {
            // its sliders have ids of their own
            valueRow(item)
        } else {
            // a row's id would be each flag's too
            valueRow(item).accessibilityIdentifier("setting-\(item.id)")
        }
    }

    private func flagRows(_ item: SettingItem, _ none: String, _ flags: [(key: String, name: String, note: String)]) -> some View {
        let on = flags.filter { rows[$0.key]?.value == .bool(on: true) }.map(\.name)
        let held = item.held.flatMap { h in text(h.key) == h.value ? h : nil }
        return DisclosureGroup {
            ForEach(flags, id: \.key) { f in
                Toggle(isOn: flag(f.key)) { SettingLabel(title: f.name, summary: f.note) }
                    .accessibilityIdentifier("setting-\(f.key)")
                    .disabled(held?.flags.contains(f.key) == true)
            }
            if let held { Text(held.note).font(.footnote).foregroundStyle(.secondary) }
        } label: {
            SettingLabel(title: item.title, summary: on.isEmpty ? none : on.joined(separator: "，"))
                .accessibilityElement(children: .combine)
                .accessibilityIdentifier("setting-\(item.id)")
        }
    }

    @ViewBuilder
    private func valueRow(_ item: SettingItem) -> some View {
        let label = SettingLabel(title: item.title, summary: item.summary)
        switch item.look {
        case .flags, .noted: EmptyView()
        case .link(let page):
            NavigationLink { page() } label: { label }
        case .bottom:
            let _ = picks
            BottomPaddingRows(title: item.title, theme: theme, style: sizeStyle, put: put) { tried = $0 }
        case .style(let key):
            let _ = picks
            KeyboardStyleRow(title: item.title, key: key, put: put)
        case .level(let names):
            // shown as the level nearest what is stored, which stays till one is picked; read anew at each pick
            let _ = picks
            if let now = levelShown(row: item.id, stored: SettingValues.stored()), now.shown {
                Picker(selection: Binding(get: { Int(now.index) }, set: { pick(item.id, $0) })) {
                    ForEach(names.indices, id: \.self) { Text(names[$0]).tag($0) }
                } label: { label }
                .pickedOnItsPage()
                .disabled(!now.enabled)
            }
        case .levels(let levels):
            // a number between two levels (a backup's) is none of them, and stays till one is picked
            Picker(selection: Binding(get: { number(item.id) }, set: { put(item.id, .int(number: $0)) })) {
                ForEach(levels, id: \.number) { Text($0.name).tag($0.number) }
                if !levels.contains(where: { $0.number == number(item.id) }) {
                    Text("\(number(item.id))").tag(number(item.id))
                }
            } label: { label }
            .pickedOnItsPage()
        case .plain(let names):
            switch rows[item.id]?.kind {
            case .switch: Toggle(isOn: flag(item.id)) { label }
            case .number(let min, let max, let step):
                Stepper(value: Binding(get: { number(item.id) }, set: { put(item.id, .int(number: $0)) }),
                        in: min...max, step: Int64.Stride(step)) {
                    if #available(iOS 16, *) {
                        LabeledContent { Text("\(number(item.id))") } label: { label }
                    } else {
                        HStack { label; Spacer(); Text("\(number(item.id))").foregroundStyle(.secondary) }
                    }
                }
            case .choice:
                // a choice this keyboard does not have yet (a backup's) shows as the first, which it types as
                let now = text(item.id)
                Picker(selection: Binding(get: { SettingItem.offered(now, names) },
                                          set: { if lacks(item, $0) { needsPack = true } else { put(item.id, .text(text: $0)) } })) {
                    ForEach(names, id: \.value) { Text(lacks(item, $0.value) ? "\($0.name)（需要文字包 v5）" : $0.name).tag($0.value) }
                } label: { label }
                .pickedOnItsPage()
            case .other, nil: EmptyView()
            }
        }
    }
}
