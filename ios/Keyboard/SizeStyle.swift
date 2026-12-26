import UIKit

/// 大小与样式 by Android's names and defaults, read as a field starts; what they come to is the board crate's
/// (ffi-ios sizes_door.rs).
struct SizeStyle: Equatable {
    var sizes = SizeSettings(heightFollow: true, height: [30, 49], sideFollow: true, side: [0, 0], bottomFollow: true,
                             bottom: [0, 0], bottomFlush: false, bottomOver: [-1, -1])
    var textSp: Int32 = 20
    /// The engine's CandidateReading: Off, Pinyin, Zhuyin.
    var reading = "Off"
    /// Embedded, Floating, InField.
    var codeRow = "Floating"
    /// 工具栏占满编码行.
    var toolbarFills = false
    var firstBlock = false
    /// 候选栏最多显示几个词 as stored: Auto, Three…Eight.
    var barCount = "Auto"
    /// The env's keyStyle, as JSON; nil while all follow the theme.
    var keyStyleJson: String?

    init() {}

    init(_ store: UserDefaults?) {
        // the app writes numbers; a test's launch, text
        let number = { (key: String, none: Int) in
            store?.object(forKey: key) as? Int ?? store?.string(forKey: key).flatMap { Int($0) } ?? none
        }
        let on = { (key: String) in store?.object(forKey: key) as? Bool ?? true }
        let pair = { (key: String, portrait: Int, landscape: Int) -> [Int32] in
            [Int32(number(key, portrait)), Int32(number(key + "_landscape", landscape))]
        }
        sizes = SizeSettings(heightFollow: on("keyboard_height_follow_theme"),
                             height: pair("keyboard_height_percent", 30, 49),
                             sideFollow: on("keyboard_side_padding_follow_theme"), side: pair("keyboard_side_padding", 0, 0),
                             bottomFollow: on("keyboard_bottom_padding_follow_theme"),
                             bottom: pair("keyboard_bottom_padding", 0, 0),
                             bottomFlush: number("keyboard_bottom_flush", 0) == 1,
                             bottomOver: pair("keyboard_bottom_over", -1, -1))
        textSp = Int32(min(max(number("candidate_text_size", 20), 14), 28))
        reading = EngineOptions.set(["CandidateReading"], in: store)["CandidateReading"] ?? "Off"
        codeRow = store?.string(forKey: "code_row_style") ?? "Floating"
        toolbarFills = store?.object(forKey: "toolbar_fills_code_row") as? Bool ?? false
        firstBlock = store?.object(forKey: "candidate_first_block") as? Bool ?? false
        barCount = store?.string(forKey: "candidate_bar_count") ?? "Auto"
        let choice = { (key: String) in store?.string(forKey: key) ?? "FollowTheme" }
        keyStyleJson = keyStyle(border: choice("key_border_choice"), across: choice("key_h_spacing_choice"),
                             upDown: choice("key_v_spacing_choice"), radius: choice("key_radius_choice"))
    }

    /// The keyboard's room on [screen], the system's row [below] it, by [theme]'s sizes under these; [syllables]: the
    /// code row has them beside the code.
    func room(screen: CGSize, below: CGFloat, theme: SceneTheme?, syllables: Bool) -> KeyboardRoom {
        keyboardRoom(theme: theme, wide: Double(screen.width), high: Double(screen.height), below: Double(below),
                     set: sizes, textSp: textSp, reading: reading, codeRow: codeRow, syllables: syllables)
    }

    static let sideKey = "one_handed_side"

    static func styleKey(landscape: Bool) -> String { landscape ? "keyboard_style_landscape" : "keyboard_style_portrait" }

    static let boardsKey = "board_styles", dockKey = "split_dock", wideSideKey = "wide_side"

    /// The 键盘样式 of the screen's way up and what is under it, as stored.
    static func stored(_ store: UserDefaults?, landscape: Bool) -> StoredStyle {
        let key = styleKey(landscape: landscape)
        return StoredStyle(style: store?.string(forKey: key) ?? "", under: store?.string(forKey: key + "_under") ?? "")
    }

    /// Where 单手 puts the keys on a keyboard [width] wide; nil where it is off for this turn, or leaves too little beside them.
    static func hand(_ store: UserDefaults?, landscape: Bool, width: CGFloat) -> HandPlace? {
        guard oneHanded(stored: stored(store, landscape: landscape), landscape: landscape, width: Int32(width)) else { return nil }
        return oneHandedPlace(side: store?.string(forKey: sideKey) ?? "Right", width: Int32(width))
    }
}
