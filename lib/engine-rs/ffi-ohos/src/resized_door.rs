//! A fold, an unfold or a turn under the keyboard: board's `resized` rule. IME Kit's attribute has no field id nor name,
//! so a field is its app, its pattern and Return's kind for `ContextMemory::field`'s id and kind, its ability and
//! capitalize mode for the name (the app's other window, a name field's words capitalized), its placeholder the hint.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::memory::ContextMemory;
#[cfg(any(target_env = "ohos", test))]
use youmo_board::resized::Kept;
use youmo_board::resized::Start;

/// How long after a resize an app may take to start its same field again (Android's).
pub const KEPT_MS: i64 = 2000;

pub fn field_key(app: &str, pattern: i32, enter: i32, placeholder: &str, ability: &str, capitalize: i32) -> String {
    let some = |s: &str| (!s.is_empty()).then_some(s.to_string());
    let name = format!("{ability}/{capitalize}");
    ContextMemory::field(some(app).as_deref(), enter, pattern, Some(&name), some(placeholder).as_deref())
}

pub fn start_name(s: Start) -> &'static str {
    match s {
        Start::Keep => "keep",
        Start::Drop => "drop",
        Start::None => "",
    }
}

/// The keyboard's thread alone.
#[cfg(target_env = "ohos")]
#[napi]
pub struct ResizeKept(Kept);

#[cfg(target_env = "ohos")]
#[napi]
impl ResizeKept {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        ResizeKept(Kept::new(KEPT_MS))
    }

    /// Resized in [field] (`resizeField`'s, none: no field) at [now] ms; [composing]: the engine holds code for it.
    #[napi(catch_unwind)]
    pub fn resized(&mut self, field: Option<String>, composing: bool, now: f64) {
        self.0.resized(field, composing, now as i64);
    }

    /// At `inputStop`: true where the code is kept (the engine's leaving left out).
    #[napi(catch_unwind)]
    pub fn finishing(&mut self, now: f64) -> bool {
        self.0.finishing(now as i64)
    }

    /// At `inputStart`: `keep` (the same field: its code stays), `drop` (another: what a stop left out is done now) or "".
    #[napi(catch_unwind)]
    pub fn started(&mut self, field: Option<String>, now: f64) -> String {
        start_name(self.0.started(field.as_deref(), now as i64)).into()
    }
}

#[cfg(target_env = "ohos")]
#[napi(catch_unwind)]
pub fn resize_field(
    app: String,
    pattern: i32,
    enter: i32,
    placeholder: String,
    ability: String,
    capitalize: i32,
) -> String {
    field_key(&app, pattern, enter, &placeholder, &ability, capitalize)
}

#[cfg(test)]
mod tests {
    use super::*;

    // a page's fields: the same app and pattern, told apart by their placeholders
    #[test]
    fn the_same_field_is_kept_through_a_fold_another_drops_the_code() {
        let field = |pattern, placeholder| field_key("com.example.browser", pattern, 3, placeholder, "EntryAbility", 0);
        let search = field(0, "搜索");
        let mut kept = Kept::new(KEPT_MS);
        kept.resized(Some(search.clone()), true, 0);
        assert!(kept.finishing(300));
        assert_eq!("keep", start_name(kept.started(Some(&field(0, "搜索")), 320)));
        kept.resized(Some(search.clone()), true, 1000);
        assert!(kept.finishing(1300));
        assert_eq!("drop", start_name(kept.started(Some(&field(0, "姓名")), 1320)));
        kept.resized(Some(search), true, 5000);
        assert!(kept.finishing(5300));
        assert_eq!("drop", start_name(kept.started(Some(&field(9, "搜索")), 5320)));
        // only Return's kind differs
        kept.resized(Some(field(0, "搜索")), true, 9000);
        assert!(kept.finishing(9300));
        let other_enter = field_key("com.example.browser", 0, 9, "搜索", "EntryAbility", 0);
        assert_eq!("drop", start_name(kept.started(Some(&other_enter), 9320)));
        assert_ne!(field_key("", 0, 0, "", "", 0), field_key("a", 0, 0, "", "", 0));
    }

    // the same app's other ability, or a field capitalizing its words (a name's) where the other does not
    #[test]
    fn the_ability_and_the_capitalize_mode_tell_fields_apart() {
        let search = field_key("com.example.browser", 0, 3, "搜索", "EntryAbility", 0);
        let mut kept = Kept::new(KEPT_MS);
        for other in [
            field_key("com.example.browser", 0, 3, "搜索", "PopupAbility", 0),
            field_key("com.example.browser", 0, 3, "搜索", "EntryAbility", 2),
        ] {
            kept.resized(Some(search.clone()), true, 0);
            assert!(kept.finishing(300));
            assert_eq!("drop", start_name(kept.started(Some(&other), 320)), "{other}");
        }
    }
}
