import SwiftUI

/// 输入法: the input methods the keyboard's switch key goes round, in order, and each one's settings.
struct InputMethodsView: View {
    @State private var list = InputMethod.list(Shared.settings?.string(forKey: InputMethod.listKey))
    @State private var keyboards: [String: String] = [:]
    @State private var quick = Shared.settings?.object(forKey: InputMethod.quickSwitchKey) as? Bool ?? true

    var body: some View {
        List {
            Section {
                Toggle("在常用的两个之间切换", isOn: $quick)
                    .accessibilityIdentifier(InputMethod.quickSwitchKey)
                    .changed(quick) { Shared.settings?.set($0, forKey: InputMethod.quickSwitchKey) }
                    .searched(InputMethod.quickSwitchKey)
            } footer: {
                Text("隔一会儿再按切换键，回到上一个用的输入法（像电脑的 Alt+Tab）；连着按照旧按列表顺序往下换。")
            }
            Section {
                ForEach(list, id: \.self) { im in
                    NavigationLink {
                        InputMethodSettings(im: im)
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(InputMethod.name(im))
                            if let keyboard = keyboards[im] {
                                Text(keyboard).font(.footnote).foregroundStyle(.secondary)
                            }
                        }
                    }
                        .accessibilityIdentifier("method-\(im)")
                        .deleteDisabled(list.count == 1)
                }
                .onMove { from, to in save { $0.move(fromOffsets: from, toOffset: to) } }
                .onDelete { at in save { $0.remove(atOffsets: at) } }
            } footer: {
                Text("键盘上的切换键按这里的顺序切换，长按它可以直接选。")
            }
            if !InputMethod.addable(list).isEmpty {
                Section("添加") {
                    ForEach(InputMethod.addable(list), id: \.self) { im in
                        Button { save { $0.append(im) } } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(InputMethod.name(im))
                                if let about = InputMethod.about(im) {
                                    Text(about).font(.footnote).foregroundStyle(.secondary)
                                }
                            }
                        }
                            .accessibilityIdentifier("method-add-\(im)")
                    }
                }
            }
        }
        .navigationTitle("输入法")
        .toolbar { EditButton() }
        // again on the way back from a page that chose another
        .onAppear { list.forEach(readKeyboard) }
        .changed(list) { $0.forEach(readKeyboard) }
    }

    private func readKeyboard(_ im: String) {
        LayoutModel.shared.keyboards(im) { r in
            keyboards[im] = (try? r.get()).flatMap { InputMethod.keyboardLine($0.choices.map { ($0.value, $0.name) }, now: $0.now) }
        }
    }

    private func save(_ change: (inout [String]) -> Void) {
        var next = list
        change(&next)
        let kept = InputMethod.unknown(Shared.settings?.string(forKey: InputMethod.listKey))
        guard !next.isEmpty, let json = InputMethod.json(next + kept) else { return }
        list = next
        Shared.settings?.set(json, forKey: InputMethod.listKey)
        BaseShelf.updateOwed()
    }
}

/// One input method's settings, Android's wording and defaults.
struct InputMethodSettings: View {
    let im: String
    // looked up once shown: it opens the pack
    @State private var has98 = true
    @State private var keyboards = KeyboardChoice.Choices.nothing
    @State private var schemes: [SchemeRow] = []
    // 整句连打 as switched on this page: the rows it turns off go grey at once
    @State private var sentence: Bool?

    private struct Table {
        let group: String
        let labels: [(String, String)]
    }

    private static let slips = "ShuangpinUnpairedSlips"
    private static let wubiLabels = [("None", "字母"), ("Names", "键名（王土大木工…）"), ("Roots", "全部字根（键盘高度紧凑时显示键名）")]
    private static let tables = [
        InputMethod.wubi: Table(group: "Wubi", labels: wubiLabels),
        InputMethod.wubiPinyin: Table(group: "WubiPinyin", labels: wubiLabels),
        "engine-cangjie": Table(group: "Cangjie", labels: [("Names", "字根"), ("None", "字母")]),
        "engine-ziranma": Table(group: "Ziranma", labels: []),
        "engine-erbi": Table(group: "Erbi", labels: []),
    ]

    var body: some View {
        Form {
            KeyboardChoice.Row(im: im, state: $keyboards)
            if case .these(let all) = keyboards, all.nine { nineKeys }
            switch im {
            case InputMethod.shuangpin:
                if !schemes.isEmpty {
                    // made anew with what 我的双拼方案 changed
                    Choice(title: "双拼方案", key: EngineOptions.scheme, values: schemes.map { ($0.stored, $0.name) },
                           fallback: schemes.first { $0.inUse }?.stored ?? Schemes.xiaohe)
                        .id(schemes.map { "\($0.stored) \($0.name) \($0.inUse)" }.joined(separator: "\n"))
                }
                Section {
                    NavigationLink { SchemesView() } label: {
                        SettingLabel(title: "我的双拼方案", summary: "导入、修改、分享方案，看每个方案的键位")
                    }
                    .accessibilityIdentifier("schemes")
                    .searched("shuangpin_schemes")
                }
                Switch(title: "编码行显示双拼按键", note: "编码行显示按下的双拼字母（小鹤 ni hc），不显示完整拼音（ni hao）；18 键、14 键、九键显示每个键读出的那个字母",
                       key: "ShuangpinKeysShown")
                let slips = settingRows(stored: SettingValues.stored(), facts: [])[Self.slips]?.enabled != false
                Switch(title: "按偏到键中间也纠",
                       note: slips ? "两个键按原样拼不成音节时，点在旁边那个键的正中也按旁边的键读（小鹤 xoxp → 谢谢）。通用输入 → 纠错 里的「错拼和按偏的键」开着时才起作用"
                           : "先在 通用输入 → 拼音 里关掉简拼才能开：开着简拼时，这样的两个键按两个声母读",
                       key: Self.slips)
                    .disabled(!slips)
            case InputMethod.stroke:
                // none of its own
                EmptyView()
            case InputMethod.english:
                Switch(title: "单词提示", note: "显示以已打字母开头的单词，以及拼错时的改正；关闭后按键直接上屏",
                       key: "EnglishSuggest")
                Switch(title: "自动加空格", note: "从候选栏选词、打完词接标点时，自动在后面加一个空格；关掉后不加，空格自己按",
                       key: "EnglishAutoSpace")
                Switch(title: "句首自动大写", note: "在句子开头自动打开 Shift（密码、网址、邮箱框除外）",
                       key: Shared.englishAutoCapsKey)
                Section("词库") {
                    NavigationLink { WordListView(source: .english) } label: {
                        SettingLabel(title: WordSource.english.title, summary: "打过或添加的英文词，打的时候会给出；添加的词和改回过一次的词不再自动改，点一个能恢复自动改")
                    }
                    .accessibilityIdentifier("englishWords")
                    .searched("english_words")
                }
            default:
                if let t = Self.tables[im] { table(t) }
            }
            Section {
                NavigationLink { SettingsPage(title: "通用输入", sections: SettingTexts.shared) } label: {
                    SettingLabel(title: "通用输入设置", summary: "各输入法共用的设置")
                }
                .accessibilityIdentifier("method-shared")
            }
        }
        .modifier(KeyboardChoice(im: im, state: $keyboards))
        .navigationTitle(InputMethod.name(im))
        .onAppear {
            has98 = Shared.pack.map { packHasWubi98(path: $0.path) } ?? false
            if im == InputMethod.shuangpin { schemes = schemeRows(userDir: Schemes.dir, stored: Schemes.stored).filter(\.reads) }
        }
    }

    /// 九键's, while this input method's keyboard is the nine keys, a layout of the user's too.
    @ViewBuilder
    private var nineKeys: some View {
        if im == InputMethod.english {
            Choice(title: "九键英文打法",
                   note: "预测：每个键可以是它的任一个字母，由输入法猜出整个词（4663 是 good、home、gone）；连按：快速再按同一个键是它的下一个字母。网址、邮箱框里总是连按",
                   key: "t9_english_typing", values: [("Predictive", "预测"), ("MultiTap", "连按")])
        }
        // a key of a table's code pressed again is its next one
        if Self.tables[im] == nil {
            Choice(title: "连按选字母",
                   note: "快速连按同一个键就是它的第几个字母（按两下是第二个），只有这一种读法；按一下仍由输入法判断；关着时每按一次都是一个键",
                   key: "t9_multi_tap", values: [("Off", "关"), ("Fast", "快（0.4 秒）"), ("Medium", "中（0.6 秒）"), ("Slow", "慢（0.9 秒）")])
        }
        Section {
            NavigationLink { NineKeyLettersView() } label: {
                SettingLabel(title: "按键字母", summary: "自定义每个数字键打出哪些字母，每键最多五个，可以重复")
            }
            .accessibilityIdentifier("t9_letters")
            .searched("t9_letters")
        }
    }

    @ViewBuilder
    private func table(_ t: Table) -> some View {
        if [InputMethod.wubi, InputMethod.wubiPinyin].contains(im) {
            Choice(title: "版本", note: "五笔和五笔拼音共用。两个版本学到的顺序和按码屏蔽各记各的，换回来还在；你的词两个版本都能打",
                   key: "WubiVersion", values: [("86", "86 版")] + (has98 ? [("98", "98 版")] : []))
            if !has98 { Text("98 版需要文字包 v2").font(.footnote).foregroundStyle(.secondary) }
        }
        if !t.labels.isEmpty {
            Choice(title: "按键显示", note: t.labels.count > 2 ? "显示所选版本的键名或每个键的全部字根；显示全部字根时，长按键看大图" : nil,
                   key: "\(t.group)/KeyLabels", values: t.labels)
        }
        // 顶字 never set follows AutoSelect, which once held both; set as shown before AutoSelect changes
        let top = "\(t.group)/TopOnNext", auto = "\(t.group)/AutoSelect"
        let set = EngineOptions.set([top, auto], in: Shared.settings)
        let topShown = (set[top] ?? set[auto] ?? "True") != "False"
        let live = Self.commitsItself(t.group, sentence: sentence)
        Switch(title: "打满码只有一个字时直接上屏", note: live ? "关掉后不自动上屏，等打下一码时再上屏" : Self.inSentences, key: auto) { _ in
            // read now: a restore may have changed AutoSelect since this body was made
            let now = EngineOptions.set([top, auto], in: Shared.settings)
            if now[top] == nil { Shared.settings?.set((now[auto] ?? "True") != "False", forKey: top) }
        }
        .disabled(!live)
        Switch(title: "再按接不上的键时顶第一个上屏", note: live ? "编码打满或下一个键接不上时，先把第一个候选上屏（顶字）" : Self.inSentences,
               key: top, shown: topShown)
            .disabled(!live)
        if [InputMethod.wubi, InputMethod.wubiPinyin].contains(im) {
            Switch(title: "整句连打", note: "一路打下去，自己断字，空格上屏整句；打满四码不自动上屏。打开时直接学你打出的词，关着时由引擎猜词来学", key: "\(t.group)/Sentence") { sentence = $0 }
        }
        Switch(title: "显示编码提示", note: "在每个候选旁显示还要按的键", key: "\(t.group)/Hint")
    }

    private static let inSentences = "开着整句连打时不起作用"

    /// Whether 直接上屏 and 顶字 of table [group] do anything; [sentence]: 整句连打 as just switched, before it is stored.
    static func commitsItself(_ group: String, sentence: Bool?, in settings: UserDefaults? = Shared.settings) -> Bool {
        var stored = SettingValues.stored(in: settings)
        if let sentence { stored["\(group)/Sentence"] = .bool(on: sentence) }
        return settingRows(stored: stored, facts: [])["\(group)/AutoSelect"]?.enabled != false
    }
}

private struct Choice: View {
    let title: String
    let note: String?
    let key: String
    let values: [(String, String)]
    @State private var value: String

    init(title: String, note: String? = nil, key: String, values: [(String, String)], fallback: String? = nil) {
        (self.title, self.note, self.key, self.values) = (title, note, key, values)
        var now: String?
        if case .text(let set)? = SettingValues.now(key), values.contains(where: { $0.0 == set }) { now = set }
        _value = State(initialValue: now ?? fallback ?? values[0].0)
    }

    var body: some View {
        Section {
            Picker(title, selection: $value) {
                ForEach(values, id: \.0) { Text($0.1).tag($0.0) }
            }
            .pickerStyle(.inline)
            .labelsHidden()
            .accessibilityIdentifier(key)
            .changed(value) { v in Shared.settings?.set(v, forKey: key) }
            .searched(key)
        } header: {
            Text(title)
        } footer: {
            if let note { Text(note) }
        }
    }
}

private struct Switch: View {
    let title: String
    let note: String
    let key: String
    let before: ((Bool) -> Void)?
    @State private var value: Bool

    /// [shown]: where it is not the setting's own value.
    init(title: String, note: String, key: String, shown: Bool? = nil, before: ((Bool) -> Void)? = nil) {
        (self.title, self.note, self.key, self.before) = (title, note, key, before)
        _value = State(initialValue: shown ?? (SettingValues.now(key) != .bool(on: false)))
    }

    var body: some View {
        Section {
            Toggle(title, isOn: $value)
                .accessibilityIdentifier(key)
                .changed(value) { v in
                    before?(v)
                    Shared.settings?.set(v, forKey: key)
                }
                .searched(key)
        } footer: {
            Text(note)
        }
    }
}
