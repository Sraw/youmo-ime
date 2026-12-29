import SwiftUI

/// The pages of 按键, 声音与振动, 剪贴板与表情 and 外观's sizes, key style, motion and pet, as Android's KeysSettingsFragment,
/// SoundSettingsFragment, the clipboard page and ThemePrefs have them: their rows the keyboard does, by the shared table's
/// keys.
extension SettingTexts {
    private static let feedback: [(value: String, name: String)] =
        [("FollowingSystem", "跟随系统设置"), ("Enabled", "启用"), ("Disabled", "禁用")]
    private static let followTheme = "跟随主题"

    static var keys: [SettingSection] {
        [
            SettingSection(title: "", items: [
                SettingItem(id: "toolbar_buttons", title: "工具栏按钮",
                            summary: "直接在栏上拖按钮，或点一下选放哪：一直在栏上、展开后显示、「⋯」面板里，或藏起来",
                            look: .link { AnyView(ToolbarButtonsView()) }),
                SettingItem(id: "two_finger_gestures", title: "手势", summary: "两指在字母键上一起滑：每个方向做什么",
                            look: .link { AnyView(GestureSettingsView()) }),
                SettingItem(id: "key_swipes", title: "按键字符和快捷键",
                            summary: "长按弹出的字符，各方向滑动做什么：长按首选、快捷键（复制、粘贴、清除、恢复）、一段文字",
                            look: .link { AnyView(SwipeKeysView()) }),
            ]),
            SettingSection(title: "键面", items: [
                SettingItem(id: "popup_on_key_press", title: "按键时弹出显示字符"),
                SettingItem(id: "letter_case", title: "中文键盘字母大小写",
                            look: .plain(names: [("Shift", "跟随 Shift"), ("Lower", "总是小写"), ("Upper", "总是大写")])),
            ]),
            SettingSection(title: "长按和滑动", items: [
                SettingItem(id: "keyboard_long_press_delay_level", title: "长按延迟", look: .level(["短", "中", "长"])),
                SettingItem(id: "swipe_ways", title: "滑动方向", look: .flags(none: "都关着", [
                    ("swipe_up", "上滑"), ("swipe_down", "下滑"), ("swipe_left", "左滑"), ("swipe_right", "右滑"),
                ]), held: (["swipe_left", "swipe_right"], "key_drawing", "Glide", "在键上划选了滑行输入时不能左右滑")),
                SettingItem(id: "swipe_places", title: "滑动图标位置", summary: "每个方向的小图标画在键的哪里",
                            look: .link { AnyView(SwipePlacesView()) }, searchedAs: "swipe_mark_places"),
                SettingItem(id: "swipe_guard_typing", title: "打字时不触发编辑类滑动",
                            summary: "打着字时（编码还没上屏），字母键和九键数字键上的复制、剪切、粘贴、清除、恢复、移光标、编辑菜单和打字、短语这类滑动不触发；开了笔画/声调筛选时这一划当笔画或声调。切换输入法、收键盘、打开面板、长按首选照常"),
            ]),
            SettingSection(title: "空格和语言键", items: [
                // no 语音输入: a keyboard extension has no microphone
                SettingItem(id: "space_long_press_behavior", title: "长按空格", look: .plain(names: [
                    ("None", "无"), ("Enumerate", "轮换输入法"), ("ToggleActivate", "在当前输入法和第一个输入法之间切换"),
                    ("ShowPicker", "显示输入法选择对话框"),
                ])),
                SettingItem(id: "space_swipe_move_cursor", title: "滑动空格移动光标"),
                SettingItem(id: "show_lang_switch_key", title: "显示语言切换键"),
            ]),
        ]
    }

    // 音色 and 音量 are the theme's sounds' (FxSettings): the system's click plays at the system's volume
    private static let feedbackNeeds = "要在系统设置里给键盘打开「允许完全访问」"

    static var sound: [SettingSection] {
        [SettingSection(title: "", items: [
            SettingItem(id: "haptic_on_keypress", title: "按键时振动", summary: feedbackNeeds, look: .plain(names: feedback)),
            SettingItem(id: "vibration_strength_level", title: "振动强度", look: .level(["系统默认", "轻", "中", "强"])),
            SettingItem(id: "sound_on_keypress", title: "按键音", summary: feedbackNeeds, look: .plain(names: feedback)),
            SettingItem(id: "key_sound_source", title: "按键音音色", look: .plain(names: [("FollowTheme", followTheme), ("System", "系统")])),
            SettingItem(id: "button_sound_volume", title: "按键音音量", summary: "0 是系统默认"),
        ])]
    }

    static var clipboard: [SettingSection] {
        [
            SettingSection(title: "剪贴板", items: [
                SettingItem(id: "clipboardPage", title: "剪贴板", summary: "最近复制的和收藏的，键盘的剪贴板面板里也是这些",
                            look: .link { AnyView(ClipboardView()) }),
            ]),
            SettingSection(title: "表情", items: [
                SettingItem(id: "default_emoji_skin_tone", title: "默认表情肤色", look: .plain(names: [
                    ("Default", "无"), ("Type_1_2", "🏻 浅肤色 (Type-1-2)"), ("Type_3", "🏼 中等浅肤色 (Type-3)"),
                    ("Type_4", "🏽 中等肤色 (Type-4)"), ("Type_5", "🏾 中等深肤色 (Type-5)"), ("Type_6", "🏿 深肤色 (Type-6)"),
                ])),
            ]),
        ]
    }

    static var look: [SettingSection] {
        [
            SettingSection(title: "大小", items: [
                SettingItem(id: "keyboard_height_level", title: "键盘高度",
                            look: .level([followTheme, "紧凑", "矮", "标准", "高", "很高"])),
                SettingItem(id: "keyboard_side_padding_level", title: "键盘两侧边距", look: .level([followTheme, "无", "窄", "宽"])),
                // no 贴底: no navigation bar's room under an iOS keyboard to give back
                SettingItem(id: "keyboard_bottom_padding_level", title: "键盘底部边距", look: .bottom),
                // nothing is drawn above an iOS keyboard, nor typed into the field meanwhile: the row is thin or a little less so
                SettingItem(id: "code_row_style", title: "编码行", summary: "候选栏上沿那一行拼音有多高",
                            look: .plain(names: [("Floating", "矮一点"), ("Embedded", "高一点")])),
                SettingItem(id: "toolbar_fills_code_row", title: "工具栏占满编码行", summary: "不打字时，工具栏用上编码行空着的地方，图标上下居中"),
                SettingItem(id: "candidate_text_size", title: "候选字号"),
                SettingItem(id: "candidate_bar_count", title: "候选栏最多显示几个词", look: .plain(names: [
                    ("Auto", "自动"), ("Three", "3 个"), ("Four", "4 个"), ("Five", "5 个"), ("Six", "6 个"), ("Seven", "7 个"),
                    ("Eight", "8 个"),
                ])),
                SettingItem(id: "candidate_first_block", title: "首选加底色", summary: "打字时，按空格会上屏的那个候选垫一块浅底色"),
            ]),
            // an iOS keyboard does not float
            SettingSection(title: "分体和单手", items: [
                SettingItem(id: "keyboard_style_portrait_list", title: "竖屏键盘样式", look: .style(key: "keyboard_style_portrait")),
                SettingItem(id: "keyboard_style_landscape_list", title: "横屏键盘样式", look: .style(key: "keyboard_style_landscape")),
                SettingItem(id: "board_styles_page", title: "每个键盘单独设置", summary: "26 键、九键这些各选普通或分体，不跟总的样式",
                            look: .link { AnyView(BoardStylesView()) }),
                SettingItem(id: "split_dock", title: "分体时其他面板",
                            look: .plain(names: [("Right", "靠右"), ("Left", "靠左"), ("Full", "铺满")])),
                SettingItem(id: "wide_side", title: "宽屏时窄键盘旁边",
                            look: .plain(names: [("Pad", "数字侧区"), ("Columns", "两侧符号栏（键盘居中）"), ("None", "空着")])),
            ]),
            SettingSection(title: "按键样式", items: [
                SettingItem(id: "key_border_choice", title: "按键边框",
                            look: .plain(names: [("FollowTheme", followTheme), ("On", "有边框"), ("Off", "无边框")])),
                SettingItem(id: "key_h_spacing_choice", title: "横向间距", look: .plain(names: [
                    ("FollowTheme", followTheme), ("Compact", "紧凑"), ("Standard", "标准"), ("Loose", "宽松"),
                ])),
                SettingItem(id: "key_v_spacing_choice", title: "纵向间距", look: .plain(names: [
                    ("FollowTheme", followTheme), ("VeryCompact", "很紧凑"), ("Compact", "紧凑"), ("Standard", "标准"), ("Loose", "宽松"),
                ])),
                SettingItem(id: "key_radius_choice", title: "按键圆角", look: .plain(names: [
                    ("FollowTheme", followTheme), ("Square", "直角"), ("Rounded", "圆角"), ("Round", "大圆角"),
                ])),
            ], footer: "跟随主题：用主题里的样式；选别的会盖过主题里的。"),
            SettingSection(title: "动效和宠物", items: [
                SettingItem(id: "keyboard_motion", title: "键盘动效",
                            summary: "按主题的设定让按键渐变、缩放。系统低电量模式或“减弱动态效果”时自动关闭"),
                SettingItem(id: "disable_animation", title: "禁用动画", summary: "按键动效和宠物都不动，和系统的“减弱动态效果”一样"),
                SettingItem(id: "pet_above", title: "宠物可以换边站",
                            summary: "站在键盘上面的宠物，在 iPhone 上站在候选栏一头，长按能拖到另一头；关掉就一直待在右边"),
            ]),
        ]
    }
}
