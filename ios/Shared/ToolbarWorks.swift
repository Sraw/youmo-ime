/// The bar's buttons this keyboard has, by Android's keys and words, in the order 工具栏按钮 offers them; one that comes
/// to work is put here and in the keyboard's KeyboardPanels.act. No voice nor handwriting on iOS; a keyboard there can
/// neither undo in the app nor open its own.
enum ToolbarWorks {
    static let names: [(key: String, name: String)] = [
        ("clipboard", "剪贴板"), ("quick_input", "快速输入"), ("emoji", "表情"), ("hide", "隐藏键盘"), ("one_handed", "单手模式"),
        ("keyboard", "键盘"), ("trad_simp", "简繁切换"), ("full_width", "全角"), ("punctuation", "中英文标点"), ("word_hint", "单词提示"),
        ("cursor_move", "文本编辑"), ("habits", "不用我的输入习惯"), ("clear_recent", "清掉最近"),
        ("cursor_left", "向左移动光标"), ("cursor_right", "向右移动光标"),
        ("key_sound", "按键音"), ("vibration", "振动"), ("globe", "切换输入法"), ("more", "「更多」按钮"),
    ]

    /// Where a button goes, in the same words on the keyboard and on 工具栏按钮.
    static let places = ["left": "放到左边", "right": "放到右边", "toolbar": "展开后显示", "panel": "放回面板", "hidden": "隐藏"]

    static func name(_ key: String) -> String { names.first { $0.key == key }?.name ?? key }

    static func joined(_ keys: [String]) -> String { keys.map(name).joined(separator: "、") }

    /// On the keyboard's menu; one with no room says so, as its line is grey.
    static func choice(_ place: String, fits: Bool) -> String {
        let said = place == "panel" ? "从工具栏移除" : places[place] ?? place
        return fits ? said : said + "（满了）"
    }

    /// [key] now in [place], and whom it sent to the panel; [onPage]: a hidden one is found again right there.
    static func said(_ key: String, _ place: String, _ displaced: [String], onPage: Bool = false) -> String {
        let said = ["left": "在左边了", "right": "在右边了", "toolbar": "放进展开栏了", "panel": "在「⋯」面板里了",
                    "hidden": onPage ? "藏起来了" : "藏起来了，在 App 的「工具栏按钮」里找回"]
        return displacing(name(key) + (said[place] ?? ""), displaced)
    }

    static func stepped(_ key: String, right: Bool, _ displaced: [String]) -> String {
        displacing(name(key) + (right ? "往右挪了" : "往左挪了"), displaced)
    }

    /// What letting go here does to them.
    static func would(_ displaced: [String]) -> String { displacing("放在这里", displaced, would: true) }

    // ⋯ has no panel to go to
    private static func displacing(_ said: String, _ displaced: [String], would: Bool = false) -> String {
        let others = displaced.filter { $0 != "more" }
        let moved = others.isEmpty ? said : "\(said)，\(joined(others))\(would ? "会挪到面板" : "挪到了面板")"
        return others.count == displaced.count ? moved : "\(moved)，\(name("more"))放不下，\(would ? "会藏起来" : "藏起来了")"
    }

    /// Of a button not always there, why the keyboard may not show it.
    static let notes = [
        "word_hint": "只在英文里出现", "trad_simp": "只在有这个开关的输入法里出现", "full_width": "只在有这个开关的输入法里出现",
        "punctuation": "只在有这个开关的输入法里出现", "keyboard": "有几种键盘可选时才出现",
    ]

    static let key = "toolbar_buttons"
    /// Off: the menu key taken off the bar, the toolbar opened by a swipe across it or a command.
    static let expandKey = "toolbar_expand_button"
}
