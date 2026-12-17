//! What the engine's answer shows, as the candidate window's layout takes it.

use youmo_board::candidate_window::{Ink, Item, Look, Page};
use youmo_scene::theme::Argb;
use youmo_wire::message::{self, Shown};

/// Whether there is anything to have a window for.
pub fn on_show(shown: &Shown) -> bool {
    shown.card.is_some() || !(shown.candidates.is_empty() && shown.aux.is_empty() && shown.tip.is_empty())
}

/// Words that may follow, which no digit picks.
pub fn predicts(shown: &Shown) -> bool {
    shown.card.is_none() && shown.preedit.is_empty() && shown.candidates.iter().all(|c| c.label.is_empty())
}

pub fn page(shown: &Shown) -> Page {
    if let Some(card) = &shown.card {
        let item = |r: &message::Row| Item {
            text: r.text.clone(),
            comment: r.comment.clone(),
            faint: r.id.is_none(),
            ..Item::default()
        };
        return Page {
            title: card.title.clone(),
            lines: card.lines.clone(),
            items: card.rows.iter().map(item).collect(),
            vertical: true,
            ..Page::default()
        };
    }
    let item = |c: &message::Candidate| Item {
        label: c.label.clone(),
        text: c.text.clone(),
        comment: c.comment.clone(),
        readings: c.readings.clone(),
        faint: false,
    };
    Page {
        title: String::new(),
        lines: [&shown.aux, &shown.tip].into_iter().filter(|l| !l.is_empty()).cloned().collect(),
        items: shown.candidates.iter().map(item).collect(),
        highlighted: shown.highlighted.map(|h| h as usize),
        previous: shown.has_previous,
        next: shown.has_next,
        vertical: shown.vertical,
        reads: !shown.candidates.is_empty() && shown.look.as_ref().is_some_and(|l| l.reads),
    }
}

/// Where a click on its item goes: the card's row by its id, or the candidate by its place.
pub fn rows(shown: &Shown) -> Option<Vec<Option<u32>>> {
    shown.card.as_ref().map(|c| c.rows.iter().map(|r| r.id).collect())
}

pub fn look(shown: &Shown) -> Look {
    let plain = message::Look {
        paper: 0xffff_ffff,
        edge: 0x2400_0000,
        radius: 8,
        plain: message::Ink { text: 0xff1a_1a1a, label: 0xff73_7373, comment: 0xff73_7373 },
        chosen: message::Ink { text: 0xff1a_1a1a, label: 0xff73_7373, comment: 0xff73_7373 },
        fill: 0xffdb_ebfc,
        fill_radius: 4,
        head: 0xff1a_1a1a,
        arrow: 0xff1a_1a1a,
        size: 14,
        weight: 400,
        ..message::Look::default()
    };
    let l = shown.look.as_deref().filter(|l| l.size > 0).unwrap_or(&plain);
    let color = |c: u32| Argb(c as i32);
    let ink = |i: &message::Ink| Ink { text: color(i.text), label: color(i.label), comment: color(i.comment) };
    Look {
        paper: color(l.paper),
        edge: color(l.edge),
        radius: l.radius.into(),
        shadow: (l.shadow_blur > 0).then(|| (l.shadow_blur.into(), color(l.shadow))),
        plain: ink(&l.plain),
        chosen: ink(&l.chosen),
        fill: (l.fill != 0).then(|| color(l.fill)),
        fill_radius: l.fill_radius.into(),
        head: color(l.head),
        arrow: color(l.arrow),
        size: l.size.into(),
        weight: l.weight.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::{Candidate, Card, Row};

    #[test]
    fn a_card_is_in_the_candidates_place() {
        let candidates = vec![Candidate { label: "1".into(), text: "银行".into(), ..Candidate::default() }];
        let shown = Shown { candidates, preedit: "yin hang".into(), aux: "拆字".into(), ..Shown::default() };
        let p = page(&shown);
        assert_eq!((p.lines.len(), p.items.len(), p.vertical), (1, 1, false));
        assert!(!predicts(&shown));
        let row = |id| Row { id, text: "上屏".into(), comment: String::new() };
        let card = Card { title: "银行".into(), lines: vec![], rows: vec![row(Some(0)), row(None)] };
        let p = page(&Shown { card: Some(Box::new(card)), ..shown });
        assert!(p.vertical && p.lines.is_empty() && !p.items[0].faint && p.items[1].faint);
        assert_eq!(p.title, "银行");
    }

    #[test]
    fn words_that_follow_are_told_from_candidates() {
        let candidates = vec![Candidate { text: "吧".into(), ..Candidate::default() }];
        let shown = Shown { candidates, ..Shown::default() };
        assert!(predicts(&shown) && on_show(&shown));
        assert!(!on_show(&Shown::default()));
    }
}
