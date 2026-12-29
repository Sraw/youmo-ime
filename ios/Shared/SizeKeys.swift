import Foundation

/// 大小与样式's and 单手模式's settings, by Android's names.
enum SizeKeys {
    #if DEBUG
    /// What a test's launch clears.
    static let all = ["keyboard_height_percent", "keyboard_side_padding", "keyboard_bottom_padding"].flatMap {
        [$0, $0 + "_landscape", $0.replacingOccurrences(of: "_percent", with: "") + "_follow_theme"]
    } + ["keyboard_bottom_flush", "keyboard_bottom_over", "keyboard_bottom_over_landscape", "candidate_text_size", "code_row_style", "toolbar_fills_code_row", "candidate_first_block", "candidate_bar_count", "key_border_choice", "key_h_spacing_choice",
         "key_v_spacing_choice", "key_radius_choice", "keyboard_style_portrait", "keyboard_style_portrait_under",
         "keyboard_style_landscape", "keyboard_style_landscape_under", "one_handed_side",
         "board_styles", "split_dock", "wide_side",
         "button_vibration_press_milliseconds", "button_vibration_long_press_milliseconds"]
    #endif
}
