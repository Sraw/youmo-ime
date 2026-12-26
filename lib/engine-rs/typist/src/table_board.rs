//! What a table's keyboard shows on its letters (Kotlin `TableKeyboard`, `SceneLetters`).
use crate::typist::{Typist, describe};
use std::sync::atomic::Ordering;
use youmo_engine::runtime::im;
use youmo_engine::table::TableRoots;
use youmo_engine::text::lossy;

// past this many on a line a letter's roots take two: 8 on one were unreadable
const ROOTS_A_LINE: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableBoard {
    /// Over each letter, its name or roots, empty for the letter itself; none where the keys show letters.
    pub labels: Vec<(char, String)>,
    /// A letter's roots for its long press, where the keys show them all.
    pub roots: Vec<(char, String)>,
    /// The keys it reads besides letters.
    pub keys: String,
    /// Its 拼 key, and whether that is on; 五笔 and 五笔拼音 have ⇧ there.
    pub look_up_key: bool,
    pub looking_up: bool,
}

impl Typist {
    /// The table typed with, as its keyboard shows it; None for another input method. [compact]: 紧凑 height, where two
    /// lines of roots are unreadable: names instead, the setting kept.
    pub fn table_board(&self, compact: bool) -> Result<Option<TableBoard>, String> {
        let Some(k) = self.engine.table_keyboard(self.method().to_string()).map_err(|e| describe(&e))? else {
            return Ok(None);
        };
        let labels = if compact && k.labels == "ROOTS" { "NAMES" } else { &*k.labels };
        let roots = match self.method() {
            _ if labels == "NONE" || !k.has_roots => None,
            im::CANGJIE => Some(TableRoots::cangjie()),
            _ if self.wubi98.load(Ordering::Relaxed) => Some(TableRoots::wubi98()),
            _ => Some(TableRoots::wubi86()),
        };
        let mut board = TableBoard {
            keys: lossy(&k.keys),
            look_up_key: k.look_up_key,
            looking_up: k.looking_up,
            ..TableBoard::default()
        };
        let Some(roots) = roots else { return Ok(Some(board)) };
        for letter in 'a'..='z' {
            let all: Vec<String> = roots.all.get(&(letter as u16)).into_iter().flatten().map(|r| lossy(r)).collect();
            let label = if labels == "NAMES" {
                roots.names.get(&(letter as u16)).map(|n| lossy(n)).unwrap_or_default()
            } else if all.len() <= ROOTS_A_LINE {
                all.concat()
            } else {
                all.chunks(all.len().div_ceil(2)).map(|line| line.concat()).collect::<Vec<_>>().join("\n")
            };
            board.labels.push((letter, label));
            if labels == "ROOTS" && !all.is_empty() {
                board.roots.push((letter, all.join(" ")));
            }
        }
        Ok(Some(board))
    }
}
