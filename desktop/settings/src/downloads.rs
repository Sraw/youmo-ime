//! Where the packs are downloaded, by the user's own browser: this program connects to nothing. The page names one of
//! these and can have no other address opened.

use serde_json::{Value as Json, json};

/// By the names the page has them by; the addresses are the phones' (Const.kt).
pub const PAGES: [(&str, &str); 2] = [
    ("github", "https://github.com/Sraw/youmo-ime/releases"),
    (
        "123",
        "https://4007097880.share.123pan.cn/123pan/Vmwowh-FpFth?pwd=PUiB#",
    ),
];

/// The answer to the page. Where `open` cannot, it has the address, for the user to copy.
pub fn open(from: &str, open: impl FnOnce(&str) -> Result<(), String>) -> Json {
    let Some((_, at)) = PAGES.into_iter().find(|(name, _)| *name == from) else {
        return json!({"error": "failed", "why": "no such page"});
    };
    match open(at) {
        Ok(()) => json!({}),
        Err(why) => json!({"error": "browser", "at": at, "why": why}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened(from: &str) -> (Json, Vec<String>) {
        let mut all = Vec::new();
        let answer = open(from, |at| {
            all.push(at.to_owned());
            Ok(())
        });
        (answer, all)
    }

    #[test]
    fn the_two_pages_are_the_phones_and_nothing_else_is_opened() {
        let app =
            include_str!("../../../app/src/main/java/org/fcitx/fcitx5/android/utils/Const.kt");
        let named = |name: &str| {
            let line = app
                .lines()
                .find(|l| l.contains(&format!("val {name} = ")))
                .unwrap();
            line.split('"').nth(1).unwrap().to_owned()
        };
        let releases = named("releasesUrl").replace("$githubRepo", &named("githubRepo"));
        assert_eq!(opened("github"), (json!({}), vec![releases]));
        assert_eq!(opened("123"), (json!({}), vec![named("packsShareUrl")]));
        for other in [
            "",
            "GitHub",
            "https://example.com/",
            "file:///etc/passwd",
            "cmd.exe",
        ] {
            let (answer, all) = opened(other);
            assert_eq!(
                (&answer["error"], all.len()),
                (&json!("failed"), 0),
                "{other}"
            );
        }
    }

    #[test]
    fn where_no_browser_opens_the_page_is_told_the_address() {
        for (from, at) in PAGES {
            let answer = open(from, |_| Err("none".into()));
            assert_eq!(answer, json!({"error": "browser", "at": at, "why": "none"}));
        }
    }
}
