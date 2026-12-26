//! A held candidate's menu and the whole list behind ⌄ for Swift: the typist's `menu`, `candidates` and `pick_at`.

use crate::{KeyReply, Keyboard, LiveWord, TypingError, failed};
use youmo_board::expanded_layout::{self, Spans};
use youmo_kept::lists::Lists;
use youmo_typist::menu::{MenuDone, MenuLine};

/// A line of the menu: tapped, [Keyboard::menu_act] by [id] and [then] in the lines' place, none closing the menu. Not
/// [enabled]: a line to read. [listed]: it takes the word out of 自定义短语 or 常用词, a file in the App Group.
#[derive(uniffi::Record)]
pub struct HeldLine {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub listed: bool,
    pub then: Vec<HeldLine>,
}

impl From<MenuLine> for HeldLine {
    fn from(l: MenuLine) -> Self {
        let then = l.then.into_iter().map(Into::into).collect();
        HeldLine { id: l.id, label: l.label, enabled: l.enabled, listed: l.listed, then }
    }
}

/// What a tap did: [said] (empty for none) with 撤销 where [undo] is not 0 ([Keyboard::undo_act]); [copy] to the
/// clipboard.
#[derive(uniffi::Record)]
pub struct HeldDone {
    pub reply: KeyReply,
    pub said: String,
    pub undo: i64,
    pub copy: Option<String>,
}

impl From<MenuDone> for HeldDone {
    fn from(d: MenuDone) -> Self {
        HeldDone { reply: d.reply.into(), said: d.said, undo: d.undo, copy: d.copy }
    }
}

/// A candidate of the whole list, its [readings] one a character as [KeyReply]'s, none without, and its [hint] beside it
/// (a table's keys still to press).
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct CandidateRead {
    pub text: String,
    pub readings: Vec<String>,
    pub hint: String,
    /// Of variables: what it says now; a pick names it by [text].
    pub live: Option<LiveWord>,
}

#[uniffi::export]
impl Keyboard {
    /// The menu of the candidate [index] shown as [text]: of the page shown if [paged], else of the whole list. Empty
    /// where it has none.
    pub fn menu(&self, index: i32, text: String, paged: bool, learning: bool) -> Result<Vec<HeldLine>, TypingError> {
        let lines = self.typist().menu(index, &text, paged, learning).map_err(failed)?;
        Ok(lines.into_iter().map(Into::into).collect())
    }

    /// A tap on the line [id] of the menu last asked for.
    pub fn menu_act(&self, id: i32) -> Result<HeldDone, TypingError> {
        self.typist().menu_act(id).map(Into::into).map_err(failed)
    }

    /// Another number each time the candidates are told anew: an open menu goes then, the expanded ones are read again.
    pub fn lists(&self) -> u64 {
        crate::panics::calm(|| 0, || self.typist().lists())
    }

    pub fn undo_act(&self, token: i64) -> Result<HeldDone, TypingError> {
        self.typist().undo_act(token).map(Into::into).map_err(failed)
    }

    /// A tap on the code row, before its code point [at].
    pub fn move_cursor(&self, at: i32) -> Result<KeyReply, TypingError> {
        self.typist().move_cursor(at).map(Into::into).map_err(failed)
    }

    /// A tap on the code row's text: the cursor there, and the syllable it falls in listed.
    pub fn tap_code(&self, at: i32) -> Result<KeyReply, TypingError> {
        self.typist().tap_code(at).map(Into::into).map_err(failed)
    }

    /// Whether to say now, this once, that the input method in use orders by the user's picks since the upgrade
    /// ([Typist::take_order_notice]).
    pub fn take_order_notice(&self, learning: bool) -> Result<bool, TypingError> {
        self.typist().take_order_notice(learning).map_err(failed)
    }

    /// Whether learning was set aside unread since the last ask ([Typist::take_kept_aside]).
    pub fn take_kept_aside(&self) -> bool {
        crate::panics::calm(|| false, || self.typist().take_kept_aside())
    }

    /// 自定义短语 and 常用词 deleted from a held candidate are written under [host]: under a lock, so [Keyboard::menu_act] of a
    /// [HeldLine::listed] is not to be suspended.
    pub fn keep_lists(&self, host: String) {
        crate::panics::calm(|| (), || self.typist().keep_lists(Some(Lists::new(&host).saver())))
    }

    /// Whether the disk refused something learned or a list since the last ask ([Typist::take_unkept]).
    pub fn take_unkept(&self) -> bool {
        crate::panics::calm(|| false, || self.typist().take_unkept())
    }

    /// [Typist::learning_saved].
    pub fn learning_saved(&self) -> bool {
        crate::panics::calm(|| true, || self.typist().learning_saved())
    }

    /// 联想's ×.
    pub fn drop_predictions(&self) -> Result<KeyReply, TypingError> {
        self.typist().drop_predictions().map(Into::into).map_err(failed)
    }

    /// [count] of the whole list from the [from]th, fewer at its end.
    pub fn candidates_from(&self, from: i32, count: i32) -> Result<Vec<CandidateRead>, TypingError> {
        let page = self.typist().candidates_read(from, count).map_err(failed)?;
        let mut readings = page.readings.into_iter();
        let mut hints = page.hints.into_iter();
        let mut live = page.live.into_iter().peekable();
        let read = |(i, text)| CandidateRead {
            text,
            live: live.next_if(|w| w.index == i).map(|w| LiveWord { index: from + i, ..w.into() }),
            readings: readings.next().unwrap_or_default(),
            hint: hints.next().unwrap_or_default(),
        };
        Ok((0..).zip(page.words).map(read).collect())
    }

    /// What a candidate of variables says now, none for another: the [index]th of [KeyReply::candidates], or of the whole
    /// list ([all]).
    pub fn candidate_now(&self, index: i32, all: bool) -> Result<Option<String>, TypingError> {
        let typist = self.typist();
        if all { typist.candidate_now(index) } else { typist.page_word_now(index) }.map_err(failed)
    }

    /// The folders 快速输入's open list can be viewed by ("" 未分类); none where its entries are all in one.
    pub fn quick_list_folders(&self) -> Result<Vec<String>, TypingError> {
        self.typist().quick_list_folders().map_err(failed)
    }

    /// The candidates of the whole list, as [Keyboard::candidates_from] counts, of [folder]'s entries, ＋添加 last.
    pub fn quick_list_rows(&self, folder: String) -> Result<Vec<i32>, TypingError> {
        self.typist().quick_list_rows(&folder).map_err(failed)
    }

    /// The [index]th of the whole list, as [Keyboard::candidates_from] counts; nothing where it no longer is [text].
    pub fn pick_at(&self, index: i32, text: String, learning: bool) -> Result<KeyReply, TypingError> {
        self.typist().pick_at(index, &text, learning).map(Into::into).map_err(failed)
    }
}

/// How many columns the expanded candidates have.
#[uniffi::export]
pub fn expanded_columns(landscape: bool) -> u32 {
    expanded_layout::columns(landscape) as u32
}

/// The expanded page's bar under the list and keys, the list's rows [row] points high.
#[uniffi::export]
pub fn filter_bar_height(row: i32) -> i32 {
    expanded_layout::filter_bar_height(row)
}

/// What that bar filters [im]'s candidates by: 0 none (no bar), 1 strokes, 2 tones and strokes, 3 lone characters alone.
#[uniffi::export]
pub fn filter_bar(im: String) -> i32 {
    crate::panics::calm(|| 0, || expanded_layout::FilterBar::of(&im).code())
}

/// How many of [columns] each expanded candidate takes, one after another; [ems]: each one's width in its text's size.
#[uniffi::export]
pub fn expanded_spans(columns: u32, ems: Vec<f32>) -> Vec<u32> {
    crate::panics::calm(
        || vec![1; ems.len()],
        || {
            let mut spans = Spans { columns: columns.max(1) as usize, at: 0, row: 0 };
            (0..ems.len()).map(|i| spans.next(ems[i], ems.get(i + 1).copied()) as u32).collect()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_the_next_does_not_fit_beside_goes_to_the_rows_end() {
        assert_eq!(expanded_spans(expanded_columns(false), vec![1.0, 1.0, 6.0, 2.0, 1.0]), [1, 1, 4, 2, 1]);
        assert_eq!(expanded_spans(expanded_columns(false), vec![2.0, 1.0, 1.0, 6.0]), [2, 1, 3, 4]);
    }
}
