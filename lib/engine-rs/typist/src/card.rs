//! The head of a held candidate's menu for the keyboards past Android: its reading line, and the word's and the
//! characters' cards a tap away, worded as Android's and stepped through by the board crate's `CardNav`.

use crate::menu::InHost;
use crate::typist::{Typist, describe, in_host};
use std::sync::Arc;
use youmo_board::card_nav::{CardNav, Head};
use youmo_engine::reading::{CandidateCard, CharCard, ReadingStyle, WordCard, Words};
use youmo_engine::stroke::StrokeShape;

/// What the head shows now: [character] or [word], else the [line] beside [text].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardHead {
    pub text: String,
    /// The reading; [wraps] under the text, nothing behind it.
    pub line: String,
    pub wraps: bool,
    /// What a tap on the line does ([Typist::card_open]), as read aloud; empty where nothing.
    pub opens: String,
    pub character: Option<CharShown>,
    pub word: Option<WordShown>,
    /// The word gone back to ([Typist::card_back]) from its character's card, and its reading.
    pub back: Option<(String, String)>,
    /// 上屏 is offered.
    pub commits: bool,
    /// 复制's label and what it copies; none on a line.
    pub copy: String,
    pub copied: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharShown {
    pub text: String,
    pub readings: Vec<ReadingShown>,
    /// 部首 and strokes, 拆字, 笔顺: those known.
    pub lines: Vec<String>,
    /// The whole card in a sentence.
    pub spoken: String,
}

/// [in_word]: the reading it has in the word it was opened from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingShown {
    pub pinyin: String,
    pub zhuyin: String,
    pub examples: String,
    pub in_word: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordShown {
    pub text: String,
    pub readings: Vec<String>,
    pub rows: Vec<RowShown>,
    pub spoken: String,
}

/// A character of the word, its card a tap away ([Typist::card_pick]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowShown {
    pub text: String,
    pub pinyin: String,
    pub zhuyin: String,
    /// Its radical and strokes.
    pub about: String,
    pub spoken: String,
}

pub(crate) struct HeldCard {
    card: CandidateCard,
    text: String,
    nav: CardNav,
    of_word: Option<CharCard>,
}

const SPACE: &str = "　";

/// `char_card_stroke_names`, as `StrokeShape`'s order has them.
pub(crate) const STROKES: [&str; 33] = [
    "横",
    "提",
    "竖",
    "竖钩",
    "撇",
    "点",
    "捺",
    "横折",
    "横撇",
    "横钩",
    "横折钩",
    "横折提",
    "横折弯",
    "横折折",
    "横斜钩",
    "横折弯钩",
    "横撇弯钩",
    "横折折撇",
    "横折折折钩",
    "横折折折",
    "竖折",
    "竖弯",
    "竖提",
    "竖折撇",
    "竖折折",
    "竖弯钩",
    "竖折折钩",
    "撇折",
    "撇点",
    "弯钩",
    "斜钩",
    "卧钩",
    "折",
];

const COUNT: &dyn Fn(i32) -> String = &|n| format!("{n} 画");
const NAME: &dyn Fn(StrokeShape) -> String = &|s| STROKES[s as usize].to_string();

fn words() -> Words<'static> {
    let label = |s: &str| format!("{s} ");
    Words {
        readings: label("读音"),
        radical: label("部首"),
        parts: label("拆字"),
        order: label("笔顺"),
        between: "、".to_string(),
        comma: "，".to_string(),
        strokes: COUNT,
        stroke: NAME,
    }
}

fn char_shown(c: &CharCard) -> CharShown {
    let first: Vec<String> =
        [c.radical.as_ref().map(|r| format!("部首 {r}")), c.strokes.map(COUNT)].into_iter().flatten().collect();
    let lines = [
        (!first.is_empty()).then(|| first.join(SPACE)),
        c.parts_shown().map(|p| format!("拆字 {p}")),
        c.order_shown().map(|o| format!("笔顺 {o}")),
    ];
    let reading = |r: &youmo_engine::reading::CharRow| ReadingShown {
        pinyin: r.pinyin.clone(),
        zhuyin: r.zhuyin.clone(),
        examples: r.examples.join(" "),
        in_word: r.in_word,
    };
    CharShown {
        text: c.text.clone(),
        readings: c.readings.iter().map(reading).collect(),
        lines: lines.into_iter().flatten().collect(),
        spoken: c.spoken(&words()),
    }
}

fn word_shown(w: &WordCard) -> WordShown {
    let readings = [ReadingStyle::Pinyin, ReadingStyle::Zhuyin].map(|s| w.line(s));
    let row = |r: &youmo_engine::reading::WordRow| RowShown {
        text: r.text.clone(),
        pinyin: r.pinyin.clone(),
        zhuyin: r.zhuyin.clone(),
        about: [r.radical.clone(), r.strokes.map(COUNT)].into_iter().flatten().collect::<Vec<_>>().join(SPACE),
        spoken: r.spoken(&words()),
    };
    WordShown {
        text: w.text.clone(),
        readings: readings.into_iter().filter(|r| !r.is_empty()).collect(),
        rows: w.rows.iter().map(row).collect(),
        spoken: w.spoken(&words()),
    }
}

impl HeldCard {
    fn head(&self) -> CardHead {
        let line = |line: &str, opens: &str| CardHead {
            text: self.text.clone(),
            line: line.to_string(),
            opens: opens.to_string(),
            ..CardHead::default()
        };
        let card = || CardHead {
            commits: true,
            copy: "复制".to_string(),
            copied: self.text.clone(),
            text: self.text.clone(),
            ..CardHead::default()
        };
        match (self.nav.head(), &self.card) {
            (Head::Compact, CandidateCard::Char { line: l, .. }) => line(l, "展开字卡"),
            (Head::Compact, CandidateCard::Word { line: l, .. }) => line(l, "展开词卡"),
            (Head::Word, CandidateCard::Word { card: w, .. }) => CardHead { word: Some(word_shown(w)), ..card() },
            (Head::WordChar(_), CandidateCard::Word { card: w, .. }) => {
                let copied = self.of_word.as_ref().map(|c| c.text.clone()).unwrap_or_default();
                CardHead {
                    character: self.of_word.as_ref().map(char_shown),
                    back: Some((w.text.clone(), w.line(ReadingStyle::Pinyin))),
                    commits: false,
                    copy: format!("复制「{copied}」"),
                    copied,
                    ..card()
                }
            }
            (_, CandidateCard::Line { line: l, .. }) => CardHead { wraps: true, ..line(l, "") },
            (_, CandidateCard::Looked(c) | CandidateCard::Char { card: c, .. }) => {
                CardHead { character: Some(char_shown(c)), ..card() }
            }
            (_, CandidateCard::Word { line: l, .. }) => line(l, ""),
        }
    }
}

impl Typist {
    /// The head of the menu of the candidate [index] shown as [text], as [Typist::menu] takes them; None where its
    /// title is all (no Han character, quick input, a list that changed). It teaches nothing: shown in a private field too.
    pub fn card(&mut self, index: i32, text: &str, paged: bool) -> Result<Option<CardHead>, String> {
        self.card = None;
        if self.shown_now().quick_phrase {
            return Ok(None);
        }
        let shown = Arc::new(InHost::new(self.host.clone(), self.time()));
        let card = self.engine.candidate_card(in_host(self.method()), index, text, paged, Some(shown));
        self.card = card.map_err(|e| describe(&e))?.map(|card| HeldCard {
            nav: CardNav::new(Some(&card)),
            card,
            text: text.to_string(),
            of_word: None,
        });
        Ok(self.card.as_ref().map(HeldCard::head))
    }

    /// A tap on the card's line; each step answers the head shown after it.
    pub fn card_open(&mut self) -> Option<CardHead> {
        self.card.as_mut()?.nav.open();
        self.card.as_ref().map(HeldCard::head)
    }

    /// A tap on the word card's [row].
    pub fn card_pick(&mut self, row: usize) -> Result<Option<CardHead>, String> {
        let Some(held) = self.card.as_mut() else { return Ok(None) };
        if let (Head::Word, CandidateCard::Word { card, .. }) = (held.nav.head(), &held.card)
            && let Some(r) = card.rows.get(row)
            && let Some(c) = self.engine.character_card(&r.text, r.reading).map_err(|e| describe(&e))?
        {
            held.of_word = Some(c);
            held.nav.pick(row);
        }
        Ok(Some(held.head()))
    }

    pub fn card_back(&mut self) -> Option<CardHead> {
        self.card.as_mut()?.nav.back();
        self.card.as_ref().map(HeldCard::head)
    }
}
