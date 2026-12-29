//! Settings search (Kotlin: ime-core `ui.search.SettingsSearch`): every query word in a setting's title, other names,
//! summary or page path; ranked exact title, title prefix, all words in the title, in another name, the rest.

pub mod index;
pub mod pages;
pub mod rows;
pub mod words;

use std::collections::{HashMap, HashSet};

/// A page, a setting on it, one choice of a list, a command a key's swipe can run (`SettingsSearch.Kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Page,
    Setting,
    Value,
    Command,
}

/// `SettingsSearch.Entry`; [target] is what opening it needs, the platform's.
#[derive(Clone, Debug)]
pub struct Entry<T> {
    pub title: String,
    pub summary: String,
    pub path: Vec<String>,
    pub target: T,
    pub id: String,
    pub kind: Kind,
    pub keywords: Vec<String>,
    pub demoted: bool,
}

/// [alias]: the other name it was found by.
#[derive(Clone, Debug)]
pub struct Found<'a, T> {
    pub entry: &'a Entry<T>,
    pub alias: Option<&'a str>,
}

struct Indexed<T> {
    entry: Entry<T>,
    order: usize,
    title: String,
    keywords: Vec<String>,
    rest: String,
    length: usize,
}

impl<T> Indexed<T> {
    fn has(&self, term: &str) -> bool {
        self.title.contains(term) || self.keywords.iter().any(|k| k.contains(term)) || self.rest.contains(term)
    }

    fn own_name(&self, term: &str) -> bool {
        self.title.contains(term) || self.keywords.iter().any(|k| k.contains(term))
    }
}

pub struct SettingsSearch<T> {
    entries: Vec<Indexed<T>>,
}

const LIMIT: usize = 50;
const EXACT: u8 = 0;
const START: u8 = 1;
const TITLE: u8 = 2;
const KEYWORD: u8 = 3;
const ELSEWHERE: u8 = 4;

impl<T> SettingsSearch<T> {
    pub fn new(entries: Vec<Entry<T>>) -> Self {
        let mut seen = HashSet::new();
        let mut kept = Vec::new();
        for e in entries.into_iter().filter(|e| !e.title.trim().is_empty()) {
            // a setting reached twice (a page under two others) offered once
            let id = if e.id.is_empty() { format!("{}\n[{}]", e.title, e.path.join(", ")) } else { e.id.clone() };
            if seen.insert(id) {
                let order = kept.len();
                kept.push(Indexed {
                    title: norm(&e.title),
                    keywords: e.keywords.iter().map(|k| norm(k)).filter(|k| !k.is_empty()).collect(),
                    rest: norm(&format!("{}\n{}", e.summary, e.path.join(" "))),
                    length: e.title.chars().count(),
                    order,
                    entry: e,
                });
            }
        }
        SettingsSearch { entries: kept }
    }

    pub fn find(&self, query: &str) -> Vec<Found<'_, T>> {
        self.find_some(query, LIMIT)
    }

    pub fn all(&self) -> Vec<Found<'_, T>> {
        self.entries.iter().map(|e| Found { entry: &e.entry, alias: None }).collect()
    }

    pub fn find_some(&self, query: &str, limit: usize) -> Vec<Found<'_, T>> {
        let normed = norm(query);
        let terms: Vec<&str> = normed.split(is_space).filter(|t| !t.is_empty()).collect();
        if terms.is_empty() {
            return Vec::new();
        }
        let whole = terms.join(" ");
        let mut hits: Vec<(&Indexed<T>, u8, Option<&str>, usize)> = self
            .entries
            .iter()
            .filter_map(|e| rank(e, &terms, &whole).map(|(tier, alias)| (e, tier, alias, 0)))
            .collect();
        // same-named entries of a tier kept together where the first of them stands
        let mut first: HashMap<(u8, &str), usize> = HashMap::new();
        for (e, tier, _, _) in &hits {
            let at = first.entry((*tier, e.entry.title.as_str())).or_insert(e.order);
            *at = (*at).min(e.order);
        }
        for hit in &mut hits {
            hit.3 = first[&(hit.1, hit.0.entry.title.as_str())];
        }
        hits.sort_by_key(|(e, tier, _, namesakes)| (*tier, e.length, *namesakes, e.entry.kind != Kind::Page, e.order));
        hits.into_iter()
            .take(limit)
            .map(|(e, _, alias, _)| Found {
                entry: &e.entry,
                alias: alias.map(|a| e.entry.keywords.iter().find(|k| norm(k) == a).map(String::as_str).unwrap_or(a)),
            })
            .collect()
    }
}

fn rank<'a, T>(e: &'a Indexed<T>, terms: &[&str], whole: &str) -> Option<(u8, Option<&'a str>)> {
    if !terms.iter().all(|t| e.has(t)) {
        return None;
    }
    if e.entry.kind == Kind::Value && !terms.iter().any(|t| e.own_name(t)) {
        return None;
    }
    let (tier, alias) = if e.title == whole {
        (EXACT, None)
    } else if e.title.starts_with(whole) {
        (START, None)
    } else if let Some(k) = e.keywords.iter().find(|k| k.as_str() == whole) {
        (START, Some(k.as_str()))
    } else if terms.iter().all(|t| e.title.contains(t)) {
        (TITLE, None)
    } else if terms.iter().all(|t| e.keywords.iter().any(|k| k.contains(t))) {
        (KEYWORD, e.keywords.iter().find(|k| terms.iter().any(|t| k.contains(t))).map(String::as_str))
    } else {
        (ELSEWHERE, None)
    };
    Some(if e.entry.demoted { ((tier + 1).min(ELSEWHERE), alias) } else { (tier, alias) })
}

/// Kotlin's `[\s\p{Z}]`: ASCII white space (Java's `\s`) and the Unicode separators.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
        || matches!(
            c,
            '\u{a0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
        )
}

/// NFKC's width forms (full-width ASCII and the ideographic space as half-width), then lower case in no locale's way.
/// Kotlin applies the whole of NFKC; the rest of it (①, ㈠, ligatures) is not in any setting's words.
pub fn norm(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            '\u{3000}' => ' ',
            c => c,
        })
        .collect::<String>()
        .to_lowercase()
}

/// `isWorthAValue`: not one Han character, two Latin letters or a number (关, 高, Up, 1.5), which would find a choice
/// on every list.
pub fn is_worth_a_value(label: &str) -> bool {
    let chars: Vec<char> = label.chars().filter(|c| !c.is_whitespace() && !is_space(*c)).collect();
    let letters: Vec<char> = chars.iter().copied().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() || chars.len() == 1 {
        return false;
    }
    !(letters.len() == chars.len() && letters.len() <= 2 && !letters.iter().any(|c| is_han(*c)))
}

fn is_han(c: char) -> bool {
    matches!(c as u32, 0x2e80..=0x2fdf | 0x3005 | 0x3007 | 0x3021..=0x3029 | 0x3038..=0x303b | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x3134f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, kind: Kind, keywords: &[&str], path: &[&str]) -> Entry<usize> {
        Entry {
            title: title.into(),
            summary: String::new(),
            path: path.iter().map(|s| s.to_string()).collect(),
            target: 0,
            id: String::new(),
            kind,
            keywords: keywords.iter().map(|s| s.to_string()).collect(),
            demoted: false,
        }
    }

    fn titles(search: &SettingsSearch<usize>, q: &str) -> Vec<String> {
        search.find(q).iter().map(|f| f.entry.title.clone()).collect()
    }

    #[test]
    fn ranks_exact_then_prefix_then_title_then_names_then_the_rest() {
        let search = SettingsSearch::new(vec![
            entry("按键音量", Kind::Setting, &[], &["按键"]),
            entry("振动", Kind::Setting, &["按键震动"], &[]),
            entry("按键", Kind::Page, &[], &[]),
            entry("长按延迟", Kind::Setting, &[], &["按键"]),
            entry("按键弹出", Kind::Setting, &[], &[]),
        ]);
        assert_eq!(titles(&search, "按键"), ["按键", "按键音量", "按键弹出", "振动", "长按延迟"]);
        assert_eq!(search.find("按键震动")[0].alias, Some("按键震动"));
    }

    #[test]
    fn a_choice_is_found_by_its_own_name_only_and_width_and_case_do_not_matter() {
        let search = SettingsSearch::new(vec![
            entry("高", Kind::Value, &[], &["键盘高度"]),
            entry("Glide Typing", Kind::Setting, &[], &[]),
            entry("Glide Typing", Kind::Setting, &[], &[]),
        ]);
        assert!(search.find("键盘高度").is_empty());
        assert_eq!(titles(&search, "ＧＬＩＤＥ\u{3000}typing"), ["Glide Typing"]);
        assert!(search.find(" \u{3000}").is_empty());
    }

    #[test]
    fn a_label_worth_a_value() {
        assert!(!is_worth_a_value("关"));
        assert!(!is_worth_a_value("Up"));
        assert!(!is_worth_a_value("1.5"));
        assert!(is_worth_a_value("跟随系统"));
        assert!(is_worth_a_value("中等"));
        assert!(is_worth_a_value("Low"));
    }
}
