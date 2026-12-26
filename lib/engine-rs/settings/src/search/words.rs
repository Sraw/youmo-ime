//! What the table's names say: `words.tsv`, copied from Android's strings.xml by the test below, and `own_words.tsv`,
//! what Android has no string for.

use std::collections::HashMap;
use std::sync::LazyLock;

const ANDROIDS: &str = include_str!("words.tsv");
const OWN: &str = include_str!("own_words.tsv");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Chinese,
    English,
}

static WORDS: LazyLock<HashMap<&str, [String; 2]>> = LazyLock::new(|| {
    let lines = ANDROIDS.lines().chain(OWN.lines()).filter(|l| !l.starts_with('#'));
    lines
        .map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().unwrap_or_default();
            (name, [0, 1].map(|_| fields.next().unwrap_or_default().replace("\\n", "\n")))
        })
        .collect()
});

/// [name]'s text, "" for "" and for one there is none of (a test holds that the tables name none such); one after `=` is
/// itself.
pub fn word(name: &'static str, language: Language) -> &'static str {
    match name.strip_prefix('=') {
        Some(said) => said,
        None => WORDS.get(name).map_or("", |w| w[language as usize].as_str()),
    }
}

/// A string array's items.
pub fn list(name: &'static str, language: Language) -> impl Iterator<Item = &'static str> {
    word(name, language).split('|').filter(|w| !w.is_empty())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use super::super::pages::PLATFORMS;
    use super::super::rows::{COMMANDS, KEYWORDS, MORE_KEYWORDS, ROWS, STROKES};
    use super::*;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).unwrap().to_path_buf()
    }

    fn unescaped(s: &str) -> String {
        let s = s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            match c {
                // as words.tsv writes it
                '\\' => match chars.next() {
                    Some('n') => out.push_str("\\n"),
                    Some(c) => out.push(c),
                    None => {}
                },
                '\t' | '\n' => out.push(' '),
                c => out.push(c),
            }
        }
        out.trim().to_string()
    }

    /// Android's `<string>`s and `<string-array>`s of one language, by name.
    fn strings(dir: &str) -> BTreeMap<String, String> {
        let mut out = BTreeMap::new();
        for file in std::fs::read_dir(repo().join("app/src/main/res").join(dir)).unwrap() {
            let file = file.unwrap().path();
            let name = file.file_name().unwrap().to_str().unwrap();
            if !name.ends_with(".xml") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let mut elements = |open: &str, close: &str, read: &dyn Fn(&str) -> String| {
                for element in text.split(open).skip(1) {
                    let (name, rest) = element.split_once('"').unwrap();
                    let Some((_, rest)) = rest.split_once('>') else { continue };
                    out.insert(name.to_string(), read(rest.split(close).next().unwrap()));
                }
            };
            elements("<string name=\"", "</string>", &unescaped);
            elements("<string-array name=\"", "</string-array>", &|items| {
                let items = items.split("<item>").skip(1).map(|i| unescaped(i.split("</item>").next().unwrap()));
                items.collect::<Vec<_>>().join("|")
            });
        }
        out
    }

    /// Every name the tables say something by, but a choice's own text.
    fn named() -> BTreeSet<&'static str> {
        let mut names: BTreeSet<&str> = super::super::index::NAMES.into_iter().collect();
        for r in ROWS {
            names.extend([r.title, r.summary]);
            names.extend(r.choices.iter().map(|c| c.1));
        }
        for p in PLATFORMS {
            names.extend(p.said.iter().flat_map(|s| [s.1, s.2]).chain([p.hint]));
            names.extend(p.in_bar.iter().map(|r| r.1));
            for page in p.pages {
                names.extend([page.title, page.summary]);
                names.extend(page.sections.iter().map(|s| s.title));
            }
        }
        names.extend(COMMANDS.iter().map(|c| c.1).chain([STROKES.1]));
        names.extend(KEYWORDS.iter().chain(MORE_KEYWORDS).map(|k| k.1));
        names.extend(crate::guide::intros::words());
        names.into_iter().filter(|n| !n.is_empty() && !n.starts_with('=')).collect()
    }

    /// `PARITY_RECORD=1` writes words.tsv anew.
    #[test]
    fn the_words_are_androids() {
        let (zh, en) = (strings("values-zh-rCN"), strings("values"));
        let mut lines = vec![
            "# Android's strings that settings search and the guide say: name, Chinese, English. \
             Written by PARITY_RECORD=1 cargo test -p youmo-settings the_words_are_androids"
                .to_string(),
        ];
        let mut none = Vec::new();
        for name in named().into_iter().filter(|n| !n.starts_with("own_")) {
            match (zh.get(name), en.get(name)) {
                (Some(zh), Some(en)) => lines.push(format!("{name}\t{zh}\t{en}")),
                _ => none.push(name),
            }
        }
        assert!(none.is_empty(), "no such string of Android's: {none:?}");
        let now = lines.join("\n") + "\n";
        if std::env::var_os("PARITY_RECORD").is_some() {
            std::fs::write(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/search/words.tsv"), &now).unwrap();
            return;
        }
        let wrong: Vec<_> = now.lines().filter(|l| !ANDROIDS.lines().any(|o| o == *l)).collect();
        let gone: Vec<_> = ANDROIDS.lines().filter(|l| !now.lines().any(|o| o == *l)).collect();
        assert!(
            wrong.is_empty() && gone.is_empty(),
            "words.tsv is stale (see its first line): {wrong:?}, not {gone:?}"
        );
    }

    #[test]
    fn own_words_are_used_and_said_in_both_languages() {
        let named = named();
        for line in OWN.lines().filter(|l| !l.starts_with('#')) {
            let fields: Vec<_> = line.split('\t').collect();
            assert!(fields.len() == 3 && fields.iter().all(|f| !f.is_empty()), "{line}");
            assert!(fields[0].starts_with("own_"), "{line}");
            assert!(named.contains(fields[0]), "{} is said nowhere", fields[0]);
        }
        let none: Vec<_> = named.into_iter().filter(|n| word(n, Language::Chinese).is_empty()).collect();
        assert!(none.is_empty(), "words nobody wrote: {none:?}");
    }
}
