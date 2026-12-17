// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's custom phrases and common words typed on the keyboards, through the engine's doors.

use super::engines::Engines;
use super::im;
use super::keyboard::{GLIDE, NINE_DIGITS, event, pinyin_nine_key, syllable_key};
use super::learning_ops::tests::fixture;
use super::lexicon::Additions;
use crate::data::{PinyinData, WordIndex};
use crate::glide::dump::qwerty;
use crate::lattice::CoarseWords;
use crate::phrase::{CommonWordBook, CommonWords, CustomPhrases};
use crate::pinyin::{NineKeyLetters, PinyinSegmenter};
use crate::session::{Action, GlidePath, Keys, Offer, PinyinParts, PinyinSession, Session, Snapshot};
use crate::text::u16s;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

// a keyboard's input method and the code its key of a letter sends
type Board = (&'static str, fn(char) -> i32);

const LETTERS: fn(char) -> i32 = |c| c as i32;

fn keyed(letters: &NineKeyLetters, c: char) -> i32 {
    letters.key(c as u16) as i32
}

const FULL: Board = (im::PINYIN, LETTERS);
const NINE: Board = (im::T9, |c| pinyin_nine_key(NineKeyLetters::standard().key(c as u16)));
const FOURTEEN: Board = (im::PINYIN_KEYS, |c| keyed(NineKeyLetters::g14(), c));
const SHUANGPIN: Board = (im::SHUANGPIN, LETTERS);
const SHUANGPIN_18: Board = (im::SHUANGPIN_KEYS18, |c| keyed(NineKeyLetters::g18(), c));
const SHUANGPIN_NINE: Board = (im::SHUANGPIN_NINE, |c| keyed(NineKeyLetters::nine_sp(), c));
const WUBI: Board = (im::WUBI, LETTERS);
const ENGLISH: Board = (im::ENGLISH, LETTERS);
const ENGLISH_NINE: Board =
    (im::ENGLISH, |c| NINE_DIGITS.0 + NineKeyLetters::standard().key(c as u16) as i32 - '0' as i32);

// an engine with the user's phrases and common words: what it saves of them, and the learning rows it writes
struct Typing<'e, 'd> {
    e: &'e mut Engines<'d>,
    phrases: Rc<RefCell<Vec<String>>>,
    words: Rc<RefCell<Vec<String>>>,
    refuse: Rc<Cell<bool>>,
    learned: Arc<AtomicUsize>,
}

fn typing(phrases: &str, common: &str, f: impl FnOnce(&mut Typing)) {
    fixture(|e| {
        let (saved_phrases, saved_words, refuse) = <(Rc<RefCell<Vec<String>>>, Rc<RefCell<Vec<String>>>, _)>::default();
        let (p, w, r, r2): (_, _, Rc<Cell<bool>>, _) =
            (saved_phrases.clone(), saved_words.clone(), Rc::clone(&refuse), Rc::clone(&refuse));
        let kept = |refuse: &Cell<bool>| if refuse.get() { Err(std::io::Error::other("refused")) } else { Ok(()) };
        e.reload(Additions {
            phrases: phrases.into(),
            common_words: common.into(),
            save_phrases: Some(Rc::new(move |now: &CustomPhrases| {
                kept(&r).map(|()| p.borrow_mut().push(CustomPhrases::format(&now.all())))
            })),
            save_common_words: Some(Rc::new(move |now: &CommonWords| {
                kept(&r2).map(|()| w.borrow_mut().push(now.format()))
            })),
            ..Additions::default()
        });
        let learned = Arc::new(AtomicUsize::new(0));
        let count = learned.clone();
        let log = e.learner().borrow_mut().log();
        log.lock().unwrap().appended = Some(Box::new(move |_, _| {
            count.fetch_add(1, Ordering::SeqCst);
        }));
        f(&mut Typing { e, phrases: saved_phrases, words: saved_words, refuse, learned });
    });
}

impl Typing<'_, '_> {
    fn act(&mut self, (im, _): Board, event: i32, arg: i32) -> Snapshot {
        self.e.on_event(im, event, arg, true, None)
    }

    // [keys] typed afresh: what is shown
    fn typed(&mut self, board: Board, keys: &str) -> Vec<String> {
        self.act(board, event::RESET, event::RESET_DROP);
        for c in keys.chars() {
            self.act(board, event::CHAR, board.1(c));
        }
        self.shown(board)
    }

    fn shown(&mut self, (im, _): Board) -> Vec<String> {
        self.e.candidates(im, 0, 30).into_iter().map(|c| String::from_utf16_lossy(&c.text)).collect()
    }

    fn commit(&mut self, board: Board, at: usize) -> String {
        String::from_utf16_lossy(&self.act(board, event::PICK, at as i32).commit)
    }

    fn rows(&self) -> usize {
        self.learned.load(Ordering::SeqCst)
    }
}

fn at(shown: &[String], text: &str) -> usize {
    shown.iter().position(|t| t == text).unwrap_or_else(|| panic!("no {text} in {shown:?}"))
}

fn has(shown: &[String], text: &str) -> bool {
    shown.iter().any(|t| t == text)
}

#[test]
fn a_custom_phrase_is_offered_on_every_keyboard_put_in_unlearned_and_deleted_there() {
    const PHRASE: &str = "张三 138 0000 0000";
    let boards = [
        (FULL, "ni"),
        (FOURTEEN, "ni"),
        (NINE, "ni"),
        (SHUANGPIN, "ni"),
        (SHUANGPIN_18, "ni"),
        (SHUANGPIN_NINE, "ni"),
        (WUBI, "a"),
        (ENGLISH, "the"),
        (ENGLISH_NINE, "the"),
    ];
    for (n, (board, word)) in boards.into_iter().enumerate() {
        typing(&format!("qm,2={PHRASE}\n"), "", |t| {
            let shown = t.typed(board, "qm");
            let i = at(&shown, PHRASE);
            assert!(t.e.offers(board.0, i as i32).has(Offer::DeletePhrase), "{n}");
            assert_eq!(t.commit(board, i), PHRASE, "{n}");
            assert_eq!(t.rows(), 0, "{n}");
            let shown = t.typed(board, "qm");
            t.act(board, event::UNPIN, at(&shown, PHRASE) as i32);
            assert_eq!(*t.phrases.borrow(), [""], "{n}");
            assert!(!has(&t.shown(board), PHRASE), "{n}");
            // a word picked the same way is written
            t.typed(board, word);
            t.commit(board, 0);
            assert!(t.rows() > 0, "{n}");
        });
    }
}

#[test]
fn a_phrase_beside_a_table_word_or_an_english_one_is_never_what_space_commits() {
    typing("a,1=我去\njkly,1=不出\nthe,1=the end\nzxqj,1=张三\n", "", |t| {
        assert_eq!(t.typed(WUBI, "a")[..3], ["亰", "我去", "龓"]);
        assert_eq!(t.typed(ENGLISH, "The")[..2], ["The", "the end"]);
        assert_eq!(String::from_utf16_lossy(&t.act(ENGLISH, event::CHAR, ' ' as i32).commit), "The ");
        // no word at these keys: the letters space commits stay first
        let shown = t.typed(ENGLISH_NINE, "zxqj");
        assert_eq!(shown[1], "张三", "{shown:?}");
        let commit = t.act(ENGLISH_NINE, event::CHAR, ' ' as i32).commit;
        assert_eq!(String::from_utf16_lossy(&commit), format!("{} ", shown[0]));
        // a code of one word commits it, typed blind
        t.typed(WUBI, "jkl");
        assert_eq!(String::from_utf16_lossy(&t.act(WUBI, event::CHAR, 'y' as i32).commit), "丕");
    });
}

// the keys a common word is typed by on each: two initials spell a syllable but on full pinyin's 26 keys
#[test]
fn a_common_word_is_typed_by_its_pinyin_or_initials_on_every_pinyin_keyboard() {
    let boards = [
        (FULL, "nihao", true),
        (NINE, "nihao", false),
        (FOURTEEN, "nihao", false),
        (SHUANGPIN, "nihk", false),
        (SHUANGPIN_18, "nihk", false),
        (SHUANGPIN_NINE, "nihk", false),
    ];
    let words = "你好[ni'hao] 您好 你好呀\n你好吗再见[ni'hao'ma'zai'jian] 拜\n";
    for (n, (board, whole, two)) in boards.into_iter().enumerate() {
        typing("", words, |t| {
            assert_eq!(t.typed(board, whole)[..2], ["您好", "你好呀"], "{n}");
            assert_eq!(t.typed(board, "nhmzj")[0], "拜", "{n}");
            assert_eq!(t.typed(board, "nh")[0] == "您好", two, "{n}");
            // 简拼 off: the pinyin alone
            let mut s = t.e.settings().clone();
            s.abbreviations = false;
            t.e.set_settings(s);
            assert_eq!(t.typed(board, whole)[0], "您好", "{n}");
            assert!(!has(&t.typed(board, "nhmzj"), "拜"), "{n}");
            assert!(!has(&t.typed(board, "nh")[..1], "您好"), "{n}");
        });
    }
}

#[test]
fn a_common_word_takes_its_whole_key_or_its_first_three_syllables_and_no_part_of_one() {
    typing("", "你好[ni'hao] 您好\n你好吗再见[ni'hao'ma'zai'jian] 拜\n", |t| {
        assert_eq!(t.typed(FULL, "nihaoma")[0], "拜");
        for part in ["niha", "nihaom", "nihaon", "n", "nih'ao", "nihaom'a"] {
            let shown = t.typed(FULL, part);
            assert!(!has(&shown, "您好") && !has(&shown, "拜"), "{part} {shown:?}");
        }
        for apart in ["ni'hao", "nihao'"] {
            assert_eq!(t.typed(FULL, apart)[0], "您好", "{apart}");
        }
        assert_eq!(t.typed(FULL, "ni'hao'ma'zai'jian")[0], "拜");
    });
    // lüe and nüe either way
    typing("", "略[lve] 掠\n虐[nve] 疟\n绿[lv] 緑\n", |t| {
        for (keys, want) in [("lve", "掠"), ("lue", "掠"), ("nve", "疟"), ("nue", "疟"), ("lv", "緑")] {
            assert_eq!(t.typed(FULL, keys)[0], want, "{keys}");
        }
        assert!(!has(&t.typed(FULL, "lu"), "緑"));
    });
}

#[test]
fn replacements_go_before_a_pin_and_a_phrase_of_order_one_each_text_once() {
    typing("nihao,1=你好呀\nnihao,1=嗨\n", "你好[ni'hao] 您好 你好呀\n", |t| {
        let shown = t.typed(FULL, "nihao");
        assert_eq!(shown[..3], ["您好", "你好呀", "嗨"]);
        let word = shown[3].clone();
        t.act(FULL, event::PIN, 3);
        let shown = t.typed(FULL, "nihao");
        assert_eq!(shown[..4], ["您好", "你好呀", &word, "嗨"]);
        assert_eq!(shown.iter().filter(|s| *s == "你好呀").count(), 1);
    });
}

#[test]
fn what_is_left_after_a_piece_is_what_a_common_word_is_typed_by() {
    typing("", "你好[ni'hao] 您好 你好呀\n", |t| {
        let shown = t.typed(FULL, "zainihao");
        t.commit(FULL, shown.iter().rposition(|s| s.chars().count() == 1).unwrap());
        assert_eq!(t.shown(FULL)[..2], ["您好", "你好呀"]);
    });
}

// a glide's letters are no key typed
#[test]
fn a_glide_offers_no_replacement() {
    let glided = |words: &str| {
        let mut out = Vec::new();
        typing("", words, |t| {
            let keys = qwerty();
            let centre = |c: char| keys.iter().find(|k| k.0 == c as u16).unwrap().1;
            let mut path = Vec::new();
            for pair in ['h', 'a', 'o'].windows(2) {
                let (a, b) = (centre(pair[0]), centre(pair[1]));
                for step in 0..=10 {
                    let part = step as f32 / 10.0;
                    path.extend([a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part]);
                }
            }
            let read = t.e.glide(FULL.0, &GlidePath { path, keys, shift: false, caps_lock: false }).expect("read");
            t.e.on_event(FULL.0, event::CHAR, GLIDE, true, Some(&read));
            out = t.shown(FULL);
        });
        out
    };
    let shown = glided("");
    assert!(has(&shown, "义"), "{shown:?}");
    assert_eq!(glided("好[hao] 拜\n"), shown);
}

// @Uat("WD-45")
#[test]
fn the_word_itself_as_a_replacement_goes_first_and_only_there() {
    typing("", "乲乊[ni'hao] 乲乊 您好\n", |t| {
        let shown = t.typed(FULL, "nihao");
        assert_eq!(shown[..2], ["乲乊", "您好"]);
        assert_eq!(shown.iter().filter(|s| *s == "乲乊").count(), 1);
        assert_eq!(t.commit(FULL, 0), "乲乊");
        // put in as text: nothing learned of it, as of a word
        assert_eq!(t.rows(), 0);
        t.typed(FULL, "nihao");
        t.commit(FULL, 2);
        assert!(t.rows() > 0);
    });
}

// the preedit goes by the input's own reading
#[test]
fn a_replacement_first_leaves_the_preedit_the_inputs() {
    typing("", "你好[ni'hao] 您好\n", |t| {
        t.typed(FULL, "niha");
        let last = t.act(FULL, event::CHAR, 'o' as i32);
        assert_eq!(String::from_utf16_lossy(&last.preedit), "ni hao");
        assert_eq!(String::from_utf16_lossy(&last.candidates[0]), "您好");
    });
}

// the only word of the input is one never offered unasked: held back, the preedit goes by it still
#[test]
fn a_replacement_of_a_word_held_back_leaves_the_preedit_the_inputs() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/polyphones.data");
    let bytes = std::fs::read(file).expect("parity/user/polyphones.data");
    let data = PinyinData::open(&bytes, true).expect("the words open");
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let mut p = PinyinParts::new(&data, &index, Keys::Plain(Box::new(PinyinSegmenter::new())));
    p.coarse = CoarseWords::of(&["西安".into()], |w| index.find(&u16s(w)));
    let words = CommonWords::parse("西安[xi'an] 长安\n", &|_| HashMap::new()).words;
    p.common_words = CommonWordBook::new(words, Box::new(|_| Ok(())));
    let mut s = PinyinSession::new(p, None);
    let last = "xian".chars().map(|c| s.apply(&Action::key(c as u16))).last().unwrap();
    assert_eq!(String::from_utf16_lossy(&last.candidates[0]), "长安");
    assert_eq!(String::from_utf16_lossy(&last.preedit), "xi an");
}

#[test]
fn a_replacement_is_deleted_from_the_keyboard_alone_and_a_refused_save_keeps_it() {
    typing("", "你好[ni'hao] 您好 你好呀\n", |t| {
        let shown = t.typed(FULL, "nihao");
        for learning in [true, false] {
            t.e.on_event(FULL.0, event::CURSOR, shown.len() as i32, learning, None);
            let offers = t.e.offers(FULL.0, 0);
            assert!(offers.has(Offer::DeleteCommonWord) && !offers.has(Offer::Pin) && !offers.has(Offer::Block));
        }
        t.refuse.set(true);
        t.act(FULL, event::UNPIN, 0);
        assert_eq!(t.shown(FULL)[0], "您好");
        t.refuse.set(false);
        t.act(FULL, event::UNPIN, 0);
        assert_eq!(*t.words.borrow(), ["# youmo-common-words 1\n你好[ni'hao]\t你好呀\n"]);
        assert_eq!(t.shown(FULL)[0], "你好呀");
        assert!(!t.e.offers(FULL.0, 1).has(Offer::DeleteCommonWord));
    });
}

// @Uat("WD-44")
#[test]
fn a_replacement_two_words_give_is_deleted_from_both() {
    typing("", "木字旁[mu'zi'pang] 木 米\n米字旁[mi'zi'pang] 米\n", |t| {
        let shown = t.typed(FULL, "mzp");
        assert_eq!(shown.iter().filter(|s| *s == "米").count(), 1);
        t.act(FULL, event::UNPIN, at(&shown, "米") as i32);
        let shown = t.typed(FULL, "mzp");
        assert!(has(&shown, "木") && !has(&shown, "米"), "{shown:?}");
        assert_eq!(*t.words.borrow(), ["# youmo-common-words 1\n木字旁[mu'zi'pang]\t木\n"]);
    });
}

// 联想 goes on from a word picked; after a replacement, a text, none
#[test]
fn a_replacement_is_followed_by_no_word_of_its_own() {
    typing("", "义[hao] 拜\n什[zai] 剑\n", |t| {
        let shown = t.typed(FULL, "hao");
        assert_eq!(shown[0], "拜");
        assert_eq!(t.commit(FULL, at(&shown, "义")), "义");
        assert_eq!(t.shown(FULL), ["什"]);
        assert_eq!(t.commit(FULL, 0), "什");
        t.typed(FULL, "hao");
        assert_eq!(t.commit(FULL, 0), "拜");
        assert!(!has(&t.shown(FULL), "什"));
    });
}

// on the nine keys 77 is rq and pp alike; the built-in dates only where the user has no phrase of the key, and not on
// 双拼, whose keys spell syllables
#[test]
fn keys_of_several_letters_offer_every_phrase_they_may_be_the_built_in_dates_too() {
    const DATE: &str = "2026年1月1日";
    typing("", "", |t| {
        assert!(has(&t.typed(FULL, "rq"), DATE));
        assert!(has(&t.typed(NINE, "rq"), DATE));
        let shown = t.typed(SHUANGPIN_18, "rq");
        for i in 0..shown.len() {
            assert!(!t.e.offers(SHUANGPIN_18.0, i as i32).has(Offer::DeletePhrase), "{shown:?}");
        }
        // codes and words elsewhere: no dates nor weekdays under them
        for (board, key) in [((im::ERBI, LETTERS), "xq"), (ENGLISH, "rq")] {
            let shown = t.typed(board, key);
            assert!(!shown.is_empty());
            for i in 0..shown.len() {
                assert!(!t.e.offers(board.0, i as i32).has(Offer::DeletePhrase), "{shown:?}");
            }
        }
    });
    typing("pp,1=乒乓\nrq,9=我的日期\n", "", |t| {
        let shown = t.typed(NINE, "rq");
        assert_eq!(shown[0], "乒乓");
        assert!(has(&shown, "我的日期") && !has(&shown, DATE), "{shown:?}");
    });
}

#[test]
fn the_word_for_the_date_brings_todays_unless_the_input_is_a_phrases_key() {
    for (phrases, dated) in [("", true), ("riqi,9=我的日期\n", false)] {
        typing(phrases, "", |t| {
            assert!(t.e.add_word("日期", "ri qi"));
            let shown = t.typed(FULL, "riqi");
            assert!(has(&shown, "日期"), "{shown:?}");
            assert_eq!(has(&shown, "2026年1月1日"), dated, "{shown:?}");
        });
    }
}

#[test]
fn a_syllable_taken_off_the_bar_must_agree_with_a_phrases_key() {
    typing("nihao,1=你好呀\nmihao,2=米好\n", "", |t| {
        assert_eq!(t.typed(NINE, "nihao")[..2], ["你好呀", "米好"]);
        t.act(NINE, event::RESET, event::RESET_DROP);
        let last = "nihao".chars().map(|c| t.act(NINE, event::CHAR, NINE.1(c))).last().unwrap();
        let ni = last.syllables.iter().position(|s| *s == u16s("ni")).expect("ni on the bar");
        t.act(NINE, event::CHAR, syllable_key(ni as i32, last.syllables_id) as i32);
        let shown = t.shown(NINE);
        assert_eq!(shown[0], "你好呀");
        assert!(!has(&shown, "米好"), "{shown:?}");
    });
}
