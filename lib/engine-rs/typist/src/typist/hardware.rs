//! A hardware keyboard's keys (Android's `forwardKeyEvent`): each goes to the host as itself, not a screen key, so
//! digits pick from the page shown, `-` `=` turn it, Return puts the letters in; what the host gives back is the app's.

use super::{Reply, Typist, describe, in_host};
use crate::host::{BULK, PAGED};
use youmo_engine_ffi::RsHostEvent;

impl Typist {
    /// [sym] and [states] as fcitx's, [up] its release. Whether the host took it, else the platform hands it on to the
    /// app and the reply holds nothing of it.
    pub fn hardware_key(&mut self, sym: i32, states: i32, up: bool, learning: bool) -> Result<(Reply, bool), String> {
        self.capabilities(learning)?;
        let mut sent = self.host.send_key(self.time(), sym, states, up, false, 0, None);
        let taken = sent.as_ref().is_ok_and(|o| o.answer);
        if let Ok(out) = &mut sent
            && !taken
        {
            // the key itself handed back: not typed here as a screen key's would be, the app types it
            out.events.retain(|e| !matches!(e, RsHostEvent::Key { sym: s, up: u, .. } if *s == sym && *u == up));
        }
        Ok((self.did([sent])?, taken))
    }

    /// Whether [Typist::hardware_key] would do anything with this key: take it, or commit or put away what is shown
    /// before the app gets it. Nothing changes, however often it is asked; a key it says no to still goes to
    /// [Typist::hardware_key], which only notes it passed.
    pub fn would_take(&self, sym: i32, states: i32, up: bool) -> Result<bool, String> {
        // settings drop the sessions, and one not made yet would take no letter; one whose data fails takes none
        if !up {
            let _ = self.engine.make(self.time(), in_host(&self.im).to_string());
        }
        self.host.would_take(&self.engine, sym, states, up).map_err(|e| describe(&e))
    }

    /// With an input method's candidates for what is typed on show: whether [c] is one of its code's keys, and whether
    /// what is typed ends with it, the first candidate going in. None with anything else on show.
    pub fn reads_next(&self, c: char) -> Result<Option<(bool, bool)>, String> {
        let c = c.encode_utf16(&mut [0; 2])[0];
        self.host.reads_next(&self.engine, c).map_err(|e| describe(&e))
    }

    /// The folder [Typist::turn_quick_folder] has 快速输入's open list viewed by ("" 未分类); None: all together.
    pub fn quick_list_folder(&self) -> Result<Option<String>, String> {
        self.host.quick_list_folder().map_err(|e| describe(&e))
    }

    /// 快速输入's open list of the next of [Typist::quick_list_folders] alone, or the one before.
    pub fn turn_quick_folder(&mut self, next: bool) -> Result<Reply, String> {
        let turned = self.host.turn_quick_folder(self.time(), next);
        self.did([turned])
    }

    /// Candidates a page at a time while a hardware keyboard types (its window's digits pick from the page), else
    /// the whole list as the bar shows it; the reply shows the list anew.
    pub fn hardware_paging(&mut self, paged: bool) -> Result<Reply, String> {
        self.paging = if paged { PAGED } else { BULK };
        let told = self.host.set_candidate_paging_mode(self.time(), self.paging);
        self.did([told])
    }
}

#[cfg(test)]
mod tests {
    use crate::typist::{Key, Typist};
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use youmo_host::key::{KeyStates, KeySyms};
    use youmo_pack::testing::{scratch, stored_zip};

    fn pack(name: &str) -> PathBuf {
        let p = scratch(name).join("text.youmopack");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        let data = std::fs::read(fixture).unwrap();
        std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
        p
    }

    fn open(pack: &Path) -> Typist {
        let mut t = Typist::open(pack, None, 8 * 3_600_000, Duration::ZERO).unwrap();
        // as the HarmonyOS engine opens
        t.show_whole_list().unwrap();
        t
    }

    fn down(t: &mut Typist, sym: i32, states: i32) -> (crate::typist::Reply, bool) {
        let r = t.hardware_key(sym, states, false, true).unwrap();
        t.hardware_key(sym, states, true, true).unwrap();
        r
    }

    fn typed(t: &mut Typist, keys: &str) -> crate::typist::Reply {
        keys.chars().map(|c| down(t, c as i32, 0).0).last().unwrap()
    }

    #[test]
    fn letters_and_space_type_a_word_and_return_puts_the_letters_in() {
        let mut t = open(&pack("hw-space"));
        t.hardware_paging(true).unwrap();
        let r = typed(&mut t, "ni");
        assert_eq!(r.preedit, "ni");
        let first = r.candidates[0].clone();
        let (r, taken) = down(&mut t, KeySyms::SPACE, 0);
        assert!(taken);
        assert_eq!((r.commit.as_str(), r.preedit.as_str()), (first.as_str(), ""));
        typed(&mut t, "abc");
        let (r, taken) = down(&mut t, KeySyms::RETURN, 0);
        assert!(taken && !r.handed_back);
        assert_eq!(r.commit, "abc");
    }

    #[test]
    fn a_digit_picks_from_the_page_and_minus_equal_turn_it() {
        let mut t = open(&pack("hw-digit"));
        t.hardware_paging(true).unwrap();
        let first = typed(&mut t, "shi");
        assert!(first.has_next_page, "{first:?}");
        let (next, taken) = down(&mut t, KeySyms::EQUAL, 0);
        assert!(taken && next.has_previous_page && next.candidates != first.candidates, "{next:?}");
        let (back, _) = down(&mut t, KeySyms::MINUS, 0);
        assert_eq!(back.candidates, first.candidates);
        let (r, taken) = down(&mut t, '3' as i32, 0);
        assert!(taken);
        assert_eq!(r.commit, first.candidates[2]);
    }

    #[test]
    fn what_the_engine_leaves_goes_to_the_app_and_is_not_typed() {
        let mut t = open(&pack("hw-left"));
        t.hardware_paging(true).unwrap();
        for (sym, states) in [(KeySyms::RETURN, 0), (KeySyms::BACKSPACE, 0), ('c' as i32, KeyStates::CTRL)] {
            let (r, taken) = down(&mut t, sym, states);
            assert!(!taken, "{sym:#x}");
            assert_eq!((r.commit.as_str(), r.handed_back), ("", false), "{sym:#x}");
        }
        // a screen key's Return is still handed back to be done by the keyboard
        assert!(t.key(Key::Enter, true).unwrap().handed_back);
    }

    #[test]
    fn the_bar_gets_the_whole_list_back() {
        let mut t = open(&pack("hw-bulk"));
        t.hardware_paging(true).unwrap();
        let paged = typed(&mut t, "shi").candidates.len();
        let whole = t.hardware_paging(false).unwrap();
        assert!(whole.candidates.len() > paged, "{paged} {}", whole.candidates.len());
    }

    #[test]
    fn a_page_holds_the_candidates_per_page_set() {
        let mut t = open(&pack("hw-page-size"));
        t.hardware_paging(true).unwrap();
        assert_eq!(typed(&mut t, "shi").candidates.len(), 7, "fcitx's default");
        t.reset().unwrap();
        t.set_options("HIGH", &[("PageSize".into(), "4".into())]).unwrap();
        t.hardware_paging(true).unwrap();
        assert_eq!(typed(&mut t, "shi").candidates.len(), 4);
    }
}
