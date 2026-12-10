/// A key command's name by its key (Android's `shortcut_…`): 按键字符和快捷键's pickers, the pet's screen-reader actions.
enum CommandNames {
    static let all = [
        "select_all": "全选", "copy": "复制", "cut": "剪切", "paste": "粘贴", "undo": "撤销", "redo": "重做", "clear": "清除",
        "restore": "恢复刚删除的", "field_start": "光标到开头", "field_end": "光标到结尾", "select_to_start": "选中至文首",
        "select_to_end": "选中至文尾", "edit_menu": "编辑菜单", "swipe_select": "滑选", "clipboard": "剪贴板", "quick_input": "快速输入",
        "emoji": "表情", "voice": "语音输入", "trad_simp": "切简繁", "choose_keyboard": "切键盘", "switch_input_method": "切输入法",
        "choose_input_method": "选输入法", "hide_keyboard": "收起键盘", "stroke_h": "笔画：横", "stroke_s": "笔画：竖",
        "stroke_p": "笔画：撇", "stroke_n": "笔画：点", "stroke_z": "笔画：折",
    ]
}
