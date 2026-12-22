//! Strips tracking parameters from a copied link with the ClearURLs rule set (Android's `res/raw/clearurls_rules.json`,
//! which each platform ships beside its keyboard), held to Android's `ClearURLs.kt` case for case. The patterns are Java's
//! as the rules mean them there: case blind, `\d` ASCII only.

use regex::bytes::{RegexSet, RegexSetBuilder};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use std::fmt;
use std::sync::OnceLock;

// bounds the recursion a crafted redirect chain could run
const MAX_REDIRECTS: usize = 5;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    url_pattern: String,
    #[serde(default)]
    rules: Vec<String>,
    #[serde(default)]
    raw_rules: Vec<String>,
    #[serde(default)]
    referral_marketing: Vec<String>,
    #[serde(default)]
    exceptions: Vec<String>,
    #[serde(default)]
    redirections: Vec<String>,
}

struct Patterns {
    /// Matched against a whole parameter key, the referral marketing's too.
    keys: Vec<Regex>,
    raw_rules: Vec<Regex>,
    exceptions: Vec<Regex>,
    /// Anchored at the link's start.
    redirections: Vec<Regex>,
}

struct Provider {
    source: Source,
    // compiled the first time a link of the provider is copied: the rule set holds about a thousand patterns
    patterns: OnceLock<Option<Patterns>>,
}

impl Provider {
    fn patterns(&self) -> Option<&Patterns> {
        let s = &self.source;
        let all = |sources: &[String], wrap: fn(&str) -> String| -> Result<Vec<Regex>, regex::Error> {
            sources.iter().map(|p| pattern(&wrap(p))).collect()
        };
        let compiled = || {
            let keys: Result<Vec<Regex>, _> =
                s.rules.iter().chain(&s.referral_marketing).map(|p| pattern(&format!("^(?:{p})$"))).collect();
            Some(Patterns {
                keys: keys.ok()?,
                raw_rules: all(&s.raw_rules, str::to_owned).ok()?,
                exceptions: all(&s.exceptions, str::to_owned).ok()?,
                redirections: all(&s.redirections, |p| format!("^(?:{p})")).ok()?,
            })
        };
        self.patterns.get_or_init(compiled).as_ref()
    }
}

// the providers in the file's order, which kotlinx keeps and the cleaning depends on (the first redirect wins)
struct Ordered(Vec<Source>);

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Ordered;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("providers by name")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
                let mut all = Vec::new();
                while let Some((_, p)) = map.next_entry::<String, Source>()? {
                    all.push(p);
                }
                Ok(Ordered(all))
            }
        }
        d.deserialize_map(V)
    }
}

#[derive(Deserialize)]
struct Catalog {
    providers: Option<Ordered>,
}

/// Java's `\d`, `\w` and `\s` are ASCII; nested in a class too (`[\d-]`), which Rust's syntax allows.
fn java(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('d') => out.push_str("[0-9]"),
            Some('D') => out.push_str("[^0-9]"),
            Some('w') => out.push_str("[0-9A-Za-z_]"),
            Some('W') => out.push_str("[^0-9A-Za-z_]"),
            Some('s') => out.push_str("[\\t\\n\\x0B\\f\\r ]"),
            Some('S') => out.push_str("[^\\t\\n\\x0B\\f\\r ]"),
            Some(e) => {
                out.push('\\');
                out.push(e);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn pattern(p: &str) -> Result<Regex, regex::Error> {
    RegexBuilder::new(&java(p)).case_insensitive(true).build()
}

/// Whether [s] starts with a link: only such a text is cleaned.
pub fn is_url(s: &str) -> bool {
    let b = s.as_bytes();
    let starts = |p: &[u8]| b.len() >= p.len() && b[..p.len()].eq_ignore_ascii_case(p);
    starts(b"http://") || starts(b"https://")
}

// an encoded target reads "http%3A", or awstrack's "http:%2F", where its "://" belongs
fn has_encoded_scheme(s: &str) -> bool {
    let b = s.as_bytes();
    let starts = |p: &[u8]| b.len() >= p.len() && b[..p.len()].eq_ignore_ascii_case(p);
    starts(b"http%") || starts(b"http:%") || starts(b"https%") || starts(b"https:%")
}

/// Kotlin's `Char.isWhitespace`: Java's whitespace and space characters.
fn is_space(c: char) -> bool {
    (c.is_whitespace() && c != '\u{85}') || ('\u{1C}'..='\u{1F}').contains(&c)
}

/// CJK and full-width punctuation and symbols a link holds none of unescaped; not 々, 〇, １ or Chinese characters,
/// which it may (the general categories P and S of those blocks).
fn is_prose_punctuation(c: char) -> bool {
    matches!(c, '\u{3001}'..='\u{3004}' | '\u{3008}'..='\u{3020}' | '\u{3030}' | '\u{3036}'..='\u{3037}'
        | '\u{303D}'..='\u{303F}' | '\u{FF01}'..='\u{FF0F}' | '\u{FF1A}'..='\u{FF20}' | '\u{FF3B}'..='\u{FF40}'
        | '\u{FF5B}'..='\u{FF65}' | '\u{2010}'..='\u{2027}')
}

/// Java's `Character.isIdeographic` (Unicode's Ideographic property).
fn is_ideographic(c: char) -> bool {
    matches!(c, '\u{3006}'..='\u{3007}' | '\u{3021}'..='\u{3029}' | '\u{3038}'..='\u{303A}' | '\u{3400}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FA6D}' | '\u{FA70}'..='\u{FAD9}' | '\u{16FE4}'
        | '\u{17000}'..='\u{18CD5}' | '\u{18CFF}'..='\u{18D1E}' | '\u{1B170}'..='\u{1B2FB}' | '\u{20000}'..='\u{2A6DF}'
        | '\u{2A700}'..='\u{2EE5D}' | '\u{2F800}'..='\u{2FA1D}' | '\u{30000}'..='\u{323AF}')
}

// + spaces the words of a query value
const VALUE_DELIMITERS: [char; 6] = ['/', '?', '&', '#', '=', '+'];

/// [end] when none: a value Chinese from its start (?q=中文) is the link's.
fn chinese_text_start(text: &str, end: usize) -> usize {
    let value = text[..end].rfind(VALUE_DELIMITERS).map_or(0, |i| i + 1);
    if value == end || text.as_bytes()[value] >= 0x80 {
        return end;
    }
    text[value..end].char_indices().find(|(_, c)| is_ideographic(*c)).map_or(end, |(i, _)| value + i)
}

/// Android's `Uri.decode`: %XX as UTF-8, a stray % or bytes that are no UTF-8 as U+FFFD; `+` stays.
fn decode_lossy(s: &str) -> String {
    decode(s, true).unwrap_or_default()
}

// none for a stray % (50%off) or bytes that are no UTF-8, which Android's decode would replace with U+FFFD
fn decode_once(s: &str) -> Option<String> {
    decode(s, false)
}

fn decode(s: &str, lossy: bool) -> Option<String> {
    let hex = |b: u8| (b as char).to_digit(16);
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'%' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        match (b.get(i + 1).copied().and_then(hex), b.get(i + 2).copied().and_then(hex)) {
            (Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            _ if lossy => {
                out.extend_from_slice("\u{FFFD}".as_bytes());
                i += 1;
            }
            _ => return None,
        }
    }
    if lossy { Some(String::from_utf8_lossy(&out).into_owned()) } else { String::from_utf8(out).ok() }
}

/// Decodes once per layer of encoding the target's scheme shows, unlike the js impl, which decodes until nothing
/// changes and so also decodes the target's own %26 or %2B.
fn decode_url(s: &str, is_query_value: bool) -> Option<String> {
    if !is_query_value && is_url(s) {
        return Some(s.to_owned());
    }
    let mut decoded = decode_once(s)?;
    while has_encoded_scheme(&decoded) {
        let next = decode_once(&decoded)?;
        if next == decoded {
            break;
        }
        decoded = next;
    }
    Some(decoded)
}

/// Kept parameters are written back as they were: re-encoding changes what %26, %2B or %20 in a value mean.
fn filter_params(params: &str, keys: &[Regex]) -> String {
    if params.is_empty() {
        return String::new();
    }
    let pairs: Vec<&str> = params.split('&').filter(|p| !p.is_empty()).collect();
    let gone = |pair: &&str| {
        let key = decode_lossy(pair.split('=').next().unwrap_or(""));
        keys.iter().any(|r| r.is_match(&key))
    };
    let kept: Vec<&str> = pairs.iter().copied().filter(|p| !gone(p)).collect();
    if kept.len() == pairs.len() { params.to_owned() } else { kept.join("&") }
}

/// Android's `Uri.parse`'s parts: what comes before the query, the query (after the first ?, up to #) and the fragment
/// (after the first #); none where the mark is not there.
fn split_uri(url: &str) -> (&str, Option<&str>, Option<&str>) {
    let (rest, fragment) = match url.find('#') {
        Some(i) => (&url[..i], Some(&url[i + 1..])),
        None => (url, None),
    };
    match rest.find('?') {
        Some(i) => (&rest[..i], Some(&rest[i + 1..]), fragment),
        None => (rest, None, fragment),
    }
}

pub struct ClearUrls {
    // the providers' link patterns as one set: a fifth of the memory of each its own
    url_patterns: RegexSet,
    providers: Vec<Provider>,
}

impl ClearUrls {
    /// The rule set's JSON; an error where it has no providers or a provider's link pattern does not compile.
    pub fn new(rules: &str) -> Result<Self, String> {
        let catalog: Catalog = serde_json::from_str(rules).map_err(|e| e.to_string())?;
        let sources = catalog.providers.ok_or("no \"providers\" in ClearURLs rules")?.0;
        let url_patterns = RegexSetBuilder::new(sources.iter().map(|s| java(&s.url_pattern)))
            .case_insensitive(true)
            .unicode(false)
            .build()
            .map_err(|e| e.to_string())?;
        let providers = sources.into_iter().map(|source| Provider { source, patterns: OnceLock::new() }).collect();
        Ok(Self { url_patterns, providers })
    }

    /// [text] with its link cleaned, when it starts with one; else as it is.
    pub fn transform(&self, text: &str) -> String {
        if !is_url(text) {
            return text.to_owned();
        }
        // the link ends at the first space or Chinese punctuation written straight after it
        let end = text.find(|c| is_space(c) || is_prose_punctuation(c)).unwrap_or(text.len());
        let link = self.transform_with(&text[..end], 0);
        // Chinese run on from the last value may be its own or text after the link: when the two readings clean
        // differently, one loses the text and the other runs it into what is kept
        let cut = chinese_text_start(text, end);
        if cut < end && self.transform_with(&text[..cut], 0) + &text[cut..end] != link {
            return text.to_owned();
        }
        link + &text[end..]
    }

    fn transform_with(&self, url: &str, redirects: usize) -> String {
        // redirect targets are cleaned in turn, only so many deep
        if redirects > MAX_REDIRECTS || !is_url(url) {
            return url.to_owned();
        }
        let mut current = url.to_owned();
        let mut matched = self.url_patterns.matches(current.as_bytes());
        for (i, provider) in self.providers.iter().enumerate() {
            if !matched.matched(i) {
                continue;
            }
            let Some(p) = provider.patterns() else { continue };
            if p.exceptions.iter().any(|e| e.is_match(&current)) {
                continue;
            }
            let before_provider = current.clone();
            for redirection in &p.redirections {
                let Some(caps) = redirection.captures(&current) else { continue };
                if redirection.captures_len() < 2 {
                    continue;
                }
                let (start, target) = caps.get(1).map_or((0, ""), |m| (m.start(), m.as_str()));
                let is_query_value = start > 0 && current.as_bytes()[start - 1] == b'=';
                // a target that does not decode cleanly stays wrapped: the redirect still reaches it
                let Some(mut target) = decode_url(target, is_query_value) else { continue };
                // an AMP link names its page without the scheme, which its `s` stands for
                if !is_url(&target) && current[..start].ends_with("/amp/s/") {
                    target.insert_str(0, "https://");
                }
                // a rule takes any `u=` for a wrapped link: `igsh=…U=`, `menu=1`
                if !is_url(&target) {
                    continue;
                }
                // its own trackers too, which a browser would clear on its next request
                return self.transform_with(&target, redirects + 1);
            }
            for raw in &p.raw_rules {
                current = raw.replace_all(&current, "").into_owned();
            }
            let (before, query, fragment) = split_uri(&current);
            let clean_query = query.map(|q| filter_params(q, &p.keys));
            let clean_fragment = fragment.map(|f| filter_params(f, &p.keys));
            // rebuilt only when a parameter went, so a link with nothing to clear is kept as copied
            if clean_query.as_deref() != query || clean_fragment.as_deref() != fragment {
                let mut rebuilt = before.to_owned();
                for (mark, part) in [('?', clean_query), ('#', clean_fragment)] {
                    if let Some(part) = part.filter(|p| !p.is_empty()) {
                        rebuilt.push(mark);
                        rebuilt.push_str(&part);
                    }
                }
                current = rebuilt;
            }
            if current != before_provider {
                matched = self.url_patterns.matches(current.as_bytes());
            }
        }
        current
    }
}

#[cfg(test)]
#[path = "clear_urls_tests.rs"]
mod tests;
