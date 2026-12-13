import SwiftUI

/// 输入法: the input methods the keyboard's switch key goes round, in order, and each one's settings.
struct InputMethodsView: View {
    @State private var list = InputMethod.list(Shared.settings?.string(forKey: InputMethod.listKey))
    @State private var quick = Shared.settings?.object(forKey: InputMethod.quickSwitchKey) as? Bool ?? true

    var body: some View {
        List {
            Section {
                Toggle("在常用的两个之间切换", isOn: $quick)
                    .accessibilityIdentifier(InputMethod.quickSwitchKey)
                    .changed(quick) { Shared.settings?.set($0, forKey: InputMethod.quickSwitchKey) }
            } footer: {
                Text("隔一会儿再按切换键，回到上一个用的输入法（像电脑的 Alt+Tab）；连着按照旧按列表顺序往下换。")
            }
            Section {
                ForEach(list, id: \.self) { im in
                    NavigationLink(InputMethod.name(im)) {
                        InputMethodSettings(im: im)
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
                                if let about = InputMethod.abouts[im] {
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
    }

    private func save(_ change: (inout [String]) -> Void) {
        var next = list
        change(&next)
        let kept = InputMethod.unknown(Shared.settings?.string(forKey: InputMethod.listKey))
        guard !next.isEmpty, let json = InputMethod.json(next + kept) else { return }
        list = next
        Shared.settings?.set(json, forKey: InputMethod.listKey)
    }
}

/// One input method's settings, Android's wording and defaults.
private struct InputMethodSettings: View {
    let im: String
    // looked up once shown: it opens the pack
    @State private var has98 = true
    @State private var keyboards = KeyboardChoice.Choices.nothing

    private struct Table {
        let group: String
        let labels: [(String, String)]
        let hint: Bool
    }

    private static let slips = "ShuangpinUnpairedSlips"
    private static let wubiLabels = [("None", "字母"), ("Names", "键名（王土大木工…）"), ("Roots", "全部字根")]
    private static let tables = [
        InputMethod.wubi: Table(group: "Wubi", labels: wubiLabels, hint: true),
        InputMethod.wubiPinyin: Table(group: "WubiPinyin", labels: wubiLabels, hint: true),
        "engine-cangjie": Table(group: "Cangjie", labels: [("Names", "字根"), ("None", "字母")], hint: false),
        "engine-ziranma": Table(group: "Ziranma", labels: [], hint: true),
        "engine-erbi": Table(group: "Erbi", labels: [], hint: false),
    ]

    var body: some View {
        Form {
            KeyboardChoice.Row(im: im, state: $keyboards)
            if case .these(let all) = keyboards, all.now == "NineKeys" { nineKeys }
            switch im {
            case InputMethod.shuangpin:
                Choice(title: "双拼方案", key: EngineOptions.scheme, values: [
                    ("Ziranma", "自然码"), ("MS", "微软"), ("Xiaohe", "小鹤"), ("Shoudao", "首道"), ("Luan17", "乱序17"),
                ], fallback: "Xiaohe")
                Switch(title: "编码行显示双拼按键", note: "编码行显示按下的双拼字母（小鹤 ni hc），不显示完整拼音（ni hao）",
                       key: "ShuangpinKeysShown", fallback: false)
                let slips = settingRows(stored: SettingValues.stored(), facts: [])[Self.slips]?.enabled != false
                Switch(title: "按偏到键中间也纠",
                       note: slips ? "两个键按原样拼不成音节时，点在旁边那个键的正中也按旁边的键读（小鹤 xoxp → 谢谢）。通用输入里的「纠正错拼和按偏的键」开着时才起作用"
                           : "先在 通用输入 → 拼音 里关掉简拼才能开：开着简拼时，这样的两个键按两个声母读",
                       key: Self.slips, fallback: false)
                    .disabled(!slips)
            case InputMethod.stroke:
                Switch(title: "调频", note: "候选按你的选择排。关着时只按字词常用程度和前面打的字排",
                       key: "Stroke/OrderPolicy", fallback: true, on: "Freq", off: "No")
                Switch(title: "逐字打出后给出组词", note: "一个字一个字打出 2～4 个字后停一下，键盘上方给出连起来的词，点了记成你的词，拼音里也能打",
                       key: "Stroke/OfferWords", fallback: true)
            case InputMethod.english:
                Switch(title: "单词提示", note: "显示以已打字母开头的单词，以及拼错时的改正；关闭后按键直接上屏",
                       key: "EnglishSuggest", fallback: true)
                Switch(title: "自动加空格", note: "从候选栏选词、打完词接标点时，自动在后面加一个空格；关掉后不加，空格自己按",
                       key: "EnglishAutoSpace", fallback: true)
                Switch(title: "句首自动大写", note: "在句子开头自动打开 Shift（密码、网址、邮箱框除外）",
                       key: Shared.englishAutoCapsKey, fallback: true)
            default:
                if let t = Self.tables[im] { table(t) }
            }
        }
        .modifier(KeyboardChoice(im: im, state: $keyboards))
        .navigationTitle(InputMethod.name(im))
        .onAppear { has98 = Shared.pack.map { packHasWubi98(path: $0.path) } ?? false }
    }

    /// 九键's, while this input method's keyboard is the nine keys.
    @ViewBuilder
    private var nineKeys: some View {
        if im == InputMethod.english {
            Choice(title: "九键英文打法",
                   note: "预测：每个键可以是它的任一个字母，由输入法猜出整个词（4663 是 good、home、gone）；连按：快速再按同一个键是它的下一个字母。网址、邮箱框里总是连按",
                   key: "t9_english_typing", values: [("Predictive", "预测"), ("MultiTap", "连按")], fallback: "Predictive")
        }
        Choice(title: "连按选字母",
               note: "快速连按同一个键就是它的第几个字母（按两下是第二个），只有这一种读法；按一下仍由输入法判断；关着时每按一次都是一个键",
               key: "t9_multi_tap", values: [("Off", "关"), ("Fast", "快（0.4 秒）"), ("Medium", "中（0.6 秒）"), ("Slow", "慢（0.9 秒）")],
               fallback: "Off")
        Section {
            NavigationLink { NineKeyLettersView() } label: {
                SettingLabel(title: "按键字母", summary: "自定义每个数字键打出哪些字母，每键最多五个，可以重复")
            }
            .accessibilityIdentifier("t9_letters")
        }
    }

    @ViewBuilder
    private func table(_ t: Table) -> some View {
        if [InputMethod.wubi, InputMethod.wubiPinyin].contains(im) {
            Choice(title: "版本", note: "五笔和五笔拼音共用。两个版本学到的东西（记住的词、调频顺序、按码屏蔽）各记各的，换回来还在",
                   key: "WubiVersion", values: [("86", "86 版")] + (has98 ? [("98", "98 版")] : []), fallback: "86")
            if !has98 { Text("98 版需要文字包 v2").font(.footnote).foregroundStyle(.secondary) }
        }
        if !t.labels.isEmpty {
            Choice(title: "按键显示", note: t.labels.count > 2 ? "显示所选版本的键名或每个键的全部字根；显示全部字根时，长按键看大图" : nil,
                   key: "\(t.group)/KeyLabels", values: t.labels, fallback: t.labels[0].0)
        }
        // 顶字 never set follows AutoSelect, which once held both; set as shown before AutoSelect changes
        let top = "\(t.group)/TopOnNext", auto = "\(t.group)/AutoSelect"
        let set = EngineOptions.set([top, auto], in: Shared.settings)
        let topShown = (set[top] ?? set[auto] ?? "True") != "False"
        Switch(title: "打满码只有一个字时直接上屏", note: "关掉后不自动上屏，等打下一码时再上屏", key: auto, fallback: true) { _ in
            // read now: a restore may have changed AutoSelect since this body was made
            let now = EngineOptions.set([top, auto], in: Shared.settings)
            if now[top] == nil { Shared.settings?.set((now[auto] ?? "True") != "False", forKey: top) }
        }
        Switch(title: "再按接不上的键时顶第一个上屏", note: "编码打满或下一个键接不上时，先把第一个候选上屏（顶字）", key: top, fallback: topShown)
        Switch(title: "显示编码提示", note: "在每个候选旁显示还要按的键", key: "\(t.group)/Hint", fallback: t.hint)
        Switch(title: "调频", note: "候选按你的选择排，你的词也一起排。关着时码表原有的字词位置不变，适合靠位置盲打",
               key: "\(t.group)/OrderPolicy", fallback: false, on: "Freq", off: "No")
        Switch(title: "逐字打出后给出组词", note: "一个字一个字打出 2～4 个字后停一下，键盘上方给出连起来的词和它的编码，点了才记住",
               key: "\(t.group)/OfferWords", fallback: true)
    }
}

private struct Choice: View {
    let title: String
    let note: String?
    let key: String
    let values: [(String, String)]
    @State private var value: String

    init(title: String, note: String? = nil, key: String, values: [(String, String)], fallback: String) {
        (self.title, self.note, self.key, self.values) = (title, note, key, values)
        let set = EngineOptions.set([key], in: Shared.settings)[key]
        _value = State(initialValue: set.flatMap { s in values.first { $0.0 == s }?.0 } ?? fallback)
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
    let values: (on: String, off: String)
    let before: ((Bool) -> Void)?
    @State private var value: Bool

    init(title: String, note: String, key: String, fallback: Bool, on: String = "True", off: String = "False",
         before: ((Bool) -> Void)? = nil) {
        (self.title, self.note, self.key, self.values, self.before) = (title, note, key, (on, off), before)
        let set = EngineOptions.set([key], in: Shared.settings)[key]
        _value = State(initialValue: set.map { $0 != off } ?? fallback)
    }

    var body: some View {
        Section {
            Toggle(title, isOn: $value)
                .accessibilityIdentifier(key)
                .changed(value) { v in
                    before?(v)
                    // a Bool to the shared table, but for one of its choices shown as a switch
                    Shared.settings?.set(values.on == "True" ? v as Any : (v ? values.on : values.off) as Any, forKey: key)
                }
        } footer: {
            Text(note)
        }
    }
}
