/// A key command's name by its key (Android's `shortcut_…`): 按键字符和快捷键's pickers, the pet's screen-reader actions.
enum CommandNames {
    static let all = [
        "select_all": "全选", "copy": "复制", "cut": "剪切", "paste": "粘贴", "undo": "撤销", "redo": "重做", "clear": "清除",
        "restore": "恢复刚删除的", "repeat_commit": "重复上屏", "cursor_left": "光标左移", "cursor_right": "光标右移",
        "cursor_up": "光标上移", "cursor_down": "光标下移", "field_start": "光标到开头", "field_end": "光标到结尾", "select_to_start": "选中至文首",
        "select_to_end": "选中至文尾", "edit_menu": "编辑菜单", "swipe_select": "滑选", "panel": "打开 ⋯ 面板", "clipboard": "剪贴板", "quick_input": "快速输入",
        "emoji": "表情", "voice": "语音输入", "symbols": "符号面板", "number_pad": "数字键盘", "chaizi": "拆字",
        "trad_simp": "切简繁", "full_width": "全角", "punctuation": "中英文标点", "candidate_reading": "候选词注音",
        "handwriting": "手写", "floating": "悬浮键盘", "choose_keyboard": "切键盘", "switch_input_method": "切输入法",
        "choose_input_method": "选输入法", "hide_keyboard": "收起键盘", "stroke_h": "笔画：横", "stroke_s": "笔画：竖",
        "stroke_p": "笔画：撇", "stroke_n": "笔画：点", "stroke_z": "笔画：折", "filter_kind": "切换笔画/声调筛选", "singles": "全/单（只列单字）",
        "tone_1": "一声", "tone_2": "二声", "tone_3": "三声", "tone_4": "四声", "toolbar": "展开/收起工具栏",
        "candidate_2": "选第二个候选", "candidate_3": "选第三个候选", "new_line": "换行", "delete_word": "删除前一个词",
        "kaomoji": "颜文字", "clipboard_favorites": "剪贴板收藏", "switch_language": "中英切换", "im_pinyin": "切到拼音",
        "im_shuangpin": "切到双拼", "im_wubi": "切到五笔", "im_cangjie": "切到仓颉", "im_ziranma": "切到自然码",
        "im_erbi": "切到二笔", "im_wubi_pinyin": "切到五笔拼音", "im_stroke": "切到笔画", "im_english": "切到英文",
        "one_handed": "单手模式", "key_sound": "按键音", "vibration": "振动", "voice_board": "悬浮语音键盘",
    ]

    /// A group's tab in the commands' picker by its key (Android's `shortcut_group_…`).
    static let groups = [
        "edit": "编辑", "cursor": "光标", "panel": "面板", "keyboard": "键盘", "switch": "开关", "stroke": "笔画声调",
    ]
}
