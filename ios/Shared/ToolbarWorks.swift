/// The bar's buttons this keyboard has, by Android's keys and words, in the order 工具栏按钮 offers them; one that comes
/// to work is put here and in the keyboard's KeyboardPanels.act. No voice nor handwriting on iOS; a keyboard there can
/// neither undo in the app nor open its own.
enum ToolbarWorks {
    static let names: [(key: String, name: String)] = [
        ("clipboard", "剪贴板"), ("quick_input", "快速输入"), ("emoji", "表情"), ("hide", "隐藏键盘"), ("one_handed", "单手模式"),
        ("keyboard", "键盘"), ("trad_simp", "简繁切换"), ("full_width", "全角"), ("punctuation", "中英文标点"), ("word_hint", "单词提示"),
        ("cursor_move", "文本编辑"), ("habits", "不用我的输入习惯"), ("clear_recent", "清掉最近"),
        ("cursor_left", "向左移动光标"), ("cursor_right", "向右移动光标"),
        ("key_sound", "按键音"), ("vibration", "振动"), ("globe", "切换输入法"),
    ]

    /// A long press's choices (the board crate's Choice keys) by their words.
    static let choices = [
        "pin_left": "固定到左侧", "pin_right": "固定到右侧", "unpin": "取消固定", "remove": "从工具栏移除", "settings": "工具栏设置…",
        "show": "放到展开栏",
    ]

    /// Said once a choice is made, with its undo.
    static let done = ["pin_left": "已固定到左侧", "pin_right": "已固定到右侧", "unpin": "已取消固定", "remove": "已从工具栏移除",
                       "show": "已放到展开栏"]

    /// [done]'s words; put on a full toolbar, the button whose slot it took named. Nil for 工具栏设置….
    static func said(_ choice: String, instead: String?) -> String? {
        guard let said = done[choice], choice == "show", let instead else { return done[choice] }
        return "\(said)，「\(names.first { $0.key == instead }?.name ?? instead)」挪到面板里了"
    }

    static let key = "toolbar_buttons"
    /// Off: the menu key taken off the bar, the toolbar opened by a swipe across it or a command.
    static let expandKey = "toolbar_expand_button"
}
