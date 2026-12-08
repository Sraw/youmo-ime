//! A held candidate's menu and its head as Kotlin's ime-core has them (parity/panels/, written by ime-eval's
//! CandidateMenuParityTest).

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use choices::named;
use keys::{or_null, said, same};
use youmo_board::candidate_menu::{self, Act, Line, Said};
use youmo_board::card_nav::{self, CardNav, Head};
use youmo_engine::learn::control::learning_op::{BlockScope, Menu, MenuItem, Why, WordKind};
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::record::Code;
use youmo_engine::reading::{CandidateCard, CharCard, WordCard};

const ITEMS: [MenuItem; 10] = [
    MenuItem::Delete,
    MenuItem::Block,
    MenuItem::Pin,
    MenuItem::Unpin,
    MenuItem::Demote,
    MenuItem::Undemote,
    MenuItem::DeletePhrase,
    MenuItem::DeleteCommonWord,
    MenuItem::NoPredict,
    MenuItem::Why,
];
const KINDS: [WordKind; 4] = [WordKind::Dictionary, WordKind::Mine, WordKind::Added, WordKind::Imported];
const TIERS: [Tier; 10] = [
    Tier::Pinned,
    Tier::FirstHere,
    Tier::Across,
    Tier::Alone,
    Tier::Used,
    Tier::Floored,
    Tier::Lifted,
    Tier::Mine,
    Tier::Imported,
    Tier::Dictionary,
];

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(s: &[u16]) -> String {
    String::from_utf16(s).unwrap()
}

fn told(lines: &[Line]) -> String {
    let each = lines.iter().map(|l| {
        let act = l.act.as_ref().map_or(String::new(), |a| format!(" ={}", told_act(a)));
        let then = l.then.as_ref().map_or(String::new(), |t| format!(" >{}", told(t)));
        format!("{}{}{act}{then}", told_said(&l.label), if l.enabled { "" } else { "!" })
    });
    format!("[{}]", each.collect::<Vec<_>>().join(" "))
}

fn told_said(s: &Said) -> String {
    let mut out = s.key.to_owned();
    out += &s.text.as_ref().map_or(String::new(), |t| format!(",text={}", text(t)));
    out += &s.im.as_ref().map_or(String::new(), |t| format!(",im={}", text(t)));
    out + &s.count.map_or(String::new(), |n| format!(",count={n}"))
}

fn told_act(act: &Act) -> String {
    let (op, done) = match act {
        Act::Learn(op, done) | Act::Report(op, done) => (op, done),
        Act::Phrase(p) => return format!("{p:?}").to_lowercase(),
    };
    let (page, op) = match op {
        LearningOp::OnPage(op) => ("page:", op),
        LearningOp::OnCandidate(op) => ("", op),
        _ => panic!("not a candidate's op: {op:?}"),
    };
    format!("{page}{:?}:{}:{}({})", op.act, op.index, text(&op.text), told_said(done))
}

fn why(s: &str) -> Option<Why> {
    let p: Vec<&str> = s.split(' ').collect();
    let flag = |i: usize| p[3].as_bytes()[i] == b'1';
    (s != "none").then(|| Why {
        tier: named(&TIERS, p[0]),
        uses: p[1].parse().unwrap(),
        code: (p[2] != "-").then(|| Code::new(utf16(p[2]), utf16("ab"))),
        whole: if flag(0) { utf16("国家大事") } else { vec![] },
        remembered: flag(1),
        long: flag(2),
        demoted: flag(3),
    })
}

#[test]
fn candidate_menu_as_kotlin() {
    let shown = utf16("國家");
    same("panels/candidate-menu", |f| {
        let result = if f[0] == "failed" {
            LearningResult::Failed
        } else {
            LearningResult::Menu(Menu {
                text: utf16("国家"),
                kind: named(&KINDS, f[0]).unwrap(),
                items: f[1].split(',').filter_map(|i| named(&ITEMS, i)).collect(),
                why: why(f[4]),
                scope: named(&[BlockScope::Everywhere, BlockScope::UnderCode], f[2]).unwrap(),
            })
        };
        let paged = f.get(3) == Some(&"1");
        let lines = candidate_menu::lines(&result, 3, &shown, paged);
        let forget = candidate_menu::forget(&result, 3, &shown, paged);
        said![or_null(lines.map(|l| told(&l))), or_null(forget.map(|a| told_act(&a)))]
    });
}

#[test]
fn phrase_menu_as_kotlin() {
    same("panels/phrase-menu", |f| vec![told(&candidate_menu::phrase_lines(f[0] == "1"))]);
}

fn card(kind: &str) -> Option<CandidateCard> {
    let char =
        CharCard {
            text: "行".into(), readings: vec![], radical: None, strokes: None, parts: None, stroke_order: None
        };
    let word = WordCard { text: "银行".into(), pinyin: vec![], zhuyin: vec![], rows: vec![] };
    Some(match kind {
        "none" => return None,
        "looked" => CandidateCard::Looked(char),
        "char" => CandidateCard::Char { line: String::new(), card: char },
        "word" => CandidateCard::Word { line: String::new(), card: word },
        _ => CandidateCard::Line { text: String::new(), line: String::new() },
    })
}

fn each(all: impl Iterator<Item = bool>) -> String {
    all.map(|b| b.to_string()).collect::<Vec<_>>().join(" ")
}

#[test]
fn card_nav_as_kotlin() {
    let mut nav = CardNav::new(None);
    same("panels/card-nav", |f| {
        let (op, n) = f[0].split_once(' ').unwrap_or((f[0], ""));
        let did = match op {
            "new" => {
                nav = CardNav::new(card(n).as_ref());
                String::new()
            }
            "open" => nav.open().to_string(),
            "pick" => nav.pick(n.parse().unwrap()).to_string(),
            _ => nav.back().to_string(),
        };
        let (head, char) = match nav.head() {
            Head::WordChar(row) => ("WORD_CHAR".into(), row.to_string()),
            head => (choices::constant(head), "-1".into()),
        };
        let grows = [None, Some(true), Some(false)].into_iter().map(|was| nav.grows_anew(was, true));
        let columns = (0..8).map(|b| nav.two_columns(b & 1 > 0, b & 2 > 0, b & 4 > 0));
        said![did, head, char, choices::constant(nav.focus()), nav.expanded(), each(grows), each(columns)]
    });
}

#[test]
fn card_layout_as_kotlin() {
    same("panels/card-layout", |f| {
        let b: i32 = f[0].parse().unwrap();
        let two = card_nav::two_columns(b & 1 > 0, b & 2 > 0, b & 4 > 0);
        said![
            two,
            card_nav::reading_rows(two),
            card_nav::word_rows(two),
            card_nav::width(f[1].parse().unwrap(), 320, two),
            card_nav::CHAR_SCALE,
            card_nav::WORD_SCALE,
            card_nav::MIN_ROW_DP,
        ]
    });
}
