/// The bar's buttons this keyboard has, by Android's keys and words, in the order 工具栏按钮 offers them; one that comes
/// to work is put here and in the keyboard's KeyboardPanels.act. No voice nor handwriting on iOS; a keyboard there can
/// neither undo in the app nor open its own.
enum ToolbarWorks {
    static let names: [(key: String, name: String)] = [
        ("clipboard", "剪贴板"), ("quick_input", "快速输入"), ("emoji", "表情"), ("hide", "隐藏键盘"), ("one_handed", "单手模式"),
        ("keyboard", "键盘"), ("trad_simp", "简繁切换"), ("full_width", "全角"), ("punctuation", "中英文标点"), ("word_hint", "单词提示"),
        ("cursor_move", "文本编辑"), ("habits", "不用我的输入习惯"), ("clear_recent", "清掉最近"),
        ("cursor_left", "向左移动光标"), ("cursor_right", "向右移动光标"),
        ("key_sound", "按键音"), ("vibration", "振动"),
    ]

    static let key = "toolbar_buttons"
}
