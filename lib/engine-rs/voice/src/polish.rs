// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The polish tagger's labels and the stream over them (`VoicePolishTags`, `VoicePolishVocab`, `VoicePolishStream`),
//! following voice-eval's `tags.py` character for character. The tagger is the platform's model: a [Tagger] that has
//! no labels yet answers none, and the step that asked leaves the stream half way, for its owner to put back as it was
//! and run again once the labels came.

use crate::jtext::{Text, among, ch, letter, push_code_point, starts_with, u16s};
use crate::marks::{self, SEAM, unseamed};
use crate::numbers::{self, Kind};
use crate::said;
use std::collections::{HashMap, HashSet};
use youmo_engine::text::{is_ideographic, is_letter, is_letter_or_digit};

pub const KEEP: i32 = 0;
pub const DEL: i32 = 1;
// U+0085 too, which Python's \s takes and Kotlin's isWhitespace does not
const DROPPED: &str = "《》·\u{85}";
const ASCII: u32 = 0x80;
/// How far back a deleted run is looked for as said before.
pub const REPEAT_BACK: usize = 20;
// as long as a stream holds a copy unfrozen (under half its window)
pub const SENTENCE_LONGEST: usize = WINDOW / 2 - 1;
const CLOSING_QUOTES: &str = "”’\"";
// the longest part a stutter repeats side by side
const STUTTER_LONGEST: usize = 6;
// a sound alone is a filler wherever it comes again
const SOUNDS: &str = "嗯呃额啊唔哦噢欸诶呀哈";
// an English word's mark, a space after it before the next word (「OK. Thanks」, 「e.g. this」)
const WORD_ENDS: &str = ",?!:;.";
/// Never deleted; 点 among them (三点五).
pub const NUMBER_CHARS: &str = "一二两三四五六七八九十百千万亿零〇幺点";
// the marks Fun-ASR writes: those the tagger writes, their ASCII forms, quotes; not ' (don't); and the seam
const FUN_MARKS: &str = "，。？！、…：；“”,.?!:;\"‘’\u{2063}";
// a talk's end the recognizer marked itself: its mark stays, whatever it is
const RECOGNIZED_MARKS: &str = "，。？！、…：；“”,.?!:;\"‘’\u{2063}…";

fn cp_in(c: u32, set: &str) -> bool {
    set.chars().any(|s| s as u32 == c)
}

fn is_ascii_word(c: u32) -> bool {
    c < 0x80 && is_letter_or_digit(c)
}

fn is_digit(c: u32) -> bool {
    (0x30..=0x39).contains(&c)
}

fn is_han(c: u32) -> bool {
    is_ideographic(c)
}

fn wide_index(c: u32) -> Option<usize> {
    marks::WIDE.chars().position(|w| w as u32 == c)
}

fn ascii_mark(i: usize) -> u16 {
    marks::ASCII.as_bytes()[i].into()
}

fn number_break(s: &[u16]) -> bool {
    marks::NUMBER_BREAKS.iter().any(|b| u16s(b) == s)
}

fn codes(s: &[u16]) -> Vec<u32> {
    youmo_engine::text::code_points(s).collect()
}

/// The labels' names, in the model's `polish-tagger.json` order.
#[derive(Clone, Debug)]
pub struct VoicePolishTags {
    pub ops: Vec<Text>,
    pub afters: Vec<Text>,
    kinds: Vec<Kind>,
}

/// [VoicePolishTags::read]'s normed text and, per character, its space before, ASCII mark and, unmarked, the marks after.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub text: Vec<u32>,
    pub spaced: Vec<bool>,
    pub ascii: Vec<bool>,
    pub marks: Option<Vec<Text>>,
}

impl VoicePolishTags {
    pub fn new(ops: &[&str], afters: &[&str], nums: &[&str]) -> Self {
        assert!(ops.first() == Some(&"keep") && ops.get(1) == Some(&"del"), "ops start keep, del: {ops:?}");
        assert!(afters.first() == Some(&""), "afters start with nothing: {afters:?}");
        let kinds: Vec<Kind> = nums.iter().map(|n| Kind::of(n)).collect();
        assert!(kinds.first() == Some(&Kind::None), "nums start with none: {nums:?}");
        VoicePolishTags {
            ops: ops.iter().map(|o| u16s(o)).collect(),
            afters: afters.iter().map(|a| u16s(a)).collect(),
            kinds,
        }
    }

    /// What the labels of normed [text] write.
    #[allow(clippy::too_many_arguments)]
    pub fn apply(
        &self,
        text: &[u32],
        op: &[i32],
        after: &[i32],
        spaced: Option<&[bool]>,
        num: Option<&[i32]>,
        ascii: Option<&[bool]>,
        marks: Option<&[Text]>,
        end: bool,
    ) -> Text {
        assert!(op.len() == text.len() && after.len() == text.len(), "a label each");
        assert!(num.is_none_or(|n| n.len() == text.len()), "a number class each");
        let mut out = Text::new();
        let mut run = Text::new();
        let mut run_kinds: Vec<Kind> = Vec::new();
        let flush = |out: &mut Text, run: &mut Text, run_kinds: &mut Vec<Kind>| {
            if run.is_empty() {
                return;
            }
            // the class most of its characters have, the first of them on a tie
            let mut counts: HashMap<Kind, usize> = HashMap::new();
            for k in run_kinds.iter() {
                *counts.entry(*k).or_default() += 1;
            }
            let mut kind = run_kinds[0];
            for k in run_kinds.iter() {
                if counts[k] > counts[&kind] {
                    kind = *k;
                }
            }
            out.extend(numbers::written(run, kind));
            run.clear();
            run_kinds.clear();
        };
        for i in 0..text.len() {
            let written: Text = match op[i] {
                KEEP => kept(text[i], &run, &out, ascii.and_then(|a| a.get(i)) == Some(&true)),
                DEL => Text::new(),
                o => self.ops[o as usize].clone(),
            };
            let kind = num.map_or(Kind::None, |n| self.kinds[n[i] as usize]);
            if !written.is_empty() {
                // an English letter or digit is no part of one (Windows11: the space before 11 kept)
                let first = crate::jtext::code_point_at(&written, 0).0;
                if kind != Kind::None && !number_break(&written) && first >= ASCII {
                    run.extend_from_slice(&written);
                    run_kinds.push(kind);
                } else {
                    flush(&mut out, &mut run, &mut run_kinds);
                    if op[i] == KEEP && spaced.and_then(|s| s.get(i)) == Some(&true) && ends_a_word(&out) {
                        out.push(0x20);
                    }
                    out.extend_from_slice(&written);
                }
            }
            let mark = self.mark_after(i, after, marks, op[i], &out, &run);
            if !mark.is_empty() {
                flush(&mut out, &mut run, &mut run_kinds);
                out.extend_from_slice(&mark);
            }
        }
        flush(&mut out, &mut run, &mut run_kinds);
        if let Some(m) = self.end_mark(end, marks, op, after, &out) {
            out.extend(m);
        }
        // a pause's mark before another mark goes; 「……」 is one mark inside
        crate::jtext::replace(&without_pause_before_mark(&out), &u16s("…"), &u16s("……"))
    }

    // Fun-ASR leaves some fluent talk unmarked, its end too: the labels' stop at the last characters
    fn end_mark(&self, end: bool, marks: Option<&[Text]>, op: &[i32], after: &[i32], out: &[u16]) -> Option<Text> {
        if !end || marks.is_none() {
            return None;
        }
        let &last = out.iter().rev().find(|&&c| !crate::jtext::is_ws(c))?;
        if among(last, RECOGNIZED_MARKS) {
            return None;
        }
        for i in (0..op.len()).rev() {
            let mark = &self.afters[after[i] as usize];
            if !mark.is_empty() {
                return if among(mark[0], marks::STOPS) { Some(english_end(mark, out)) } else { None };
            }
            if op[i] != DEL {
                return None;
            }
        }
        None
    }

    // a deleted sound's own mark would lead the text (「嗯，我」) or double another (「好。嗯，我」)
    fn mark_after(&self, i: usize, after: &[i32], marks: Option<&[Text]>, op: i32, out: &[u16], run: &[u16]) -> Text {
        let Some(marks) = marks else { return self.afters[after[i] as usize].clone() };
        let own = marks.get(i).cloned().unwrap_or_default();
        let mark = if own.contains(&SEAM) { seam_mark(&unseamed(&own), &self.afters[after[i] as usize]) } else { own };
        if mark.is_empty() || op != DEL || !run.is_empty() {
            return mark;
        }
        let Some(&last) = out.last() else { return Text::new() };
        if !number_break(&[last]) {
            return mark;
        }
        // a stop after a pause ends the sentence in its place (「好，嗯。」 is 「好。」)
        if among(last, marks::PAUSE_BEFORE) && among(mark[0], marks::STOPS) { mark } else { Text::new() }
    }

    /// Undoes, in place, what the model gets wrong (an English letter always kept, nothing after 。？！, a number's
    /// character never deleted), keeps a run said apart or a whole sentence said again; [lead]: the text before.
    #[allow(clippy::too_many_arguments)]
    pub fn guarded(
        &self,
        text: &[u32],
        op: &mut [i32],
        after: &mut [i32],
        num: Option<&mut [i32]>,
        lead: &[u32],
        words: &[Vec<u32>],
        ends: Option<&[bool]>,
        marks: Option<&[Text]>,
    ) {
        for i in 0..text.len() {
            if text[i] < 0x80 && is_letter(text[i]) {
                op[i] = KEEP;
            }
            if cp_in(text[i], marks::STOPS) {
                after[i] = 0;
            }
            if op[i] == DEL && (cp_in(text[i], NUMBER_CHARS) || is_digit(text[i])) {
                op[i] = KEEP;
            }
        }
        keep_repeats_apart(text, op, lead, ends);
        keep_numbers_apart(text, op);
        let Some(num) = num else { return };
        let all: Vec<u32> = [lead, text].concat();
        said::keep(text, num, lead, marks);
        for (from, to) in find_words(&all, words) {
            for i in from..to {
                if i >= lead.len() {
                    num[i - lead.len()] = 0;
                }
            }
        }
        beside_digits(text, num, lead);
        whole_prices(text, num);
        if let Some(time) = self.kinds.iter().position(|&k| k == Kind::Time) {
            clocks(text, num, time as i32);
        }
        self.keep_values(text, op, after, num, marks.map(|m| &m[lead.len()..]));
    }

    /// A number the labels would write as another stays as said.
    fn keep_values(&self, text: &[u32], op: &[i32], after: &[i32], num: &mut [i32], marks: Option<&[Text]>) {
        let of_it = |i: usize| {
            op[i] == DEL || cp_in(text[i], NUMBER_CHARS) || is_digit(text[i]) || cp_in(text[i], "分之比:.%/")
        };
        let mut i = 0;
        while i < text.len() {
            let from = i;
            // up to a mark, which ends a number
            while i < text.len() && of_it(i) {
                i += 1;
                if after[i - 1] != 0 || marks.is_some_and(|m| !m[i - 1].is_empty()) {
                    break;
                }
            }
            if i == from {
                i += 1;
            } else if num[from..i].iter().any(|&k| k != 0) {
                // 周 of 周五九点
                let part = if from > 0 && !of_it(from - 1) { from - 1..i } else { from..i };
                let (text, op, after) = (&text[part.clone()], &op[part.clone()], &after[part.clone()]);
                let written = |num| self.apply(text, op, after, None, num, None, None, false);
                if !crate::values::same(&written(None), &written(Some(&num[part]))) {
                    num[from..i].fill(0);
                }
            }
        }
    }

    /// [norm]ed [raw] and its per-character facts; [unmarked]: the recognizer's marks apart, after each character.
    pub fn read(raw: &[u16], unmarked: bool) -> Read {
        let all = norm(raw);
        let spaced = spaces(raw, &all);
        let ascii = ascii_marks(raw, &all);
        if !unmarked {
            return Read { text: all, spaced, ascii, marks: None };
        }
        // norm drops the spaces that tell 「OK. Thanks」's mark from 「e.g」's point, so points are judged in raw
        let in_word = points_in_words(raw);
        let mut point = 0;
        let keep: Vec<usize> = (0..all.len())
            .filter(|&i| {
                if all[i] == u32::from(b'.') {
                    let k = in_word.get(point).copied().unwrap_or(false);
                    point += 1;
                    k
                } else {
                    !is_fun_mark(i, all.len(), |k| all[k])
                }
            })
            .collect();
        let mut marks = vec![Text::new(); keep.len()];
        let mut k: isize = -1;
        for i in 0..all.len() {
            if ((k + 1) as usize) < keep.len() && keep[(k + 1) as usize] == i {
                k += 1;
            } else if k >= 0 {
                // English reads ASCII marks after its words, Chinese wide ones
                let wide = wide_index(all[i]);
                let as_is = ascii[i] && wide.is_some() && is_ascii_word(all[keep[k as usize]]);
                match wide.filter(|_| as_is) {
                    Some(w) => marks[k as usize].push(ascii_mark(w)),
                    None => push_code_point(&mut marks[k as usize], all[i]),
                }
            }
        }
        Read {
            text: keep.iter().map(|&i| all[i]).collect(),
            spaced: keep.iter().map(|&i| spaced[i]).collect(),
            ascii: vec![false; keep.len()],
            marks: Some(marks),
        }
    }
}

// where a 。 was taken out: the labels' mark, after a closing quote Fun-ASR wrote before it (「“行”，」)
fn seam_mark(own: &[u16], labels: &[u16]) -> Text {
    if own.iter().all(|&c| among(c, CLOSING_QUOTES)) { [own, labels].concat() } else { own.to_vec() }
}

// English alone ends as English does (「see you tomorrow.」)
fn english_end(mark: &[u16], out: &[u16]) -> Text {
    let &last = out.iter().rev().find(|&&c| !crate::jtext::is_ws(c)).expect("a character");
    if u32::from(last) >= ASCII || !letter(last) || out.iter().any(|&c| is_han(u32::from(c))) {
        return mark.to_vec();
    }
    let c = mark[0];
    if c == ch('。') {
        return u16s(".");
    }
    match wide_index(u32::from(c)) {
        None => mark.to_vec(),
        Some(i) => vec![ascii_mark(i)],
    }
}

// `[，、；：]+(?=[。？！…，])`, every match taken out
fn without_pause_before_mark(s: &[u16]) -> Text {
    let mut out = Text::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if among(s[i], marks::PAUSE_BEFORE) {
            let mut j = i;
            while j < s.len() && among(s[j], marks::PAUSE_BEFORE) {
                j += 1;
            }
            // greedy, then backing off to where the look-ahead holds
            if let Some(k) = (i + 1..=j).rev().find(|&k| k < s.len() && among(s[k], "。？！…，")) {
                i = k;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

// the tagger deletes a word said again further on as a stutter (「可能有两三种可能吧」 lost its second 可能)
fn keep_repeats_apart(text: &[u32], op: &mut [i32], lead: &[u32], ends: Option<&[bool]>) {
    let all: Vec<u32> = [lead, text].concat();
    let mut i = 0;
    while i < text.len() {
        if op[i] != DEL {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < text.len() && op[j] == DEL {
            j += 1;
        }
        if said_apart(&all, lead.len() + i, lead.len() + j) {
            op[i..j].fill(KEEP);
        } else {
            sentences_again(&all, op, lead.len(), i, j, ends);
        }
        i = j;
    }
}

fn not_said(all: &[u32], from: usize, to: usize) -> bool {
    (from..to).any(|k| !is_han(all[k])) || (from..to).all(|k| cp_in(all[k], SOUNDS))
}

// [from, to) is Chinese, no sound alone, written within REPEAT_BACK before it with more than sounds between, and not
// beside a copy of itself: a run inside two copies side by side is a stutter still, a word made of two (「妈妈」) is not
fn said_apart(all: &[u32], from: usize, to: usize) -> bool {
    let n = to - from;
    if not_said(all, from, to) {
        return false;
    }
    let lo = (from as isize - REPEAT_BACK as isize - n as isize).max(0);
    let hi = from as isize - n as isize - 1;
    let earlier = (lo..=hi).any(|s| {
        let s = s as usize;
        same(all, s, from, n) && (s + n..from).any(|k| !cp_in(all[k], SOUNDS))
    });
    if !earlier {
        return false;
    }
    if from >= n && same(all, from - n, from, n) {
        return false;
    }
    if to + n <= all.len() && same(all, to, from, n) {
        return false;
    }
    for p in 1..=STUTTER_LONGEST {
        for s in to.saturating_sub(2 * p)..=from {
            if pair_over(all, s, p, from, to) && same(all, s, s + p, p) {
                return false;
            }
        }
    }
    true
}

// a run over a sentence's end is judged a sentence at a time: 「好的。好的。好的。」 lost its last two as one run
fn sentences_again(all: &[u32], op: &mut [i32], lead: usize, from: usize, to: usize, ends: Option<&[bool]>) {
    let Some(ends) = ends else { return };
    let mut i = from;
    while i < to {
        let mut j = i + 1;
        while j < to && !ends[lead + j] {
            j += 1;
        }
        if sentence_again(all, lead + i, lead + j, ends) {
            op[i..j].fill(KEEP);
        }
        i = j;
    }
}

// 「发微信给我。发微信给我。」 is said twice; a word again across a cut's stop is the cut's overlap, no sentence
fn sentence_again(all: &[u32], from: usize, to: usize, ends: &[bool]) -> bool {
    if not_said(all, from, to) {
        return false;
    }
    let Some(start) = (0..=from).rev().find(|&k| ends[k]) else { return false };
    let Some(end) = (to..=all.len()).find(|&k| ends[k]) else { return false };
    let n = end - start;
    if n > SENTENCE_LONGEST {
        return false;
    }
    (start >= n && ends[start - n] && same(all, start - n, start, n))
        || (end + n <= all.len() && ends[end + n] && same(all, end, start, n))
}

// two copies of p from s that cover from..to and reach past it: a doubled word (妈妈) is not one said side by side
fn pair_over(all: &[u32], s: usize, p: usize, from: usize, to: usize) -> bool {
    let end = s + 2 * p;
    end <= all.len() && to <= end && (s < from || end > to)
}

fn same(all: &[u32], a: usize, b: usize, n: usize) -> bool {
    (0..n).all(|k| all[a + k] == all[b + k])
}

// digits the recognizer wrote stay as written and the characters next to them as said: 3十 is no 310
/// What is between two numbers is not deleted, 343块3毛 becoming 3433毛, but a sound or a 那个 (二零那个二六年).
fn keep_numbers_apart(text: &[u32], op: &mut [i32]) {
    let numeral = |c: u32| cp_in(c, NUMBER_CHARS) || is_digit(c);
    let mut i = 1;
    while i < text.len() {
        let from = i;
        while i < text.len() && op[i] == DEL {
            i += 1;
        }
        if i > from && i < text.len() && numeral(text[from - 1]) && numeral(text[i]) {
            let sound = |c: &char| "嗯呃额啊哦唔诶哎".contains(*c) || !is_letter_or_digit(u32::from(*c));
            let gone: String = text[from..i].iter().filter_map(|&c| char::from_u32(c)).filter(|c| !sound(c)).collect();
            if !["", "那个", "这个"].contains(&gone.as_str()) {
                op[from..i].fill(KEEP);
            }
        }
        i += usize::from(i == from);
    }
}

/// 十点零五 is a clock's, 10:05, only with 分 after it, a time word right before it, 的票 and the like after it or the tagger's say (现在是十点零五,
/// 八点零五分到), and none before a unit or a score's (六点零八级, 考了九点零五分); else its labels are left (增长三点零五).
fn clocks(text: &[u32], num: &mut [i32], time: i32) {
    const UNITS: &str = "米公里厘毫微克千斤吨升度倍元块毛角万亿个折秒平寸英码版人年天小兆赫级伏瓦安比涨跌降%％点";
    const TIMES: &str = "早上 早晨 清晨 上午 中午 下午 傍晚 晚上 夜里 半夜 凌晨 今天 明天 昨天 前天 后天 今早 明早 今晚 明晚 昨晚 \
                         每天 当天 当晚 现在 刚才 时间 闹钟 闹钟定";
    const TIMED: &str = "票 预约 高铁 动车 火车 飞机 航班 车 会 课 电影 闹钟";
    const SCORES: &str = "考了 得了 打了 给了 评分 得分 均分 分数 平均 豆瓣 拿了 得到 打出 满意度 口碑 系数";
    let codes = |s: &str| s.chars().map(u32::from).collect::<Vec<u32>>();
    let numeral = |c: u32| cp_in(c, NUMBER_CHARS) || is_digit(c);
    // where the word of [words] before [at] starts, a 是 的 在 between
    let word = |at: usize, words: &str| {
        let at = at - usize::from(at > 0 && cp_in(text[at - 1], "是的在"));
        words.split_whitespace().map(codes).find(|w| text[..at].ends_with(w)).map(|w| at - w.len())
    };
    // from, to, a clock's
    let mut all: Vec<(usize, usize, bool)> = Vec::new();
    for i in (1..text.len().saturating_sub(2)).filter(|&i| cp_in(text[i], "点") && cp_in(text[i + 1], "零〇")) {
        let from = (0..i).rev().find(|&k| !numeral(text[k])).map_or(0, |k| k + 1);
        let to = i + 3;
        let hour = said::value(&text[from..i]).is_some_and(|h| (0..=24).contains(&h));
        let of_it = hour && said::value(&text[to - 1..to]).is_some_and(|m| (1..10).contains(&m));
        let at = |k: usize, set: &str| text.get(k).is_some_and(|&c| cp_in(c, set));
        let fen = at(to, "分") && !at(to + 1, "之贝米钟");
        if !of_it || num[from..to].iter().all(|&k| k == 0) || (at(to, "分") && !fen) || at(to, UNITS) {
            continue;
        }
        // 十点零五分十秒
        if fen && text.get(to + 1).is_some_and(|&c| numeral(c)) {
            num[from..=to].fill(0);
            continue;
        }
        // 股价现在是九点零七
        let timed = word(from, TIMES).is_some_and(|w| w == 0 || !cp_in(text[w - 1], "价率值数"));
        let score = fen && word(from, SCORES).is_some();
        // 七点零五的票
        let kept = at(to, "的") && TIMED.split(' ').any(|w| text[to + 1..].starts_with(&codes(w)));
        let sign = (fen || timed || kept || num[from..to].contains(&time)) && !score;
        all.push((from, to + usize::from(fen), sign));
    }
    // 早上八点零五到九点零五: one is as the other
    let ranged = |a: &(usize, usize, bool), b: &(usize, usize, bool)| a.1 + 1 == b.0 && cp_in(text[a.1], "到至");
    for i in 1..all.len() {
        if ranged(&all[i - 1], &all[i]) {
            let sign = all[i - 1].2 || all[i].2;
            (all[i - 1].2, all[i].2) = (sign, sign);
        }
    }
    for (from, to, _) in all.into_iter().filter(|one| one.2) {
        num[from..to].fill(time);
    }
}

/// 四十七块三, 五块五: one side in digits puts the other in digits.
fn whole_prices(text: &[u32], num: &mut [i32]) {
    let one = |i: usize| text.get(i).is_some_and(|&c| cp_in(c, "一二三四五六七八九"));
    for i in (1..text.len().saturating_sub(1)).filter(|&i| cp_in(text[i], "块")) {
        let ends = text.get(i + 2).is_none_or(|&c| cp_in(c, "的了吧呢吗啊，。？！、"));
        if !ends || !one(i + 1) || !cp_in(text[i - 1], NUMBER_CHARS) {
            continue;
        }
        if num[i - 1] != 0 {
            num[i + 1] = num[i - 1];
        } else if num[i + 1] != 0 && (i == 1 || !cp_in(text[i - 2], NUMBER_CHARS)) {
            num[i - 1] = num[i + 1];
        }
    }
}

fn beside_digits(text: &[u32], num: &mut [i32], lead: &[u32]) {
    for i in -1..text.len() as isize {
        let digit = if i < 0 { lead.last().is_some_and(|&c| is_digit(c)) } else { is_digit(text[i as usize]) };
        if !digit {
            continue;
        }
        let mut j = i - 1;
        while j >= 0 && num[j as usize] != 0 && !is_digit(text[j as usize]) {
            num[j as usize] = 0;
            j -= 1;
        }
        let mut j = (i + 1) as usize;
        while j < text.len() && num[j] != 0 && !is_digit(text[j]) {
            num[j] = 0;
            j += 1;
        }
    }
}

fn find_words(text: &[u32], words: &[Vec<u32>]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for word in words {
        if word.len() > text.len() {
            continue;
        }
        for i in 0..=text.len() - word.len() {
            if word.iter().enumerate().all(|(k, &c)| text[i + k] == c) {
                found.push((i, i + word.len()));
            }
        }
    }
    found
}

// a mark English wrote after an English letter, as English writes it: norm made it full width
fn kept(c: u32, run: &[u16], out: &[u16], english: bool) -> Text {
    let after_letter = run.last().or(out.last()).is_some_and(|&l| u32::from(l) < ASCII && letter(l));
    match wide_index(c) {
        Some(w) if english && after_letter => vec![ascii_mark(w)],
        _ => {
            let mut t = Text::new();
            push_code_point(&mut t, c);
            t
        }
    }
}

// an English word, or its mark (「Yes, I」: the space after the comma kept)
fn ends_a_word(out: &[u16]) -> bool {
    out.last().is_some_and(|&l| is_ascii_word(u32::from(l)) || among(l, WORD_ENDS))
}

fn is_space(c: u32) -> bool {
    c == 0x85 || (c < 0x10000 && crate::jtext::is_ws(c as u16))
}

/// For each normed character, whether the raw text had a space before it between English words or after an English
/// word's mark: the tagger reads none.
pub fn spaces(raw: &[u16], normed: &[u32]) -> Vec<bool> {
    let mut wanted = Vec::new();
    let mut last_word = false;
    let mut gap = false;
    for c in codes(raw) {
        if is_ascii_word(c) {
            wanted.push(last_word && gap);
            last_word = true;
            gap = false;
        } else if is_space(c) {
            gap = true;
        } else if last_word && !gap && c < ASCII && cp_in(c, WORD_ENDS) {
        } else {
            last_word = false;
            gap = false;
        }
    }
    let mut k = 0;
    normed
        .iter()
        .map(|&c| {
            is_ascii_word(c) && {
                let w = wanted.get(k).copied().unwrap_or(false);
                k += 1;
                w
            }
        })
        .collect()
}

/// For each normed character, whether it was an ASCII mark: norm widens both, apply writes this one back.
pub fn ascii_marks(raw: &[u16], normed: &[u32]) -> Vec<bool> {
    let was_ascii: Vec<bool> = codes(raw)
        .into_iter()
        .filter(|&c| wide_index(c).is_some() || (c < ASCII && cp_in(c, marks::ASCII)))
        .map(|c| c < ASCII)
        .collect();
    let mut k = 0;
    normed
        .iter()
        .map(|&c| {
            wide_index(c).is_some() && {
                let w = was_ascii.get(k).copied().unwrap_or(false);
                k += 1;
                w
            }
        })
        .collect()
}

// a point inside a number or a word (3.5, e.g) is part of it
fn is_fun_mark(at: usize, length: usize, code: impl Fn(usize) -> u32) -> bool {
    let c = code(at);
    if c >= 0x10000 || !cp_in(c, FUN_MARKS) {
        return false;
    }
    if c != u32::from(b'.') || at == 0 || at + 1 >= length {
        return true;
    }
    !(is_ascii_word(code(at - 1)) && is_ascii_word(code(at + 1)))
}

/// [raw] without the recognizer's marks, for the tagger to put its own; a space where two English words would join.
pub fn unmarked(raw: &[u16]) -> Text {
    let mut out = Text::new();
    for i in 0..raw.len() {
        if !is_fun_mark(i, raw.len(), |k| u32::from(raw[k])) {
            out.push(raw[i]);
        } else if out.last().is_some_and(|&l| is_ascii_word(u32::from(l)))
            && raw.get(i + 1).is_some_and(|&n| is_ascii_word(u32::from(n)))
        {
            out.push(0x20);
        }
    }
    out
}

// each point norm keeps, in order: its ... are counted with the spaces gone, as norm counts them
fn points_in_words(raw: &[u16]) -> Vec<bool> {
    let at: Vec<usize> = (0..raw.len()).filter(|&i| !crate::jtext::is_ws(raw[i]) && !among(raw[i], DROPPED)).collect();
    let point = |k: usize| k < at.len() && raw[at[k]] == u16::from(b'.');
    let mut out = Vec::new();
    let mut j = 0;
    while j < at.len() {
        if point(j) && point(j + 1) && point(j + 2) {
            j += 3;
            continue;
        }
        if point(j) {
            out.push(!is_fun_mark(at[j], raw.len(), |k| u32::from(raw[k])));
        }
        j += 1;
    }
    out
}

/// As the tagger reads it: no spaces, title marks or ·, 「……」 and ... as one 「…」, ASCII marks full width.
pub fn norm(text: &[u16]) -> Vec<u32> {
    let s: Text = text.iter().copied().filter(|&c| !crate::jtext::is_ws(c) && !among(c, DROPPED)).collect();
    let s = crate::jtext::replace(&s, &u16s("……"), &u16s("…"));
    let mut s = crate::jtext::replace(&s, &u16s("..."), &u16s("…"));
    for c in s.iter_mut() {
        *c = match *c {
            0x2C => ch('，'),
            0x3F => ch('？'),
            0x21 => ch('！'),
            0x3A => ch('：'),
            0x3B => ch('；'),
            o => o,
        };
    }
    codes(&s)
}

/// The model's I/O: ids `[CLS] text [SEP]`, logits a label each.
#[derive(Clone, Debug)]
pub struct VoicePolishVocab {
    ids: HashMap<u32, i64>,
    cls: i64,
    sep: i64,
    unk: i64,
}

impl VoicePolishVocab {
    pub fn new(vocab: &[Text], cls: i64, sep: i64, unk: i64) -> Self {
        let mut ids = HashMap::new();
        for (i, t) in vocab.iter().enumerate() {
            if youmo_engine::text::code_point_count(t) == 1 {
                ids.entry(crate::jtext::code_point_at(t, 0).0).or_insert(i as i64);
            }
        }
        VoicePolishVocab { ids, cls, sep, unk }
    }

    pub fn encode(&self, text: &[u32]) -> Vec<i64> {
        let mut out = Vec::with_capacity(text.len() + 2);
        out.push(self.cls);
        out.extend(text.iter().map(|c| self.ids.get(c).copied().unwrap_or(self.unk)));
        out.push(self.sep);
        out
    }

    /// Each of [n] rows' best label of [logits].
    pub fn best(logits: &[f32], n: usize, width: usize) -> Vec<i32> {
        assert_eq!(logits.len(), n * width, "{} logits, not {n} rows of {width}", logits.len());
        (0..n)
            .map(|row| {
                let mut best = 0;
                for k in 1..width {
                    if logits[row * width + k] > logits[row * width + best] {
                        best = k;
                    }
                }
                best as i32
            })
            .collect()
    }
}

/// A label each of the text asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Labels {
    pub op: Vec<i32>,
    pub after: Vec<i32>,
    pub num: Vec<i32>,
}

/// The polish model, run by the platform: none if its labels are not here yet.
pub trait Tagger {
    fn labels(&mut self, text: &[u32]) -> Option<Labels>;
}

/// No tagger: a stream is never asked of it.
pub struct NoTagger;

impl Tagger for NoTagger {
    fn labels(&mut self, _text: &[u32]) -> Option<Labels> {
        None
    }
}

pub const FREEZE_AFTER: usize = 16;
pub const WINDOW: usize = 64;
// a repeat's first copy before the window's start: REPEAT_BACK and a run's few characters
const REPEAT_LEAD: usize = REPEAT_BACK + 12;
const SENTENCE_ENDS: &str = ".。？！?!\u{2063}";

/// The tagger over streaming text: tagged on the last [WINDOW] characters, a character's labels frozen once
/// [FREEZE_AFTER] follow it or it leaves the window. Where the recogniser rewrites text, labels from the first
/// difference on are dropped, frozen ones too.
#[derive(Clone, Debug)]
pub struct VoicePolishStream {
    tags: VoicePolishTags,
    freeze_after: usize,
    window: usize,
    guard: bool,
    /// The user's words voice put in so far, kept as they are: no number rule may write 十一郎 11郎.
    pub words: Vec<Text>,
    add_marks: bool,
    text: Vec<u32>,
    spaced: Vec<bool>,
    ascii: Vec<bool>,
    marks: Option<Vec<Text>>,
    done: usize,
    seen_op: Vec<i32>,
    seen_after: Vec<i32>,
    seen_num: Vec<i32>,
    frozen: usize,
    // where the recognizer's segments ended, in the tagger's characters
    closed_ends: HashSet<usize>,
    ends_read: Vec<i32>,
    ends_raw: Text,
    stepped_ends: HashSet<usize>,
    stepped_marks: Option<Vec<Text>>,
    // polished again only when the frozen prefix changed
    shown_cut: isize,
    shown_polished: Text,
}

impl VoicePolishStream {
    pub fn new(tags: VoicePolishTags, guard: bool, add_marks: bool) -> Self {
        Self::with_window(tags, FREEZE_AFTER, WINDOW, guard, add_marks)
    }

    pub fn with_window(
        tags: VoicePolishTags,
        freeze_after: usize,
        window: usize,
        guard: bool,
        add_marks: bool,
    ) -> Self {
        assert!(freeze_after < window, "freezeAfter {freeze_after}, window {window}");
        VoicePolishStream {
            tags,
            freeze_after,
            window,
            guard,
            words: Vec::new(),
            add_marks,
            text: Vec::new(),
            spaced: Vec::new(),
            ascii: Vec::new(),
            marks: None,
            done: 0,
            seen_op: Vec::new(),
            seen_after: Vec::new(),
            seen_num: Vec::new(),
            frozen: 0,
            closed_ends: HashSet::new(),
            ends_read: Vec::new(),
            ends_raw: Text::new(),
            stepped_ends: HashSet::new(),
            stepped_marks: None,
            shown_cut: -1,
            shown_polished: Text::new(),
        }
    }

    /// The frozen part polished, then the rest as recognised; none if the tagger's labels are not here yet.
    pub fn update(&mut self, raw: &[u16], ends: &[i32], tagger: &mut dyn Tagger) -> Option<(Text, Text)> {
        self.take(raw);
        self.segments_ended(raw, ends);
        while self.done < self.text.len() {
            let e = self.next_end();
            self.step(e, false, tagger)?;
        }
        // a copy's end come with no new text: judged now, not at the next words
        if self.done == self.text.len() && self.done > 0 && self.ends_moved() {
            self.step(self.done, false, tagger)?;
        }
        Some(self.shown())
    }

    pub fn finish(&mut self, raw: &[u16], ends: &[i32], tagger: &mut dyn Tagger) -> Option<Text> {
        self.take(raw);
        self.segments_ended(raw, ends);
        if self.text.is_empty() {
            return Some(Text::new());
        }
        while self.next_end() < self.text.len() {
            let e = self.next_end();
            self.step(e, false, tagger)?;
        }
        self.step(self.text.len(), true, tagger)?;
        let n = self.text.len();
        Some(self.tags.apply(
            &self.text,
            &self.seen_op[..n],
            &self.seen_after[..n],
            Some(&self.spaced),
            Some(&self.seen_num[..n]),
            Some(&self.ascii),
            self.marks.as_deref(),
            true,
        ))
    }

    /// No more than are frozen; a pause's mark at its very end may still go.
    pub fn frozen_prefix_of(&self, count: usize) -> Text {
        let n = count.min(self.frozen);
        self.tags.apply(
            &self.text[..n],
            &self.seen_op[..n],
            &self.seen_after[..n],
            Some(&self.spaced[..n]),
            Some(&self.seen_num[..n]),
            Some(&self.ascii[..n]),
            self.marks.as_deref(),
            false,
        )
    }

    /// [frozen_prefix_of] as many characters as the tagger reads of [raw].
    pub fn frozen_prefix(&self, raw: &[u16]) -> Text {
        self.frozen_prefix_of(VoicePolishTags::read(raw, !self.add_marks).text.len())
    }

    // a step at most window - freezeAfter long, and none past what is held unfrozen
    fn next_end(&self) -> usize {
        self.text.len().min(self.done + self.window - self.freeze_after).min(self.frozen + self.window)
    }

    fn segments_ended(&mut self, raw: &[u16], ends: &[i32]) {
        if ends == self.ends_read.as_slice() && starts_with(raw, &self.ends_raw) {
            return;
        }
        // labels not frozen yet are judged again with them at the next step, the last at finish
        self.closed_ends = ends
            .iter()
            .map(|&e| VoicePolishTags::read(&raw[..(e as usize).min(raw.len())], !self.add_marks).text.len())
            .collect();
        self.ends_read = ends.to_vec();
        let most = ends.iter().copied().max().unwrap_or(0).max(0) as usize;
        self.ends_raw = raw[..most.min(raw.len())].to_vec();
    }

    fn take(&mut self, raw: &[u16]) {
        let read = VoicePolishTags::read(raw, !self.add_marks);
        let next = read.text;
        let most = self.text.len().min(next.len());
        let mut same = 0;
        while same < most && self.text[same] == next[same] {
            same += 1;
        }
        self.done = self.done.min(same);
        self.frozen = self.frozen.min(same);
        self.text = next;
        let was_spaced = std::mem::replace(&mut self.spaced, read.spaced);
        let was_ascii = std::mem::replace(&mut self.ascii, read.ascii);
        let was_marks = std::mem::replace(&mut self.marks, read.marks);
        // a mark inside the frozen part may still change (Fun rewrites 「好，」 as 「好。」); only settled text is committed
        let changed = |i: usize| {
            self.spaced[i] != was_spaced[i]
                || self.ascii[i] != was_ascii[i]
                || self.marks.as_ref().map(|m| &m[i]) != was_marks.as_ref().map(|m| &m[i])
        };
        if self.shown_cut > self.frozen as isize || (0..self.shown_cut.max(0) as usize).any(changed) {
            self.shown_cut = -1;
        }
        if self.seen_op.len() < self.text.len() {
            self.seen_op.resize(self.text.len(), 0);
            self.seen_after.resize(self.text.len(), 0);
            self.seen_num.resize(self.text.len(), 0);
        }
    }

    fn step(&mut self, end: usize, last: bool, tagger: &mut dyn Tagger) -> Option<()> {
        let start = end.saturating_sub(self.window);
        self.frozen = self.frozen.max(start);
        let part = self.text[start..end].to_vec();
        let labels = tagger.labels(&part)?;
        let (mut op, mut after, mut num) = (labels.op, labels.after, labels.num);
        let mut hold = end;
        let n = end - start;
        assert!(op.len() == n && after.len() == n && num.len() == n, "a label each of {n} characters");
        if self.guard {
            let numbered: Vec<Vec<u32>> =
                self.words.iter().filter(|w| w.iter().any(|&c| among(c, NUMBER_CHARS))).map(|w| codes(w)).collect();
            let longest = numbered.iter().map(Vec::len).max().unwrap_or(0);
            let back = longest.max(REPEAT_LEAD);
            let lead_from = start.saturating_sub(back);
            // the recognizer's stops and a block's pause, and its segments' ends; the talk's start, its end at the last
            let ends: Option<Vec<bool>> = if self.marks.is_none() && self.closed_ends.is_empty() {
                None
            } else {
                Some(
                    (0..=end - lead_from)
                        .map(|i| {
                            let at = lead_from + i;
                            at == 0
                                || (last && at == end)
                                || self.closed_ends.contains(&at)
                                || self
                                    .marks
                                    .as_ref()
                                    .is_some_and(|m| m[at - 1].iter().any(|&c| among(c, SENTENCE_ENDS)))
                        })
                        .collect(),
                )
            };
            let lead = self.text[lead_from..start].to_vec();
            let marks = self.marks.as_ref().map(|m| &m[lead_from..end]);
            self.tags.guarded(&part, &mut op, &mut after, Some(&mut num), &lead, &numbered, ends.as_deref(), marks);
            if let Some(e) = &ends
                && !last
            {
                hold = self.copy_start(e, lead_from, end);
            }
        }
        let skip = self.frozen - start;
        self.seen_op[self.frozen..self.frozen + n - skip].copy_from_slice(&op[skip..]);
        self.seen_after[self.frozen..self.frozen + n - skip].copy_from_slice(&after[skip..]);
        self.seen_num[self.frozen..self.frozen + n - skip].copy_from_slice(&num[skip..]);
        let to =
            if last { end } else { (end as isize - self.freeze_after as isize).min(hold as isize).max(0) as usize };
        self.frozen = self.frozen.max(if last || !self.guard { to } else { self.number_start(to, end) });
        self.done = end;
        self.stepped_ends = self.closed_ends.clone();
        self.stepped_marks = self.marks.clone();
        Some(())
    }

    // a number is frozen whole, its labels being of one reading; a long one is not waited for
    fn number_start(&self, to: usize, end: usize) -> usize {
        let numeral = |i: usize| cp_in(self.text[i], NUMBER_CHARS) || is_digit(self.text[i]);
        let least = end.saturating_sub(2 * self.freeze_after).max((end + 1).saturating_sub(self.window));
        if to == 0 || to >= end || !numeral(to) {
            return to;
        }
        // up to a mark, which ends a number
        let ends = |i: usize| self.seen_after[i] != 0 || self.marks.as_ref().is_some_and(|m| !m[i].is_empty());
        let from = (0..to).rev().find(|&i| !numeral(i) || ends(i)).map_or(0, |i| i + 1);
        if from >= least { from } else { to }
    }

    fn ends_moved(&self) -> bool {
        self.closed_ends != self.stepped_ends || self.marks != self.stepped_marks
    }

    // what follows the last known end begins the sentence before it again: a copy on its way, neither frozen before
    // its end is known
    fn copy_start(&self, ends: &[bool], from: usize, end: usize) -> usize {
        let top = if self.closed_ends.contains(&end) { end as isize } else { end as isize - 1 };
        let Some(e) = (from as isize..=top).rev().find(|&k| ends[(k - from as isize) as usize]) else { return end };
        let e = e as usize;
        let Some(p) = (from..e).rev().find(|&k| ends[k - from]) else { return end };
        let n = e - p;
        let tail = end - e;
        let held = n <= SENTENCE_LONGEST && 2 * n < self.window;
        if held && (1..=n).contains(&tail) && (0..tail).all(|k| self.text[p + k] == self.text[e + k]) { p } else { end }
    }

    fn shown(&mut self) -> (Text, Text) {
        // a number going on past the frozen end shows whole in the rest, not half written (二零二 202 then 六)
        let mut cut = self.frozen;
        if cut < self.done && self.seen_num[cut] != 0 {
            while cut > 0 && self.seen_num[cut - 1] != 0 {
                cut -= 1;
            }
        }
        if cut as isize != self.shown_cut {
            self.shown_polished = self.tags.apply(
                &self.text[..cut],
                &self.seen_op[..cut],
                &self.seen_after[..cut],
                Some(&self.spaced),
                Some(&self.seen_num[..cut]),
                Some(&self.ascii),
                self.marks.as_deref(),
                false,
            );
            self.shown_cut = cut as isize;
        }
        let mut rest = Text::new();
        for i in cut..self.text.len() {
            if self.spaced[i] {
                rest.push(0x20);
            }
            push_code_point(&mut rest, self.text[i]);
            if let Some(m) = &self.marks {
                rest.extend(unseamed(&m[i]));
            }
        }
        (self.shown_polished.clone(), rest)
    }
}
