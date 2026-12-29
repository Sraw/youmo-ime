// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The doors that ask the tables outside their sessions (`Engines.tableKeys`, `tableKeyboard`,
//! `LexiconFacade.sameCodes`).

use super::engines::Engines;
use super::factory::{board_letters, on_keys, table_options};
use super::im;
use super::load_error::LoadError;
use super::tables::{Shared, same_code};
use crate::learn::Habits;
use crate::learn::record::{Code, kinds};
use crate::table::{KeyLabels, TableRoots};
use crate::text::{Text, u16s};
use std::collections::BTreeSet;

/// A text and the (im, table word) each table types for it.
pub type SameCodes = (Text, Vec<(String, Text)>);

/// `TableKeyboard`: what a table's keyboard shows.
#[derive(Clone, Debug, PartialEq)]
pub struct TableKeyboard {
    pub im: String,
    /// The non-letter keys it reads: 分词 too where whole sentences are typed.
    pub keys: BTreeSet<u16>,
    pub looking_up: bool,
    pub labels: KeyLabels,
    pub roots: Option<&'static TableRoots>,
    /// Whether it has a 拼 key; 五笔 and 五笔拼音 have ⇧ there.
    pub look_up_key: bool,
}

/// What a [TableKeyboard] was made for: Kotlin's `LastTableKeyboard`, the session by its address and the settings by
/// [Engines::set_settings]' count.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LastTableKeyboard {
    im: String,
    session: Option<usize>,
    settings: u64,
}

// Java's Character.isLetter for the keys a table names, all in the BMP
fn is_letter(c: u16) -> bool {
    char::from_u32(u32::from(c)).is_some_and(char::is_alphabetic)
}

impl<'d> Engines<'d> {
    /// `tableKeys`: non-letter keys table [im] reads now; none for other input methods or a table with no session
    /// yet, whose table is not read here.
    pub fn table_keys(&mut self, im: &str) -> BTreeSet<u16> {
        let Some((table, method)) = self.settings().table_method_of(im) else { return BTreeSet::new() };
        let options = (method.options)();
        let shown = self.shown_session(im);
        if !self.desk.sessions.contains_key(&shown) {
            return BTreeSet::new();
        }
        let Some(mut keys) = self.with_table(table, |t| t.keys.chars().collect::<Vec<u16>>()) else {
            return BTreeSet::new();
        };
        keys.extend(options.matching_key);
        keys.extend(options.pinyin_key);
        keys.push(crate::pinyin::SEPARATOR);
        keys.extend(options.selection_keys.iter().copied());
        let Some(session) = self.desk.sessions.get(&shown) else { return BTreeSet::new() };
        keys.into_iter().filter(|&c| !is_letter(c) && session.reads(c)).collect()
    }

    /// `tableKeyboard`: what table [im]'s keyboard shows, [im] naming its session on keys of several letters for one of
    /// those; None for other input methods. Code keys only once a session of the table is made. Cached while nothing changes: asked
    /// on every key.
    pub fn table_keyboard(&mut self, im: &str) -> Option<TableKeyboard> {
        let (table, method) = self.settings().table_method_of(im)?;
        let on = self.parts.tables.look_up_mode(table).get();
        // before a first key on these its own is not made: the marks are the table's, on whatever keyboard
        let made = im::table_board(im).map_or(im, |(listed, _)| listed);
        let session = self
            .desk
            .sessions
            .get(im)
            .or_else(|| self.desk.sessions.get(made))
            .map(|s| std::ptr::from_ref(&**s).cast::<()>() as usize);
        let key = LastTableKeyboard { im: im.to_string(), session, settings: self.settings_made };
        if let Some((last, k)) = &self.last_table_keyboard
            && *last == key
            && k.looking_up == (on && k.look_up_key)
        {
            return Some(k.clone());
        }
        let mut options = table_options(method, self.settings());
        if let Some((_, board)) = im::table_board(im) {
            options = on_keys(options, &board_letters(board, self.settings()));
        }
        let mut keys = BTreeSet::new();
        if session.is_some() {
            let read = self.with_table(table, |t| t.keys.chars().collect::<Vec<u16>>()).unwrap_or_default();
            let parted = options.sentence.then_some(crate::pinyin::SEPARATOR);
            keys.extend(read.into_iter().chain(options.matching_key).chain(parted).filter(|&c| !is_letter(c)));
        }
        let k = TableKeyboard {
            im: im.to_string(),
            keys,
            looking_up: on && options.look_up_key,
            labels: options.key_labels,
            roots: options.roots,
            look_up_key: options.look_up_key,
        };
        self.last_table_keyboard = Some((key, k.clone()));
        Some(k)
    }

    // [table]'s dictionary as its session reads it, kept by the registry; read anew only where the registry has none,
    // so asking does not keep a table no session holds
    fn with_table<R>(&self, table: &str, f: impl FnOnce(&crate::table::TableDictionary<'_>) -> R) -> Option<R> {
        if let Some(t) = self.parts.tables.loaded(table) {
            return Some(f(&t.dictionary));
        }
        self.parts.assets.shelf().and_then(|s| s.table(table).ok().flatten()).map(|t| f(&t))
    }

    /// `sameCodes`: words of [texts] that tables among [ims] cannot type, with the table words committed first; in
    /// [texts]' order as first found, each with (im, word) in [ims]' order; a table named by its session on keys of
    /// several letters types them all, as no code commits itself there. A table that auto-selects and does not read
    /// fails it all, as Kotlin's throws.
    pub fn same_codes(&mut self, texts: &[Text], ims: &[&str]) -> Result<Vec<SameCodes>, LoadError> {
        let mut out: Vec<SameCodes> = Vec::new();
        let Some(shelf) = self.parts.assets.shelf() else { return Ok(out) };
        let blocks = self.parts.learner.borrow_mut().habits();
        let gate = self.parts.lexicon.borrow_mut().gate();
        // the version typed now: the other's codes are not what the user types
        for &listed in ims {
            if im::table_board(listed).is_some() {
                continue;
            }
            let Some((im, method)) = self.settings().table_method_of(listed) else { continue };
            let options = table_options(method, self.settings());
            let kind = kinds::table(&u16s(im));
            // Kotlin reads the table only past this
            if !options.auto_select || options.auto_select_length == 0 {
                continue;
            }
            let assets = &self.parts.assets;
            let reading_of = |t: &[u16]| super::factory::pinyin_of(assets, t);
            let Some(t) = self.parts.tables.table(im, shelf, &mut self.parts.learner.borrow_mut(), &reading_of)? else {
                continue;
            };
            let shared = Shared::new(t.clone(), self.parts.clone(), false);
            let hidden = |code: &[u16], text: &[u16]| {
                gate.holds(text) || blocks.blocked_under(&Code::new(kind.clone(), code.to_vec())).contains(text)
            };
            for (text, word) in same_code(&t, &shared, &options, texts, &hidden) {
                match out.iter_mut().find(|(t, _)| *t == text) {
                    Some((_, l)) => l.push((listed.to_string(), word)),
                    None => out.push((text, vec![(listed.to_string(), word)])),
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::assets::{Blobs, Bytes};
    use super::super::dump::{DumpBlobs, with_engines};
    use super::super::im;
    use super::super::keyboard::{event, table_tap};
    use super::super::shelf::table_method;
    use super::*;
    use crate::data::PinyinData;
    use crate::table::SharedWords;
    use std::cell::Cell;
    use std::path::PathBuf;

    // the fixture's files, each table read counted; tables from YOUMO_BENCH_TABLES where set (the text pack's own)
    struct Counted(DumpBlobs, Cell<usize>, Option<PathBuf>);

    impl Blobs for Counted {
        fn load(&self, name: &str) -> std::io::Result<Bytes> {
            if let Some(file) = name.strip_prefix("engine/table/") {
                self.1.set(self.1.get() + 1);
                if let Some(dir) = &self.2 {
                    return std::fs::read(dir.join(file)).map(Into::into);
                }
            }
            self.0.load(name)
        }
    }

    fn with_tables<R>(f: impl FnOnce(&mut Engines<'_>, &Counted) -> R) -> R {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
        let buf = std::fs::read(dir.join("fixture.data")).expect("fixture.data");
        let data = PinyinData::open(&buf, true).expect("the fixture opens");
        let tables = std::env::var_os("YOUMO_BENCH_TABLES").filter(|d| !d.is_empty()).map(PathBuf::from);
        let blobs = Counted(DumpBlobs(Some(dir.join("engine/files"))), Cell::new(0), tables);
        with_engines(&data, &blobs, |e| f(e, &blobs))
    }

    // a host short of memory leaves an input method: what it alone holds goes, and it types again as before
    #[test]
    fn an_input_method_left_lets_go_of_its_session_and_data() {
        with_tables(|e, _| {
            for (im, keys) in
                [(im::WUBI, "a"), (im::CANGJIE, "c"), (im::STROKE, "h"), (im::ENGLISH, "th"), (im::SHUANGPIN, "ni")]
            {
                let typed = |e: &mut Engines<'_>| {
                    e.make(im).expect("its session");
                    let s = keys.chars().map(|c| e.on_event(im, event::CHAR, c as i32, true, None)).last();
                    s.map(|s| (s.preedit, s.candidates)).expect("typed")
                };
                let before = typed(e);
                assert!(!before.0.is_empty(), "{im}");
                e.on_event(im, event::RESET, event::RESET_LEAVE, true, None);
                assert!(!e.desk.sessions.contains_key(im) && !e.desk.keyboards.contains_key(im), "{im}");
                assert!(e.parts.tables.loaded(im).is_none(), "{im}");
                assert!(!e.parts.assets.shelf().is_some_and(|s| s.strokes_held()), "{im}");
                assert_eq!(typed(e), before, "{im}");
                e.on_event(im, event::RESET, event::RESET_LEAVE, true, None);
            }
            e.make(im::PINYIN).expect("its session");
            e.on_event(im::PINYIN, event::RESET, event::RESET_LEAVE, true, None);
            assert!(e.desk.sessions.contains_key(im::PINYIN), "the others read its data");
        });
    }

    // 笔画's ranks and word buckets are megabytes
    #[test]
    fn strokes_are_made_ahead_only_in_their_own_field_and_let_go_in_another_input_methods() {
        with_tables(|e, _| {
            let field = |e: &mut Engines<'_>, im: &str| {
                e.context(im, &crate::session::Context::of(Vec::new()), true);
                while e.warm_up() {}
                let words = e.parts.assets.shelf().filter(|s| s.strokes_held()).and_then(|s| s.stroke_words());
                (e.desk.sessions.contains_key(im::STROKE), words.is_some_and(|w| w.is_built()))
            };
            assert_eq!(field(e, im::PINYIN), (false, false));
            assert_eq!(field(e, im::STROKE), (false, true), "before its first key");
            e.on_event(im::STROKE, event::CHAR, 'h' as i32, true, None);
            assert_eq!(field(e, im::PINYIN), (false, false));
            assert_eq!(field(e, im::STROKE), (false, true), "made again on the way back");
        });
    }

    // what a key of several letters asks at once is what each of its codes is asked alone
    #[test]
    fn the_users_words_under_many_codes_are_those_under_each() {
        with_tables(|e, _| {
            // any characters of the table's: a word's code is made of theirs, whatever it reads as
            let chars: Vec<String> = e
                .with_table(im::WUBI, |t| {
                    let one = |i: usize| Some(t.text(i)).filter(|w| w.len() == 1 && t.encode(&[w[0], w[0]]).is_some());
                    (0..t.size()).filter_map(one).map(|w| crate::text::lossy(&w)).collect()
                })
                .expect("its table");
            let added: Vec<String> = chars.windows(3).step_by(3).take(8).map(|w| w[..2].concat()).collect();
            for text in &added {
                assert!(e.add_word(text, "ni'hao"), "{text}");
            }
            e.make(im::WUBI).expect("its session");
            let t = e.parts.tables.loaded(im::WUBI).expect("its table");
            let shared = Shared::new(t.clone(), e.parts.clone(), false);
            let codes: Vec<Text> = added.iter().filter_map(|w| t.dictionary.encode(&u16s(w))).collect();
            assert!(!codes.is_empty());
            let mut starts: Vec<Text> =
                codes.iter().flat_map(|c| (1..=c.len()).map(|n| c[..n].to_vec())).chain([u16s("zz")]).collect();
            starts.sort();
            starts.dedup();
            let leads: Vec<bool> = starts.iter().map(|p| shared.leads_anywhere(p)).collect();
            assert_eq!(shared.each_leads(&starts), leads);
            assert!(leads.contains(&true) && leads.contains(&false));
            let exact = |p: &Text| shared.words(p).into_iter().filter(|w| w.0 == *p).collect::<Vec<_>>();
            let under: Vec<_> = starts.iter().flat_map(exact).collect();
            assert!(!under.is_empty());
            assert_eq!(shared.under(&starts), under);
            let mine: Vec<_> = starts.iter().flat_map(|p| shared.mine(p)).collect();
            assert_eq!(shared.mine_under(&starts), mine);
            let sorted = |mut l: Vec<crate::table::Coded>| {
                l.sort();
                l
            };
            let longer = |p: &Text| shared.words(p).into_iter().filter(|w| w.0.len() > p.len()).collect::<Vec<_>>();
            assert_eq!(
                sorted(shared.going_on(&starts).into_iter().flatten().collect()),
                sorted(starts.iter().flat_map(longer).collect())
            );
        });
    }

    // its keys of several letters alone typed on, a table holds no 26-key session, and none of any once left
    #[test]
    fn a_tables_grouped_keys_make_no_other_session_and_go_with_it() {
        with_tables(|e, _| {
            let nine = im::table_on(im::WUBI, im::TableBoard::Nine).expect("its nine keys");
            let held = |e: &Engines<'_>| [im::WUBI, nine].map(|s| e.desk.sessions.contains_key(s));
            let tap = table_tap(im::TableBoard::Nine, u16::from(b'2'), 0.5, 0.5);
            assert!(!e.on_event(im::WUBI, event::CHAR, tap, true, None).preedit.is_empty());
            assert_eq!(held(e), [false, true]);
            e.on_event(im::WUBI, event::RESET, 0, true, None);
            assert_eq!(held(e), [false, true], "reset");
            assert!(!e.on_event(im::WUBI, event::ESCAPE, 0, true, None).handled);
            assert_eq!(held(e), [false, true], "Escape with nothing shown");
            for (event, mark) in
                [event::CHAR, event::HARD_CHAR].into_iter().flat_map(|e| [(e, ','), (e, '.'), (e, '*')])
            {
                assert!(!e.on_event(im::WUBI, event, mark as i32, true, None).handled, "{mark} is the app's");
                assert_eq!((held(e), e.shown_session(im::WUBI).as_str()), ([false, true], nine), "{mark}");
            }
            e.on_event(im::WUBI, event::CHAR, tap, true, None);
            e.on_event(im::WUBI, event::RESET, event::RESET_LEAVE, true, None);
            assert_eq!(held(e), [false, false], "left");
            assert!(e.parts.tables.loaded(im::WUBI).is_none());
        });
    }

    // 拼 is every keyboard's of a table, 五笔's 26 keys having none
    #[test]
    fn a_keyboard_with_no_look_up_key_is_kept_while_the_mode_is_on() {
        with_tables(|e, _| {
            e.make(im::WUBI).expect("its session");
            e.parts.tables.look_up_mode(im::WUBI).set(true);
            assert!(!e.table_keyboard(im::WUBI).expect("a table").looking_up);
            e.last_table_keyboard.as_mut().expect("kept").1.im = "kept".into();
            assert_eq!(e.table_keyboard(im::WUBI).expect("a table").im, "kept");
        });
    }

    // the cached answer is the one made anew at each step that changes it, and asking reads no table
    #[test]
    fn table_keyboard_cached_as_made() {
        fn fresh(e: &mut Engines<'_>, im: &str) -> Option<TableKeyboard> {
            e.last_table_keyboard = None;
            e.table_keyboard(im)
        }
        fn same(e: &mut Engines<'_>, im: &str) -> TableKeyboard {
            let cached = e.table_keyboard(im);
            assert_eq!(cached, fresh(e, im), "{im}");
            let again = e.table_keyboard(im);
            assert_eq!(cached, again, "{im}");
            again.expect("a table")
        }
        with_tables(|e, blobs| {
            assert_eq!(e.table_keyboard(im::PINYIN), None);
            for (im, table) in [(im::CANGJIE, im::CANGJIE), (im::WUBI, im::WUBI)] {
                assert!(same(e, im).keys.is_empty(), "no session, no keys");
                e.make(im).expect("its session");
                let made = same(e, im);
                let read = blobs.1.get();
                for _ in 0..5 {
                    e.table_keyboard(im);
                    e.table_keys(im);
                }
                assert_eq!(blobs.1.get(), read, "{im}: asked without reading its table");
                let mode = e.parts.tables.look_up_mode(table);
                mode.set(!mode.get());
                let flipped = same(e, im);
                assert_eq!(flipped.looking_up, made.look_up_key && mode.get(), "{im}");
                mode.set(false);
                same(e, im);
                let mut s = e.settings().clone();
                let group = table_method(table).expect("a table").group;
                s.tables.entry(group.to_string()).or_default().key_labels = Some("Names".into());
                e.set_settings(s);
                same(e, im);
                e.make(im).expect("its session");
                same(e, im);
                e.drop_sessions();
                assert!(same(e, im).keys.is_empty(), "{im}: dropped with its session");
            }
            assert_eq!(same(e, im::CANGJIE).im, im::CANGJIE, "the other input method's");
            e.make(im::CANGJIE).expect("its session");
            assert!(same(e, im::CANGJIE).keys.contains(&u16::from(b'*')), "仓颉's matching key");
        });
    }

    // per-key cost of the door the bridge follows on every key (Kotlin's is cached); `YOUMO_BENCH_TABLES=<dir of
    // wbx.data> cargo test --release -p youmo-engine --lib table_keyboard_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn table_keyboard_cost() {
        with_tables(|e, _| {
            e.make(im::WUBI).expect("wubi's session");
            let n = 2000;
            let at = std::time::Instant::now();
            for _ in 0..n {
                std::hint::black_box(e.table_keyboard(im::WUBI));
            }
            println!("table_keyboard: {} ns/call", at.elapsed().as_nanos() / n);
            let at = std::time::Instant::now();
            for _ in 0..n {
                std::hint::black_box(e.table_keys(im::WUBI));
            }
            println!("table_keys: {} ns/call", at.elapsed().as_nanos() / n);
        });
    }
}
