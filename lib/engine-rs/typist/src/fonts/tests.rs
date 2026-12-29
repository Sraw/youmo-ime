use super::*;
use crate::tests::{NOW, ZONE, fixture, typed};
use youmo_pack::testing::{scratch, stored_zip};

fn typist(name: &str) -> Typist {
    let p = scratch(name).join("text.youmopack");
    let data = std::fs::read(fixture()).unwrap();
    let files: [(&str, &[u8]); 4] = [
        ("manifest.json", b"{}"),
        ("engine/pinyin.data", &data),
        (EMOJI_DATA, "@smileys\t😀\n义\t👍 🫩\t\n".as_bytes()),
        (CHAIZI_DATA, "niuniuniu\t犇 𠀀\n".as_bytes()),
    ];
    std::fs::write(&p, stored_zip(&files)).unwrap();
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    t.show_whole_list().unwrap();
    t
}

fn emoji(t: &mut Typist) -> Vec<String> {
    let shown = typed(t, "hao").candidates.into_iter().filter(|c| !c.is_ascii() && c.chars().all(|c| c > '\u{1F000}'));
    let shown = shown.collect();
    t.reset().unwrap();
    shown
}

#[test]
fn what_no_font_draws_is_no_candidate_from_when_it_is_told() {
    let mut t = typist("fonts-lack");
    assert_eq!(emoji(&mut t), ["👍", "🫩"], "all, till told");
    let fonts = t.fonts();
    fonts.lack(FontTexts { emoji: vec!["🫩".into()], text: vec!["👍".into()] }).unwrap();
    assert_eq!(emoji(&mut t), ["👍"], "asked before, asked again; a character's font is not the emoji's");
    fonts.lack(FontTexts::default()).unwrap();
    assert_eq!(emoji(&mut t), ["👍", "🫩"], "another font");
}

#[test]
fn all_that_candidates_may_hold_is_asked_once() {
    let asks = typist("fonts-asks").fonts().asks();
    assert_eq!(asks.emoji, ["👍", "🫩"]);
    for c in ["犇", "𠀀", "℃"] {
        assert_eq!(asks.text.iter().filter(|t| *t == c).count(), 1, "{c}");
    }
}
