//! What a screen reader is told of the candidate window.

use crate::page;
use youmo_board::candidate_window::Page;
use youmo_wire::message::Shown;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spoken {
    /// The words may follow what was typed, and no digit picks them.
    pub predicts: bool,
    /// The list's own name.
    pub name: String,
    pub items: Vec<Item>,
    pub chosen: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    /// Said after the name, where the user has the reader say more.
    pub help: String,
    pub enabled: bool,
}

/// `page`: what `shown` puts in the window ([page::page]).
pub fn spoken(shown: &Shown, page: &Page) -> Spoken {
    let items = page.items.iter().map(|item| {
        let read = item.readings.iter().filter(|r| !r.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        Item {
            name: item.text.clone(),
            help: if item.comment.is_empty() { read } else { item.comment.clone() },
            enabled: !item.faint,
        }
    });
    let title = (!page.title.is_empty()).then_some(&page.title);
    let name = title.into_iter().chain(&page.lines).cloned().collect::<Vec<_>>().join(" ");
    Spoken {
        predicts: page::predicts(shown),
        name: if name.is_empty() { "候选".to_owned() } else { name },
        items: items.collect(),
        chosen: page.highlighted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::{Candidate, Card, Row};

    fn of(shown: &Shown) -> Spoken {
        spoken(shown, &page::page(shown))
    }

    #[test]
    fn a_candidate_is_said_with_its_comment_or_else_its_readings() {
        let one = |text: &str, comment: &str, readings: &[&str]| Candidate {
            label: "1".into(),
            text: text.into(),
            comment: comment.into(),
            readings: readings.iter().map(|r| (*r).to_owned()).collect(),
        };
        let candidates = vec![one("银行", "", &["yín", "", "háng"]), one("因", "拆字", &["yīn"])];
        let shown = Shown { candidates, highlighted: Some(1), preedit: "yin".into(), ..Shown::default() };
        let said = of(&shown);
        assert_eq!((said.name.as_str(), said.chosen, said.predicts), ("候选", Some(1), false));
        assert_eq!(said.items.iter().map(|i| i.help.as_str()).collect::<Vec<_>>(), ["yín háng", "拆字"]);
        assert_eq!(of(&Shown { aux: "快速输入".into(), ..shown }).name, "快速输入");
    }

    #[test]
    fn a_card_is_said_by_its_title_and_a_line_to_read_is_not_to_choose() {
        let row = |id| Row { id, text: "屏蔽".into(), comment: String::new() };
        let card =
            Card { title: "银行".into(), lines: vec!["yín háng".into()], rows: vec![row(Some(0)), row(None)] };
        let said = of(&Shown { card: Some(Box::new(card)), ..Shown::default() });
        assert_eq!(said.name, "银行 yín háng");
        assert_eq!(said.items.iter().map(|i| i.enabled).collect::<Vec<_>>(), [true, false]);
    }
}
