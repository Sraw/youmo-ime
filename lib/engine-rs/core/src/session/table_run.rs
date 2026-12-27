// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `TableRun`: the characters a table types one at a time, a run, handed on as it ends to learn its words from.

use super::table_run_words::{LONGEST, SHORTEST};
use super::{Action, Context, Snapshot};
use crate::text::{Text, code_point_count, code_points};

const FUNCTION_WORDS: &str =
    "的地得了着过是在我你您他她它们这那就也都和与跟吗呢吧啊呀哦嗯么个不没很太还又再才把被给对向从到";
const NO_START: &str = "的地得了着过是在我你他她它和与跟就也都把被给对向从到";
const NO_END_MORE: &str = "说要会能去来有啦嘛嘞滴";
const NUMERALS: &str = "一二三四五六七八九十百千万两零";

/// A character of a run, the commit that wrote it, if one was learned, and the word before it.
pub type Typed = (Text, Option<i64>, Text);

/// `TableRun`.
#[derive(Default)]
pub struct TableRun {
    // the run's length, beyond what [run] keeps
    count: usize,
    // the code being typed has a glided key: its commit is a glide's, which ends a run
    glided: bool,
    // the run's first characters, to learn its words from as it ends
    run: Vec<Typed>,
    // no letter, digit or character is right before the run
    open: bool,
    // one a reset ended, which says nothing of what is in the field after it: the context told next does
    unsure: Option<Vec<Typed>>,
    /// A run just ended, two characters or more, till taken.
    pub ended: Option<Vec<Typed>>,
    /// One of [SHORTEST] to [LONGEST] characters with nothing written right before or after it, till taken.
    pub alone: Option<Vec<Typed>>,
}

/// A run's characters learned from at most: its end, past a run this long, is mostly a sentence.
const RUN: usize = 32;

fn in_set(set: &str, text: &[u16]) -> bool {
    text.len() == 1 && set.encode_utf16().any(|c| c == text[0])
}

pub(super) fn no_start(text: &[u16]) -> bool {
    in_set(NO_START, text)
}

pub(super) fn no_end(text: &[u16]) -> bool {
    in_set(FUNCTION_WORDS, text) || in_set(NO_END_MORE, text)
}

/// `Character.UnicodeScript.of(c) == HAN`, as Java 21 has it.
pub fn is_han_script(c: u32) -> bool {
    const RANGES: [(u32, u32); 21] = [
        (0x2E80, 0x2E99),
        (0x2E9B, 0x2EF3),
        (0x2F00, 0x2FD5),
        (0x3005, 0x3005),
        (0x3007, 0x3007),
        (0x3021, 0x3029),
        (0x3038, 0x303B),
        (0x3400, 0x4DBF),
        (0x4E00, 0x9FFF),
        (0xF900, 0xFA6D),
        (0xFA70, 0xFAD9),
        (0x16FE2, 0x16FE3),
        (0x16FF0, 0x16FF1),
        (0x20000, 0x2A6DF),
        (0x2A700, 0x2B739),
        (0x2B740, 0x2B81D),
        (0x2B820, 0x2CEA1),
        (0x2CEB0, 0x2EBE0),
        (0x2F800, 0x2FA1D),
        (0x30000, 0x3134A),
        (0x31350, 0x323AF),
    ];
    RANGES.iter().any(|&(a, b)| (a..=b).contains(&c))
}

// `isHan`: one code point of the Han script
fn is_han(text: &[u16]) -> bool {
    code_point_count(text) == 1 && code_points(text).next().is_some_and(is_han_script)
}

// what ends a phrase: a mark, a space, a line's end; no letter or digit, nor a key of the host's own
fn is_mark(c: char) -> bool {
    !c.is_alphanumeric() && !('\u{E000}'..='\u{F8FF}').contains(&c)
}

fn ends_open(text: &[u16]) -> bool {
    char::decode_utf16(text.iter().copied()).last().is_none_or(|c| c.is_ok_and(is_mark))
}

fn starts_open(text: &[u16]) -> bool {
    char::decode_utf16(text.iter().copied()).next().is_none_or(|c| c.is_ok_and(is_mark))
}

// whether [c] is told since [run] was sent, left, or had a line ended or a mark put after it
fn left_whole(c: &Context, run: &[Typed]) -> bool {
    if c.started || c.cleared && c.before.is_empty() {
        return starts_open(&c.wrote);
    }
    let before = String::from_utf16_lossy(&c.before);
    let text = before.trim_end_matches(is_mark);
    let run: String = run.iter().map(|c| String::from_utf16_lossy(&c.0)).collect();
    text.len() < before.len() && text.ends_with(&run)
}

impl TableRun {
    /// `followed`: what [action] did ([s], learned as commit [by] after the word [prev]) to the run.
    pub fn followed(
        &mut self,
        action: &Action,
        s: &Snapshot,
        verified: bool,
        composing: bool,
        by: Option<i64>,
        prev: Text,
    ) {
        let glide = matches!(action, Action::Key { glided: true, .. });
        // a glided key starting the next code (顶字) commits a code it is no part of
        let glided_commit = self.glided || glide && !composing;
        let unsure = self.unsure.take();
        match action {
            Action::Context(c) => {
                let whole = self.whole().or(unsure);
                self.end();
                self.alone = whole.filter(|run| left_whole(c, run));
                self.open = ends_open(&c.before) && c.after.as_deref().is_none_or(starts_open);
            }
            Action::Reset => {
                self.unsure = unsure;
                self.reset()
            }
            Action::CommitRaw => self.end(),
            _ if s.delete_before > 0 => self.end(),
            // the app's Backspace: the run's last character, while the field is as written
            Action::Backspace if !s.handled => {
                if verified {
                    self.deleted()
                } else {
                    // what it took is not known: a word read off the rest may hold a character deleted
                    self.drop_run()
                }
            }
            _ if !s.commit.is_empty() => {
                if glided_commit {
                    self.end()
                } else {
                    self.committed(&s.commit, by, prev)
                }
            }
            _ => {}
        }
        // the key itself went into the field after
        if let Action::Key { char, .. } = action
            && !s.handled
        {
            self.end_with(&[*char]);
        }
        self.glided = composing && (glide || self.glided && s.commit.is_empty());
    }

    /// A word of a sentence just put in, told before [followed](Self::followed) is told of the rest; a glide's ends the run.
    pub fn word_committed(&mut self, text: &[u16], by: Option<i64>, prev: Text) {
        if self.glided { self.end() } else { self.committed(text, by, prev) }
    }

    /// `committed`: one Han character goes on the run, anything else ends it.
    pub fn committed(&mut self, text: &[u16], by: Option<i64>, prev: Text) {
        if !is_han(text) {
            return self.end_with(text);
        }
        if self.run.len() < RUN {
            self.run.push((text.to_vec(), by, prev));
        }
        self.count += 1;
    }

    /// `deleted`: a Backspace took the run's last character.
    pub fn deleted(&mut self) {
        if self.count == 0 {
            return self.end();
        }
        if self.run.len() == self.count {
            self.run.pop();
        }
        self.count -= 1;
    }

    /// The run ends, what is written after it not a mark or not known.
    pub fn end(&mut self) {
        let run = std::mem::take(&mut self.run);
        if run.len() >= 2 {
            self.ended = Some(run);
        }
        self.count = 0;
        self.open = false;
    }

    /// The run ends, the context told next saying what is written after it.
    pub fn reset(&mut self) {
        self.unsure = self.whole().or(self.unsure.take());
        if self.count > 0 {
            self.end();
        }
    }

    /// [text] was written after the run by another session: what is not open with it is no word by itself, what a mark
    /// follows is.
    pub fn written_after(&mut self, text: &[u16]) {
        self.unsure = self.unsure.take().filter(|_| starts_open(text));
        if !text.is_empty() && self.unsure.is_some() {
            self.alone = self.unsure.take();
        }
    }

    /// The field is left: nothing more is written after the run.
    pub fn leave(&mut self) {
        self.alone = self.whole().or(self.unsure.take());
        self.end();
    }

    // [text] written after the run
    fn end_with(&mut self, text: &[u16]) {
        if starts_open(text) {
            self.alone = self.whole();
        }
        self.end();
        self.open = ends_open(text);
    }

    // the run where it may be a word by itself
    fn whole(&self) -> Option<Vec<Typed>> {
        (self.open && (SHORTEST..=LONGEST).contains(&self.count)).then(|| self.run.clone())
    }

    fn drop_run(&mut self) {
        self.run.clear();
        self.count = 0;
        self.open = false;
    }
}

pub(super) fn word_like(part: &[Text]) -> bool {
    if part.iter().all(|c| in_set(FUNCTION_WORDS, c)) {
        return false;
    }
    if no_start(&part[0]) || no_end(&part[part.len() - 1]) {
        return false;
    }
    if part.iter().all(|c| *c == part[0]) {
        return false;
    }
    !part.iter().all(|c| in_set(NUMERALS, c))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    #[test]
    fn han_is_the_script_not_the_block() {
        assert!(is_han(&u16s("〇")) && is_han(&u16s("々")) && is_han(&u16s("⺀")));
        assert!(!is_han(&u16s("〆")) && !is_han(&u16s("中文")) && !is_han(&u16s("a")));
    }

    /// What a table does as someone types, told to the run as a session tells it; the runs ended, those alone.
    #[derive(Default)]
    struct Typing {
        run: TableRun,
        ended: Vec<String>,
        alone: Vec<String>,
    }

    fn text_of(run: Vec<Typed>) -> String {
        run.iter().map(|c| String::from_utf16_lossy(&c.0)).collect()
    }

    impl Typing {
        fn tell(&mut self, action: Action, commit: &str, handled: bool, composing: bool) {
            self.tell_in(action, commit, handled, composing, true);
        }

        fn tell_in(&mut self, action: Action, commit: &str, handled: bool, composing: bool, verified: bool) {
            let s = Snapshot::new(u16s(commit), Text::new(), Vec::new(), 0, false, false, handled, false);
            self.run.followed(&action, &s, verified, composing, None, Text::new());
            self.ended.extend(self.run.ended.take().map(text_of));
            self.alone.extend(self.run.alone.take().map(text_of));
        }

        fn context(&mut self, before: &str, after: Option<&str>) {
            let c = Context { after: after.map(u16s), ..Context::of(u16s(before)) };
            self.tell(Action::Context(c), "", true, false);
        }

        fn cleared(&mut self, started: bool) {
            let c = Context { started, cleared: !started, after: Some(Text::new()), ..Context::of(Text::new()) };
            self.tell(Action::Context(c), "", true, false);
        }

        fn mark(&mut self) {
            self.tell(Action::key(b',' as u16), "，", true, false);
        }

        // each by a key of its code and a pick
        fn pick(&mut self, chars: &str) {
            for c in chars.chars() {
                self.tell(Action::key(b'a' as u16), "", true, true);
                self.tell(Action::Select(0), &c.to_string(), true, false);
            }
        }

        fn glide(&mut self, commit: &str, composing: bool) {
            let key = Action::Key { char: b'a' as u16, glided: true, at: f32::NAN, touch: None, caps_lock: false };
            self.tell(key, commit, true, composing);
        }

        fn backspace(&mut self, verified: bool) {
            self.tell_in(Action::Backspace, "", false, false, verified);
        }
    }

    #[test]
    fn what_ends_a_run_ends_it_before_the_next_character() {
        let key = |c: char| Action::key(c as u16);
        type Between = fn(&mut Typing, &dyn Fn(char) -> Action);
        let rows: [(&str, Between, &[&str]); 19] = [
            ("nothing between", |_, _| {}, &["山水人家"]),
            ("a mark of the table's", |t, key| t.tell(key(','), "，", true, false), &["山水", "人家"]),
            (
                "a mark that commits the character before it",
                |t, key| t.tell(key(','), "天，", true, false),
                &["山水", "人家"],
            ),
            ("a mark the app takes", |t, key| t.tell(key(','), "", false, false), &["山水", "人家"]),
            (
                "one the app takes after a character it commits",
                |t, key| {
                    t.tell(key('a'), "", true, true);
                    t.tell(key(','), "天", false, false);
                },
                &["山水天", "人家"],
            ),
            ("a capital letter", |t, key| t.tell(key('A'), "", false, false), &["山水", "人家"]),
            ("a space the app types", |t, key| t.tell(key(' '), "", false, false), &["山水", "人家"]),
            (
                "Enter on a code",
                |t, key| {
                    t.tell(key('a'), "", true, true);
                    t.tell(Action::CommitRaw, "a", true, false);
                },
                &["山水", "人家"],
            ),
            ("a word", |t, _| t.tell(Action::Select(0), "天下", true, false), &["山水", "人家"]),
            (
                "a commit in place of text",
                |t, _| {
                    let deletes = Snapshot {
                        delete_before: 1,
                        ..Snapshot::new(u16s("天"), Text::new(), Vec::new(), 0, false, false, true, false)
                    };
                    t.run.followed(&Action::Select(0), &deletes, true, false, None, Text::new());
                    t.tell(Action::Select(0), "", true, false);
                },
                &["山水", "人家"],
            ),
            (
                "a glided code put in by a space",
                |t, _| {
                    t.glide("", true);
                    t.tell(Action::Select(0), "天", true, false);
                },
                &["山水", "人家"],
            ),
            (
                "a code glided in part",
                |t, key| {
                    t.glide("", true);
                    t.tell(key('a'), "", true, true);
                    t.tell(Action::Select(0), "天", true, false);
                },
                &["山水", "人家"],
            ),
            ("a glided code that fills", |t, _| t.glide("天", false), &["山水", "人家"]),
            (
                "a glided code topped by a tapped key, whose own goes on",
                |t, key| {
                    t.glide("", true);
                    t.tell(key('a'), "天", true, true);
                    t.tell(Action::Select(0), "下", true, false);
                },
                &["山水", "下人家"],
            ),
            (
                "a tapped code topped by a glided key: it goes on, the glided one ends",
                |t, key| {
                    t.tell(key('a'), "", true, true);
                    t.glide("天", true);
                    t.tell(Action::Select(0), "下", true, false);
                },
                &["山水天", "人家"],
            ),
            (
                "a Backspace in the code",
                |t, key| {
                    t.tell(key('a'), "", true, true);
                    t.tell(Action::Backspace, "", true, false);
                },
                &["山水人家"],
            ),
            ("a Backspace in the text", |t, _| t.backspace(true), &["山人家"]),
            ("one that may have deleted anything: nothing known of what is left", |t, _| t.backspace(false), &["人家"]),
            (
                "the cursor moved",
                |t, _| t.tell(Action::Context(super::super::Context::of(Text::new())), "", true, false),
                &["山水", "人家"],
            ),
        ];
        let wrong: Vec<String> = rows
            .into_iter()
            .filter_map(|(why, between, expected)| {
                let mut t = Typing::default();
                t.pick("山水");
                between(&mut t, &key);
                t.pick("人家");
                t.tell(Action::Reset, "", true, false);
                (t.ended != expected).then(|| format!("{why}: {:?}, not {expected:?}", t.ended))
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_short_run_with_no_words_against_it_is_alone() {
        type Row = (&'static str, &'static str, Option<&'static str>, fn(&mut Typing), &'static [&'static str]);
        let rows: [Row; 25] = [
            ("sent, the field emptied", "", Some(""), |t| t.cleared(false), &["赣江公"]),
            ("another field", "", Some(""), |t| t.cleared(true), &["赣江公"]),
            ("a mark", "", Some(""), Typing::mark, &["赣江公"]),
            ("after a mark, before one", "去，", Some("。"), Typing::mark, &["赣江公"]),
            ("after a line's end", "你好\n", Some(""), Typing::mark, &["赣江公"]),
            ("text not known after", "", None, Typing::mark, &["赣江公"]),
            ("a word before", "去", Some(""), Typing::mark, &[]),
            ("a word after", "", Some("好"), Typing::mark, &[]),
            ("a letter before", "a", Some(""), Typing::mark, &[]),
            (
                "a space the app types",
                "",
                Some(""),
                |t| t.tell(Action::key(b' ' as u16), "", false, false),
                &["赣江公"],
            ),
            ("Enter", "", Some(""), |t| t.tell(Action::key(b'\n' as u16), "", false, false), &["赣江公"]),
            ("a letter", "", Some(""), |t| t.tell(Action::key(b'A' as u16), "", false, false), &[]),
            ("a key of the app's own", "", Some(""), |t| t.tell(Action::key(0xE001), "", false, false), &[]),
            ("a word picked", "", Some(""), |t| t.tell(Action::Select(0), "公园", true, false), &[]),
            (
                "a mark that commits one more",
                "",
                Some(""),
                |t| t.tell(Action::key(b',' as u16), "园，", true, false),
                &[],
            ),
            ("Enter on a code", "", Some(""), |t| t.tell(Action::CommitRaw, "a", true, false), &[]),
            ("the cursor moved back into it", "", Some(""), |t| t.context("赣江", Some("公")), &[]),
            ("text the app put in", "", Some(""), |t| t.context("赣江公园", Some("")), &[]),
            ("a line's end the app put in", "", Some(""), |t| t.context("赣江公\n", Some("")), &["赣江公"]),
            ("more typed", "", Some(""), |t| t.pick("园好"), &[]),
            (
                "one deleted, another typed",
                "",
                Some(""),
                |t| {
                    t.backspace(true);
                    t.pick("水");
                    t.mark();
                },
                &["赣江水"],
            ),
            (
                "one that may have deleted anything",
                "",
                Some(""),
                |t| {
                    t.backspace(false);
                    t.mark();
                },
                &[],
            ),
            (
                "a reset, then the field left",
                "",
                Some(""),
                |t| {
                    t.tell(Action::Reset, "", true, false);
                    t.cleared(true);
                },
                &["赣江公"],
            ),
            (
                "a reset, then a word of the app's after it",
                "",
                Some(""),
                |t| {
                    t.tell(Action::Reset, "", true, false);
                    t.context("赣江公园", Some(""));
                },
                &[],
            ),
            (
                "a reset, then a word picked",
                "",
                Some(""),
                |t| {
                    t.tell(Action::Reset, "", true, false);
                    t.tell(Action::Select(0), "公园", true, false);
                    t.cleared(true);
                },
                &[],
            ),
        ];
        let wrong: Vec<String> = rows
            .into_iter()
            .filter_map(|(why, before, after, then, expected)| {
                let mut t = Typing::default();
                t.context(before, after);
                t.pick("赣江公");
                then(&mut t);
                (t.alone != expected).then(|| format!("{why}: {:?}, not {expected:?}", t.alone))
            })
            .collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_run_alone_is_two_to_four_characters() {
        let alone = |typed: &str| {
            let mut t = Typing::default();
            t.context("", Some(""));
            t.pick(typed);
            t.mark();
            t.pick("人家");
            t.mark();
            t.alone
        };
        assert_eq!(alone("赣"), ["人家"]);
        assert_eq!(alone("赣江"), ["赣江", "人家"]);
        assert_eq!(alone("赣江公园"), ["赣江公园", "人家"]);
        assert_eq!(alone("赣江公园里"), ["人家"]);
    }

    #[test]
    fn a_run_ends_with_what_is_left_of_it_and_only_its_first_characters() {
        let ended = |typed: &str, deleted: usize, then: &str| {
            let mut r = TableRun::default();
            typed.chars().for_each(|c| r.committed(&u16s(&c.to_string()), None, Text::new()));
            (0..deleted).for_each(|_| r.deleted());
            then.chars().for_each(|c| r.committed(&u16s(&c.to_string()), None, Text::new()));
            r.committed(&u16s("a"), None, Text::new());
            r.ended.map(|e| e.iter().map(|c| String::from_utf16_lossy(&c.0)).collect::<String>())
        };
        assert_eq!(ended("中国人民", 0, ""), Some("中国人民".into()));
        assert_eq!(ended("汪小工", 1, "明"), Some("汪小明".into()));
        assert_eq!(ended("汪小", 2, "明"), None);
        assert_eq!(ended("汪小", 3, "小明"), Some("小明".into()));
        let long = "汪小明".repeat(12);
        assert_eq!(ended(&long, 4, ""), Some(long.chars().take(RUN).collect()));
        assert_eq!(ended(&long, 4 + 1, ""), Some(long.chars().take(RUN - 1).collect()));
    }
}
