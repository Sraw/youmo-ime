// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;
use std::collections::HashMap;

// orders by stroke letters
struct Orders(HashMap<char, &'static str>);

impl StrokeStarts for Orders {
    fn starts_with(&self, code_point: i32, keys: &[u16]) -> bool {
        let Some(order) = char::from_u32(code_point as u32).and_then(|c| self.0.get(&c)) else { return false };
        let keys: String = keys.iter().map(|&k| k as u8 as char).collect();
        !keys.is_empty() && order.starts_with(&keys)
    }
}

// tones by (character, syllable): its usual one and all it has; words' own by id
#[derive(Default)]
struct Tones {
    chars: HashMap<(char, i32), (i32, Vec<i32>)>,
    words: HashMap<i32, Vec<i32>>,
}

impl ReadingTable for Tones {
    fn name(&self) -> &str {
        "test"
    }

    fn tones(&self, text: &str, syllables: &[i32], word: i32) -> Option<Vec<i32>> {
        if let Some(t) = self.words.get(&word) {
            return Some(t.clone());
        }
        Some(text.chars().zip(syllables).map(|(c, &s)| self.chars.get(&(c, s)).map_or(0, |t| t.0)).collect())
    }

    fn allows(&self, code_point: i32, syllable: i32, tone: i32) -> bool {
        let c = char::from_u32(code_point as u32).unwrap();
        self.chars.get(&(c, syllable)).is_none_or(|t| t.1.contains(&tone))
    }
}

struct List(Vec<(&'static str, Option<Vec<WordReading>>)>);

impl CandidateSource for List {
    fn candidates(&mut self, from: usize, count: usize) -> Vec<Vec<u16>> {
        self.0.iter().skip(from).take(count).map(|(t, _)| t.encode_utf16().collect()).collect()
    }

    fn reading_of(&mut self, index: usize) -> Option<Vec<WordReading>> {
        self.0.get(index)?.1.clone()
    }
}

fn word(text: &str, word: i32, syllables: &[i32]) -> WordReading {
    WordReading { text: text.into(), word, syllables: syllables.to_vec() }
}

fn read(text: &'static str, syllables: &[i32]) -> (&'static str, Option<Vec<WordReading>>) {
    (text, Some(vec![word(text, -1, syllables)]))
}

const ZHONG: i32 = 1;
const GUO: i32 = 2;
const REN: i32 = 3;
const CHANG: i32 = 4;
const ZHANG: i32 = 5;
const HAO: i32 = 6;
const LE: i32 = 7;
const YIN: i32 = 8;
const HANG: i32 = 9;
const XING: i32 = 10;
const YINHANG: i32 = 100;

fn orders() -> Orders {
    Orders(HashMap::from([
        ('中', "szhs"),
        ('国', "szhhshnh"),
        ('人', "pn"),
        ('众', "pnpnpn"),
        ('长', "phzn"),
        ('好', "zphzsh"),
        ('了', "zs"),
        ('银', "phhhzhzhspn"),
        ('行', "ppshhs"),
        ('𬌗', "hzsppnhszh"),
    ]))
}

fn tones() -> Tones {
    Tones {
        chars: HashMap::from([
            (('中', ZHONG), (1, vec![1, 4])),
            (('国', GUO), (2, vec![2])),
            (('人', REN), (2, vec![2])),
            (('长', CHANG), (2, vec![2])),
            (('长', ZHANG), (3, vec![3])),
            (('好', HAO), (3, vec![3, 4])),
            (('了', LE), (5, vec![5])),
            (('银', YIN), (2, vec![2])),
            (('行', XING), (2, vec![2])),
            (('行', HANG), (2, vec![2])),
        ]),
        words: HashMap::from([(YINHANG, vec![2, 2])]),
    }
}

fn shown(f: &mut StrokeFilter, source: &mut List) -> Vec<String> {
    let mut out = Vec::new();
    while let Some((_, t)) = f.kept_at(source, out.len()) {
        out.push(String::from_utf16_lossy(t));
    }
    out
}

fn strokes(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn head_mode_filters_by_the_first_characters_strokes_alone() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    let mut l = List(vec![read("中国人", &[ZHONG, GUO, REN]), read("众人", &[ZHONG, REN]), read("中", &[ZHONG])]);
    strokes("sz").into_iter().for_each(|s| f.stroke(s));
    assert_eq!(shown(&mut f, &mut l), ["中国人", "中"]);
    assert_eq!(f.shown(), "丨乛");
}

#[test]
fn a_character_past_the_bmp_is_filtered_by_its_code_point() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    let mut l = List(vec![read("𬌗", &[HAO]), read("好", &[HAO])]);
    f.stroke(b'h' as u16);
    assert_eq!(shown(&mut f, &mut l), ["𬌗"]);
}

#[test]
fn per_char_mode_filters_the_nth_character_by_the_nth_stroke_and_puts_shorter_ones_after() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 2).with_mode(StrokeMode::PerChar);
    let mut l = List(vec![
        read("中", &[ZHONG]),
        read("中国", &[ZHONG, GUO]),
        read("中国人", &[ZHONG, GUO, REN]),
        read("众人", &[ZHONG, REN]),
        read("国中人", &[GUO, ZHONG, REN]),
    ]);
    strokes("ssp").into_iter().for_each(|s| f.stroke(s));
    // 众 starts with 丿: out; the two short ones kept, after; lone characters not lifted past two strokes
    assert_eq!(shown(&mut f, &mut l), ["中国人", "国中人", "中", "中国"]);
    assert_eq!(f.total(), Some(4));
}

#[test]
fn per_char_mode_lifts_lone_characters_at_one_stroke_only() {
    let o = orders();
    let mut l = List(vec![read("中国", &[ZHONG, GUO]), read("中国人", &[ZHONG, GUO, REN]), read("中", &[ZHONG])]);
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 1).with_mode(StrokeMode::PerChar);
    f.stroke(b's' as u16);
    assert_eq!(shown(&mut f, &mut l), ["中国", "中", "中国人"]);
    f.stroke(b's' as u16);
    assert_eq!(shown(&mut f, &mut l), ["中国", "中国人", "中"]);
}

#[test]
fn a_tone_keeps_the_reading_typed_now_of_a_character_of_several() {
    let (o, t) = (orders(), tones());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0).with_tones(Some(&t));
    let mut chang = List(vec![read("长", &[CHANG])]);
    let mut zhang = List(vec![read("长", &[ZHANG])]);
    let mut both = |f: &mut StrokeFilter| {
        let c = shown(f, &mut chang);
        f.refilter();
        (c, shown(f, &mut zhang))
    };
    f.tone(2);
    assert_eq!(both(&mut f), (vec!["长".to_string()], vec![]));
    f.end();
    f.tone(3);
    assert_eq!(both(&mut f), (vec![], vec!["长".to_string()]));
}

#[test]
fn a_lone_character_keeps_every_tone_of_its_syllable_a_word_its_own() {
    let (o, t) = (orders(), tones());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0).with_tones(Some(&t));
    let mut l = List(vec![
        read("好", &[HAO]),
        ("银行", Some(vec![word("银行", YINHANG, &[YIN, HANG])])),
        ("行", Some(vec![word("行", -1, &[XING])])),
    ]);
    f.tone(4);
    assert_eq!(shown(&mut f, &mut l), ["好"]);
    f.erase();
    f.tone(3);
    assert_eq!(shown(&mut f, &mut l), ["好"]);
    f.end();
    f.tone(2);
    f.tone(2);
    // 银行's own tones; 行 short of a second character, after
    assert_eq!(shown(&mut f, &mut l), ["银行", "行"]);
    f.erase();
    f.tone(4);
    assert_eq!(shown(&mut f, &mut l), ["行"]);
}

#[test]
fn a_neutral_reading_keeps_any_tone_and_one_without_a_reading_none() {
    let (o, t) = (orders(), tones());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0).with_tones(Some(&t));
    let mut l = List(vec![read("了", &[LE]), ("😀", None), ("OK", None), read("好", &[HAO])]);
    for tone in TONES {
        f.end();
        f.tone(tone);
        let kept = shown(&mut f, &mut l);
        assert_eq!(kept.first().map(String::as_str), Some("了"), "{tone}");
        assert!(!kept.iter().any(|k| k == "😀" || k == "OK"), "{tone}");
    }
}

#[test]
fn an_emoji_follows_its_word_by_strokes_but_never_by_tone() {
    let (o, t) = (orders(), tones());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0).with_tones(Some(&t));
    let mut l = List(vec![read("好", &[HAO]), ("👍", None), read("了", &[LE])]);
    f.stroke(b'z' as u16);
    assert_eq!(shown(&mut f, &mut l), ["好", "👍", "了"]);
    f.tone(3);
    assert_eq!(shown(&mut f, &mut l), ["好", "了"]);
    assert_eq!(f.shown(), "乛ˇ");
}

#[test]
fn lone_characters_only_and_with_strokes_and_tones_together() {
    let (o, t) = (orders(), tones());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 2).with_tones(Some(&t));
    let mut l = List(vec![
        read("中国", &[ZHONG, GUO]),
        ("👍", None),
        read("中", &[ZHONG]),
        read("长", &[CHANG]),
        read("人", &[REN]),
    ]);
    f.set_singles_only(true);
    assert!(f.filtering() && !f.chose());
    assert_eq!(shown(&mut f, &mut l), ["中", "长", "人"]);
    f.tone(2);
    assert_eq!(shown(&mut f, &mut l), ["长", "人"]);
    f.stroke(b'p' as u16);
    assert_eq!(shown(&mut f, &mut l), ["长", "人"]);
    f.stroke(b'n' as u16);
    assert_eq!(shown(&mut f, &mut l), ["人"]);
    // backspace takes the last chosen back, whichever kind; lone characters only stays
    f.erase();
    f.erase();
    assert_eq!(f.shown(), "ˊ");
    f.end();
    assert!(f.filtering() && f.shown().is_empty());
    f.set_singles_only(false);
    assert!(!f.filtering());
}

#[test]
fn lone_characters_only_are_looked_for_past_the_look_ahead() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), 3, 0);
    let mut l = List(vec![("中国", None), ("中华", None), ("中间", None), ("中", None), ("种", None)]);
    assert_eq!(shown(&mut f, &mut l), ["中国", "中华", "中间"]);
    f.set_singles_only(true);
    assert_eq!(shown(&mut f, &mut l), ["中", "种"]);
}

#[test]
fn two_thousand_candidates_are_looked_through_and_none_after_them() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    let mut words = vec![("中", None); 1999];
    words.extend([("好", None), ("好", None)]);
    f.stroke(b'z' as u16);
    assert_eq!(shown(&mut f, &mut List(words)), ["好"]);
}

#[test]
fn lone_characters_only_stop_looking_at_their_own_look_ahead() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), 3, 0);
    let mut words = vec![("中国", None); SINGLES_LOOK_AHEAD - 1];
    words.extend([("中", None), ("种", None)]);
    let mut l = List(words);
    f.set_singles_only(true);
    assert_eq!(shown(&mut f, &mut l), ["中"]);
    assert_eq!(f.scanned(), SINGLES_LOOK_AHEAD);
}

#[test]
fn a_tone_without_a_table_or_outside_the_four_does_nothing() {
    let (o, t) = (orders(), tones());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    f.tone(2);
    assert!(!f.filtering());
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0).with_tones(Some(&t));
    f.tone(5);
    f.tone(0);
    assert!(!f.filtering());
}

#[test]
fn a_mode_reads_back_its_key() {
    for m in [StrokeMode::Head, StrokeMode::PerChar] {
        assert_eq!(StrokeMode::of(m.key()), m);
    }
    assert_eq!(StrokeMode::of("x"), StrokeMode::Head);
}

fn aux_table(text: &str) -> Option<Rc<AuxTable>> {
    Some(Rc::new(AuxTable::parse(text.as_bytes()).unwrap().table))
}

fn aux_letters(f: &mut StrokeFilter, typed: &str) {
    typed.split(',').for_each(|k| assert!(f.aux_letter(k.encode_utf16().collect())));
}

const ZHEN: &str = "镇=jv\n针=jq\n真=hl\n震=yc\n侦=rz\n珍=wr\n";

fn zhen() -> List {
    List(["真", "真的", "镇", "震", "针", "镇定", "😊", "侦", "珍", "zhen"].iter().map(|&t| (t, None)).collect())
}

#[test]
fn an_aux_code_keeps_the_first_characters_whose_code_starts_so_lone_characters_after_the_first() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 2);
    f.set_aux_table(aux_table(ZHEN));
    let mut l = zhen();
    assert!(!f.aux_letter(vec![b'j' as u16]), "no letter before 形");
    f.toggle_aux();
    assert!(f.aux_on() && !f.filtering() && f.chose());
    assert_eq!(f.shown(), "·");
    aux_letters(&mut f, "j");
    assert!(f.filtering());
    assert_eq!(shown(&mut f, &mut l), ["镇", "针", "镇定", "😊"]);
    assert_eq!(f.shown(), "·j");
    aux_letters(&mut f, "v");
    assert_eq!(shown(&mut f, &mut l), ["镇", "镇定", "😊"]);
    assert!(!f.aux_letter(vec![b'a' as u16]), "past the longest code");
    assert_eq!(f.aux_hint(&strokes("镇定")), "jv");
    assert_eq!(f.aux_hint(&strokes("zhen")), "");
}

#[test]
fn a_grouped_keys_place_is_any_of_its_letters_and_backspace_takes_a_letter_then_the_code() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    f.set_aux_table(aux_table(ZHEN));
    let mut l = zhen();
    f.toggle_aux();
    aux_letters(&mut f, "jk,qw");
    assert_eq!(shown(&mut f, &mut l), ["针"]);
    assert_eq!(f.shown(), "·jq");
    f.erase();
    assert_eq!(shown(&mut f, &mut l), ["镇", "针", "镇定", "😊"]);
    f.erase();
    assert!(f.aux_on() && !f.filtering());
    f.erase();
    assert!(!f.aux_on() && !f.chose());
}

#[test]
fn an_aux_code_goes_with_strokes_and_the_bars_clear_keeps_it() {
    let o = Orders(HashMap::from([('镇', "pzhhs"), ('针', "phhhs"), ('真', "hszhh")]));
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    f.set_aux_table(aux_table(ZHEN));
    let mut l = List(vec![("真", None), ("镇", None), ("针", None)]);
    f.stroke(b'p' as u16);
    f.toggle_aux();
    aux_letters(&mut f, "j");
    assert_eq!(shown(&mut f, &mut l), ["镇", "针"]);
    assert_eq!(f.shown(), "丿 ·j");
    f.stroke(b'z' as u16);
    assert_eq!(shown(&mut f, &mut l), ["镇"]);
    f.clear_chosen();
    assert_eq!(shown(&mut f, &mut l), ["镇", "针"]);
    assert_eq!(f.shown(), "·j");
    f.toggle_aux();
    assert!(!f.aux_on() && !f.filtering());
    f.toggle_aux();
    f.end();
    assert!(!f.aux_on());
}

#[test]
fn without_a_table_there_is_no_aux_code_and_a_table_gone_ends_it() {
    let o = orders();
    let mut f = StrokeFilter::new(Some(&o), LOOK_AHEAD, 0);
    f.toggle_aux();
    assert!(!f.aux_on());
    f.set_aux_table(aux_table(ZHEN));
    f.toggle_aux();
    aux_letters(&mut f, "j");
    f.set_aux_table(None);
    assert!(!f.aux_on() && !f.filtering());
}
