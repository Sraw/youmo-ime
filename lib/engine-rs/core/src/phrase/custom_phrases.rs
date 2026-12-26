// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Now, PhraseKeys, Rate, TextVariables, kt_lines, len16};
use crate::text::{Text, u16s};
use crate::util::LinkedMap;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// `CustomPhrases.Phrase`: [order] is 1-based; negative means turned off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    pub key: String,
    pub order: i32,
    pub value: String,
}

impl Phrase {
    pub fn enabled(&self) -> bool {
        self.order > 0
    }

    /// Filled in when offered ([`TextVariables`]).
    pub fn dynamic(&self) -> bool {
        self.value.starts_with('#')
    }

    /// The value the editor's text is stored as, 使用变量 `ticked` or not. A `#` before a variable is a tick typed by hand,
    /// as the format has it; before anything else it is itself, which only a text filled in can start with.
    pub fn value_of(text: &str, ticked: bool) -> String {
        match text.strip_prefix('#') {
            _ if ticked => format!("#{text}"),
            Some(rest) if TextVariables::rate(rest) == Rate::Still => format!("#{}", text.replace('$', "$$")),
            _ => text.to_string(),
        }
    }

    /// What the editor shows of [value]: the text and whether 使用变量 is ticked, [Self::value_of] giving back [value].
    pub fn form_of(value: &str) -> (String, bool) {
        let Some(filled) = value.strip_prefix('#') else { return (value.to_string(), false) };
        let itself = filled.replace("$$", "$");
        if filled.starts_with('#') && Self::value_of(&itself, false) == value {
            (itself, false)
        } else {
            (filled.to_string(), true)
        }
    }

    /// What it is filled in from, where that changes with the time.
    pub fn template(&self) -> Option<&str> {
        self.value.strip_prefix('#').filter(|t| TextVariables::rate(t) != Rate::Still)
    }
}

/// The whole list is written at each save and read by the engine at each start.
pub const MAX_PHRASES: usize = 5000;

/// A file's phrases to go after the user's list, and how many more had no room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportedPhrases {
    pub added: Vec<Phrase>,
    pub over: usize,
}

impl std::fmt::Display for Phrase {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{},{}={}", self.key, self.order, self.value)
    }
}

/// `CustomPhrases.Offered`: [index] is the 0-based place the phrase asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub index: i32,
    pub text: String,
    pub phrase: Phrase,
}

/// libime's `customphrase` file, read as fcitx5-chinese-addons does, so users' phrases carry over
/// (`CustomPhrases.kt`). Unlike libime, a phrase's order is its place among the shown candidates (`1=A`, `2=B` over
/// `x y`: `A B x y` here, `A x B y` there). Lines are `key,order=value`; a negative order disables it; an empty
/// value takes the following lines; a value starting with `#` is filled in when offered ([`TextVariables`]).
#[derive(Clone, Debug, Default)]
pub struct CustomPhrases {
    phrases: LinkedMap<String, Vec<Phrase>>,
    // asked every key on grouped keys and tables: indexed once
    keys_by_length: OnceCell<HashMap<usize, Vec<String>>>,
    keys_on: OnceCell<BTreeSet<String>>,
    // [keys_on] in UTF-16, sorted so
    keys_on16: OnceCell<Vec<Text>>,
}

const BUILT_IN: &str = "rq,2=#$year年$month月$day日
rq,3=#$year-$month_mm-$day_dd
rq,4=#$year_cn年$month_cn月$day_cn日
rq,5=#农历$lunar_year_cn年$lunar_month_cn$lunar_day_cn
sj,2=#$fullhour:$minute
sj,3=#$fullhour时$minute分
xq,2=#星期$weekday_cn
xq,3=#周$weekday_cn";

fn is_ascii_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

// fcitx-utils/stringutils.cpp's escapes, both ways
const ESCAPES: [(char, char); 7] =
    [('\\', '\\'), ('"', '"'), ('\n', 'n'), ('\u{c}', 'f'), ('\r', 'r'), ('\t', 't'), ('\u{b}', 'v')];

/// `escapeValue` (`FcitxUtils.escapeForValue`): quoted, with escapes, if it has a blank, quote or backslash.
pub(crate) fn escape_value(s: &str) -> String {
    if !s.contains(['\u{c}', '\r', '\t', '\u{b}', ' ', '"', '\\', '\n']) {
        return s.to_string();
    }
    let mut out = String::from('"');
    for c in s.chars() {
        match ESCAPES.iter().find(|(from, _)| *from == c) {
            Some((_, to)) => {
                out.push('\\');
                out.push(*to);
            }
            None => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `unescapeValue` (`FcitxUtils.unescapeForValue`): a whole quoted value unescaped; anything else as it is.
pub(crate) fn unescape_value(s: &str) -> String {
    if len16(s) < 2 || !s.starts_with('"') || !s.ends_with('"') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut chars = s.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        if c == '"' {
            // closed before the end: not one value
            return if i + 1 == s.len() { out } else { s.to_string() };
        }
        if c == '\\'
            && let Some((_, e)) = chars.next()
        {
            out.push(ESCAPES.iter().find(|(_, to)| *to == e).map_or(e, |(from, _)| *from));
        } else {
            out.push(c);
        }
    }
    s.to_string()
}

impl CustomPhrases {
    fn new(phrases: LinkedMap<String, Vec<Phrase>>) -> Self {
        CustomPhrases { phrases, keys_by_length: OnceCell::new(), keys_on: OnceCell::new(), keys_on16: OnceCell::new() }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    /// `BUILT_IN`: date, time and weekday under `rq`, `sj`, `xq`, after the first candidate (as Sogou). Offered where
    /// the user has no phrase of that key; deleting one turns it off in the user's file so it stays gone.
    pub fn built_in() -> Self {
        Self::parse(BUILT_IN)
    }

    pub fn is_empty(&self) -> bool {
        self.phrases.is_empty()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.phrases.contains_key(key)
    }

    /// `all`: every phrase, turned off too, by key then order: as the settings list them.
    pub fn all(&self) -> Vec<Phrase> {
        let mut keys: Vec<&String> = self.phrases.keys().collect();
        keys.sort();
        keys.into_iter().flat_map(|k| self.phrases.get(k).expect("a key").iter().cloned()).collect()
    }

    fn of(&self, key: &str) -> &[Phrase] {
        self.phrases.get(key).map_or(&[], Vec::as_slice)
    }

    /// `offered`: turned-on phrases under [keys], each text once: by order, ties by [keys]' order then the file's;
    /// not one with a variable that has no value now, its text broken.
    pub fn offered(&self, keys: &[String], now: &Now) -> Vec<Offered> {
        let mut found: Vec<&Phrase> = keys.iter().flat_map(|k| self.of(k)).filter(|p| p.enabled()).collect();
        // stable: one key's are in order already
        if keys.len() > 1 {
            found.sort_by_key(|p| p.order);
        }
        let mut seen = HashSet::new();
        found
            .into_iter()
            .filter(|p| !p.dynamic() || !TextVariables::lacks_value(&p.value[1..], now))
            .filter_map(|p| {
                let text = if p.dynamic() { Self::evaluate(&p.value[1..], now) } else { p.value.clone() };
                (!text.is_empty() && seen.insert(text.clone())).then(|| Offered {
                    index: p.order - 1,
                    text,
                    phrase: p.clone(),
                })
            })
            .collect()
    }

    pub fn offered_one(&self, key: &str, now: &Now) -> Vec<Offered> {
        self.offered(&[key.to_string()], now)
    }

    /// `keysRead`: the keys [typed] reads.
    pub fn keys_read(&self, typed: &PhraseKeys) -> Vec<String> {
        let by_length = self.keys_by_length.get_or_init(|| {
            let mut m: HashMap<usize, Vec<String>> = HashMap::new();
            for k in self.phrases.keys() {
                m.entry(len16(k)).or_default().push(k.clone());
            }
            m.values_mut().for_each(|v| v.sort());
            m
        });
        let mut out: Vec<String> = typed
            .lengths()
            .flat_map(|n| by_length.get(&n).into_iter().flatten())
            .filter(|k| typed.reads(k))
            .cloned()
            .collect();
        if typed.lengths().start() != typed.lengths().end() {
            out.sort();
        }
        out
    }

    /// `leadsTo`: a table's code leading somewhere.
    pub fn leads_to(&self, prefix: &str) -> bool {
        self.on().range(prefix.to_string()..).next().is_some_and(|k| k.starts_with(prefix))
    }

    fn on(&self) -> &BTreeSet<String> {
        self.keys_on.get_or_init(|| {
            self.phrases.iter().filter(|(_, l)| l.iter().any(Phrase::enabled)).map(|(k, _)| k.clone()).collect()
        })
    }

    /// The phrases' keys that start with one of the characters of each of [places] in turn, on keys of several letters.
    pub fn leading(&self, places: &[Text]) -> impl Iterator<Item = &Text> {
        let all = self.keys_on16.get_or_init(|| {
            let mut all: Vec<Text> = self.on().iter().map(|k| u16s(k)).collect();
            all.sort_unstable();
            all
        });
        // those of a run start alike, so each next character is in order in it
        let mut runs: Vec<_> = std::iter::once(0..all.len()).collect();
        for (at, on) in places.iter().enumerate() {
            let narrowed = runs.iter().flat_map(|r| {
                on.iter().map(|c| {
                    let run = &all[r.clone()];
                    let from = run.partition_point(|k| k.get(at) < Some(c));
                    let to = run.partition_point(|k| k.get(at) <= Some(c));
                    r.start + from..r.start + to
                })
            });
            runs = narrowed.filter(|r| !r.is_empty()).collect();
        }
        runs.into_iter().flat_map(|r| &all[r])
    }

    /// `lookup`: each offered phrase's place and text.
    #[cfg(test)]
    fn lookup(&self, key: &str, now: &Now) -> Vec<(i32, String)> {
        self.offered_one(key, now).into_iter().map(|o| (o.index, o.text)).collect()
    }

    /// `pinned`: [value] first under [key], as fcitx5-chinese-addons pins: duplicates of it there go, the rest keep
    /// order. Panics on a key that is not one ([`is_key`](Self::is_key)), as Kotlin's `require`.
    pub fn pinned(&self, key: &str, value: &str) -> CustomPhrases {
        assert!(Self::is_key(key), "not a key: {key}");
        let mut list = vec![Phrase { key: key.to_string(), order: 1, value: value.to_string() }];
        list.extend(self.of(key).iter().filter(|p| p.value != value).cloned());
        // stable: the pinned one stays ahead of any other of order 1
        list.sort_by_key(|p| p.order);
        let mut phrases = self.phrases.clone();
        phrases.insert(key.to_string(), list);
        Self::new(phrases)
    }

    /// `over`: plus [built_in]'s under keys these have none of.
    pub fn over(&self, built_in: &CustomPhrases) -> CustomPhrases {
        if built_in.is_empty() {
            return self.clone();
        }
        let mut phrases = LinkedMap::new();
        for (k, v) in built_in.phrases.iter().filter(|(k, _)| !self.phrases.contains_key(*k)) {
            phrases.insert(k.clone(), v.clone());
        }
        for (k, v) in self.phrases.iter() {
            phrases.insert(k.clone(), v.clone());
        }
        Self::new(phrases)
    }

    pub fn adopting(&self, key: &str, built_in: &CustomPhrases) -> CustomPhrases {
        let k = key.to_string();
        match built_in.phrases.get(&k) {
            Some(adopted) if !self.phrases.contains_key(&k) => {
                let mut phrases = self.phrases.clone();
                phrases.insert(k, adopted.clone());
                Self::new(phrases)
            }
            _ => self.clone(),
        }
    }

    /// `turnedOff`: kept, so the settings can turn it on again.
    pub fn turned_off(&self, key: &str, value: &str) -> CustomPhrases {
        let k = key.to_string();
        let Some(list) = self.phrases.get(&k) else { return self.clone() };
        let list = list
            .iter()
            .map(|p| if p.value == value && p.enabled() { Phrase { order: -p.order, ..p.clone() } } else { p.clone() })
            .collect();
        let mut phrases = self.phrases.clone();
        phrases.insert(k, list);
        Self::new(phrases)
    }

    pub fn without(&self, key: &str, value: &str) -> CustomPhrases {
        let k = key.to_string();
        let Some(list) = self.phrases.get(&k) else { return self.clone() };
        let left: Vec<Phrase> = list.iter().filter(|p| p.value != value).cloned().collect();
        let mut phrases = self.phrases.clone();
        if left.is_empty() {
            phrases.remove(&k);
        } else {
            phrases.insert(k, left);
        }
        Self::new(phrases)
    }

    /// `place`: [candidates] with [keys]' phrases placed (text, not learned), none before candidate [from]
    /// (English: the word space commits stays first). A candidate of the same text reading [all] the input ranked
    /// before its phrase stays there (to be picked and learned) and the phrase is not repeated; ranked after, the
    /// phrase stands for it. Partial readings of the same text are dropped.
    #[allow(clippy::too_many_arguments)]
    pub fn place<T>(
        &self,
        keys: &[String],
        now: impl FnOnce() -> Now,
        candidates: Vec<T>,
        text: impl Fn(&T) -> &str,
        all: impl Fn(&T) -> bool,
        from: usize,
        make: impl Fn(&str) -> T,
    ) -> Vec<T> {
        if !keys.iter().any(|k| self.contains(k)) {
            return candidates;
        }
        let found: Vec<(i32, String)> = self.offered(keys, &now()).into_iter().map(|o| (o.index, o.text)).collect();
        if found.is_empty() {
            return candidates;
        }
        let texts: HashSet<&str> = found.iter().map(|(_, t)| t.as_str()).collect();
        let mut out: Vec<T> = candidates.into_iter().filter(|c| !texts.contains(text(c)) || all(c)).collect();
        let mut last: i64 = -1;
        for (order, phrase) in &found {
            // found is in order: one of the same order goes after the one before
            let at = (*order as i64).max(last + 1).max(from as i64).min(out.len() as i64) as usize;
            // the same text before it stands for it: nothing added, so later phrases do not shift
            if out[..at].iter().any(|c| text(c) == phrase) {
                last = at as i64 - 1;
                continue;
            }
            out.insert(at, make(phrase));
            last = at as i64;
            // it stands for a same-text one after it: removed before placing the next
            let mut i = out.len() - 1;
            while i > at {
                if text(&out[i]) == phrase {
                    out.remove(i);
                }
                i -= 1;
            }
        }
        out
    }

    /// `parse`.
    pub fn parse(text: &str) -> CustomPhrases {
        let mut phrases: LinkedMap<String, Vec<Phrase>> = LinkedMap::new();
        // the phrase taking the following lines, and them so far
        let mut open: Option<Phrase> = None;
        let mut lines = String::new();
        fn close(open: &mut Option<Phrase>, lines: &mut String, phrases: &mut LinkedMap<String, Vec<Phrase>>) {
            let Some(p) = open.take() else { return };
            if !lines.is_empty() {
                lines.pop();
            }
            phrases.entry_or(p.key.clone(), Vec::new).push(Phrase { value: std::mem::take(lines), ..p });
        }
        // as getline: a final newline ends the last line rather than starting another
        let body = text.strip_suffix('\n').unwrap_or(text);
        let body = body.strip_suffix('\r').unwrap_or(body);
        for line in kt_lines(body) {
            if open.is_none() && (line.starts_with(';') || line.starts_with('#')) {
                continue;
            }
            match Self::line(line) {
                Some(p) => {
                    close(&mut open, &mut lines, &mut phrases);
                    // `""` is an empty phrase, not the following lines
                    if p.value.is_empty() && line.ends_with('=') {
                        open = Some(p);
                    } else {
                        phrases.entry_or(p.key.clone(), Vec::new).push(p);
                    }
                }
                None if open.is_some() => {
                    lines.push_str(line);
                    lines.push('\n');
                }
                None => {}
            }
        }
        close(&mut open, &mut lines, &mut phrases);
        // stable: file order among phrases of one order
        let keys: Vec<String> = phrases.keys().cloned().collect();
        for k in keys {
            phrases.entry_or(k, Vec::new).sort_by_key(|p| p.order);
        }
        Self::new(phrases)
    }

    /// [mine]'s changes since [base] over the file as it is now, [theirs], an editor's save in between kept: a key [mine]
    /// changed takes [mine]'s order, less what the file lost since, then what it gained; other keys as the file has them.
    pub fn merged(base: &CustomPhrases, mine: &CustomPhrases, theirs: &CustomPhrases) -> CustomPhrases {
        let mut phrases = theirs.phrases.clone();
        let keys: BTreeSet<&String> = base.phrases.keys().chain(mine.phrases.keys()).collect();
        for k in keys {
            let (b, m, t) = (base.of(k), mine.of(k), theirs.of(k));
            if m == b {
                continue;
            }
            let kept = m.iter().filter(|p| !b.contains(p) || t.contains(p));
            let gained = t.iter().filter(|p| !b.contains(p) && !m.contains(p));
            let list: Vec<Phrase> = kept.chain(gained).cloned().collect();
            if list.is_empty() {
                phrases.remove(k);
            } else {
                phrases.insert(k.clone(), list);
            }
        }
        Self::new(phrases)
    }

    /// `format`: as fcitx5-chinese-addons saves them, quoting values it would escape; an empty value is `""`, else
    /// it would take the following lines.
    pub fn format(phrases: &[Phrase]) -> String {
        let mut by_key: BTreeMap<&str, Vec<&Phrase>> = BTreeMap::new();
        for p in phrases {
            by_key.entry(&p.key).or_default().push(p);
        }
        let mut out = String::new();
        for (key, list) in by_key {
            for p in list {
                out.push_str(&format!("{key},{}=", p.order));
                out.push_str(&if p.value.is_empty() { "\"\"".to_string() } else { escape_value(&p.value) });
                out.push('\n');
            }
        }
        out
    }

    /// The phrases of [text], a file, that [list] has not yet, on or off alike.
    pub fn imported(list: &[Phrase], text: &str) -> ImportedPhrases {
        let same = |p: &Phrase| (p.key.clone(), p.order.unsigned_abs(), p.value.clone());
        let mut have: HashSet<_> = list.iter().map(same).collect();
        let mut added: Vec<Phrase> = Self::parse(text).all().into_iter().filter(|p| have.insert(same(p))).collect();
        let over = added.len().saturating_sub(MAX_PHRASES.saturating_sub(list.len()));
        added.truncate(added.len() - over);
        ImportedPhrases { added, over }
    }

    /// What of [typed] in a key's field is kept: letters alone, lower case, as they are matched.
    pub fn key_typed(typed: &str) -> String {
        typed.chars().filter(char::is_ascii_alphabetic).map(|c| c.to_ascii_lowercase()).collect()
    }

    /// The place [typed] in its field, in full-width digits too: 1 for no number, and for 0, which would be neither on
    /// (positive) nor off.
    pub fn order_typed(typed: &str) -> i32 {
        let half = |c| if matches!(c, '０'..='９') { char::from(b'0' + (c as u32 - '０' as u32) as u8) } else { c };
        let typed: String = typed.trim().chars().map(half).collect();
        typed.parse::<i32>().ok().filter(|n| !matches!(*n, 0 | i32::MIN)).unwrap_or(1)
    }

    /// `isKey`: letters only: `'` or `;` would end it.
    pub fn is_key(key: &str) -> bool {
        !key.is_empty() && key.chars().all(is_ascii_letter)
    }

    fn line(line: &str) -> Option<Phrase> {
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() && b[i].is_ascii_alphabetic() {
            i += 1;
        }
        if i == 0 || i >= b.len() || b[i] != b',' {
            return None;
        }
        // matched in either case (English) or by keys (nine keys): one case kept
        let key = line[..i].to_ascii_lowercase();
        i += 1;
        let negative = i < b.len() && b[i] == b'-';
        if negative {
            i += 1;
        }
        let digits = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits || i >= b.len() || b[i] != b'=' {
            return None;
        }
        // non-int is 0 as libime reads it, and 0 is no order
        let order = line[digits..i].parse::<i32>().ok().filter(|&o| o != 0)?;
        Some(Phrase { key, order: if negative { -order } else { order }, value: unescape_value(&line[i + 1..]) })
    }

    /// `evaluate`: fills in `$name` / `${name}` at [now] ([`TextVariables::expand`]); unknown ones dropped, `$$` a `$`.
    pub fn evaluate(content: &str, now: &Now) -> String {
        TextVariables::expand(content, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a Tuesday
    fn now() -> Now {
        Now::new(2023, 7, 11, 23, 16, 6)
    }

    fn looked_up(text: &str, key: &str) -> Vec<(i32, String)> {
        CustomPhrases::parse(text).lookup(key, &now())
    }

    fn at(all: &[(i32, &str)]) -> Vec<(i32, String)> {
        all.iter().map(|&(i, t)| (i, t.to_string())).collect()
    }

    fn shown(phrases: &CustomPhrases, key: &str) -> Vec<String> {
        phrases.all().iter().filter(|p| p.key == key).map(Phrase::to_string).collect()
    }

    #[test]
    fn the_editor_gives_back_every_value_as_it_was() {
        let shown = |v: &str| Phrase::form_of(v);
        for (value, text, ticked) in [
            ("$5", "$5", false),
            ("#$year年", "$year年", true),
            ("#标签", "标签", true),
            ("##标签", "#标签", false),
            ("##", "#", false),
            ("#", "", true),
            ("##a$$b", "#a$b", false),
            ("##5$", "#5$", true),
            ("##$year", "#$year", true),
            ("###", "##", false),
            ("#$$$$", "$$$$", true),
        ] {
            assert_eq!(shown(value), (text.to_string(), ticked), "{value}");
            assert_eq!(Phrase::value_of(text, ticked), value, "{value}");
        }
        // typed new, not ticked
        assert_eq!(Phrase::value_of("#标签", false), "##标签");
        assert_eq!(Phrase::value_of("#$year年", false), "#$year年", "ticked by hand, as docs/words.md had it");
        assert_eq!(Phrase::value_of("#$yaer", false), "##$$yaer");
        let typed = |v: &str| CustomPhrases::parse(&format!("a,1={v}")).lookup("a", &now());
        assert_eq!(typed(&Phrase::value_of("#$yaer", false)), at(&[(0, "#$yaer")]));
        assert_eq!(typed("##标签"), at(&[(0, "#标签")]));
    }

    #[test]
    fn the_keys_leading_on_from_several_letters_a_place_are_those_starting_so() {
        let p = CustomPhrases::parse("ab,1=1\nabc,1=2\nac,1=3\nb,1=4\nbd,-1=5\ncbe,1=6\n");
        let of = |places: &[&str]| -> Vec<String> {
            let places: Vec<Text> = places.iter().map(|l| u16s(l)).collect();
            p.leading(&places).map(|k| String::from_utf16_lossy(k)).collect()
        };
        assert_eq!(of(&["abc", "bd"]), ["ab", "abc", "cbe"], "bd is off");
        assert_eq!(of(&["ba"]), ["b", "ab", "abc", "ac"]);
        assert_eq!(of(&["abc", "b", "e"]), ["cbe"]);
        assert!(of(&["x"]).is_empty() && of(&["b", "b"]).is_empty());
        assert_eq!(of(&[]).len(), 5);
    }

    #[test]
    fn a_phrase_is_offered_where_its_order_says_and_a_line_of_none_is_skipped() {
        let text = "; a comment\n# and another\nyx,3=a@b.c\nyx,1=邮箱\nyx,-2=turned off\nyx,1=邮箱\nnot a phrase\n\
                    yx,0=no order\ny1,1=not a key\n,1=no key\nyx,1x=no order\nyx,99999999999=too big\nDH,2=电话";
        assert_eq!(looked_up(text, "yx"), at(&[(0, "邮箱"), (2, "a@b.c")]));
        assert_eq!(looked_up(text, "dh"), at(&[(1, "电话")]));
        assert_eq!(looked_up(text, "y"), []);
    }

    #[test]
    fn an_empty_value_takes_the_lines_after_it_to_the_next_phrase() {
        let text = "sig,1=\nfirst\n# not a comment here\n\nlast\nsig,2=one line\noff,-1=\nhidden\nx,1=y\n";
        assert_eq!(looked_up(text, "sig"), at(&[(0, "first\n# not a comment here\n\nlast"), (1, "one line")]));
        assert_eq!(looked_up(text, "x"), at(&[(0, "y")]));
        assert_eq!(looked_up(text, "off"), []);
        // `""` is empty, and a value ending in = is no empty one
        assert_eq!(looked_up("k,1=\"\"\nfoo\nk,2=bar", "k"), at(&[(1, "bar")]));
        assert_eq!(looked_up("k,1=a=\nfoo", "k"), at(&[(0, "a=")]));
        // the last newline ends the last line, with either ending
        for end in ["\n", "\r\n", ""] {
            assert_eq!(looked_up(&format!("sig,1=\nfirst\nlast{end}"), "sig"), at(&[(0, "first\nlast")]), "{end:?}");
        }
    }

    #[test]
    fn a_quoted_value_is_unescaped() {
        let value = |raw: &str| CustomPhrases::parse(&format!("k,1={raw}")).all()[0].value.clone();
        assert_eq!(value(r#""a\"b\\c\nd""#), "a\"b\\c\nd");
        assert_eq!(value(r#""a\r\nb\tc\f\v""#), "a\r\nb\tc\u{c}\u{b}");
        // another character after a backslash is itself
        assert_eq!(value(r#""a\x""#), "ax");
        for raw in ["abc", "\"", "\"a\"b\"", "\"a\\\""] {
            assert_eq!(value(raw), raw);
        }
    }

    #[test]
    fn a_dynamic_phrase_is_filled_in_when_offered() {
        for (value, want) in [
            ("$year-$month_mm-${day_dd}", "2023-07-11"),
            ("${year_cn}年${month_cn}月${day_cn}日 星期$weekday_cn", "二〇二三年七月十一日 星期二"),
            ("$fullhour:$minute:$second $ampm", "23:16:06 PM"),
            ("$ampm_cn$halfhour_cn点$minute_cn分$second_cn秒", "下午十一点十六分零六秒"),
            ("$$5 $9 $unknown! ${open", "$5 $9 ! ${open"),
            ("${zodiac_cn}年$lunar_month_cn${lunar_day_cn}，$lunar_year_cn", "兔年五月廿四，癸卯"),
        ] {
            let offered = CustomPhrases::parse(&format!("k,1=#{value}")).offered_one("k", &now());
            assert_eq!(offered[0].text, want);
            assert_eq!(offered[0].phrase.value, format!("#{value}"));
        }
    }

    // past 2100's last day a lunar phrase would be 农历年: not offered, the others in their places
    #[test]
    fn a_phrase_whose_variable_has_no_value_is_not_offered() {
        let built_in = CustomPhrases::built_in();
        let rq = |year, month, day| built_in.lookup("rq", &Now::new(year, month, day, 0, 0, 0));
        assert_eq!(rq(2101, 1, 28)[3], (4, "农历庚申年腊月廿九".into()));
        assert_eq!(rq(2101, 1, 29).iter().map(|o| o.0).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(rq(1900, 1, 30).len(), 3);
        // an unknown name is dropped as ever, not the phrase
        assert_eq!(looked_up("k,1=#$yaer好", "k"), at(&[(0, "好")]));
    }

    // a candidate ending in … reads only part of the input; one made for a phrase is shown +
    fn placed(phrases: &str, key: &str, candidates: &[&str]) -> Vec<String> {
        CustomPhrases::parse(phrases).place(
            &[key.into()],
            now,
            candidates.iter().map(|c| c.to_string()).collect(),
            |c| c.trim_end_matches('…').trim_start_matches('+'),
            |c| !c.ends_with('…'),
            0,
            |p| format!("+{p}"),
        )
    }

    #[test]
    fn phrases_go_where_their_order_says_each_text_once() {
        let many = "ab,1=甲\nab,3=乙\nab,9=丙\nab,2=丁\nab,1=戊\nab,2=己";
        // a candidate of a phrase's text goes: ranked after it, or reading only part
        let want = ["+甲", "+戊", "+丁", "+己", "+乙", "x", "y", "+丙"];
        assert_eq!(placed(many, "ab", &["x", "乙", "y", "甲…"]), want);
        // ranked before it, that stands for it, and a later phrase is moved by none
        assert_eq!(placed("ab,3=乙", "ab", &["乙", "x"]), ["乙", "x"]);
        assert_eq!(placed("ab,2=x\nab,3=y", "ab", &["x", "a"]), ["x", "a", "+y"]);
        assert_eq!(placed("ab,2=x\nab,4=y", "ab", &["a", "x", "b"]), ["a", "+x", "b", "+y"]);
        for (phrases, key) in [(many, "abc"), ("ab,-1=甲", "ab")] {
            assert_eq!(placed(phrases, key, &["x"]), ["x"]);
        }
        // the time is asked only for a phrase
        let none = CustomPhrases::parse(many).place(
            &["abc".into()],
            || panic!("asked"),
            vec!["x"],
            |c| c,
            |_| true,
            0,
            |_| "",
        );
        assert_eq!(none, ["x"]);
    }

    #[test]
    fn the_settings_list_every_phrase_and_save_them_to_be_read_the_same() {
        let text = "zz,2=乙\nab,-1=off\nzz,1=甲\nsig,1=\nline one\nline two\nq,1=\"\"\nD,1=大";
        let saved = CustomPhrases::format(&CustomPhrases::parse(text).all());
        assert_eq!(saved, "ab,-1=off\nd,1=大\nq,1=\"\"\nsig,1=\"line one\\nline two\"\nzz,1=甲\nzz,2=乙\n");
        assert_eq!(CustomPhrases::format(&CustomPhrases::parse(&saved).all()), saved);
        assert_eq!(looked_up(&saved, "sig"), at(&[(0, "line one\nline two")]));
        // one key's in the order given
        let phrase = |key: &str, order, value: &str| Phrase { key: key.into(), order, value: value.into() };
        let saved = CustomPhrases::format(&[phrase("b", 2, "x y"), phrase("a", 1, "\"q\""), phrase("b", 1, "z")]);
        assert_eq!(saved, "a,1=\"\\\"q\\\"\"\nb,2=\"x y\"\nb,1=z\n");
        assert_eq!(looked_up(&saved, "a"), at(&[(0, "\"q\"")]));
    }

    #[test]
    fn a_pinned_phrase_goes_first_of_its_key_and_a_deleted_one_goes_whole() {
        let phrases = CustomPhrases::parse("yx,1=邮箱\nyx,1=信箱\nyx,3=a@b.c\nyx,-2=信箱\ndh,1=电话");
        let first = phrases.pinned("yx", "a@b.c").lookup("yx", &now());
        assert_eq!(first, at(&[(0, "a@b.c"), (0, "邮箱"), (0, "信箱")]));
        assert_eq!(shown(&phrases.pinned("yx", "信箱"), "yx"), ["yx,1=信箱", "yx,1=邮箱", "yx,3=a@b.c"]);
        assert_eq!(phrases.pinned("xin", "新").lookup("xin", &now()), at(&[(0, "新")]));
        assert_eq!(shown(&phrases.without("yx", "信箱"), "yx"), ["yx,1=邮箱", "yx,3=a@b.c"]);
        let without = phrases.without("dh", "电话");
        assert!(phrases.contains("dh") && !without.contains("dh"));
        assert!(CustomPhrases::is_key("nihao") && !CustomPhrases::is_key("xi'an") && !CustomPhrases::is_key(""));
        assert!(std::panic::catch_unwind(|| CustomPhrases::empty().pinned("xi'an", "西安")).is_err());
    }

    fn phrase(key: &str, order: i32, value: &str) -> Phrase {
        Phrase { key: key.into(), order, value: value.into() }
    }

    #[test]
    fn an_import_adds_what_the_list_lacks_up_to_the_limit() {
        let list = [phrase("ni", -1, "泥")];
        let made = CustomPhrases::imported(&list, "ni,1=泥\nni,2=你\nni,2=你\nNI,-3=\"a b\"\n");
        assert_eq!(made.added, [phrase("ni", -3, "a b"), phrase("ni", 2, "你")], "one turned off is there");
        assert_eq!(made.over, 0);
        let long = |n: usize| (1..=n as i32).map(|i| phrase("a", i, "x")).collect::<Vec<_>>();
        let made = CustomPhrases::imported(&long(MAX_PHRASES - 1), "b,1=1\nb,2=2\nb,3=3\n");
        assert_eq!((made.added, made.over), (vec![phrase("b", 1, "1")], 2));
        let full = CustomPhrases::imported(&long(MAX_PHRASES + 5), "b,1=1\n");
        assert_eq!((full.added, full.over), (vec![], 1));
    }

    #[test]
    fn a_key_is_typed_as_letters_and_a_place_as_a_number() {
        // the Kelvin sign's lower case is k
        assert_eq!(["Ni Hao1", "xi'an", "\u{212a}你"].map(CustomPhrases::key_typed), ["nihao", "xian", ""]);
        let typed = ["3", " 12 ", "-2", "+4", "150", "", "0", "2abc", "9999999999", "-2147483648", "１２", "-３0"];
        assert_eq!(typed.map(CustomPhrases::order_typed), [3, 12, -2, 4, 150, 1, 1, 1, 1, 1, 12, -30]);
    }

    // the least i32 has no opposite to turn it on with
    #[test]
    fn a_files_place_has_its_opposite() {
        let read = CustomPhrases::parse("a,-2147483648=x\na,2147483648=x\na,-2147483647=y\na,0=z\n");
        assert_eq!(read.all(), [phrase("a", -i32::MAX, "y")]);
    }

    // a table's code leads on to a phrase's key, not to one turned off
    #[test]
    fn a_key_leads_where_it_is_turned_on() {
        let phrases = CustomPhrases::parse("DZ,1=北京\nyx,-1=关了\n");
        assert_eq!(["d", "y", "dzz"].map(|p| phrases.leads_to(p)), [true, false, false]);
    }
}
