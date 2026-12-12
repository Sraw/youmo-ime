//! ClearURLs for the keyboard's 最近: a link copied goes into the history without its tracking parameters, as
//! Android's `ClipboardManager.transform`; what is pasted, and the system pasteboard, stay as they are.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use std::sync::OnceLock;
use youmo_kept::clear_urls::{ClearUrls, is_url};

// compiling the providers' patterns takes a while: once a process, on the first link
static RULES: OnceLock<Option<ClearUrls>> = OnceLock::new();

/// [text] with its link cleaned by [rules] (Android's `clearurls_rules.json`, a rawfile of the HAP's, read once); as it
/// is where it is no link or the rules do not read.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn clear_urls(text: String, rules: String) -> String {
    // none given (the resources not there yet): tried again next time
    if !is_url(&text) || rules.is_empty() && RULES.get().is_none() {
        return text;
    }
    match RULES.get_or_init(|| ClearUrls::new(&rules).ok()) {
        Some(c) => c.transform(&text),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracked_link_is_cleaned_and_other_text_kept() {
        let rules = include_str!("../../../../app/src/main/res/raw/clearurls_rules.json");
        let link = "https://www.google.com/search?q=youmo&utm_source=x";
        assert_eq!(clear_urls(link.into(), rules.into()), "https://www.google.com/search?q=youmo");
        assert_eq!(clear_urls("你好 utm_source".into(), String::new()), "你好 utm_source");
    }
}
