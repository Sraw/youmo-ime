//! What a backup may take, on the bytes actually read and inflated: a phone's data stays within them, a zip bomb
//! does not.

use crate::checks::{LAYOUT_BYTES, PACK_LAYOUTS, THEME_BYTES, THEME_FILE_BYTES, THEME_XML, THEME_XML_BYTES};
use crate::items::ItemKind;
use crate::manifest::MANIFEST;
use youmo_engine::pinyin::own_schemes;
use youmo_zip::Limits;

pub const FILE_BYTES: u64 = 2 << 30;
/// files and directories, a directory no entry names among them; the import's limits let themes alone hold 30 000
pub const ENTRIES: u64 = 50_000;
/// all entries' names together: each is held in memory a few times over
pub const NAMES_BYTES: u64 = 4 << 20;
pub const ENTRY_BYTES: u64 = 1 << 30;
pub const TOTAL_BYTES: u64 = 2 << 30;
pub const RATIO: u64 = 200;
/// a small file of one repeated byte compresses past any ratio without being a bomb
pub const RATIO_FROM: u64 = 1 << 20;
/// the bytes a read may be past [RATIO] on its way, put on the phone before a bomb is refused
pub const RATIO_SLACK: u64 = 64 << 20;
/// the writer's: it looks less often than a read does
pub const RATIO_SLACK_WRITTEN: u64 = RATIO_SLACK - (1 << 20);
/// a file up to this deflates past [RATIO] by less than its headers weigh: the writer need not look
pub const RATIO_FREE: u64 = 8 << 10;
/// the JSON files read whole into memory
pub const SMALL_BYTES: u64 = 4 << 20;
/// as `LearningRestore.MAX_BACKUP`
pub const LEARNING_BYTES: u64 = 64 << 20;
/// left free on a volume after a restore's files are put there
pub const ROOM_MARGIN: u64 = 64 << 20;
/// what a file takes past its bytes, and a directory
pub const BLOCK: u64 = 4 << 10;

pub const LEARNING: &str = "words/learning.fxlb";
const SMALL: [&str; 4] = [MANIFEST, "settings.json", "input-methods.json", "clipboard/favorites.json"];

pub const LIMITS: Limits = Limits {
    file_bytes: FILE_BYTES,
    entries: ENTRIES,
    entry_bytes: ENTRY_BYTES,
    total_bytes: TOTAL_BYTES,
    ratio: RATIO,
    ratio_from: RATIO_FROM,
    ratio_slack: RATIO_SLACK,
};

/// The most bytes the entry `name` may inflate to.
pub fn entry_cap(name: &str) -> u64 {
    if SMALL.contains(&name) {
        SMALL_BYTES
    } else if name == LEARNING {
        LEARNING_BYTES
    } else {
        ENTRY_BYTES
    }
}

/// a text file the engine or the host reads whole
pub const TEXT_BYTES: u64 = 16 << 20;
// a page of options, a kilobyte or two
const CONFIG_BYTES: u64 = 64 << 10;
// what the engine reads of a scheme, and writes of the table of the ids there were
const SCHEME_BYTES: u64 = youmo_engine::pinyin::scheme_file::MOST_BYTES as u64;
const KNOWN_BYTES: u64 = own_schemes::KNOWN_BYTES as u64;
const AUX_BYTES: u64 = youmo_engine::stroke::aux_code::MOST_BYTES as u64;

/// The most bytes the file `name` of an item of `kind` may have, and all the item's, for the item to be restored;
/// past them it is skipped, the rest of the backup restored.
pub fn item_cap(kind: ItemKind, name: &str) -> (u64, u64) {
    match kind {
        ItemKind::Theme => {
            // themes/<id>/…
            let rest = name.splitn(3, '/').nth(2).unwrap_or("");
            let file = match rest {
                THEME_XML => THEME_XML_BYTES,
                r if r.starts_with(PACK_LAYOUTS) => LAYOUT_BYTES,
                _ => THEME_FILE_BYTES,
            };
            (file, THEME_BYTES)
        }
        ItemKind::Layout => (LAYOUT_BYTES, LAYOUT_BYTES),
        ItemKind::QuickPhrase => (TEXT_BYTES, 4 * TEXT_BYTES),
        ItemKind::EnglishBlocked
        | ItemKind::CustomPhrase
        | ItemKind::CommonWords
        | ItemKind::RareChars
        | ItemKind::VoiceWriting
        | ItemKind::QuickPhraseState => (TEXT_BYTES, TEXT_BYTES),
        ItemKind::FcitxConfig => (CONFIG_BYTES, CONFIG_BYTES),
        // past what the engine reads a table restored would do nothing
        ItemKind::AuxCode => (AUX_BYTES, AUX_BYTES),
        ItemKind::Shuangpin if name.ends_with(own_schemes::KNOWN) => (KNOWN_BYTES, KNOWN_BYTES),
        ItemKind::Shuangpin => (SCHEME_BYTES, SCHEME_BYTES),
        _ => (ENTRY_BYTES, TOTAL_BYTES),
    }
}

/// Whether `need` bytes put on a volume with `free` left leave [ROOM_MARGIN].
pub fn fits(need: u64, free: u64) -> bool {
    need.checked_add(ROOM_MARGIN).is_some_and(|n| n <= free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps() {
        assert_eq!(entry_cap("youmo-backup.json"), 4 << 20);
        assert_eq!(entry_cap("clipboard/favorites.json"), 4 << 20);
        assert_eq!(entry_cap("words/learning.fxlb"), 64 << 20);
        assert_eq!(entry_cap("data/pinyin/dictionaries/a.txt"), 1 << 30);
        assert_eq!(item_cap(ItemKind::AuxCode, "engine/auxcode.txt"), (8 << 20, 8 << 20));
        assert_eq!(item_cap(ItemKind::FcitxConfig, "config/conf/punctuation.conf"), (64 << 10, 64 << 10));
        // the bytes the writer takes between two looks
        const { assert!(RATIO_SLACK_WRITTEN + (1 << 16) <= RATIO_SLACK) };
        assert!(fits(0, ROOM_MARGIN) && !fits(1, ROOM_MARGIN) && !fits(u64::MAX, u64::MAX));
    }
}
