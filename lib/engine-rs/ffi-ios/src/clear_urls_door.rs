//! ClearURLs for the keyboard's 最近: a link copied goes into the history without its tracking parameters, as
//! Android's `ClipboardManager.transform`; the system pasteboard is left as it is.

use std::sync::OnceLock;
use youmo_kept::clear_urls::{ClearUrls, is_url};

// compiling the providers' patterns takes a while: once a process, on the first link
static RULES: OnceLock<Option<ClearUrls>> = OnceLock::new();

/// [text] with its link cleaned by the rules in the file at [rules]; as it is where it is no link or the rules do not
/// read.
#[uniffi::export]
pub fn clear_urls(text: String, rules: String) -> String {
    if !is_url(&text) {
        return text;
    }
    let cleaner = RULES.get_or_init(|| std::fs::read_to_string(&rules).ok().and_then(|r| ClearUrls::new(&r).ok()));
    match cleaner {
        Some(c) => c.transform(&text),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tracked_link_is_cleaned_and_other_text_kept() {
        let rules = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/src/main/res/raw/clearurls_rules.json");
        let link = "https://www.google.com/search?q=youmo&utm_source=x";
        assert_eq!(clear_urls(link.into(), rules.into()), "https://www.google.com/search?q=youmo");
        assert_eq!(clear_urls("你好 utm_source".into(), rules.into()), "你好 utm_source");
    }
}
