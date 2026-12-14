//! The built-in layouts and themes, the files themselves (as the app's and the page's are).

/// By file name without `.xml`.
pub const LAYOUTS: [(&str, &str); 19] = [
    ("emoji-search", include_str!("../../../keyboard-scene/src/commonMain/layouts/emoji-search.xml")),
    ("emoji", include_str!("../../../keyboard-scene/src/commonMain/layouts/emoji.xml")),
    ("emoticon", include_str!("../../../keyboard-scene/src/commonMain/layouts/emoticon.xml")),
    ("expanded-bottom", include_str!("../../../keyboard-scene/src/commonMain/layouts/expanded-bottom.xml")),
    ("expanded-side", include_str!("../../../keyboard-scene/src/commonMain/layouts/expanded-side.xml")),
    ("grouped-bottom", include_str!("../../../keyboard-scene/src/commonMain/layouts/grouped-bottom.xml")),
    ("k14", include_str!("../../../keyboard-scene/src/commonMain/layouts/k14.xml")),
    ("k18", include_str!("../../../keyboard-scene/src/commonMain/layouts/k18.xml")),
    ("luan17", include_str!("../../../keyboard-scene/src/commonMain/layouts/luan17.xml")),
    ("nine", include_str!("../../../keyboard-scene/src/commonMain/layouts/nine.xml")),
    ("number-row", include_str!("../../../keyboard-scene/src/commonMain/layouts/number-row.xml")),
    ("number", include_str!("../../../keyboard-scene/src/commonMain/layouts/number.xml")),
    ("qwerty", include_str!("../../../keyboard-scene/src/commonMain/layouts/qwerty.xml")),
    ("stroke", include_str!("../../../keyboard-scene/src/commonMain/layouts/stroke.xml")),
    ("symbols", include_str!("../../../keyboard-scene/src/commonMain/layouts/symbols.xml")),
    ("wide-columns", include_str!("../../../keyboard-scene/src/commonMain/layouts/wide-columns.xml")),
    ("wide-pad", include_str!("../../../keyboard-scene/src/commonMain/layouts/wide-pad.xml")),
    ("zhuyin-nine", include_str!("../../../keyboard-scene/src/commonMain/layouts/zhuyin-nine.xml")),
    ("zhuyin", include_str!("../../../keyboard-scene/src/commonMain/layouts/zhuyin.xml")),
];

pub const THEMES: [(&str, &str); 7] = [
    ("amoled-black", include_str!("../../../keyboard-scene/src/commonMain/themes/amoled-black.xml")),
    ("deep-blue", include_str!("../../../keyboard-scene/src/commonMain/themes/deep-blue.xml")),
    ("material", include_str!("../../../keyboard-scene/src/commonMain/themes/material.xml")),
    ("monet", include_str!("../../../keyboard-scene/src/commonMain/themes/monet.xml")),
    ("monokai", include_str!("../../../keyboard-scene/src/commonMain/themes/monokai.xml")),
    ("nord", include_str!("../../../keyboard-scene/src/commonMain/themes/nord.xml")),
    ("pixel", include_str!("../../../keyboard-scene/src/commonMain/themes/pixel.xml")),
];

pub fn layout(name: &str) -> Option<&'static str> {
    LAYOUTS.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}

pub fn theme(name: &str) -> Option<&'static str> {
    THEMES.iter().find(|(n, _)| *n == name).map(|(_, t)| *t)
}
