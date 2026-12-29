//! The card of a candidate held: what it is read as, its word's and characters' cards a click away, and what can be
//! done with it, as the phone's menu of a candidate has them. One column of rows, each with an act of its own.

use crate::{Desk, shown};
use youmo_typist::card::{CardHead, CharShown, ReadingShown, WordShown};
use youmo_typist::menu::MenuLine;
use youmo_wire::message::{Card, Row, Shown};

/// The row that shuts the card; no card has as many.
pub const SHUT: u32 = u32::MAX;

#[derive(Clone)]
enum Act {
    Open,
    Character(usize),
    Back,
    Commit,
    Menu(i32),
    Then(Vec<MenuLine>),
}

pub(crate) struct Held {
    pub card: Card,
    acts: Vec<Act>,
    index: i32,
    text: String,
    menu: Vec<MenuLine>,
    // its menu is one that teaches
    learns: bool,
}

impl Held {
    fn new(index: i32, text: &str, head: Option<&CardHead>, menu: Vec<MenuLine>, learns: bool) -> Held {
        let mut held = Held { card: Card::default(), acts: Vec::new(), index, text: text.to_owned(), menu, learns };
        held.show(head);
        held
    }

    fn row(&mut self, text: &str, comment: String, act: Act) {
        self.card.rows.push(Row { id: Some(self.acts.len() as u32), text: text.to_owned(), comment });
        self.acts.push(act);
    }

    fn show(&mut self, head: Option<&CardHead>) {
        (self.card, self.acts) = (Card { title: self.text.clone(), ..Card::default() }, Vec::new());
        if let Some(head) = head {
            if let Some(word) = &head.word {
                self.word(word);
            } else if let Some(character) = &head.character {
                self.character(character);
            } else if head.opens.is_empty() {
                self.card.lines.push(head.line.clone());
            } else {
                self.row(&head.line, "›".into(), Act::Open);
            }
            if let Some((word, _)) = &head.back {
                self.row(&format!("‹ {word}"), String::new(), Act::Back);
            }
            if head.commits {
                self.row("上屏", String::new(), Act::Commit);
            }
        }
        self.lines(&self.menu.clone());
    }

    fn word(&mut self, word: &WordShown) {
        self.card.lines.extend(word.readings.iter().cloned());
        for (i, row) in word.rows.iter().enumerate() {
            let about = [&*row.pinyin, &*row.zhuyin, &*row.about];
            self.row(&row.text, spaced(&about), Act::Character(i));
        }
    }

    fn character(&mut self, c: &CharShown) {
        self.card.title = c.text.clone();
        let reading = |r: &ReadingShown| spaced(&[&r.pinyin, &r.zhuyin, &r.examples]);
        self.card.lines.extend(c.readings.iter().map(reading));
        self.card.lines.extend(c.lines.iter().cloned());
    }

    // a desktop's window puts nothing on the clipboard
    fn lines(&mut self, lines: &[MenuLine]) {
        for line in lines.iter().filter(|l| !l.copies) {
            match (line.enabled, line.then.is_empty()) {
                (false, _) => self.card.rows.push(Row { text: line.label.clone(), ..Row::default() }),
                (true, true) => self.row(&line.label, String::new(), Act::Menu(line.id)),
                (true, false) => self.row(&line.label, "›".into(), Act::Then(line.then.clone())),
            }
        }
    }
}

fn spaced(parts: &[&str]) -> String {
    parts.iter().filter(|p| !p.is_empty()).copied().collect::<Vec<_>>().join("　")
}

impl Desk {
    pub(crate) fn hold(&mut self, page: u32, index: u32) -> Result<Shown, String> {
        let there = self.on_page(page, index).filter(|_| self.card.is_none());
        let candidates = self.typist.shown_now().candidates;
        let there = there.filter(|(i, text)| candidates.get(*i as usize) == Some(text));
        let Some((index, text)) = there else { return Ok(self.now()) };
        let text = &*text;
        let head = if self.cards { self.typist.card(index, text, true)? } else { None };
        let menu = self.typist.menu(index, text, true, self.learns())?;
        if head.is_some() || !menu.is_empty() {
            self.card = Some(Held::new(index, text, head.as_ref(), menu, self.learns()));
        }
        Ok(self.now())
    }

    /// A row that is there no more does nothing.
    pub(crate) fn choose(&mut self, row: u32) -> Result<Shown, String> {
        let Some(mut held) = self.card.take().filter(|_| row != SHUT) else { return Ok(self.now()) };
        let head = match held.acts.get(row as usize).cloned() {
            None => None,
            Some(Act::Open) => self.typist.card_open(),
            Some(Act::Character(i)) => self.typist.card_pick(i)?,
            Some(Act::Back) => self.typist.card_back(),
            Some(Act::Commit) => {
                return self.typist.pick(held.index, &held.text, self.learns()).map(|r| shown(r, true));
            }
            // what was offered in front is not done for a program behind
            Some(Act::Menu(_)) if held.learns && !self.learns() => return Ok(self.now()),
            Some(Act::Menu(id)) => {
                let done = self.typist.menu_act(id)?;
                return Ok(Shown { tip: done.said, ..shown(done.reply, true) });
            }
            Some(Act::Then(lines)) => {
                (held.card.rows, held.acts) = (Vec::new(), Vec::new());
                held.card.lines.clear();
                held.lines(&lines);
                self.card = Some(held);
                return Ok(self.now());
            }
        };
        if head.is_some() {
            held.show(head.as_ref());
        }
        self.card = Some(held);
        Ok(self.now())
    }
}
