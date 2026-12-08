// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Address endings from the user's lists, most used first, and in an email field whole addresses used before, ahead (ime-core's
//! `AddressSuggestions`). Email: before `@`, suffixes (cursor at the end, or before `@` with no name yet); after it, those
//! continuing what follows. URL: empty, `https://` and `www.`; after a host, suffixes it lacks; a half-typed suffix
//! (`baidu.c`) is completed, but none after one the host has (`sina.com.c`: `.com.cn`'s `n` alone). Only after ASCII names
//! (none after 张三) and at the end of what is typed; mid-address, remembered ones alone.

use std::collections::HashSet;

use youmo_engine::english::chars::equals_ignore_case;
use youmo_scene::kt::len16;

use crate::address_book::{AddressBook, AddressField, AddressLists, is_separator, same_address};

/// Tapped: `delete_before`/`delete_after` units go, `text` in their place, the cursor `cursor` units into it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddressSuggestion {
    pub shown: String,
    pub text: String,
    pub cursor: usize,
    pub delete_before: usize,
    pub delete_after: usize,
}

impl AddressSuggestion {
    fn new(shown: &str, text: &str) -> Self {
        Self { shown: shown.into(), text: text.into(), cursor: len16(text), delete_before: 0, delete_after: 0 }
    }
}

/// The most used first.
pub const ADDRESSES_SHOWN: usize = 5;

/// `read`: a token that fills it was cut and gets nothing; `book` None where not used (「不用我的输入习惯」).
pub fn suggest(
    field: AddressField,
    before: &str,
    after: &str,
    lists: &AddressLists,
    book: Option<&AddressBook>,
    read: usize,
) -> Vec<AddressSuggestion> {
    let head = before.rsplit(is_separator).next().unwrap_or(before);
    let tail = after.split(is_separator).next().unwrap_or(after);
    // its start not read: replaced in part, a surrogate pair maybe split; or its end: what follows the read part would stay
    // after the address put in
    let cut = |token: &str, whole: &str| token.len() == whole.len() && len16(whole) >= read;
    if cut(head, before) || cut(tail, after) {
        return Vec::new();
    }
    match field {
        AddressField::Email => email(head, tail, lists, book),
        AddressField::Url => url(head, tail, lists, book),
    }
}

// a word in Chinese (天气, 张三) is neither
fn is_host_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || ".-_".contains(c)
}

/// What follows `start` in `s`, any case.
fn after_start(s: &str, start: &str) -> Option<String> {
    let [s, start] = [s, start].map(|t| t.encode_utf16().collect::<Vec<_>>());
    let (head, rest) = s.split_at_checked(start.len())?;
    equals_ignore_case(head, &start).then(|| String::from_utf16_lossy(rest))
}

fn email(head: &str, tail: &str, lists: &AddressLists, book: Option<&AddressBook>) -> Vec<AddressSuggestion> {
    let token = format!("{head}{tail}");
    let known = book.map_or(&[][..], |b| &b.addresses).iter();
    let mut known: Vec<_> =
        known.filter(|a| after_start(&a.address, head).is_some() && !same_address(&a.address, &token)).collect();
    // stable: of the same count, the latest used first, as the book keeps them
    known.sort_by_key(|a| std::cmp::Reverse(a.count));
    let (delete_before, delete_after) = (len16(head), len16(tail));
    let whole =
        |address: &str| AddressSuggestion { delete_before, delete_after, ..AddressSuggestion::new(address, address) };
    let mut out: Vec<_> = known.into_iter().take(ADDRESSES_SHOWN).map(|a| whole(&a.address)).collect();
    let (name, domain) = head.split_once('@').map_or((head, None), |(n, d)| (n, Some(d)));
    // a name may carry a +tag (a+tag@), a domain may not
    let typed = name.chars().all(|c| is_host_char(c) || c == '+') && domain.is_none_or(|d| d.chars().all(is_host_char));
    if !tail.is_empty() || !typed {
        return out;
    }
    let suffixes = ranked(&lists.email, book, "@").into_iter().filter_map(|end| {
        let suffix = format!("@{end}");
        Some(match domain {
            // no name yet: the cursor before the @, for the name next
            None if name.is_empty() => AddressSuggestion { cursor: 0, ..AddressSuggestion::new(&suffix, &suffix) },
            None => AddressSuggestion::new(&suffix, &suffix),
            Some(domain) => AddressSuggestion::new(&suffix, &after_start(end, domain).filter(|rest| !rest.is_empty())?),
        })
    });
    // a suffix that makes an address offered already is not offered again
    let made: HashSet<String> = out.iter().map(|a| a.text.to_lowercase()).collect();
    out.extend(suffixes.filter(|s| !made.contains(&format!("{head}{}", s.text).to_lowercase())));
    out
}

fn url(head: &str, tail: &str, lists: &AddressLists, book: Option<&AddressBook>) -> Vec<AddressSuggestion> {
    let start = |s: &str| AddressSuggestion::new(s, s);
    if head.is_empty() && tail.is_empty() {
        return vec![start("https://"), start("www.")];
    }
    let (scheme, host) = head.split_once("://").map_or((false, head), |h| (true, h.1));
    if host.is_empty() && scheme && tail.is_empty() {
        return vec![start("www.")];
    }
    // where the host ends: the path, the query, the port
    let inside = !tail.is_empty() && !tail.starts_with(['/', '?', '#', ':']);
    let ends = |host: &str| lists.url.iter().any(|end| begun(host, end, len16(end)));
    if inside || host.is_empty() || host.ends_with('.') || !host.chars().all(is_host_char) || ends(host) {
        return Vec::new();
    }
    let ranked = ranked(&lists.url, book, "");
    // a suffix begun (baidu.c), the longest, after a name: those continuing it; none where the host has one already
    // (sina.cn.c)
    let longest = |end: &str| (2..len16(end)).rev().find(|&n| host.len() > n && begun(host, end, n));
    let begun: Vec<(&String, usize)> = ranked.iter().filter_map(|end| Some((*end, longest(end)?))).collect();
    if begun.is_empty() {
        return ranked.into_iter().map(|end| start(end)).collect();
    }
    let mut seen = HashSet::new();
    let rest = |end: &str, n: usize| String::from_utf16_lossy(&end.encode_utf16().skip(n).collect::<Vec<_>>());
    // sina.com.c: not .com nor .cn after the .com it has, .com.cn's n alone
    let open = begun.into_iter().filter(|(_, n)| !ends(&host[..host.len() - n]));
    open.map(|(end, n)| AddressSuggestion::new(end, &rest(end, n)))
        .filter(|s| seen.insert(s.text.to_lowercase()))
        .collect()
}

/// The host, ASCII, ends in the first `n` units of `end`, any case.
fn begun(host: &str, end: &str, n: usize) -> bool {
    let [host, end] = [host, end].map(|t| t.encode_utf16().collect::<Vec<_>>());
    host.len() >= n && equals_ignore_case(&host[host.len() - n..], &end[..n])
}

// of the same count in the list's order
fn ranked<'a>(list: &'a [String], book: Option<&AddressBook>, mark: &str) -> Vec<&'a String> {
    let mut out: Vec<&String> = list.iter().collect();
    if let Some(book) = book {
        out.sort_by_cached_key(|end| std::cmp::Reverse(book.count(&format!("{mark}{end}"))));
    }
    out
}
