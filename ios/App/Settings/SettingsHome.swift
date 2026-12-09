import SwiftUI

/// The settings' home rows, in the order and words of Android's MainFragment; a page is there once the keyboard does
/// what it sets.
struct SettingsHome: View {
    var body: some View {
        Section("设置") {
            link("输入法", "添加、排序，每种输入法自己的选项", id: "inputMethods") { InputMethodsView() }
            link("通用输入", "联想、模糊音、性能档位", id: "settings-shared") {
                SettingsPage(title: "通用输入", sections: SettingTexts.shared)
            }
            link("词库与短语", "你的词、导入的词库、自定义短语", id: "settings-words") { WordsHome() }
            link("外观", "主题", id: "themes") { ThemesView() }
            link("布局", "导入自己的键盘布局，选用在哪里", id: "layouts") { LayoutsView() }
            link("按键", "长按、按键时弹出的字符", id: "settings-keys") { SettingsPage(title: "按键", sections: SettingTexts.keys) }
            // 剪贴板与表情
            link("备份与恢复", "设置、词和主题存成一个文件", id: "settings-backup") { BackupView() }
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
    }

    let id: String
    let title: String
    var summary = ""
    var look = Look.plain(names: [])
}

struct SettingSection: Identifiable {
    let title: String
    let items: [SettingItem]
    var id: String { title }
}

enum SettingTexts {
    static var shared: [SettingSection] {
        var chinese = [
            SettingItem(id: "Prediction", title: "联想下一个词", summary: "打完一个词，接着给出可能要打的下一个词"),
            SettingItem(id: "SpacePicksPrediction", title: "空格上屏联想词",
                        summary: "联想词显示时，按空格上屏第一个联想词。刚上屏后马上按的空格，仍是空格"),
            SettingItem(id: "BuiltInPhrases", title: "自带的日期时间",
                        summary: "日期、时间、星期这几个词后面给出今天的日期、现在的时间、星期几；全拼里打 rq、sj、xq 也行"),
            SettingItem(id: Shared.modelLevelKey, title: "性能档位", summary: "档位越高越准，也越费电", look: .plain(names: [
                ("Auto", "自动（本机：高档）"), ("Low", "低档：只按词频和搭配，最省电"), ("Medium", "中档：每次按键按整句通顺程度重排"),
                ("High", "高档：拿不准时用大模型复核，最准"),
            ])),
        ]
        // their data is in the keyboard only when the build put it there
        if EngineFiles.has("emoji") {
            chinese.insert(SettingItem(id: "Emoji", title: "表情候选", summary: "打的词有对应的表情时，一并给出：哈哈 😄、点赞 👍"), at: 2)
        }
        var pinyin = [
            SettingItem(id: "Fuzzy/NG_GN", title: "纠正错拼和按偏的键",
                        summary: "按在键的边上、靠着旁边哪个键，也按那个键读（点在键中间不改）；全拼还认 gn 当成 ng 这类错拼，双拼全键盘还认 j、q、x、y 后的 u 按成了 ü 的键"),
            SettingItem(id: "LatinWords", title: "中英混输", summary: "全拼里直接打英文单词，比如 iphone 出 iPhone；九键上也能打"),
            SettingItem(id: "Abbreviations", title: "简拼",
                        summary: "只打声母出词：zg 中国、wsm 为什么。关掉后只按完整拼音和最后没打完的拼音出词，九键也一样"),
            SettingItem(id: "Fuzzy", title: "模糊音", look: .flags(none: "未开启", [
                ("Fuzzy/V_U", "u ↔ v"), ("Fuzzy/AN_ANG", "an ↔ ang"), ("Fuzzy/EN_ENG", "en ↔ eng"),
                ("Fuzzy/IAN_IANG", "ian ↔ iang"), ("Fuzzy/IN_ING", "in ↔ ing"), ("Fuzzy/U_OU", "u ↔ ou"),
                ("Fuzzy/UAN_UANG", "uan ↔ uang"), ("Fuzzy/C_CH", "c ↔ ch"), ("Fuzzy/F_H", "f ↔ h"), ("Fuzzy/L_N", "l ↔ n"),
                ("Fuzzy/L_R", "l ↔ r"), ("Fuzzy/S_SH", "s ↔ sh"), ("Fuzzy/Z_ZH", "z ↔ zh"),
            ])),
        ]
        if EngineFiles.has("chaizi") {
            pinyin.insert(SettingItem(id: "Chaizi", title: "拆字",
                                      summary: "不会读的字按它的几个部分打：先打 u，再打各部分的拼音：u niu niu niu 犇"), at: 2)
        }
        return [SettingSection(title: "中文输入法", items: chinese), SettingSection(title: "拼音（全拼、九键）", items: pinyin)]
    }

    static let keys = [SettingSection(title: "", items: [
        SettingItem(id: "popup_on_key_press", title: "按键时弹出显示字符"),
        SettingItem(id: "letter_case", title: "中文键盘字母大小写",
                    look: .plain(names: [("Shift", "跟随 Shift"), ("Lower", "总是小写"), ("Upper", "总是大写")])),
        SettingItem(id: "keyboard_long_press_delay", title: "长按延迟", look: .levels([(200, "短"), (300, "中"), (450, "长")])),
    ])]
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
    @State private var rows = SettingsPage.read()

    private static func read() -> [String: SettingRow] {
        settingRows(stored: SettingValues.stored(), facts: [])
    }

    var body: some View {
        Form {
            ForEach(sections) { s in
                Section(s.title) {
                    ForEach(s.items) { item in
                        if rows[item.id]?.shown ?? true { row(item).disabled(rows[item.id]?.enabled == false) }
                    }
                }
            }
        }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .onAppear { rows = Self.read() }
    }

    private func put(_ key: String, _ value: SettingValue) {
        SettingValues.put(key, value)
        rows = Self.read()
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
            flagRows(item, none, flags)
        } else {
            // a row's id would be each flag's too
            valueRow(item).accessibilityIdentifier("setting-\(item.id)")
        }
    }

    private func flagRows(_ item: SettingItem, _ none: String, _ flags: [(key: String, name: String)]) -> some View {
        let on = flags.filter { rows[$0.key]?.value == .bool(on: true) }.map(\.name)
        return DisclosureGroup {
            ForEach(flags, id: \.key) { f in
                Toggle(f.name, isOn: flag(f.key)).accessibilityIdentifier("setting-\(f.key)")
            }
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
        case .flags: EmptyView()
        case .levels(let levels):
            // a number between two levels (a backup's) is none of them, and stays till one is picked
            Picker(selection: Binding(get: { number(item.id) }, set: { put(item.id, .int(number: $0)) })) {
                ForEach(levels, id: \.number) { Text($0.name).tag($0.number) }
                if !levels.contains(where: { $0.number == number(item.id) }) {
                    Text("\(number(item.id)) ms").tag(number(item.id))
                }
            } label: { label }
        case .plain(let names):
            switch rows[item.id]?.kind {
            case .switch: Toggle(isOn: flag(item.id)) { label }
            case .number(let min, let max, let step):
                Stepper(value: Binding(get: { number(item.id) }, set: { put(item.id, .int(number: $0)) }),
                        in: min...max, step: Int64.Stride(step)) {
                    LabeledContent { Text("\(number(item.id))") } label: { label }
                }
            case .choice:
                // a choice this keyboard does not have yet (a backup's) shows as the first, which it types as
                let now = text(item.id)
                Picker(selection: Binding(get: { names.contains { $0.value == now } ? now : names.first?.value ?? now },
                                          set: { put(item.id, .text(text: $0)) })) {
                    ForEach(names, id: \.value) { Text($0.name).tag($0.value) }
                } label: { label }
                .pickerStyle(.navigationLink)
            case .other, nil: EmptyView()
            }
        }
    }
}
