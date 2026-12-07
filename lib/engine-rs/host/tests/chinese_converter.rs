// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ChineseConverterTest's cases.

use youmo_engine::text::{Text, u16s};
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};

pub fn data(phrases: &[(&str, &str)], characters: &[(&str, &str)], variants: &[(&str, &str)]) -> Vec<u8> {
    let dict = |d: &[(&str, &str)]| d.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
    OpenCcData::write(&[dict(phrases), dict(characters), dict(variants)]).unwrap()
}

fn convert(data: &[u8], text: &str) -> String {
    convert_held(data, text, &[])
}

fn convert_held(data: &[u8], text: &str, held: &[&str]) -> String {
    let dicts = OpenCcData::read(data).unwrap();
    let c = ChineseConverter::s2tw(&dicts).unwrap();
    String::from_utf16(&c.convert(&u16s(text), &mut |f| held.iter().any(|h| u16s(h) == f))).unwrap()
}

#[test]
fn the_group_asks_st_phrases_first_and_takes_a_dictionarys_longest_key() {
    // a segment that is a phrase converts as the phrase, though STCharacters has each character
    assert_eq!("P", convert(&data(&[("ab", "P")], &[("a", "x"), ("b", "y")], &[]), "ab"));
    assert_eq!("Q", convert(&data(&[], &[("x", "1"), ("xy", "Q")], &[]), "xy"));
}

#[test]
fn a_withheld_form_is_not_written_its_source_is_and_a_value_of_another_length_keeps_its_whole_key() {
    let held = ["臺", "颱", "B"];
    let d = data(&[("台风", "颱風"), ("ab", "ABC")], &[("台", "臺"), ("风", "風")], &[("x", "B")]);
    assert_eq!("台", convert_held(&d, "台", &held));
    assert_eq!("台風", convert_held(&d, "台风", &held), "only the held one goes back");
    assert_eq!("ab", convert_held(&d, "ab", &held));
    assert_eq!("x", convert_held(&d, "x", &held), "the variants step as well");
    assert_eq!("臺颱風ABCB", convert(&d, "台台风abx"));
}

#[test]
fn each_segment_converts_on_its_own() {
    let d = data(&[("bc", "BC")], &[("ab", "X"), ("cd", "Y")], &[]);
    // segments a | bc | d: neither ab nor cd is inside one
    assert_eq!("aBCd", convert(&d, "abcd"));
    // unmatched characters gather into one segment, where ab does match
    assert_eq!("Xz", convert(&d, "abz"));
}

#[test]
fn the_variants_step_runs_on_the_first_steps_output_segment_by_segment() {
    assert_eq!("裏面", convert(&data(&[], &[("里", "裡")], &[("裡", "裏")]), "里面"));
    // ab | c: the variant Bc would span the two
    assert_eq!("ABc", convert(&data(&[("ab", "AB")], &[], &[("Bc", "Z")]), "abc"));
}

#[test]
fn a_nul_ends_the_text() {
    let d = data(&[], &[("后", "後")], &[]);
    assert_eq!("後", convert(&d, "后\u{0}后"));
    assert_eq!("", convert(&d, "\u{0}"));
    assert_eq!("", convert(&d, ""));
}

#[test]
fn a_character_is_a_code_point_a_lone_surrogate_one_character() {
    let d = data(&[("😀后", "E")], &[("𠀀", "A"), ("后", "後")], &[]);
    assert_eq!("A後", convert(&d, "𠀀后"));
    assert_eq!("E", convert(&d, "😀后"));
    let dicts = OpenCcData::read(d.as_slice()).unwrap();
    let c = ChineseConverter::s2tw(&dicts).unwrap();
    let lone: Text = [&[0xD800][..], &u16s("后"), &[0xDC00]].concat();
    assert_eq!([&[0xD800][..], &u16s("後"), &[0xDC00]].concat(), c.convert(&lone, &mut |_| false));
}

#[test]
fn the_data_file_reads_back_what_was_written_keys_in_utf16_order() {
    let d = data(&[("b", "2"), ("a", "1"), ("𠀀", "3"), ("ｚ", "4")], &[], &[]);
    let dicts = OpenCcData::read(d.as_slice()).unwrap();
    assert_eq!(3, dicts.len());
    assert_eq!(4, dicts[0].size());
    assert_eq!(2, dicts[0].max_key_length);
    let i = dicts[0].match_prefix(&u16s("x𠀀"), 1, 3).unwrap();
    assert_eq!(u16s("3"), dicts[0].value(i));
    // ｚ sorts before the surrogates as a char
    assert_eq!(u16s("4"), dicts[0].value(dicts[0].match_prefix(&u16s("ｚ"), 0, 1).unwrap()));
    assert_eq!(None, dicts[1].match_prefix(&u16s("a"), 0, 1));
    // a longer key that fails falls back to the shorter one matched; the run narrows past keys of other lengths
    let b = data(&[("a", "1"), ("abc", "3"), ("abcde", "5")], &[], &[]);
    let back = OpenCcData::read(b.as_slice()).unwrap().remove(0);
    assert_eq!(u16s("1"), back.value(back.match_prefix(&u16s("abd"), 0, 3).unwrap()));
    assert_eq!(u16s("3"), back.value(back.match_prefix(&u16s("abcdx"), 0, 5).unwrap()));
    assert!(OpenCcData::write(&[vec![(u16s("a"), u16s("1")), (u16s("a"), u16s("2"))]]).is_err());
    assert!(OpenCcData::read([0u8; 12].as_slice()).is_err());
    assert!(ChineseConverter::s2tw(&dicts[..2]).is_err());
}

#[test]
fn a_data_file_cut_short_or_out_of_order_is_an_error() {
    let d = data(&[("a", "1"), ("b", "2")], &[], &[]);
    for n in 0..d.len() {
        assert!(OpenCcData::read(&d[..n]).is_err(), "{n} bytes");
    }
    // the second key offset (after magic, count, four ints, the first offset) past the key chars
    let mut bad = d.clone();
    bad[8 + 4 + 16 + 4 + 3] = 9;
    assert!(OpenCcData::read(bad.as_slice()).is_err());
}

#[test]
fn dictionary_text_takes_the_first_value_skips_comments_and_lines_with_no_tab() {
    let text = "# Open Chinese Convert (OpenCC) Dictionary\n\n干\t幹 乾 干\n后\t後\r\nno tab\n";
    assert_eq!(vec![(u16s("干"), u16s("幹")), (u16s("后"), u16s("後"))], OpenCcData::parse(text));
}
