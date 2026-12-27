//! fcitx's `conf/androidengine.conf` options as `EngineOptions` declares them, by path (`Fuzzy/L_N`); a table's group by
//! its name (`Wubi/Hint`). EngineOptionsSchemaTest holds them so. Which input method's page shows which stays the host's.

use crate::schema::{Check, EVERY, Kind, SettingDef, Store, TextRule, Value};

fn option(key: &'static str, kind: Kind, default: Value) -> SettingDef {
    SettingDef {
        key,
        store: Store::Engine,
        kind,
        default: Some(default),
        page: "",
        section: "",
        enabled_when: None,
        disabled_note: "",
        shown_when: None,
        via: "",
        renamed_from: &[],
        local: false,
        platforms: EVERY,
    }
}

fn text(s: &str) -> Value {
    Value::Text(s.to_string())
}

pub(crate) fn all() -> Vec<SettingDef> {
    vec![
        option("ShuangpinProfile", Kind::Text(TextRule::Checked(Check::Scheme)), text("Xiaohe")),
        option("PageSize", Kind::Int { min: 3, max: 10, step: 1 }, Value::Int(7)),
        option("Prediction", Kind::Bool, Value::Bool(true)),
        option("SpacePicksPrediction", Kind::Bool, Value::Bool(false)),
        option("Emoji", Kind::Bool, Value::Bool(true)),
        option("Symbols", Kind::Bool, Value::Bool(false)),
        option("Chaizi", Kind::Bool, Value::Bool(true)),
        option("BuiltInPhrases", Kind::Bool, Value::Bool(true)),
        option("ModelLevel", Kind::Choice(vec!["Auto", "Low", "Medium", "High"]), text("Auto")),
        option("LatinWords", Kind::Bool, Value::Bool(true)),
        option("Fuzzy/NG_GN", Kind::Bool, Value::Bool(true)),
        option("Fuzzy/KEY_TWICE", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/KEY_MISSED", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/KEYS_SWAPPED", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/V_U", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/AN_ANG", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/EN_ENG", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/IAN_IANG", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/IN_ING", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/U_OU", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/UAN_UANG", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/C_CH", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/F_H", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/L_N", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/L_R", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/S_SH", Kind::Bool, Value::Bool(false)),
        option("Fuzzy/Z_ZH", Kind::Bool, Value::Bool(false)),
        option("EnglishSuggest", Kind::Bool, Value::Bool(true)),
        option("EnglishAutoSpace", Kind::Bool, Value::Bool(true)),
        option("CandidateReading", Kind::Choice(vec!["Off", "Pinyin", "Zhuyin"]), text("Off")),
        option("ShuangpinKeysShown", Kind::Bool, Value::Bool(false)),
        option("WubiVersion", Kind::Choice(vec!["86", "98"]), text("86")),
        option("Wubi/AutoSelect", Kind::Bool, Value::Bool(true)),
        option("Wubi/TopOnNext", Kind::Bool, Value::Bool(true)),
        option("Wubi/Sentence", Kind::Bool, Value::Bool(false)),
        option("Wubi/Hint", Kind::Bool, Value::Bool(true)),
        // a table's OrderPolicy is 0.7.3's 调频, on no page now: a phone's and an old backup's, for the engine to move the old
        // firsts by
        option("Wubi/OrderPolicy", Kind::Choice(vec!["No", "Freq", "Fast"]), text("No")),
        option("Wubi/KeyLabels", Kind::Choice(vec!["None", "Names", "Roots"]), text("None")),
        option("Cangjie/AutoSelect", Kind::Bool, Value::Bool(true)),
        option("Cangjie/TopOnNext", Kind::Bool, Value::Bool(true)),
        option("Cangjie/Hint", Kind::Bool, Value::Bool(false)),
        option("Cangjie/OrderPolicy", Kind::Choice(vec!["No", "Freq", "Fast"]), text("No")),
        option("Cangjie/KeyLabels", Kind::Choice(vec!["None", "Names", "Roots"]), text("Names")),
        option("Ziranma/AutoSelect", Kind::Bool, Value::Bool(true)),
        option("Ziranma/TopOnNext", Kind::Bool, Value::Bool(true)),
        option("Ziranma/Hint", Kind::Bool, Value::Bool(true)),
        option("Ziranma/OrderPolicy", Kind::Choice(vec!["No", "Freq", "Fast"]), text("No")),
        option("Erbi/AutoSelect", Kind::Bool, Value::Bool(true)),
        option("Erbi/TopOnNext", Kind::Bool, Value::Bool(true)),
        option("Erbi/Hint", Kind::Bool, Value::Bool(false)),
        option("Erbi/OrderPolicy", Kind::Choice(vec!["No", "Freq", "Fast"]), text("No")),
        option("WubiPinyin/AutoSelect", Kind::Bool, Value::Bool(true)),
        option("WubiPinyin/TopOnNext", Kind::Bool, Value::Bool(true)),
        option("WubiPinyin/Sentence", Kind::Bool, Value::Bool(false)),
        option("WubiPinyin/Hint", Kind::Bool, Value::Bool(true)),
        option("WubiPinyin/OrderPolicy", Kind::Choice(vec!["No", "Freq", "Fast"]), text("No")),
        option("WubiPinyin/KeyLabels", Kind::Choice(vec!["None", "Names", "Roots"]), text("None")),
        option("Stroke/OrderPolicy", Kind::Choice(vec!["No", "Freq", "Fast"]), text("Freq")),
    ]
}
