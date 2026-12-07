// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ChineseAddonsTest's cases on the modules: [Host] stands in for the key pipeline in fcitx's order (post hooks
//! fullwidth, punctuation, chttrans; commit filters punctuation, fullwidth, chttrans; the key result after them).

use std::collections::HashMap;
use youmo_engine::text::{Text, u16s};
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};
use youmo_host::chttrans::{Chttrans, Conversion, CurrentIm};
use youmo_host::full_width::{self, FullWidth};
use youmo_host::key::Key;
use youmo_host::punctuation::{Punctuation, PunctuationConfig, PunctuationEntry, PunctuationProfile};
use youmo_host::status_area::{StatusArea, StatusEntry, Tip};
use youmo_host::{FormattedText, ModuleEvent};

// punc.mb.zh_CN, the lines these tests read
const TABLE: &str = ". 。\n, ，\n? ？\n\" “ ”\n' ‘ ’\n[ 【\n[ 「\n[ 『\n[ ［\n";
const CTRL: u32 = 1 << 2;
const SHIFT: u32 = 1;
const CAPS_LOCK: u32 = 1 << 1;
const SPACE: u32 = 0x20;
const RETURN: u32 = 0xFF0D;
const KP_0: u32 = 0xFFB0;
const IC: i32 = 1;

fn s(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

fn pair(p: (Text, Text)) -> (String, String) {
    (s(&p.0), s(&p.1))
}

struct Host {
    area: StatusArea<i32>,
    punctuation: Punctuation<i32>,
    full_width: FullWidth,
    chttrans: Chttrans,
    out: Vec<ModuleEvent<i32>>,
    ims: HashMap<i32, &'static str>,
    data: Option<Vec<u8>>,
    commits: Vec<String>,
}

impl Host {
    fn new() -> Self {
        let mut area = StatusArea::new();
        // androidengine's registration order
        let punctuation = Punctuation::new(PunctuationProfile::parse(TABLE), PunctuationConfig::default(), &mut area);
        let full_width = FullWidth::new(&mut area);
        let chttrans = Chttrans::new(Vec::new(), &mut area);
        let data = super_data();
        let mut h = Self {
            area,
            punctuation,
            full_width,
            chttrans,
            out: Vec::new(),
            ims: HashMap::from([(IC, "pinyin"), (2, "pinyin")]),
            data: Some(data),
            commits: Vec::new(),
        };
        h.chinese_activated(IC);
        h.out.clear();
        h
    }

    /// As AndroidEngine::activate does for a Chinese input method.
    fn chinese_activated(&mut self, ic: i32) {
        self.area.set_input_method_actions(ic, &["chttrans", "punctuation", "fullwidth"], &mut self.out);
    }

    fn im(&self, ic: i32) -> CurrentIm<'static> {
        let name = self.ims.get(&ic).copied();
        CurrentIm { name, language: name.map(|n| if n == "pinyin" { "zh_CN" } else { "en" }) }
    }

    fn converted<T>(&self, f: impl FnOnce(&mut Conversion) -> T) -> T {
        let dicts = self.data.as_deref().map(|d| OpenCcData::read(d).unwrap());
        let converter = dicts.as_deref().map(|d| ChineseConverter::s2tw(d).unwrap());
        f(&mut Conversion { converter: converter.as_ref(), withheld: &mut |_| false })
    }

    fn commit(&mut self, ic: i32, text: &str) {
        let t = u16s(text);
        self.punctuation.commit_filter(ic, &t, &mut self.out);
        let t = self.full_width.commit_filter(&self.area, ic, &t);
        let im = self.im(ic);
        let t = self.converted(|c| self.chttrans.commit_filter(&self.area, ic, im, &t, c));
        self.commits.push(s(&t));
    }

    /// Accepted.
    fn key(&mut self, ic: i32, sym: u32, states: u32, release: bool) -> bool {
        let key = Key::new(sym as i32, states as i32);
        let mut accepted = false;
        if let Some(t) = self.full_width.key_hook(&self.area, ic, key, release) {
            accepted = true;
            self.commit(ic, &s(&t));
        }
        accepted |= self.punctuation.hotkey(&self.area, ic, key, release, &mut self.out);
        let im = self.im(ic);
        accepted |= self.chttrans.hotkey(&self.area, ic, im, key, release, &mut self.out);
        self.punctuation.key_result(ic, key, release, accepted, &mut self.out);
        accepted
    }

    fn press(&mut self, sym: u32, states: u32) -> bool {
        self.key(IC, sym, states, false)
    }

    fn last(&mut self) -> u32 {
        self.punctuation.state(IC).last_is_eng_or_digit
    }

    fn push(&mut self, ic: i32, c: char) -> (String, String) {
        pair(self.punctuation.push_punctuation_v2(ic, c as u32))
    }

    fn as_typed(&self) -> Vec<Vec<String>> {
        self.out
            .iter()
            .filter_map(|e| if let ModuleEvent::AsTyped(_, m) = e { Some(m.clone()) } else { None })
            .collect()
    }

    fn tips(&self) -> Vec<Tip> {
        self.out.iter().filter_map(|e| if let ModuleEvent::Tip(t) = e { Some(*t) } else { None }).collect()
    }

    fn set_config(&mut self, f: impl FnOnce(&mut PunctuationConfig)) {
        let mut c = self.punctuation.config();
        f(&mut c);
        self.punctuation.set_config(c, &mut self.out);
    }

    fn entries(&self, ic: i32) -> Vec<StatusEntry> {
        let im = self.im(ic);
        self.area.entries(ic, |id, _| {
            if id == self.punctuation.action_id() {
                self.punctuation.look()
            } else if id == self.full_width.action_id() {
                self.full_width.look()
            } else {
                self.chttrans.look(im)
            }
        })
    }

    fn activate(&mut self, id: i32) {
        let im = self.im(IC);
        match self.area.activate(id) {
            Some("punctuation") => self.punctuation.activate(IC, &mut self.out),
            Some("fullwidth") => self.full_width.activate(IC, &mut self.out),
            Some("chttrans") => self.chttrans.toggle(&self.area, IC, im, &mut self.out),
            _ => {}
        }
    }
}

fn super_data() -> Vec<u8> {
    let d = |m: &[(&str, &str)]| m.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
    OpenCcData::write(&[
        d(&[("头发", "頭髮")]),
        d(&[("发", "發"), ("头", "頭"), ("后", "後"), ("汉", "漢")]),
        d(&[("裡", "裏")]),
    ])
    .unwrap()
}

fn strs(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn quotes_alternate_per_context_and_reset_starts_again() {
    let mut h = Host::new();
    assert_eq!(("“".into(), "".into()), h.push(IC, '"'));
    assert_eq!(("”".into(), "".into()), h.push(IC, '"'));
    assert_eq!(("“".into(), "".into()), h.push(IC, '"'));
    assert_eq!(("“".into(), "".into()), h.push(2, '"'), "another context has its own state");
    h.punctuation.on_reset(IC, &mut h.out);
    assert_eq!(("“".into(), "".into()), h.push(IC, '"'));
    assert_eq!(("‘".into(), "".into()), h.push(IC, '\''), "each key its own turn");
    assert_eq!(("’".into(), "".into()), h.push(IC, '\''));
}

#[test]
fn paired_together_types_both_halves_and_keeps_no_state() {
    let mut h = Host::new();
    h.set_config(|c| c.type_paired_together = true);
    assert_eq!(("“".into(), "”".into()), h.push(IC, '"'));
    assert_eq!(("“".into(), "”".into()), h.push(IC, '"'));
    assert!(h.punctuation.state(IC).last_punc_stack.is_empty());
}

#[test]
fn reset_clears_every_part_of_the_state() {
    let mut h = Host::new();
    h.push(IC, '"');
    h.punctuation.state(IC).last_is_eng_or_digit = 'a' as u32;
    h.punctuation.on_reset(IC, &mut h.out);
    assert_eq!(0, h.last());
    assert!(h.punctuation.state(IC).last_punc_stack.is_empty());
}

#[test]
fn half_width_after_a_letter_or_digit() {
    let mut h = Host::new();
    h.set_config(|c| c.half_width_after_latin_or_number = true);
    h.commit(IC, "abc");
    assert_eq!('c' as u32, h.last());
    assert_eq!(("".into(), "".into()), h.push(IC, '.'));
    assert_eq!(("".into(), "".into()), h.push(IC, ','));
    assert_eq!(("？".into(), "".into()), h.push(IC, '?'), "only . and , stay");
    h.commit(IC, "中");
    assert_eq!(("。".into(), "".into()), h.push(IC, '.'));
}

#[test]
fn the_keys_typing_themselves_are_told_as_they_change() {
    let mut h = Host::new();
    h.set_config(|c| c.half_width_after_latin_or_number = true);
    h.commit(IC, "a");
    assert_eq!(vec![strs(&[".", ","])], h.as_typed());
    assert!(h.punctuation.types_as_itself(IC, ',' as u32));
    assert!(!h.punctuation.types_as_itself(IC, '?' as u32), "only . and ,");
    h.commit(IC, "b3");
    assert_eq!(1, h.as_typed().len(), "no change, not told again");
    h.commit(IC, "中");
    assert_eq!(Vec::<String>::new(), *h.as_typed().last().unwrap());
    assert!(!h.punctuation.types_as_itself(IC, ',' as u32));
    assert_eq!(("，".into(), "".into()), h.push(IC, ','));
    h.press('7' as u32, 0);
    assert_eq!(strs(&[".", ","]), *h.as_typed().last().unwrap());
    h.punctuation.set_enabled(false, IC, &mut h.out);
    assert_eq!(Vec::<String>::new(), *h.as_typed().last().unwrap(), "off, nothing typed as a mark either");
}

#[test]
fn focused_anew_the_keys_typing_themselves_are_told_whatever_was_told() {
    let mut h = Host::new();
    h.punctuation.on_focus_in(IC, &mut h.out);
    assert_eq!(vec![Vec::<String>::new()], h.as_typed(), "focused: told, though nothing changed");
    h.commit(IC, "a");
    assert_eq!(1, h.as_typed().len(), "the option off: nothing new");
    h.set_config(|c| c.half_width_after_latin_or_number = true);
    assert_eq!(strs(&[".", ","]), *h.as_typed().last().unwrap(), "the option on, after a letter");
    h.punctuation.on_focus_in(IC, &mut h.out);
    assert_eq!(3, h.as_typed().len(), "focused again: told again");
    assert_eq!(strs(&[".", ","]), *h.as_typed().last().unwrap());
}

#[test]
fn the_option_off_tells_nothing_after_a_letter_and_still_converts() {
    let mut h = Host::new();
    h.commit(IC, "a");
    assert!(h.as_typed().is_empty());
    assert!(!h.punctuation.types_as_itself(IC, '.' as u32));
    assert_eq!(("。".into(), "".into()), h.push(IC, '.'));
}

#[test]
fn commit_filter_reads_the_last_character_as_ascii_only() {
    let mut h = Host::new();
    h.commit(IC, "x9");
    assert_eq!('9' as u32, h.last());
    h.commit(IC, "Ａ");
    assert_eq!(0, h.last());
    h.commit(IC, "Z");
    h.commit(IC, "");
    assert_eq!(0, h.last());
}

#[test]
fn an_unaccepted_letter_digit_or_keypad_digit_press_is_the_last_character() {
    let mut h = Host::new();
    h.press('q' as u32, 0);
    assert_eq!('q' as u32, h.last());
    h.press(KP_0 + 7, 0);
    assert_eq!('7' as u32, h.last());
    h.key(IC, SPACE, 0, true);
    assert_eq!('7' as u32, h.last(), "a release changes nothing");
    h.press(SPACE, 0);
    assert_eq!(0, h.last());
    h.press('Q' as u32, 0);
    h.punctuation.key_result(IC, Key::of('w' as i32), false, true, &mut h.out);
    assert_eq!('Q' as u32, h.last(), "an accepted key never reaches the result");
    h.press('q' as u32, CTRL);
    assert_eq!(0, h.last(), "a modifier: not a letter");
}

#[test]
fn a_forwarded_key_updates_it_too() {
    let mut h = Host::new();
    h.commit(IC, "a");
    h.punctuation.forward_key(IC, Key::of(0xFF51), false, &mut h.out);
    assert_eq!(0, h.last());
    h.punctuation.forward_key(IC, Key::of('5' as i32), false, &mut h.out);
    assert_eq!('5' as u32, h.last());
    h.punctuation.forward_key(IC, Key::of(0xFF51), true, &mut h.out);
    assert_eq!('5' as u32, h.last());
}

#[test]
fn off_gives_nothing() {
    let mut h = Host::new();
    h.punctuation.set_enabled(false, IC, &mut h.out);
    assert_eq!(("".into(), "".into()), h.push(IC, '.'));
    assert_eq!(("".into(), "".into()), pair(h.punctuation.get_punctuation('.' as u32)));
    assert!(h.punctuation.get_punctuation_candidates('[' as u32).is_empty());
    let off = PunctuationConfig { enabled: false, ..PunctuationConfig::default() };
    assert_eq!(
        vec![ModuleEvent::SavePunctuation(off), ModuleEvent::StatusChanged(IC)],
        h.out,
        "nothing typed as itself before either: nothing told"
    );
}

#[test]
fn ctrl_period_toggles_on_a_chinese_input_method_only_with_a_tip() {
    let mut h = Host::new();
    assert!(h.press('.' as u32, CTRL));
    assert!(!h.punctuation.enabled());
    assert_eq!(vec![Tip::PunctuationDisabled], h.tips());
    assert!(h.out.contains(&ModuleEvent::StatusChanged(IC)), "the status area shown anew");
    h.press('.' as u32, CTRL);
    assert_eq!(vec![Tip::PunctuationDisabled, Tip::PunctuationEnabled], h.tips());
    // English: its status area is empty, the key goes back
    h.area.set_input_method_actions(IC, &[], &mut h.out);
    assert!(!h.press('.' as u32, CTRL));
    assert!(h.punctuation.enabled());
    h.chinese_activated(IC);
    assert!(!h.key(IC, '.' as u32, CTRL, true), "a release never toggles");
}

#[test]
fn a_user_table_replaces_the_built_in_one_wholesale() {
    let mut h = Host::new();
    h.punctuation.set_profile(PunctuationProfile::load(TABLE, Some(", ，\n")), &mut h.out);
    assert_eq!(("".into(), "".into()), h.push(IC, '.'));
    assert_eq!(("，".into(), "".into()), h.push(IC, ','));
    assert_eq!(0, PunctuationProfile::load(TABLE, Some("")).entries.len(), "an empty user file is an empty table");
    assert_eq!(PunctuationProfile::parse(TABLE).entries, PunctuationProfile::load(TABLE, None).entries);
}

#[test]
fn table_lines_are_2_or_3_words_a_key_one_character_hash_a_key() {
    let p = PunctuationProfile::parse(" # ＃ \n. 。 。 。\nab x\n\n\t[ 【\t\n' ‘ ’\r\nonly\n😀 笑\n");
    assert_eq!(
        vec![
            PunctuationEntry::new("#", "＃", ""),
            PunctuationEntry::new("[", "【", ""),
            PunctuationEntry::new("'", "‘", "’"),
            PunctuationEntry::new("😀", "笑", ""),
        ],
        p.entries
    );
    assert_eq!(("笑".into(), "".into()), pair(p.punctuation('😀' as u32)));
}

#[test]
fn a_piece_that_is_not_utf8_beside_one_that_is_reads_replaced_a_line_of_none_is_left_out() {
    let entries = youmo_host::punctuation::table::parse(b"a \xff\nb \xfe \xff\n\xff \xfe\n");
    assert_eq!(
        vec![PunctuationEntry::new("a", "\u{FFFD}", ""), PunctuationEntry::new("b", "\u{FFFD}", "\u{FFFD}")],
        entries
    );
    let written = youmo_host::punctuation::table::write(&entries);
    assert_eq!("a \u{FFFD}\nb \u{FFFD} \u{FFFD}\n".as_bytes(), written);
}

#[test]
fn a_key_of_one_entry_offers_its_first_mark_of_several_each_pair_apart() {
    let p = PunctuationProfile::parse(TABLE);
    let list = |p: &PunctuationProfile, c: char| p.punctuations(c as u32).iter().map(|t| s(t)).collect::<Vec<_>>();
    assert_eq!(strs(&["“"]), list(&p, '"'));
    assert_eq!(strs(&["【", "「", "『", "［"]), list(&p, '['));
    assert_eq!(strs(&["“", "”", "＂"]), list(&PunctuationProfile::parse("\" “ ”\n\" ＂\n"), '"'));
    assert!(list(&p, 'z').is_empty());
}

#[test]
fn the_edit_pages_table_drops_empty_and_long_keys() {
    let p = PunctuationProfile::from_entries(vec![
        PunctuationEntry::new("", "x", ""),
        PunctuationEntry::new("a", "", ""),
        PunctuationEntry::new("ab", "x", ""),
        PunctuationEntry::new("/", "、", ""),
    ]);
    assert_eq!(vec![PunctuationEntry::new("/", "、", "")], p.entries);
}

#[test]
fn an_untaken_space_commits_u3000() {
    let mut h = Host::new();
    h.full_width.set_enabled(true, IC, &mut h.out);
    assert!(h.press(SPACE, 0));
    assert_eq!(strs(&["　"]), h.commits);
    assert_eq!(0, h.last(), "the space is not a letter: the last character is cleared");
}

#[test]
fn a_letters_full_width_goes_through_the_commit_filters_a_modifier_or_release_is_left_alone() {
    let mut h = Host::new();
    h.full_width.set_enabled(true, IC, &mut h.out);
    h.press('a' as u32, 0);
    assert_eq!(strs(&["ａ"]), h.commits);
    assert_eq!(0, h.last(), "the commit was already full width: no ASCII letter last");
    h.commits.clear();
    assert!(!h.press('a' as u32, CTRL));
    assert!(!h.key(IC, 'a' as u32, 0, true));
    assert!(!h.press(RETURN, 0));
    assert!(h.commits.is_empty());
}

#[test]
fn the_commit_filter_converts_above_space_only_while_on_and_in_the_white_list() {
    let mut h = Host::new();
    h.commit(IC, "a 1");
    h.full_width.set_enabled(true, IC, &mut h.out);
    h.commit(IC, "a 1!~中😀");
    h.area.set_input_method_actions(IC, &[], &mut h.out);
    h.commit(IC, "a 1");
    assert_eq!(strs(&["a 1", "ａ １！～中😀", "a 1"]), h.commits);
    assert_eq!(95, full_width::TABLE.chars().count());
    assert_eq!([0xD800, 0xFF41], full_width::convert(&[0xD800, 'a' as u16])[..], "a lone surrogate passes");
}

#[test]
fn commit_order_is_punctuation_then_fullwidth_then_chttrans() {
    let mut h = Host::new();
    h.full_width.set_enabled(true, IC, &mut h.out);
    h.press('F' as u32, CTRL | SHIFT);
    h.commits.clear();
    h.commit(IC, "头发z");
    assert_eq!(strs(&["頭髮ｚ"]), h.commits);
    assert_eq!('z' as u32, h.last(), "punctuation saw the ASCII z");
}

#[test]
fn ctrl_shift_f_toggles_the_current_input_method_saved_with_a_tip_the_panel_sent() {
    let mut h = Host::new();
    assert!(h.press('F' as u32, CTRL | SHIFT));
    assert_eq!(strs(&["pinyin"]), h.chttrans.enabled_im());
    assert_eq!(
        vec![
            ModuleEvent::SaveChttrans(strs(&["pinyin"])),
            ModuleEvent::StatusChanged(IC),
            ModuleEvent::PanelChanged(IC),
            ModuleEvent::Tip(Tip::TraditionalEnabled),
        ],
        h.out
    );
    assert!(h.chttrans.is_traditional(h.im(IC)));
    let first = h.entries(IC)[0].clone();
    assert_eq!(
        StatusEntry {
            id: h.chttrans.action_id(),
            name: "chttrans".into(),
            icon: "fcitx-chttrans-active".into(),
            short_text: "Traditional Chinese".into(),
            active: true
        },
        first
    );
    // Caps Lock is not a state the hotkey sees once normalized: not taken
    assert!(!h.press('F' as u32, CTRL | SHIFT | CAPS_LOCK));
    h.press('F' as u32, CTRL | SHIFT);
    assert!(h.chttrans.enabled_im().is_empty());
    assert_eq!(vec![Tip::TraditionalEnabled, Tip::SimplifiedEnabled], h.tips());
}

#[test]
fn not_on_an_input_method_that_is_not_zh_cn() {
    let mut h = Host::new();
    h.ims.insert(IC, "keyboard-us");
    assert!(!h.press('F' as u32, CTRL | SHIFT));
    let im = h.im(IC);
    h.chttrans.toggle(&h.area, IC, im, &mut h.out);
    assert!(h.chttrans.enabled_im().is_empty());
    assert!(h.tips().is_empty());
}

#[test]
fn enabled_per_input_method_commit_and_output_converted_others_left() {
    let mut h = Host::new();
    let mut other_area = StatusArea::<i32>::new();
    let other = Chttrans::new(strs(&["pinyin"]), &mut other_area);
    let im = h.im(IC);
    let left = h.converted(|c| other.commit_filter(&other_area, IC, im, &u16s("头发"), c));
    assert_eq!("头发", s(&left), "listed, but its toggle is not in that status area");
    h.chttrans.toggle(&h.area, IC, im, &mut h.out);
    h.commit(IC, "头发");
    assert_eq!("頭髮", h.commits.last().unwrap());
    let text = FormattedText { strings: vec![u16s("头"), u16s("发后")], flags: vec![1, 2], cursor: 3 };
    let shown = h.converted(|c| h.chttrans.output_filter(&h.area, IC, im, &text, c));
    assert_eq!(vec![u16s("頭"), u16s("髮後")], shown.strings);
    assert_eq!(vec![1, 2], shown.flags);
    assert_eq!(3, shown.cursor);
    let one = FormattedText { strings: vec![u16s("汉")], flags: vec![0], cursor: -1 };
    assert_eq!("漢", s(&h.converted(|c| h.chttrans.output_filter(&h.area, IC, im, &one, c)).text()));
}

#[test]
fn a_page_ahead_answers_its_forms_at_once_and_converts_each_text_once() {
    let mut h = Host::new();
    let im = h.im(IC);
    h.chttrans.toggle(&h.area, IC, im, &mut h.out);
    let data = h.data.clone().unwrap();
    let dicts = OpenCcData::read(data.as_slice()).unwrap();
    let converter = ChineseConverter::s2tw(&dicts).unwrap();
    let texts = vec![u16s("头发"), u16s("后")];
    let mut asked = Vec::new();
    let opened = h.chttrans.ahead_begin(&h.area, IC, im, Some(&converter), &texts, &mut |forms| {
        asked.push(forms.to_vec());
        forms.iter().map(|f| *f == u16s("後")).collect()
    });
    assert!(opened);
    assert_eq!(vec![vec![u16s("頭"), u16s("髮"), u16s("後")]], asked);
    assert!(
        !h.chttrans.ahead_begin(&h.area, IC, im, Some(&converter), &texts, &mut |_| unreachable!()),
        "not within another"
    );
    let mut alone = 0;
    let mut c = Conversion {
        converter: Some(&converter),
        withheld: &mut |_| {
            alone += 1;
            false
        },
    };
    assert_eq!("頭髮", s(&h.chttrans.convert(&u16s("头发"), &mut c)));
    assert_eq!("后", s(&h.chttrans.convert(&u16s("后"), &mut c)), "held, as the page's answer says");
    assert_eq!("漢", s(&h.chttrans.convert(&u16s("汉"), &mut c)), "past the page: asked alone");
    h.chttrans.ahead_end();
    assert_eq!(1, alone);
}

#[test]
fn a_page_made_in_the_block_form_leaves_no_answers_behind() {
    let mut h = Host::new();
    let im = h.im(IC);
    h.chttrans.toggle(&h.area, IC, im, &mut h.out);
    let dicts = OpenCcData::read(h.data.clone().unwrap().as_slice()).unwrap();
    let converter = ChineseConverter::s2tw(&dicts).unwrap();
    let texts = vec![u16s("后")];
    let mut held = |forms: &[Text]| vec![true; forms.len()];
    let mut nested = None;
    let made = h.chttrans.ahead(&h.area, IC, im, Some(&converter), &texts, &mut held, |c| {
        nested = Some(c.ahead(&h.area, IC, im, Some(&converter), &texts, &mut |_| unreachable!(), |_| "inner"));
        let mut c2 = Conversion { converter: Some(&converter), withheld: &mut |_| false };
        s(&c.convert(&u16s("后"), &mut c2))
    });
    assert_eq!(("后".to_string(), Some("inner")), (made, nested));
    // closed: the next page asks anew
    assert!(h.chttrans.ahead_begin(&h.area, IC, im, Some(&converter), &texts, &mut |f| vec![false; f.len()]));
    h.chttrans.ahead_end();
}

#[test]
fn data_that_does_not_load_leaves_text_as_it_is() {
    let mut h = Host::new();
    h.data = None;
    let im = h.im(IC);
    h.chttrans.toggle(&h.area, IC, im, &mut h.out);
    h.commit(IC, "头发");
    assert_eq!("头发", h.commits.last().unwrap());
}

#[test]
fn status_area_lists_the_three_in_androidengines_order_and_a_tap_toggles() {
    let mut h = Host::new();
    let names = |h: &Host| h.entries(IC).iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(strs(&["chttrans", "punctuation", "fullwidth"]), names(&h));
    let icons = h.entries(IC).iter().map(|e| e.icon.clone()).collect::<Vec<_>>();
    assert_eq!(strs(&["fcitx-chttrans-inactive", "fcitx-punc-active", "fcitx-fullwidth-inactive"]), icons);
    assert_eq!(vec![false, true, false], h.entries(IC).iter().map(|e| e.active).collect::<Vec<_>>());
    let mut ids = vec![h.chttrans.action_id(), h.punctuation.action_id(), h.full_width.action_id()];
    ids.sort();
    assert_eq!(vec![1, 2, 3], ids);
    h.activate(h.full_width.action_id());
    h.activate(h.punctuation.action_id());
    h.activate(h.chttrans.action_id());
    assert!(h.full_width.enabled());
    assert!(!h.punctuation.enabled());
    assert!(h.chttrans.is_traditional(h.im(IC)));
    let texts = h.entries(IC).iter().map(|e| e.short_text.clone()).collect::<Vec<_>>();
    assert_eq!(strs(&["Traditional Chinese", "Half width punctuation", "Full width Character"]), texts);
    assert_eq!(vec![true, false, true], h.entries(IC).iter().map(|e| e.active).collect::<Vec<_>>());
    assert!(h.tips().is_empty(), "a tap never tips");
    h.activate(99);
    // a switch clears the list: the modules leave that context alone
    h.area.set_input_method_actions(IC, &[], &mut h.out);
    assert!(!h.full_width.in_white_list(&h.area, IC) && !h.punctuation.in_white_list(&h.area, IC));
    assert!(h.entries(IC).is_empty());
}

// told per context: another in the same state too; one not focused told when turned off
#[test]
fn another_context_in_the_same_state_is_told_its_keys() {
    let mut h = Host::new();
    h.punctuation.on_focus_in(IC, &mut h.out);
    h.set_config(|c| c.half_width_after_latin_or_number = true);
    h.commit(IC, "a");
    assert_eq!(strs(&[".", ","]), *h.as_typed().last().unwrap());
    let told = h.as_typed().len();
    h.commit(2, "b");
    assert_eq!(told + 1, h.as_typed().len(), "the other context told, though the marks are the same");
    h.punctuation.set_enabled(false, 2, &mut h.out);
    // the focused context (by setConfig), then the other one
    assert_eq!(told + 3, h.as_typed().len());
    assert_eq!(Vec::<String>::new(), *h.as_typed().last().unwrap());
}

#[test]
fn a_context_gone_is_never_the_one_last_told() {
    let mut h = Host::new();
    h.set_config(|c| c.half_width_after_latin_or_number = true);
    h.commit(3, "a");
    assert_eq!(1, h.as_typed().len());
    h.punctuation.forget(3);
    h.area.forget(3);
    // a new context under the same key, in the same state: told, as Kotlin's new InputContext is
    h.commit(3, "a");
    assert_eq!(2, h.as_typed().len());
}

#[test]
fn the_keys_drawn_are_each_keys_first_mark_none_when_off_or_without_the_toggle() {
    let mut h = Host::new();
    let keys = h.punctuation.keys(&h.area, IC).into_iter().map(|(k, v)| (s(&k), s(&v))).collect::<Vec<_>>();
    let want = [(".", "。"), (",", "，"), ("?", "？"), ("\"", "“"), ("'", "‘"), ("[", "【")];
    assert_eq!(want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>(), keys);
    assert!(h.punctuation.keys(&h.area, 2).is_empty(), "no toggle in that context");
    h.punctuation.set_enabled(false, IC, &mut h.out);
    assert!(h.punctuation.keys_with(true).is_empty());
}
