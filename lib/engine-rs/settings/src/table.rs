//! The table itself: the settings whose rows are enabled or shown by a condition and those the conditions read; the
//! others are in `plain` and `engine`.

use crate::schema::{Check, Cond, EVERY, Kind, SettingDef, Store, TOUCH, TextRule, Value};

const FEEDBACK: &[&str] = &["FollowingSystem", "Enabled", "Disabled"];

fn def(
    key: &'static str,
    store: Store,
    kind: Kind,
    default: Value,
    page: &'static str,
    section: &'static str,
) -> SettingDef {
    SettingDef {
        key,
        store,
        kind,
        default: Some(default),
        page,
        section,
        enabled_when: None,
        disabled_note: "",
        shown_when: None,
        via: "",
        renamed_from: &[],
        local: false,
        platforms: TOUCH,
    }
}

fn section(key: &'static str, page: &'static str) -> SettingDef {
    SettingDef {
        default: None,
        ..def(key, Store::Row, Kind::Text(TextRule::Free), Value::Bool(false), page, "keyboard_nine")
    }
}

fn int(min: i64, max: i64) -> Kind {
    Kind::Int { min, max, step: 1 }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

/// 辅助码's tables, `AuxScheme::ALL`'s names but its Off, in the list's order.
const AUX_SCHEMES: &[&str] = &["Ziranma", "Moran", "Moqi", "Hexing", "Huma", "Wubi86", "Wubi98", "Imported"];

/// 模糊音's pairs, on its row.
const FUZZY_PAIRS: &[&str] = &[
    "Fuzzy/V_U",
    "Fuzzy/AN_ANG",
    "Fuzzy/EN_ENG",
    "Fuzzy/IAN_IANG",
    "Fuzzy/IN_ING",
    "Fuzzy/U_OU",
    "Fuzzy/UAN_UANG",
    "Fuzzy/C_CH",
    "Fuzzy/F_H",
    "Fuzzy/L_N",
    "Fuzzy/L_R",
    "Fuzzy/S_SH",
    "Fuzzy/Z_ZH",
];

fn is(key: &'static str, value: &str) -> Cond {
    Cond::Is(key, text(value))
}

fn not(c: Cond) -> Cond {
    Cond::Not(Box::new(c))
}

fn when(mut d: SettingDef, enabled: Cond) -> SettingDef {
    d.enabled_when = Some(enabled);
    d
}

fn shown(mut d: SettingDef, cond: Cond, via: &'static str) -> SettingDef {
    d.shown_when = Some(cond);
    d.via = via;
    d
}

pub(crate) fn all() -> Vec<SettingDef> {
    let mut all = conditioned();
    all.extend(crate::plain::all());
    all.extend(crate::engine::all());
    for d in all.iter_mut().filter(|d| on_desktop(d)) {
        d.platforms = EVERY;
    }
    all
}

// what does something with the keys of a computer and a window of candidates
fn on_desktop(d: &SettingDef) -> bool {
    const APP: [&str; 13] = [
        "learning.use_habits",
        "learning.auto_backup",
        "app_language",
        "hardware_switch_shortcuts",
        "candidates_window_orientation",
        "candidates_window_font_size",
        "follow_system_dark_mode",
        "light_mode_theme",
        "dark_mode_theme",
        "normal_mode_theme",
        "light_mode_theme_kept",
        "dark_mode_theme_kept",
        "normal_mode_theme_kept",
    ];
    // a computer's English suggests too, but never puts in a space of its own
    const SCREENS: [&str; 6] =
        ["StrokeSingles", "StrokeMode", "ToneMode", "EnglishAutoSpace", "ShuangpinKeysShown", "AuxCodeButton"];
    match d.store {
        Store::Engine => {
            let screens = SCREENS.contains(&d.key) || d.key.ends_with("/KeyLabels");
            !screens && !d.key.starts_with("Stroke/")
        }
        _ => APP.contains(&d.key),
    }
}

fn conditioned() -> Vec<SettingDef> {
    const KEYBOARD: &str = "virtual_keyboard";
    const SOUND: &str = "section_sound_and_vibration";
    const CLIPBOARD: &str = "clipboard";
    const THEME: &str = "theme";
    const SHARED: &str = "shared_input";
    let haptic = || not(is("haptic_on_keypress", "Disabled"));
    let sound = || not(is("sound_on_keypress", "Disabled"));
    let listening = || Cond::Is("clipboard_enable", Value::Bool(true));
    let follow = || Cond::Is("follow_system_dark_mode", Value::Bool(true));
    let strokes = || is("key_drawing", "StrokeFilter");
    let haptic_row = |key, max| when(def(key, Store::App, int(0, max), Value::Int(0), "", ""), haptic());
    let amplitude = || {
        Cond::All(vec![
            haptic(),
            Cond::Any(vec![
                not(Cond::Is("button_vibration_press_milliseconds", Value::Int(0))),
                not(Cond::Is("button_vibration_long_press_milliseconds", Value::Int(0))),
            ]),
            Cond::Fact("amplitude_control"),
        ])
    };
    let clipboard_switch = |key| when(def(key, Store::App, Kind::Bool, Value::Bool(true), CLIPBOARD, ""), listening());
    let mut volume = def("button_sound_volume", Store::App, int(0, 100), Value::Int(0), KEYBOARD, SOUND);
    volume.enabled_when = Some(sound());
    let mut unpaired = def(
        "ShuangpinUnpairedSlips",
        Store::Engine,
        Kind::Bool,
        Value::Bool(false),
        "im:shuangpin",
        "im_section_typing",
    );
    unpaired.enabled_when = Some(not(Cond::Is("Abbreviations", Value::Bool(true))));
    unpaired.disabled_note = "im_shuangpin_unpaired_slips_off";
    vec![
        def(
            "haptic_on_keypress",
            Store::App,
            Kind::Choice(FEEDBACK.to_vec()),
            text("FollowingSystem"),
            KEYBOARD,
            SOUND,
        ),
        haptic_row("button_vibration_press_milliseconds", 100),
        haptic_row("button_vibration_long_press_milliseconds", 100),
        when(def("button_vibration_press_amplitude", Store::App, int(0, 255), Value::Int(0), "", ""), amplitude()),
        when(def("button_vibration_long_press_amplitude", Store::App, int(0, 255), Value::Int(0), "", ""), amplitude()),
        SettingDef {
            default: None,
            ..when(def("vibration_strength_level", Store::Row, int(0, 0), Value::Int(0), KEYBOARD, SOUND), haptic())
        },
        def("sound_on_keypress", Store::App, Kind::Choice(FEEDBACK.to_vec()), text("FollowingSystem"), KEYBOARD, SOUND),
        when(
            def(
                "key_sound_source",
                Store::App,
                Kind::Choice(vec!["FollowTheme", "System"]),
                text("FollowTheme"),
                KEYBOARD,
                SOUND,
            ),
            sound(),
        ),
        volume,
        def("clipboard_enable", Store::App, Kind::Bool, Value::Bool(true), CLIPBOARD, ""),
        when(def("clipboard_limit", Store::App, int(0, i32::MAX as i64), Value::Int(10), CLIPBOARD, ""), listening()),
        when(def("clipboard_move_used_first", Store::App, Kind::Bool, Value::Bool(true), CLIPBOARD, ""), listening()),
        clipboard_switch("clipboard_suggestion"),
        clipboard_switch("clipboard_clear_urls"),
        when(
            def("split_dock", Store::Theme, Kind::Choice(vec!["Right", "Left", "Full"]), text("Right"), THEME, ""),
            Cond::Fact("split_dock_offered"),
        ),
        when(
            def("wide_side", Store::Theme, Kind::Choice(vec!["Pad", "Columns", "None"]), text("Pad"), THEME, ""),
            // wide_side_offered: a split's dock to a side; the large screen itself is not kept, so not asked
            Cond::All(vec![
                Cond::Fact("split_dock_offered"),
                Cond::Not(Box::new(Cond::Is("split_dock", text("Full")))),
            ]),
        ),
        when(
            def("toolbar_fills_code_row", Store::Theme, Kind::Bool, Value::Bool(false), THEME, ""),
            Cond::Any(vec![is("code_row_style", "Embedded"), Cond::Fact("code_row_inside")]),
        ),
        def("follow_system_dark_mode", Store::Theme, Kind::Bool, Value::Bool(true), THEME, "section_day_night"),
        when(
            def(
                "light_mode_theme",
                Store::Theme,
                Kind::Text(TextRule::Checked(Check::ThemeRef)),
                text("pixel#light"),
                THEME,
                "section_day_night",
            ),
            follow(),
        ),
        when(
            def(
                "dark_mode_theme",
                Store::Theme,
                Kind::Text(TextRule::Checked(Check::ThemeRef)),
                text("pixel#dark"),
                THEME,
                "section_day_night",
            ),
            follow(),
        ),
        def(
            "key_drawing",
            Store::App,
            Kind::Choice(vec!["Glide", "StrokeFilter", "Off"]),
            text("Off"),
            SHARED,
            "shared_section_all",
        ),
        shown(
            def(
                "stroke_lift",
                Store::App,
                Kind::Choice(vec!["High", "Medium", "Low"]),
                text("Medium"),
                SHARED,
                "shared_section_all",
            ),
            strokes(),
            "key_drawing",
        ),
        shown(
            def("stroke_plain_keys", Store::App, Kind::Bool, Value::Bool(false), SHARED, "shared_section_all"),
            strokes(),
            "key_drawing",
        ),
        // always shown: 展开候选's bar's stroke filter orders by it too, with no 笔画筛选 chosen
        def("StrokeSingles", Store::Engine, int(0, 5), Value::Int(2), SHARED, "shared_section_all"),
        // always shown: 展开候选's bar filters by strokes with no 笔画筛选 chosen
        def(
            "StrokeMode",
            Store::Engine,
            Kind::Choice(vec!["Head", "PerChar", "Any"]),
            text("Head"),
            SHARED,
            "shared_section_all",
        ),
        // always shown: the bar's tones are there whatever a stroke on the keys draws
        def(
            "ToneMode",
            Store::Engine,
            Kind::Choice(vec!["Head", "PerChar", "Any"]),
            text("PerChar"),
            SHARED,
            "shared_section_all",
        ),
        def("Abbreviations", Store::Engine, Kind::Bool, Value::Bool(true), SHARED, "shared_section_pinyin"),
        def(
            "AuxCode",
            Store::Engine,
            Kind::Choice([&["Off"], AUX_SCHEMES].concat()),
            text("Off"),
            SHARED,
            "shared_section_pinyin",
        ),
        shown(
            def("AuxCodeButton", Store::Engine, Kind::Bool, Value::Bool(true), SHARED, "shared_section_pinyin"),
            Cond::Any(AUX_SCHEMES.iter().map(|s| is("AuxCode", s)).collect()),
            "",
        ),
        shown(
            def(
                "AuxCodeMode",
                Store::Engine,
                Kind::Choice(vec!["Head", "PerChar", "Any"]),
                text("Head"),
                SHARED,
                "shared_section_pinyin",
            ),
            Cond::Any(AUX_SCHEMES.iter().map(|s| is("AuxCode", s)).collect()),
            "",
        ),
        shown(
            def("AuxCodeDirect", Store::Engine, Kind::Bool, Value::Bool(false), SHARED, "shared_section_pinyin"),
            Cond::Any(AUX_SCHEMES.iter().map(|s| is("AuxCode", s)).collect()),
            "",
        ),
        // no order to choose while no pair is on
        shown(
            def("FuzzyEven", Store::Engine, Kind::Bool, Value::Bool(false), SHARED, "shared_section_pinyin"),
            Cond::Any(FUZZY_PAIRS.iter().map(|&p| Cond::Is(p, Value::Bool(true))).collect()),
            "",
        ),
        unpaired,
        def(
            "t9_multi_tap",
            Store::App,
            Kind::Choice(vec!["Off", "Fast", "Medium", "Slow"]),
            text("Off"),
            "im:pinyin",
            "keyboard_nine",
        ),
        // the nine keys' section of pinyin's and English's pages, shown while that keyboard draws as the nine keys
        shown(section("pinyin_nine_keys", "im:pinyin"), Cond::Fact("pinyin_nine_drawn"), "pinyin_keyboard"),
        shown(section("english_nine_keys", "im:english"), Cond::Fact("english_nine_drawn"), "english_keyboard"),
        def("table_keyboard_layout", Store::App, Kind::Text(TextRule::Free), text(""), "im:table", ""),
    ]
}
