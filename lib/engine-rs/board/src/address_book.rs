// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 网址和邮箱 (ime-core's `AddressLists` and `AddressBook`): the user's address ends, and what address suggestions learned. A
//! field's text is a `str`, an unpaired surrogate in it told as U+FFFD, as long in UTF-16 units.

use std::collections::{HashMap, HashSet};

use youmo_engine::english::chars::equals_ignore_case;
use youmo_engine::text::{is_letter_or_digit, is_whitespace};
use youmo_scene::kt::{OMap, first_max_by, len16, oget, oput, trim};
use youmo_scene::skin::text::to_int;

/// Only fields that declare it get suggestions, none is guessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressField {
    Email,
    Url,
}

/// In order: `email`'s domains without `@` (`qq.com`), `url`'s with their dot (`.com`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressLists {
    pub email: Vec<String>,
    pub url: Vec<String>,
}

const DEFAULT_EMAIL: [&str; 7] =
    ["qq.com", "163.com", "gmail.com", "outlook.com", "126.com", "foxmail.com", "icloud.com"];
const DEFAULT_URL: [&str; 5] = [".com", ".cn", ".com.cn", ".net", ".org"];

impl Default for AddressLists {
    fn default() -> Self {
        Self { email: DEFAULT_EMAIL.map(String::from).into(), url: DEFAULT_URL.map(String::from).into() }
    }
}

impl AddressLists {
    /// As stored, a line each: what is no entry ([email_entry], [url_entry]) dropped, each once.
    pub fn parse(email: &str, url: &str) -> Self {
        Self { email: entries_of(email, email_entry), url: entries_of(url, url_entry) }
    }
}

fn entries_of(raw: &str, entry: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    lines(raw).filter_map(entry).filter(|e| seen.insert(e.clone())).collect()
}

// an empty one more between \r and \n: no entry either
fn lines(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(['\r', '\n'])
}

/// `@QQ.com` and `qq.com` alike `qq.com`; None for no domain.
pub fn email_entry(typed: &str) -> Option<String> {
    Some(trim(typed).trim_start_matches('@').to_lowercase()).filter(|e| is_domain(e) && e.contains('.'))
}

/// `com` and `.COM` alike `.com`.
pub fn url_entry(typed: &str) -> Option<String> {
    let typed = trim(typed).to_lowercase();
    let domain = typed.strip_prefix('.').unwrap_or(&typed);
    is_domain(domain).then(|| format!(".{domain}"))
}

// labels of letters, digits and hyphens (and an IDN's own letters), between single dots
fn is_domain(s: &str) -> bool {
    let part = |c: char| c == '-' || (c.len_utf16() == 1 && is_letter_or_digit(c.into()));
    s.split('.').all(|label| !label.is_empty() && label.chars().all(part))
}

/// A Chinese one's too.
pub(crate) fn is_separator(c: char) -> bool {
    u16::try_from(u32::from(c)).is_ok_and(is_whitespace) || ",;，；、".contains(c)
}

pub(crate) fn same_address(a: &str, b: &str) -> bool {
    let utf16 = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    equals_ignore_case(&utf16(a), &utf16(b))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RememberedAddress {
    pub address: String,
    pub count: i32,
}

/// What was learned as a field is left: how often each suffix ended an address (an email's with its `@`), and where kept (on
/// by default) whole email addresses, latest first. Of a URL only its suffix. Nothing from fields that ask not to be learned
/// from; the caller asks no [Self::left] there. Stored one entry a line, count first and a tab (neither has a tab:
/// [is_address]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddressBook {
    pub counts: OMap<String, i32>,
    pub addresses: Vec<RememberedAddress>,
}

pub const MAX_ADDRESSES: usize = 50;

const MAX_LENGTH: usize = 254;

/// So what is written stays under a learning backup string's 64 KB, whatever the prefs hold.
pub const MAX_COUNTS: usize = 64;

impl AddressBook {
    pub fn count(&self, suffix: &str) -> i32 {
        oget(&self.counts, suffix).copied().unwrap_or(0)
    }

    /// Those it `started` with (a reply's 收件人, a browser's page) are not counted; a suffix gone from the lists keeps no
    /// count.
    pub fn left(&mut self, field: AddressField, text: &str, lists: &AddressLists, remember: bool, started: &str) {
        self.counts.retain(|(key, _)| match key.strip_prefix('@') {
            Some(domain) => lists.email.iter().any(|e| e == domain),
            None => lists.url.contains(key),
        });
        match field {
            AddressField::Email => {
                for address in added(text, started).into_iter().filter(|a| is_address(a)) {
                    let domain = address.split_once('@').map_or(address, |a| a.1).to_lowercase();
                    if lists.email.contains(&domain) {
                        self.count_one(format!("@{domain}"));
                    }
                    if remember {
                        self.remember(address);
                    }
                }
            }
            AddressField::Url => {
                let host = host_of(text);
                // the app's own (a browser's page, only added to): not the user's to count
                if host != host_of(started) {
                    let ends = lists.url.iter().filter(|u| host.len() > u.len() && host.ends_with(*u));
                    if let Some(suffix) = first_max_by(ends, |u| u.len()) {
                        self.count_one(suffix.clone());
                    }
                }
            }
        }
    }

    fn count_one(&mut self, key: String) {
        let count = self.count(&key).wrapping_add(1);
        oput(&mut self.counts, key, count);
    }

    // put first, its count one more
    fn remember(&mut self, address: &str) {
        let old = self.addresses.iter().position(|a| same_address(&a.address, address));
        let count = old.map_or(0, |i| self.addresses.remove(i).count).wrapping_add(1);
        self.addresses.insert(0, RememberedAddress { address: address.into(), count });
        self.addresses.truncate(MAX_ADDRESSES);
    }

    pub fn forget(&mut self, address: &str) {
        self.addresses.retain(|a| !same_address(&a.address, address));
    }

    /// The suffixes' counts stay.
    pub fn forget_addresses(&mut self) {
        self.addresses.clear();
    }

    /// A backup's put back: larger counts, this book's addresses first; putting the same back twice loses nothing.
    pub fn merge(&mut self, other: &AddressBook) {
        for (key, n) in &other.counts {
            let count = oget(&self.counts, key.as_str()).map_or(*n, |c| *c.max(n));
            oput(&mut self.counts, key.clone(), count);
        }
        let theirs: HashMap<String, i32> =
            other.addresses.iter().map(|a| (a.address.to_lowercase(), a.count)).collect();
        let mut known = HashSet::new();
        for a in &mut self.addresses {
            let key = a.address.to_lowercase();
            a.count = theirs.get(&key).map_or(a.count, |n| a.count.max(*n));
            known.insert(key);
        }
        self.addresses.extend(other.addresses.iter().filter(|a| known.insert(a.address.to_lowercase())).cloned());
        self.addresses.truncate(MAX_ADDRESSES);
    }

    pub fn serialize_counts(&self) -> String {
        self.counts.iter().map(|(key, n)| format!("{n}\t{key}")).collect::<Vec<_>>().join("\n")
    }

    pub fn serialize_addresses(&self) -> String {
        self.addresses.iter().map(|a| format!("{}\t{}", a.count, a.address)).collect::<Vec<_>>().join("\n")
    }

    /// A bad line dropped; bounded as written.
    pub fn parse(counts: &str, addresses: &str) -> Self {
        let mut counted: OMap<String, i32> = Vec::new();
        let mut places = HashMap::new();
        let keys =
            entries(counts).filter(|(_, key)| !key.is_empty() && len16(key) <= MAX_LENGTH && !key.contains('\t'));
        for (n, key) in keys {
            let place = *places.entry(key).or_insert(counted.len());
            match counted.get_mut(place) {
                Some(c) => c.1 = c.1.max(n),
                None => counted.push((key.into(), n)),
            }
        }
        counted.sort_by_key(|c| std::cmp::Reverse(c.1));
        counted.truncate(MAX_COUNTS);
        let mut seen = HashSet::new();
        let kept = entries(addresses).filter(|(_, a)| is_address(a) && seen.insert(a.to_lowercase()));
        let kept = kept.take(MAX_ADDRESSES).map(|(count, a)| RememberedAddress { address: a.into(), count });
        Self { counts: counted, addresses: kept.collect() }
    }
}

fn entries(raw: &str) -> impl Iterator<Item = (i32, &str)> {
    lines(raw).filter_map(|line| {
        let (n, key) = line.split_once('\t')?;
        Some((to_int(n).filter(|n| *n > 0)?, key))
    })
}

fn host_of(text: &str) -> String {
    let text = trim(text);
    let host = text.split_once("://").map_or(text, |t| t.1);
    host.split(['/', '?', '#', ':']).next().unwrap_or(host).to_lowercase()
}

/// A name, one `@`, a domain with a dot, no space nor separator.
pub fn is_address(s: &str) -> bool {
    if len16(s) > MAX_LENGTH || s.contains(|c| is_separator(c) || matches!(c, '<' | '>' | '"')) {
        return false;
    }
    // labels between single dots: not me@qq.com。 nor a@b.com/x, kept and offered for good
    s.split_once('@').is_some_and(|(name, domain)| !name.is_empty() && domain.contains('.') && is_domain(domain))
}

// `now`'s but as many of each as `before` had: what the user added
fn added<'a>(now: &'a str, before: &str) -> Vec<&'a str> {
    let mut had: HashMap<&str, usize> = HashMap::new();
    for token in before.split(is_separator) {
        *had.entry(token).or_default() += 1;
    }
    let mut out = Vec::new();
    for token in now.split(is_separator).filter(|t| !t.is_empty()) {
        match had.get_mut(token) {
            Some(n) if *n > 0 => *n -= 1,
            _ => out.push(token),
        }
    }
    out
}
