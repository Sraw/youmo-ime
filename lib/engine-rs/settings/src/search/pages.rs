//! Where each result leads, a platform at a time: the settings' pages in the order Android searches them, and the rows
//! each has, by [super::rows]. A row is here once its page has it, so none is offered where it is not. Android's index
//! is read from its own pages (`SettingsIndex`), not from here.

/// [id]: Android's route name where it has the page, else the page's own; the platform opens its screen by it.
pub struct Page {
    pub id: &'static str,
    /// Its title and its line on the page it is on, as rows' are.
    pub title: &'static str,
    pub summary: &'static str,
    /// The page it is on, "" for the settings' home.
    pub under: &'static str,
    /// Whether it is a result itself; not one whose row is ([Section::rows]), or a page all of whose rows are another's.
    pub listed: bool,
    pub sections: &'static [Section],
}

pub struct Section {
    /// "" for none.
    pub title: &'static str,
    /// The input method its rows are of, "" for all: said 未添加 while the user has not added it.
    pub im: &'static str,
    /// The row that shows the section, where another's choice hides it: its rows' [Place::via](super::index::Place::via).
    pub via: &'static str,
    pub rows: &'static [&'static str],
}

pub struct Platform {
    /// As the schema names it.
    pub id: &'static str,
    pub pages: &'static [Page],
    /// Choices a row does not offer here: the row's id and the value.
    pub without: &'static [(&'static str, &'static str)],
    /// Where a row says otherwise here: `<row>` or `<row>=<value>`, the title and the summary, "" for the row's own.
    pub said: &'static [(&'static str, &'static str, &'static str)],
}

const fn page(id: &'static str, title: &'static str, summary: &'static str, sections: &'static [Section]) -> Page {
    Page { id, title, summary, under: "", listed: true, sections }
}

const fn under(
    parent: &'static str,
    id: &'static str,
    title: &'static str,
    summary: &'static str,
    sections: &'static [Section],
) -> Page {
    Page { id, title, summary, under: parent, listed: true, sections }
}

/// A page a row leads to: the row is the result.
const fn by_row(parent: &'static str, id: &'static str, title: &'static str, sections: &'static [Section]) -> Page {
    Page { id, title, summary: "", under: parent, listed: false, sections }
}

const fn section(title: &'static str, rows: &'static [&'static str]) -> Section {
    Section { title, im: "", via: "", rows }
}

const fn of(im: &'static str, title: &'static str, rows: &'static [&'static str]) -> Section {
    Section { title, im, via: "", rows }
}

/// Shown while [keyboard] is the nine keys.
const fn nine_keys(im: &'static str, keyboard: &'static str, rows: &'static [&'static str]) -> Section {
    Section { title: "keyboard_nine", im, via: keyboard, rows }
}

const PINYIN: &str = "engine-pinyin";
const SHUANGPIN: &str = "engine-shuangpin";
const WUBI: &str = "engine-wubi";
const CANGJIE: &str = "engine-cangjie";
const ZIRANMA: &str = "engine-ziranma";
const ERBI: &str = "engine-erbi";
const WUBI_PINYIN: &str = "engine-wubipinyin";
const STROKE: &str = "engine-stroke";
const ENGLISH: &str = "keyboard-us";

const WUBI_ROWS: &[&str] = &["WubiVersion", "Wubi/KeyLabels", "Wubi/AutoSelect", "Wubi/TopOnNext", "Wubi/Hint"];
const CANGJIE_ROWS: &[&str] = &["Cangjie/KeyLabels", "Cangjie/AutoSelect", "Cangjie/TopOnNext", "Cangjie/Hint"];
const ZIRANMA_ROWS: &[&str] = &["Ziranma/AutoSelect", "Ziranma/TopOnNext", "Ziranma/Hint"];
const ERBI_ROWS: &[&str] = &["Erbi/AutoSelect", "Erbi/TopOnNext", "Erbi/Hint"];
const WUBI_PINYIN_ROWS: &[&str] =
    &["WubiVersion", "WubiPinyin/KeyLabels", "WubiPinyin/AutoSelect", "WubiPinyin/TopOnNext", "WubiPinyin/Hint"];

const SHARED_ALL: Section = section(
    "shared_section_all",
    &[
        "key_drawing",
        "stroke_lift",
        "stroke_plain_keys",
        "StrokeSingles",
        "StrokeMode",
        "ToneMode",
        "auto_pairs",
        "addresses",
    ],
);
const SHARED_CHINESE: Section = section(
    "shared_section_chinese",
    &[
        "Prediction",
        "SpacePicksPrediction",
        "double_space",
        "Emoji",
        "Symbols",
        "BuiltInPhrases",
        "ModelLevel",
        "CandidateReading",
    ],
);
const SHARED_PINYIN: Section = section(
    "shared_section_pinyin",
    &["Fuzzy/NG_GN", "LatinWords", "Chaizi", "Abbreviations", "AuxCode", "AuxCodeMode", "aux_code_import", "Fuzzy"],
);
const ADDRESSES: Page = by_row(
    "SharedInput",
    "Addresses",
    "address_suggestions",
    &[section("", &["address_email_suffixes", "address_url_suffixes", "address_remember"])],
);
const T9_LETTERS: Page = by_row("InputMethodList", "T9Letters", "t9_letters", &[]);
const SCHEMES: Page = by_row("InputMethodList", "ShuangpinSchemes", "shuangpin_schemes", &[]);
const SWIPE_MARK_PLACES: Page = by_row("Keys", "SwipeMarkPlaces", "swipe_mark_places", &[]);
const LEARNING_BACKUPS: Page =
    by_row("PinyinDict", "LearningBackups", "learning_backups", &[section("", &["learning_revert"])]);

const WORD_LISTS: Section = section(
    "my_words",
    &[
        "user_words_added",
        "user_words_learned",
        "user_words_blocked",
        "learned_no_predict",
        "learned_pins",
        "learned_demoted",
        "table_blocks",
    ],
);
const WORD_FILES: Page = under(
    "PinyinDict",
    "WordFiles",
    "own_word_files",
    "own_word_files_summary",
    &[section("", &["import_dict", "export_words"])],
);
const BASE_DICTIONARIES: Page = under("PinyinDict", "BaseDictionaries", "layer_base", "", &[]);
const CUSTOM_PHRASES: Page = under("PinyinDict", "PinyinCustomPhrase", "custom_phrases", "custom_phrases_summary", &[]);
const COMMON_WORDS: Page = under("PinyinDict", "CommonWords", "common_words", "common_words_summary", &[]);
const RARE_CHARS: Page =
    under("PinyinDict", "RareChars", "rare_chars", "", &[section("", &["rare/switch", "rare/reset"])]);
const QUICK_PHRASES: Page = under(
    "PinyinDict",
    "QuickPhrase",
    "quick_phrases",
    "own_quick_phrases_summary",
    &[section("", &["quick/new_folder", "quick_phrase_list"])],
);

const SIZE: Section = section(
    "section_size",
    &[
        "keyboard_height_level",
        "keyboard_side_padding_level",
        "keyboard_bottom_padding_level",
        "code_row_style",
        "toolbar_fills_code_row",
        "candidate_text_size",
        "candidate_bar_count",
        "candidate_first_block",
        "pet_above",
    ],
);
const KEY_STYLE: Section = section(
    "section_key_style",
    &["key_border_choice", "key_h_spacing_choice", "key_v_spacing_choice", "key_radius_choice"],
);
const ANIMATION: Section = section("section_animation", &["disable_animation", "keyboard_motion"]);
const SIZE_STYLE: Page = under("Theme", "SizeStyle", "configure_look", "", &[SIZE, KEY_STYLE, ANIMATION]);
const LAYOUTS: &str = "layout_tab";

const KEYS: Page = page(
    "Keys",
    "virtual_keyboard",
    "home_keys_summary",
    &[
        section("section_key_face", &["popup_on_key_press", "letter_case"]),
        section(
            "section_long_press_swipe",
            &["keyboard_long_press_delay_level", "swipe_ways", "swipe_mark_places", "swipe_guard_typing"],
        ),
        section("section_space", &["space_swipe_move_cursor"]),
    ],
);
/// 按键字符和快捷键: the commands' results lead here.
pub const COMMANDS_PAGE: &str = "PopupOverrides";
const POPUP_OVERRIDES: Page = under(
    "Keys",
    COMMANDS_PAGE,
    "long_press_characters",
    "long_press_characters_summary",
    &[section("", &["keys/presets", "keys/flip", "keys/multi", "keys/reset_all"])],
);
const TOOLBAR_BUTTONS: Page = under(
    "Keys",
    "ToolbarButtons",
    "toolbar_buttons",
    "toolbar_buttons_summary",
    &[section("", &["toolbar/reset", "toolbar_expand_button", "toolbar_even_spacing"])],
);
const GESTURES: Page = under(
    "Keys",
    "Gestures",
    "gestures",
    "gestures_summary",
    &[section("", &["two_finger_gestures", "expanded_zones_hint_again"])],
);
const SOUND: Page = page(
    "SoundAndVibration",
    "section_sound_and_vibration",
    "home_sound_summary",
    &[section(
        "",
        &[
            "haptic_on_keypress",
            "vibration_strength_level",
            "sound_on_keypress",
            "key_sound_source",
            "button_sound_volume",
        ],
    )],
);
const CLIPBOARD: Page = page(
    "Clipboard",
    "clipboard_and_emoji",
    "home_clipboard_summary",
    &[section("section_emoji", &["default_emoji_skin_tone"])],
);
const BACKUP: Page = page(
    "Backup",
    "user_data",
    "own_backup_summary",
    &[section("", &["export_user_data", "import_user_data", "restore_undo"])],
);

pub const IOS: Platform = Platform {
    id: "ios",
    pages: &[
        page(
            "InputMethodList",
            "input_methods",
            "home_input_methods_summary",
            &[section("", &["quick_switch_input_methods"])],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-pinyin",
            "im_pinyin",
            "",
            &[
                of(PINYIN, "", &["pinyin_keyboard"]),
                nine_keys(PINYIN, "pinyin_keyboard", &["t9_multi_tap", "t9_letters"]),
            ],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-shuangpin",
            "im_shuangpin",
            "",
            &[
                of(SHUANGPIN, "im_section_scheme", &["ShuangpinProfile", "shuangpin_schemes", "shuangpin_keyboard"]),
                of(SHUANGPIN, "im_section_typing", &["ShuangpinKeysShown", "ShuangpinUnpairedSlips"]),
            ],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-wubi",
            "im_wubi",
            "",
            &[of(WUBI, "", &["table_keyboard_layout"]), of(WUBI, "im_section_typing", WUBI_ROWS)],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-cangjie",
            "im_cangjie",
            "",
            &[of(CANGJIE, "", &["table_keyboard_layout"]), of(CANGJIE, "im_section_typing", CANGJIE_ROWS)],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-ziranma",
            "im_ziranma",
            "",
            &[of(ZIRANMA, "", &["table_keyboard_layout"]), of(ZIRANMA, "im_section_typing", ZIRANMA_ROWS)],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-erbi",
            "im_erbi",
            "",
            &[of(ERBI, "", &["table_keyboard_layout"]), of(ERBI, "im_section_typing", ERBI_ROWS)],
        ),
        under(
            "InputMethodList",
            "InputMethodConfig/engine-wubipinyin",
            "im_wubipinyin",
            "",
            &[of(WUBI_PINYIN, "", &["table_keyboard_layout"]), of(WUBI_PINYIN, "im_section_typing", WUBI_PINYIN_ROWS)],
        ),
        under("InputMethodList", "InputMethodConfig/engine-stroke", "im_stroke", "", &[of(STROKE, "", &[])]),
        under(
            "InputMethodList",
            "InputMethodConfig/keyboard-us",
            "im_english",
            "",
            &[
                of(ENGLISH, "", &["english_keyboard"]),
                nine_keys(ENGLISH, "english_keyboard", &["t9_english_typing", "t9_multi_tap", "t9_letters"]),
                of(ENGLISH, "im_section_typing", &["EnglishSuggest", "EnglishAutoSpace", "english_auto_caps"]),
            ],
        ),
        T9_LETTERS,
        SCHEMES,
        page("SharedInput", "shared_input", "home_shared_input_summary", &[SHARED_ALL, SHARED_CHINESE, SHARED_PINYIN]),
        ADDRESSES,
        page(
            "PinyinDict",
            "word_packs",
            "home_words_summary",
            &[
                section("", &["learning.use_habits", "learning.auto_backup"]),
                WORD_LISTS,
                section("my_words", &["learning_clear_learned"]),
                section("", &["learning_backups"]),
            ],
        ),
        WORD_FILES,
        BASE_DICTIONARIES,
        LEARNING_BACKUPS,
        CUSTOM_PHRASES,
        COMMON_WORDS,
        RARE_CHARS,
        QUICK_PHRASES,
        page(
            "Theme",
            "theme_and_size",
            "own_look_summary",
            &[section("theme", &["follow_system_dark_mode", "light_mode_theme", "dark_mode_theme"])],
        ),
        SIZE_STYLE,
        page("Layouts", LAYOUTS, "", &[]),
        KEYS,
        POPUP_OVERRIDES,
        SWIPE_MARK_PLACES,
        TOOLBAR_BUTTONS,
        GESTURES,
        SOUND,
        CLIPBOARD,
        under(
            "Clipboard",
            "ClipboardHistory",
            "clipboard",
            "",
            &[section(
                "",
                &["clipboard_enable", "clipboard_limit", "clipboard_move_used_first", "clipboard_return_after_paste"],
            )],
        ),
        BACKUP,
        page(
            "About",
            "about",
            "",
            &[section("", &["help", "privacy_policy", "open_source_licenses", "source_code", "own_feedback"])],
        ),
    ],
    without: &[
        // its table is not in the iPhone's pack
        ("AuxCode", "Moran"),
        // no navigation bar's room under an iPhone's keyboard to give back
        ("keyboard_bottom_padding_level", "flush"),
        ("code_row_style", "InField"),
    ],
    said: &[
        ("quick_switch_input_methods", "", "own_quick_switch_summary"),
        ("Cangjie/KeyLabels", "im_wubi_key_labels", ""),
        // every iPhone the app runs on is one
        ("ModelLevel=Auto", "own_level_auto_high", ""),
        ("code_row_style=Embedded", "own_code_row_taller", ""),
        ("code_row_style=Floating", "own_code_row_thinner", ""),
        ("pet_above", "own_pet_side", "own_pet_side_summary"),
    ],
};

pub const OHOS: Platform = Platform {
    id: "ohos",
    pages: &[
        // one page for every input method's rows, the list a page of its own
        page(
            "InputMethodConfig",
            "input_methods",
            "home_input_methods_summary",
            &[
                of(PINYIN, "im_pinyin", &["pinyin_keyboard"]),
                section("keyboard_nine", &["t9_multi_tap", "t9_english_typing", "t9_letters"]),
                of(
                    SHUANGPIN,
                    "im_shuangpin",
                    &[
                        "shuangpin_keyboard",
                        "ShuangpinProfile",
                        "shuangpin_schemes",
                        "ShuangpinKeysShown",
                        "ShuangpinUnpairedSlips",
                    ],
                ),
                section("", &["table_keyboard_layout"]),
                of(WUBI, "im_wubi", WUBI_ROWS),
                of(CANGJIE, "im_cangjie", CANGJIE_ROWS),
                of(ZIRANMA, "im_ziranma", ZIRANMA_ROWS),
                of(ERBI, "im_erbi", ERBI_ROWS),
                of(WUBI_PINYIN, "im_wubipinyin", WUBI_PINYIN_ROWS),
                section("im_english", &["english_keyboard"]),
                of(
                    ENGLISH,
                    "im_english",
                    &["EnglishSuggest", "EnglishAutoSpace", "english_auto_caps", "english_words"],
                ),
            ],
        ),
        by_row(
            "InputMethodConfig",
            "InputMethodList",
            "input_methods",
            &[section("", &["quick_switch_input_methods"])],
        ),
        by_row("InputMethodConfig", "T9Letters", "t9_letters", &[]),
        by_row("InputMethodConfig", "ShuangpinSchemes", "shuangpin_schemes", &[]),
        page(
            "SharedInput",
            "shared_input",
            "home_shared_input_summary",
            &[SHARED_ALL, section("learning_kind_handwriting", &["handwriting_pause"]), SHARED_CHINESE, SHARED_PINYIN],
        ),
        ADDRESSES,
        page(
            "PinyinDict",
            "word_packs",
            "home_words_summary",
            &[
                WORD_LISTS,
                section("my_words", &["english_words"]),
                section(
                    "",
                    &["learning.use_habits", "learning_clear_learned", "learning.auto_backup", "learning_backups"],
                ),
            ],
        ),
        by_row("PinyinDict", "EnglishWords", "english_words", &[]),
        WORD_FILES,
        BASE_DICTIONARIES,
        LEARNING_BACKUPS,
        CUSTOM_PHRASES,
        COMMON_WORDS,
        RARE_CHARS,
        QUICK_PHRASES,
        page(
            "Theme",
            "theme_and_size",
            "own_look_summary",
            &[
                section("", &["follow_system_dark_mode"]),
                section("", &["split_dock", "wide_side", "floating_handle", "always_show_floating_handle"]),
            ],
        ),
        under("Theme", "Themes", "theme", "", &[]),
        SIZE_STYLE,
        under("Theme", "Layouts", LAYOUTS, "", &[]),
        KEYS,
        POPUP_OVERRIDES,
        SWIPE_MARK_PLACES,
        TOOLBAR_BUTTONS,
        GESTURES,
        page(
            "Voice",
            "voice_settings",
            "home_voice_summary",
            &[
                section("", &["voice_engine"]),
                section(
                    "section_voice_talk",
                    &["voice_how_to_talk", "voice_pause_playback", "voice_sensitivity", "voice_sensitivity_test"],
                ),
                section("section_voice_text", &["voice_end_mark", "voice_marks_as_spaces"]),
            ],
        ),
        under(
            "Voice",
            "VoiceWriting",
            "voice_writing",
            "voice_writing_summary",
            &[section("", &["voice_unit_symbols"])],
        ),
        SOUND,
        CLIPBOARD,
        under(
            "Clipboard",
            "ClipboardHistory",
            "clipboard",
            "",
            &[section(
                "",
                &[
                    "clipboard_enable",
                    "clipboard_limit",
                    "clipboard_move_used_first",
                    "clipboard_suggestion",
                    "clipboard_return_after_paste",
                    "clipboard_clear_urls",
                ],
            )],
        ),
        page(
            "HardwareKeyboard",
            "hardware_keyboard",
            "home_hardware_summary",
            &[section(
                "",
                &[
                    "show_candidates_window",
                    "hardware_switch_shortcuts",
                    "candidates_window_orientation",
                    "candidates_window_font_size",
                    "PageSize",
                ],
            )],
        ),
        BACKUP,
        page(
            "About",
            "about",
            "",
            &[section("", &["help", "privacy_policy", "open_source_licenses", "source_code", "own_diagnostics"])],
        ),
    ],
    without: &[],
    said: &[
        ("pinyin_keyboard", "own_pinyin_keyboard", ""),
        ("shuangpin_keyboard", "own_shuangpin_keyboard", ""),
        ("english_keyboard", "own_english_keyboard", ""),
        ("table_keyboard_layout", "own_table_keyboard", ""),
    ],
};

pub const PLATFORMS: [&Platform; 2] = [&IOS, &OHOS];
