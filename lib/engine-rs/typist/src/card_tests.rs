use crate::card::STROKES;
use crate::tests::{NOW, ZONE, pack, typed};
use crate::typist::Typist;

#[test]
fn a_held_words_line_opens_its_card_a_characters_and_back() {
    let mut t = Typist::open(&pack("card"), None, ZONE, NOW).unwrap();
    let shown = typed(&mut t, "women").candidates;
    let at = shown.iter().position(|c| c.chars().count() == 2).expect("a word of two") as i32;
    let word = shown[at as usize].clone();
    let line = t.card(at, &word, true).unwrap().expect("a card");
    assert_eq!((line.text.as_str(), line.opens.as_str(), line.wraps), (word.as_str(), "展开词卡", false));
    assert!(line.line.contains(' ') && line.word.is_none() && !line.commits, "{line:?}");
    assert_eq!(t.card_pick(0).unwrap(), Some(line.clone()), "a line has no rows");
    assert_eq!(t.card_back(), Some(line));

    let card = t.card_open().unwrap();
    let rows = &card.word.as_ref().unwrap().rows;
    assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<String>(), word);
    assert_eq!((card.commits, card.copy.as_str(), card.copied.as_str()), (true, "复制", word.as_str()));
    assert_eq!(t.card_pick(9).unwrap(), Some(card.clone()), "no such row");

    let second = t.card_pick(1).unwrap().unwrap();
    let c = second.character.as_ref().unwrap();
    assert!(c.readings[0].in_word && c.readings[0].pinyin == rows[1].pinyin, "{c:?}");
    assert_eq!(second.back.as_ref().unwrap().0, word);
    assert_eq!((second.commits, second.copy.clone()), (false, format!("复制「{}」", rows[1].text)));
    assert_eq!(t.card_back(), Some(card));

    assert_eq!(t.card(at, "别的", true).unwrap(), None, "the list changed");
    assert_eq!(t.card_open(), None);
}

#[test]
fn a_characters_line_opens_its_card() {
    let mut t = Typist::open(&pack("card-char"), None, ZONE, NOW).unwrap();
    let shown = typed(&mut t, "wo").candidates;
    let at = shown.iter().position(|c| c.chars().count() == 1).expect("a character") as i32;
    assert_eq!(t.card(at, &shown[at as usize], true).unwrap().unwrap().opens, "展开字卡");
    let card = t.card_open().unwrap();
    assert_eq!((card.character.unwrap().text, card.commits, card.back), (shown[at as usize].clone(), true, None));
}

#[test]
fn the_strokes_are_named_as_android_names_them() {
    let xml = include_str!("../../../../app/src/main/res/values-zh-rCN/strings.xml");
    let names = xml.split("name=\"char_card_stroke_names\">").nth(1).unwrap().split("</string-array>").next().unwrap();
    let names: Vec<&str> = names.split("<item>").skip(1).map(|i| i.split('<').next().unwrap()).collect();
    assert_eq!(names, STROKES);
}
