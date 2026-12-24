// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 语音先问再记's following of voice's text: which edits are asked about, with what word, and where the window ends.

use super::*;
use crate::pinyin::syllables;
use crate::voice::homophones::reading;

fn u(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn s(text: &[u16]) -> String {
    String::from_utf16_lossy(text)
}

/// The user's words of a case, each a list by blanks; [refused]: what voice would not put in (inside a longer word,
/// say); [doubted]: what the word model would not, only 「总是换」 would.
#[derive(Clone, Default)]
struct Fake {
    added: &'static str,
    learned: &'static str,
    blocked: &'static str,
    always: &'static str,
    refused: &'static str,
    doubted: &'static str,
    dictionary: Option<(&'static str, &'static str)>,
    taken: Vec<String>,
}

impl Words for Fake {
    fn readings(&mut self, c: u16) -> Option<Vec<i32>> {
        let of: &[(&str, i32)] = match char::from_u32(c as u32)? {
            '我' => &[("wo", 3)],
            '找' => &[("zhao", 3)],
            '了' => &[("le", 0), ("liao", 3)],
            '徐' => &[("xu", 2)],
            '许' => &[("xu", 3)],
            '静' | '婧' | '靖' | '㛃' => &[("jing", 4)],
            '长' => &[("chang", 2), ("zhang", 3)],
            '掌' => &[("zhang", 3)],
            '公' | '攻' => &[("gong", 1)],
            '式' | '势' => &[("shi", 4)],
            '柜' | '贵' => &[("gui", 4)],
            _ => return None,
        };
        Some(of.iter().map(|&(s, tone)| reading(syllables().id(s), tone)).collect())
    }

    fn mine(&mut self) -> Mine {
        let set = |list: &str| list.split_whitespace().map(u).collect::<HashSet<Text>>();
        Mine {
            added: set(self.added),
            learned: set(self.learned),
            blocked: set(self.blocked),
            always: set(self.always),
        }
    }

    fn pinyin_of(&mut self, text: &[u16]) -> Option<Text> {
        self.dictionary.filter(|(w, _)| u(w) == text).map(|(_, pinyin)| u(pinyin))
    }

    fn takes(
        &mut self,
        text: &[u16],
        at: usize,
        heard: &[u16],
        word: &[u16],
        pinyin: &[u16],
        _: Option<&[u16]>,
    ) -> Takes {
        self.taken.push(format!("{}@{at}:{}>{}({})", s(text), s(heard), s(word), s(pinyin)));
        let is_in = |list: &str| list.split_whitespace().any(|w| u(w) == word);
        match () {
            _ if is_in(self.refused) => Takes::No,
            _ if is_in(self.doubted) => Takes::IfAlways,
            _ => Takes::Yes,
        }
    }
}

struct Follow {
    e: VoiceEdits,
    words: Fake,
}

impl Follow {
    fn new(words: Fake) -> Follow {
        let simplify = |t: &[u16]| u(&s(t).replace('靜', "静").replace('許', "许"));
        Follow { e: VoiceEdits::simplified_by(Box::new(simplify)), words }
    }

    /// Voice put in [text], the field read as [before] its end.
    fn said(text: &str, before: Option<&str>) -> Follow {
        let mut f = Follow::new(Fake::default());
        f.say(text, before);
        f
    }

    fn say(&mut self, text: &str, before: Option<&str>) {
        self.e.said(&u(text), before.map(u).as_deref());
    }

    fn back(&mut self, n: usize) -> &mut Self {
        (0..n).for_each(|_| self.e.backspace());
        self
    }

    fn commit(&mut self, text: &str, typed: bool) {
        self.e.committed(&mut self.words, &u(text), typed, None);
    }

    /// [text] typed by pinyin and reported by the app: what is asked, not confirmed yet.
    fn typed(&mut self, text: &str) -> Option<Ask> {
        self.commit(text, true);
        self.e.put_in(&u(text)).ask
    }

    fn confirm(&mut self, before: &str, after: &str) -> Option<Ask> {
        self.e.confirm(Some(&u(before)), Some(&u(after)))
    }

    fn context(&mut self, before: &str, after: &str, selected: bool, cleared: bool) -> &mut Self {
        self.e.context(&Context {
            before: u(before),
            cleared,
            cleared_to: 0,
            typed: false,
            host: true,
            started: false,
            after: Some(u(after)),
            selected,
            offers: false,
            said: true,
            wrote: Vec::new(),
        });
        self
    }

    /// Voice's [said] in an empty field, its last [n] backspaced, [typed] by pinyin: what is asked once followed.
    fn retype(&mut self, said: &str, n: usize, typed: &str) -> Option<Ask> {
        self.say(said, Some(said));
        let ask = self.back(n).typed(typed);
        assert!(self.e.open(), "open after its own commit");
        ask?;
        let left: String = said.chars().take(said.chars().count() - n).collect();
        self.confirm(&(left + typed), "")
    }
}

fn retype(words: Fake, said: &str, n: usize, typed: &str) -> Option<Ask> {
    Follow::new(words).retype(said, n, typed)
}

fn word(ask: Option<Ask>) -> Option<String> {
    ask.map(|a| s(&a.word))
}

// @Uat("VO-41")
#[test]
fn a_word_deleted_and_typed_again_read_the_same_is_asked_about() {
    let mut f = Follow::new(Fake::default());
    let ask = f.retype("我找徐静", 2, "徐婧").expect("asked");
    assert_eq!((s(&ask.word), s(&ask.pinyin), s(&ask.heard)), ("徐婧".into(), "xu jing".into(), "徐静".into()));
    // voice's own replacing asked, at the place, with the word added
    assert_eq!(f.words.taken, ["我找徐静@2:徐静>徐婧(xu jing)"]);
    assert!(!ask.hint);
    // the sentence's mark deleted with the word: judged once the Chinese is typed again, the mark not yet
    let mut f = Follow::said("我找徐静。", Some("我找徐静。"));
    assert!(f.back(3).typed("徐婧").is_some() && f.e.open());
    assert_eq!(word(f.confirm("我找徐婧", "")).as_deref(), Some("徐婧"));
    // the mark typed after: a mark, the window over
    f.commit("。", true);
    assert!(!f.e.open());
    // a character of CJK extension A is Chinese here as it is to the hot words
    assert_eq!(word(retype(Fake::default(), "我找徐静", 2, "徐㛃")).as_deref(), Some("徐㛃"));
}

// @Uat("VO-47")
#[test]
fn a_gap_filled_and_not_reported_voice_going_on_after_it_the_next_change_is_asked_about() {
    let mut f = Follow::said("我找徐静", Some("我找徐静"));
    f.back(2).commit("徐婧", true);
    f.say("。", Some("我找徐婧。"));
    assert!(f.back(3).typed("徐靖").is_some() && f.e.open());
    assert_eq!(word(f.confirm("我找徐靖", "")).as_deref(), Some("徐靖"));
}

// @Uat("VO-67")
#[test]
fn another_tone_of_the_same_syllables_is_asked_about_voices_judgement_not_asked() {
    let mut f = Follow::new(Fake { refused: "徐静", ..Fake::default() });
    let ask = f.retype("我找许静", 2, "徐静").expect("asked");
    assert_eq!((s(&ask.word), s(&ask.pinyin), ask.always), ("徐静".into(), "xu jing".into(), false));
    assert!(f.words.taken.is_empty());
    assert_eq!(retype(Fake { added: "徐静", ..Fake::default() }, "我找许静", 2, "徐静"), None);
}

// @Uat("VO-43", "VO-48")
#[test]
fn what_is_not_asked_about() {
    let none = Fake::default;
    for (why, words, said, n, typed) in [
        ("another syllable", none(), "我找公静", 2, "柜静"),
        ("typed as voice wrote it", none(), "我找徐静", 2, "徐静"),
        ("one character, no word around it", Fake { refused: "徐婧 找徐婧 婧了", ..none() }, "我找徐静", 1, "婧"),
        (
            "always put in already",
            Fake { added: "徐婧", always: "徐婧", doubted: "徐婧", ..none() },
            "我找徐静",
            2,
            "徐婧",
        ),
        ("a blocked character in it", Fake { blocked: "婧", ..none() }, "我找徐静", 2, "徐婧"),
        ("voice would not put it in", Fake { refused: "徐婧", ..none() }, "我找徐静", 2, "徐婧"),
        ("a polyphone beside it, its reading not known", none(), "长长", 2, "掌长"),
    ] {
        assert_eq!(retype(words, said, n, typed), None, "{why}");
    }
    // a character not Chinese: the window over
    let mut f = Follow::said("我找徐静", Some("我找徐静"));
    f.back(2).commit("徐A", true);
    assert!(!f.e.open());
}

// @Uat("VO-43", "VO-59")
#[test]
fn where_the_word_model_would_not_put_it_in_asked_whether_always_to() {
    let none = Fake::default;
    for (why, words, always, added) in [
        ("a new word the model takes", none(), Some(false), false),
        ("a new word it does not", Fake { doubted: "攻势", ..none() }, Some(true), false),
        ("one added already, left", Fake { added: "攻势", doubted: "攻势", ..none() }, Some(true), true),
        ("one added already the model would take", Fake { added: "攻势", ..none() }, Some(true), true),
        ("a learned one it does not take", Fake { learned: "攻势", doubted: "攻势", ..none() }, Some(true), false),
        ("one even always would not put in there", Fake { refused: "攻势", ..none() }, None, false),
    ] {
        let ask = retype(words, "推导这个公式", 2, "攻势");
        assert_eq!(ask.map(|a| (a.always, a.added)), always.map(|a| (a, added)), "{why}");
    }
}

// @Uat("VO-42", "VO-52")
#[test]
fn asked_once_in_a_window_again_in_the_next() {
    let mut f = Follow::new(Fake::default());
    assert!(f.retype("我找徐静", 2, "徐婧").is_some());
    f.say("，徐静", Some("我找徐婧，徐静"));
    assert_eq!(f.back(2).typed("徐婧"), None);
    // a talk of its own, another window
    assert!(f.retype("找徐静", 2, "徐婧").is_some());
}

// @Uat("VO-43")
#[test]
fn the_word_to_ask_about() {
    let none = Fake::default;
    let pinyin = |ask: Option<Ask>| ask.map(|a| s(&a.pinyin)).unwrap_or_default();
    // one character typed again, a learned word over it: that word
    assert_eq!(word(retype(Fake { learned: "徐婧", ..none() }, "我找徐静", 1, "婧")).unwrap(), "徐婧");
    // a learned word added since, corrected where voice left it: 「总是换」, as any added one
    let mine = Fake { learned: "徐婧", added: "徐婧", ..none() };
    let ask = retype(mine, "我找徐静", 1, "婧").expect("asked");
    assert_eq!((s(&ask.word), ask.always), ("徐婧".into(), true));
    // two to four typed: all where one is kept, else the changed ones first
    assert_eq!(pinyin(retype(none(), "找长柜", 2, "掌柜")), "zhang gui");
    assert_eq!(word(retype(none(), "我找攻势", 3, "找公式")).unwrap(), "公式");
    assert_eq!(word(retype(Fake { refused: "公式", ..none() }, "我找攻势", 3, "找公式")).unwrap(), "找公式");
    // the dictionary's reading settles a polyphone kept beside the changed one
    let settled = Fake { dictionary: Some(("掌长", "zhang zhang")), ..none() };
    assert_eq!(pinyin(retype(settled, "长长", 2, "掌长")), "zhang zhang");
    // traditional is read simplified
    assert_eq!(word(retype(none(), "我找徐靜", 2, "徐婧")).unwrap(), "徐婧");
}

// @Uat("VO-51")
#[test]
fn one_character_typed_again_is_told_once_how_to_have_it_remembered() {
    // a word around it voice would take, but none to add
    let ask = retype(Fake::default(), "我找徐静", 1, "婧").expect("asked");
    assert_eq!((ask.hint, s(&ask.word)), (true, String::new()));
}

// @Uat("VO-43")
#[test]
fn typed_by_what_is_no_word_typed_the_window_ends() {
    let mut f = Follow::said("我找徐静", Some("我找徐静"));
    f.back(2).commit("徐婧", false);
    assert!(!f.e.open());
    assert_eq!(f.e.put_in(&u("徐婧")).ask, None);
}

// @Uat("VO-49")
#[test]
fn the_window_ends_where_what_happened_is_not_sure() {
    let said = || Follow::said("我找徐静", Some("我找徐静"));
    let ended = |why: &str, f: &mut Follow| assert!(!f.e.open(), "{why}");
    let mut f = said();
    assert!(!f.e.put_in(&u("，")).open);
    ended("something else put in", &mut f);
    let mut f = said();
    f.back(1).commit("婧了", true);
    ended("more typed into the gap than was deleted", &mut f);
    let mut f = said();
    f.commit("了", true);
    ended("typed with nothing deleted", &mut f);
    ended("Backspace past voice's start", Follow::said("徐静", Some("徐静")).back(3));
    let mut f = said();
    assert!(f.back(2).typed("徐婧").is_some());
    assert_eq!(f.confirm("我找徐静", ""), None);
    ended("the field read as the prompt is to show is not as followed", &mut f);
    ended("the field cleared (a message sent)", said().context("我找徐静", "", false, true));
    ended("the cursor somewhere the text followed cannot say", said().context("别的", "", false, false));
}

// @Uat("VO-49")
#[test]
fn the_anchor_not_read_as_voices_text_waits_for_a_context() {
    // a Backspace while waiting: not counted
    assert!(!Follow::said("我找徐静", Some("我找")).back(1).e.open());
    // a context that finds it: followed from there
    let mut f = Follow::said("我找徐静", None);
    assert_eq!(word(f.context("你好我找徐静", "", false, false).back(2).typed("徐婧")).unwrap(), "徐婧");
    // one that finds a stretch deleted while waiting: not counted
    assert!(!Follow::said("我找徐静", None).context("我找", "", false, false).e.open());
}

// @Uat("VO-49")
#[test]
fn edits_made_other_ways_than_backspace_at_the_end() {
    let said = |text: &str| Follow::said(text, Some(text));
    // the cursor put in the middle, Backspace there
    let mut f = said("我找徐静了");
    assert_eq!(word(f.context("我找徐静", "了", false, false).back(2).typed("徐婧")).unwrap(), "徐婧");
    assert!(f.confirm("我找徐婧", "了").is_some());
    // a stretch selected, or deleted at once (a long press, a cut), and typed over
    for selected in [true, false] {
        let ask = said("我找徐静了").context("我找", "了", selected, false).typed("徐婧");
        assert_eq!(word(ask).unwrap(), "徐婧", "{selected}");
    }
    // a stretch selected, the cursor put back: nothing deleted
    let mut f = said("我找徐静");
    f.context("我找", "", true, false).context("我找徐静", "", false, false);
    assert!(f.e.open());
    assert_eq!(word(f.back(2).typed("徐婧")).unwrap(), "徐婧");
    // typed a character at a time
    let mut f = said("我找徐静");
    assert_eq!(f.back(2).typed("徐"), None);
    assert_eq!(word(f.typed("婧")).unwrap(), "徐婧");
    // a typo of the retyping taken back with Backspace
    let mut f = said("我找徐静");
    f.back(2).typed("许");
    assert_eq!(word(f.back(1).typed("徐婧")).unwrap(), "徐婧");
    // two talks, the second going on at the first's end: one window
    let mut f = said("我找");
    f.say("徐静", Some("我找徐静"));
    assert_eq!(s(&f.back(2).typed("徐婧").unwrap().heard), "徐静");
}

// its Backspace waits, and the next one, not knowing where it is, ends the window
// @Uat("VO-49")
#[test]
fn an_emojis_backspace_is_not_counted() {
    let said = |text: &str| Follow::said(text, Some(text));
    let mut f = said("我找徐静😀");
    assert!(f.back(1).e.open());
    assert!(!f.back(1).e.open());
    // one elsewhere in the window: a Backspace over Chinese is counted
    assert_eq!(s(&said("😀我找徐静").back(2).typed("徐婧").unwrap().heard), "徐静");
    // before a gap: the unit a Backspace takes there is the one before the gap, not the cursor's
    let mut f = said("我😀找");
    assert!(f.back(2).e.open());
    assert!(!f.back(1).e.open());
}

// @Uat("VO-44")
#[test]
fn asked_again_at_the_same_place_the_word_it_adds_takes_the_firsts_place() {
    for undone in [false, true] {
        let mut f = Follow::new(Fake::default());
        let first = f.retype("我找徐静", 2, "徐婧").expect("asked");
        f.e.remembered(&first);
        if undone {
            f.e.forgot(&u("徐婧"));
        }
        let second = f.back(2).typed("徐靖").expect("asked again");
        assert_eq!((s(&second.word), second.replaces), ("徐靖".into(), (!undone).then(|| u("徐婧"))), "{undone}");
    }
}

// @Uat("VO-44")
#[test]
fn a_word_added_here_then_always_put_in_is_still_added_here() {
    for (added_before, here) in [(false, true), (true, false)] {
        let mut f = Follow::new(Fake::default());
        let first = f.retype("我找徐静", 2, "徐婧").expect("asked");
        f.e.remembered(&Ask { added: added_before, ..first.clone() });
        f.e.remembered(&Ask { added: true, always: true, ..first });
        assert_eq!(f.e.added_here(&u("徐婧")), here, "added before: {added_before}");
        f.e.forgot(&u("徐婧"));
        assert_eq!(f.e.added_here(&u("徐婧")), here, "always taken back, added before: {added_before}");
    }
}

// @Uat("VO-49")
#[test]
fn only_the_last_characters_are_kept() {
    let long = "我".repeat(MAX_CHARS) + "找徐静";
    assert_eq!(word(Follow::said(&long, Some(&long)).back(2).typed("徐婧")).unwrap(), "徐婧");
}

// @Uat("VO-49")
#[test]
fn what_the_host_read_is_cut_at_its_length() {
    let wo = |n: usize| "我".repeat(n);
    // a read as long as the host reads ends a longer text; a shorter one is all the field has
    assert!(ends_with_part(&u(&wo(64)), &u(&format!("找{}", wo(64)))));
    assert!(!ends_with_part(&u(&wo(10)), &u(&format!("找{}", wo(10)))));
    assert!(starts_with_part(&u(&wo(64)), &u(&format!("{}找", wo(64)))));
}
