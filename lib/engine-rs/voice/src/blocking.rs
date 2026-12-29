// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Blocked words as typing blocks them (`VoiceBlocking`): a word, not a run of characters (开饭 blocked took 开饭店
//! and 打开饭盒). Fun-ASR gives one result: a blocked word standing in it is written another way that sounds the same,
//! else recognized again with it banned, else taken out ([gapped]).

use crate::choice::Language;
use crate::jmath::{binary_search, max_by_index};
use crate::jtext::{Text, among, code_point_at, contains, index_of, is_han_script, is_ws};
use crate::marks;
use std::collections::HashMap;
use youmo_engine::voice::rerank::bare;

/// What a blocked word in Fun-ASR's one result comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Nothing blocked left in [text].
    Clean(Text),
    /// No other writing found: recognize again with these phrases banned; the text the one judged.
    Redecode(Vec<Text>, Text),
}

// a blocked word has no space in it: VoiceText takes out those X-ASR puts by Chinese, not those by letters
fn typed(text: &[u16]) -> Text {
    text.iter().copied().filter(|&c| !is_ws(c)).collect()
}

/// [typed], and whether a space stood before each of its characters: letters it brings together are not one word.
struct Spaced {
    typed: Text,
    gaps: Vec<bool>,
}

impl Spaced {
    fn of(text: &[u16]) -> Self {
        let kept = || (0..text.len()).filter(|&i| !is_ws(text[i]));
        Spaced { typed: kept().map(|i| text[i]).collect(), gaps: kept().map(|i| i > 0 && is_ws(text[i - 1])).collect() }
    }

    // `at` inside a run of letters or digits: hell is not in hello, nor sex in sexy
    fn inside(&self, at: usize) -> bool {
        let latin = |c: u16| c < 0x80 && (c as u8).is_ascii_alphanumeric();
        at > 0 && at < self.typed.len() && !self.gaps[at] && latin(self.typed[at - 1]) && latin(self.typed[at])
    }

    // every occurrence when there are no boundaries: a recognizer without them can't tell 开饭 from 打开饭盒
    fn stands_at(&self, word: &[u16], boundaries: Option<&[i32]>) -> Vec<usize> {
        let mut found = Vec::new();
        let mut at = index_of(&self.typed, word, 0);
        while let Some(a) = at {
            let ends = [a, a + word.len()];
            let split = boundaries.is_none_or(|b| ends.iter().all(|&e| binary_search(b, e as i32) >= 0));
            if split && !ends.iter().any(|&e| self.inside(e)) {
                found.push(a);
            }
            at = index_of(&self.typed, word, a + 1);
        }
        found
    }

    /// Of [blocked], those standing as words somewhere.
    fn standing(&self, blocked: &[Text], boundaries: Option<&[i32]>) -> Vec<Text> {
        let stands = |w: &&Text| !w.is_empty() && !self.stands_at(w, boundaries).is_empty();
        blocked.iter().filter(stands).cloned().collect()
    }
}

/// Typed without the recognizer's spaces; those with a blocked word in them at all, the only ones to split.
pub fn suspects(nbest: &[Text], blocked: &[Text]) -> Vec<Text> {
    let mut out: Vec<Text> = Vec::new();
    for t in nbest.iter().map(|t| typed(t)) {
        if blocked.iter().any(|b| contains(&t, b)) && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// The first in which none of [blocked] stands as words; none if none. Below the first, only one without them at all;
/// the [last] search takes one standing-free below its first.
pub fn pick(nbest: &[Text], blocked: &[Text], boundaries: &HashMap<Text, Vec<i32>>, last: bool) -> Option<usize> {
    (0..nbest.len()).find(|&i| {
        let text = Spaced::of(&nbest[i]);
        let boundaries = boundaries.get(&text.typed).map(Vec::as_slice);
        if i > 0 && !last {
            !blocked.iter().any(|word| contains(&text.typed, word))
        } else {
            text.standing(blocked, boundaries).is_empty()
        }
    })
}

/// Fun-ASR's one result, typed: each blocked word standing in it written as the likeliest of the ways the language's
/// alike gives that sound the same, if none of them leaves a blocked word standing; else, to be recognized again. One
/// with no such way that is never taken out ([gapped]) costs the others nothing: they are written another way still.
pub fn fix(text: &[u16], blocked: &[Text], language: &mut dyn Language) -> Fix {
    let words: Vec<Text> = blocked.iter().filter(|w| !w.is_empty()).cloned().collect();
    let mut said = Spaced::of(text);
    // each live update comes here: the language's answer only where a blocked word occurs
    if !words.iter().any(|w| contains(&said.typed, w)) {
        return Fix::Clean(text.to_vec());
    }
    let boundaries = language.boundaries(std::slice::from_ref(&said.typed)).remove(&said.typed);
    let standing = said.standing(&words, boundaries.as_deref());
    if standing.is_empty() {
        return Fix::Clean(text.to_vec());
    }
    let mut left: Vec<Text> = Vec::new();
    for word in &standing {
        // as long as the word, so the words around keep their places
        let ways: Vec<Text> = language
            .alike(word)
            .into_iter()
            .filter(|way| way != word && way.len() == word.len() && !words.iter().any(|w| contains(way, w)))
            .collect();
        if ways.is_empty() && stays(word) {
            left.push(word.clone());
            continue;
        }
        if ways.is_empty() {
            return Fix::Redecode(standing, text.to_vec());
        }
        let at = said.stands_at(word, boundaries.as_deref());
        let texts: Vec<Text> = ways
            .iter()
            .map(|way| {
                let mut t = said.typed.clone();
                for &from in &at {
                    t.splice(from..from + word.len(), way.iter().copied());
                }
                t
            })
            .collect();
        let bares: Vec<Text> = texts.iter().map(|t| bare(t)).collect();
        // an answer not one score a text is none, as the rerank takes it, not a panic across the door
        let best = match language.log_probs(&bares).filter(|s| s.len() == texts.len()) {
            Some(s) => max_by_index(texts.len(), |i| s[i]),
            None => 0,
        };
        said.typed.clone_from(&texts[best]);
    }
    // a new writing may make a blocked word with what is next to it (开 放饭 for 开饭 and 放饭)
    let again = language.boundaries(std::slice::from_ref(&said.typed)).remove(&said.typed);
    if said.standing(&words, again.as_deref()).iter().any(|w| !left.contains(w)) {
        return Fix::Redecode(standing, text.to_vec());
    }
    // written back over the text's own characters, so its spaces stay (「I love you」)
    let mut out = text.to_vec();
    let mut k = 0;
    for c in out.iter_mut() {
        if !is_ws(*c) {
            *c = said.typed[k];
            k += 1;
        }
    }
    if left.is_empty() { Fix::Clean(out) } else { Fix::Redecode(left, out) }
}

// typed as heard where it has no other writing, no gap left: one with letters beside its characters, or a sentence
fn stays(word: &[u16]) -> bool {
    let han = word.iter().filter(|&&c| is_han_script(u32::from(c))).count();
    word.len() > 12 || (han > 0 && han < word.len())
}

/// The last resort: [text] with each of [phrases] taken out, but for one with letters or a whole sentence.
pub fn gapped(text: &[u16], phrases: &[Text]) -> Text {
    let phrases: Vec<Text> = phrases.iter().filter(|p| !stays(p)).cloned().collect();
    deleted(text, &phrases)
}

/// [text] with each of [phrases] taken out, and a mark the gap would double or lead with.
pub fn deleted(text: &[u16], phrases: &[Text]) -> Text {
    let mut words: Vec<&Text> = phrases.iter().filter(|p| !p.is_empty()).collect();
    words.sort_by_key(|w| std::cmp::Reverse(w.len()));
    let mut out = Text::new();
    let mut gap = false;
    let mut i = 0;
    while i < text.len() {
        let end = words.iter().find_map(|w| matched_to(text, i, w));
        let c = text[i];
        i = end.unwrap_or(i + 1);
        let last = out.last().copied();
        if end.is_some() {
            gap = true;
        } else if gap && is_ws(c) && last.is_none_or(is_ws) {
            // 「oh damn it」 is 「oh it」, one space
        } else if gap && among(c, marks::JOINING) && last.is_none_or(|l| among(l, marks::JOINING)) {
            // the mark after the gap ends what the one before it ended
            if let Some(l) = out.last_mut() {
                *l = c;
            }
        } else {
            out.push(c);
            gap = false;
        }
    }
    out
}

// found as fix finds it, the recognizer's spaces inside passed over (坏 词 for 坏词): else it would never go
fn matched_to(text: &[u16], from: usize, word: &[u16]) -> Option<usize> {
    let mut i = from;
    for (k, &c) in word.iter().enumerate() {
        if k > 0 {
            while i < text.len() && is_ws(text[i]) && !is_ws(c) {
                i += 1;
            }
        }
        if i >= text.len() || text[i] != c {
            return None;
        }
        i += 1;
    }
    Some(i)
}

/// Fun-ASR's one result with each 生僻字屏蔽 character written as the likeliest of the common characters the
/// language's alike gives that sound the same; one with none stays.
pub fn unheld(text: &[u16], held: &std::collections::HashSet<Text>, language: &mut dyn Language) -> Text {
    if held.is_empty() {
        return text.to_vec();
    }
    let mut out = text.to_vec();
    let mut i = 0;
    while i < out.len() {
        let n = code_point_at(&out, i).1;
        let c = out[i..i + n].to_vec();
        if held.contains(&c) {
            let ways: Vec<Text> = language.alike(&c).into_iter().filter(|w| !held.contains(w) && *w != c).collect();
            if !ways.is_empty() {
                let texts: Vec<Text> = ways.iter().map(|w| [&out[..i], &w[..], &out[i + n..]].concat()).collect();
                let bares: Vec<Text> = texts.iter().map(|t| bare(t)).collect();
                let best = match language.log_probs(&bares).filter(|s| s.len() == ways.len()) {
                    Some(s) => max_by_index(ways.len(), |k| s[k]),
                    None => 0,
                };
                out = texts[best].clone();
                i += ways[best].len();
                continue;
            }
        }
        i += n;
    }
    out
}
