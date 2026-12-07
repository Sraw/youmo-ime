//! Kotlin ThemeStickerTest: a key's sticker, a PNG or still WebP over its face.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::scene::Op;
use youmo_scene::theme::Theme;
use youmo_scene::theme::blank_keys::{self, Board};
use youmo_scene::theme::features;
use youmo_scene::theme::raster_icon::MAX_STICKERS;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::writer;

fn sticker_op(ops: &[Op]) -> Option<Op> {
    let s: Vec<&Op> = ops.iter().filter(|o| matches!(o, Op::Sticker { .. })).collect();
    if s.len() == 1 { Some(s[0].clone()) } else { None }
}

fn sticker_at(t: &Rc<Theme>, key: &str, pressed: bool) -> Option<String> {
    match sticker_op(&ops(&scene(&portrait(), t), key, pressed)) {
        Some(Op::Sticker { file, .. }) => Some(file),
        _ => None,
    }
}

fn sticker(t: &Rc<Theme>, key: &str) -> Option<String> {
    sticker_at(t, key, false)
}

fn unwarned(w: Vec<String>) -> Vec<String> {
    w.into_iter().filter(|m| !m.contains("min-app")).collect()
}

#[test]
fn a_png_a_still_webp_or_none() {
    let t = theme(&[
        r#"<style select="qwerty/q" sticker="st-q.png"/>"#,
        r#"<style select="qwerty/w" sticker="st-w.webp"/>"#,
    ]);
    assert_eq!(Some("st-q.png".into()), sticker(&t, "q"));
    assert_eq!(Some("st-w.webp".into()), sticker(&t, "w"));
    assert_eq!(None, sticker(&t, "e"));
    let none = theme(&[r#"<style select="key" sticker="all.png"/>"#, r#"<style select="qwerty/q" sticker="none"/>"#]);
    assert_eq!(None, sticker(&none, "q"));
    // a file 0.6.0–0.6.2 took for a reserved sticker: warned of and dropped, the pack still read
    let gif = with_style(&[r#"<style select="key" sticker="st.gif"/>"#]);
    assert_eq!(vec!["sticker=\"st.gif\" is no PNG or WebP: ignored"], warnings(&gif));
    assert_eq!(None, sticker(&Rc::new(ok(theme_plain(&gif))), "q"));
    assert!(
        problems(&with_style(&[r#"<style select="key" sticker="a/b.png"/>"#]))[0].contains("is not a value of sticker")
    );
    let many: Vec<String> =
        (0..=MAX_STICKERS).map(|i| format!(r#"<style select="qwerty/q:pressed" sticker="s{i}.png"/>"#)).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(vec![format!("over {MAX_STICKERS} sticker files")], problems(&with_style(&many)));
    assert!(problems(&with_style(&many[..many.len() - 1])).is_empty());
}

#[test]
fn a_pack_of_062_with_a_reserved_sticker_still_reads() {
    // as 0.6.2's reserved.xml wrote it, the file never in the pack
    let t = theme(&[r#"<style select="key" sticker="cat.png"/>"#]);
    assert_eq!(Some("cat.png".into()), sticker(&t, "q"));
    let again = Rc::new(ok(theme_plain(&writer::write(&t).expect("writes"))));
    assert_eq!(Some("cat.png".into()), sticker(&again, "q"));
}

#[test]
fn a_keys_whole_face_has_one() {
    assert_eq!(
        vec!["sticker= on a key's label does nothing: it is the key's, over its face"],
        unwarned(warnings(&with_style(&[r#"<style select="qwerty/q label" sticker="q.png"/>"#])))
    );
    assert_eq!(
        vec!["sticker= on popup does nothing: only a key has one"],
        unwarned(warnings(&with_style(&[r#"<style select="popup" sticker="q.png"/>"#])))
    );
}

#[test]
fn a_state_without_its_own_has_the_normal_one() {
    let t = theme(&[
        r#"<style select="qwerty/q" sticker="q.png"/>"#,
        r#"<style select="qwerty/w" sticker="w.png"/>"#,
        r#"<style select="qwerty/w:pressed" sticker="w-p.png"/>"#,
    ]);
    assert_eq!(Some("q.png".into()), sticker_at(&t, "q", true));
    assert_eq!(Some("w.png".into()), sticker(&t, "w"));
    assert_eq!(Some("w-p.png".into()), sticker_at(&t, "w", true));
}

#[test]
fn over_the_face_under_the_words_standing_in_for_a_hidden_label() {
    let shown = ops(&scene(&portrait(), &theme(&[r#"<style select="qwerty/q" sticker="q.png"/>"#])), "q", false);
    let at = shown.iter().position(|o| matches!(o, Op::Sticker { .. })).expect("a sticker");
    assert!(
        at > 0
            && !shown[..at].iter().any(|o| matches!(o, Op::Text(_) | Op::Icon { .. }))
            && shown[at + 1..].iter().any(|o| matches!(o, Op::Text(_))),
        "{shown:?}"
    );
    // its label drawn: none stands in
    assert!(matches!(&shown[at], Op::Sticker { stand_in, .. } if stand_in.is_empty()));
    let t =
        theme(&[r#"<style select="qwerty/q" sticker="q.png"/>"#, r#"<style select="qwerty/q label" hidden="true"/>"#]);
    let hidden = ops(&scene(&portrait(), &t), "q", false);
    let Some(Op::Sticker { stand_in, bx, .. }) = sticker_op(&hidden) else { panic!("{hidden:?}") };
    assert!(!hidden.iter().any(|o| matches!(o, Op::Text(x) if x.text == "q")), "{hidden:?}");
    let words: Vec<&str> = stand_in
        .iter()
        .filter_map(|o| match o {
            Op::Text(x) => Some(x.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(vec!["q"], words);
    assert!(bx.width() > 0.0 && bx.height() > 0.0);
}

#[test]
fn an_icon_keys_stand_in_is_its_icon() {
    let t = theme(&[
        r#"<style select="*/shift" sticker="shift.png"/>"#,
        r#"<style select="*/shift label" hidden="true"/>"#,
    ]);
    let ops = ops(&scene(&portrait(), &t), "shift", false);
    let Some(Op::Sticker { stand_in, .. }) = sticker_op(&ops) else { panic!("{ops:?}") };
    assert_eq!(vec!["shift"], names(&icons_of(&stand_in)));
    assert!(icons_of(&ops).is_empty(), "{ops:?}");
}

#[test]
fn a_shift_with_a_sticker_is_not_blank() {
    let boards = [Board::new(qwerty())];
    let hidden =
        [r#"<style select="*/shift icon" hidden="true"/>"#, r#"<style select="*/shift label" hidden="true"/>"#];
    let found = |styles: &[&str]| blank_keys::find(&theme(styles), &boards, 1);
    assert_eq!(
        vec!["qwerty/shift"],
        found(&hidden).iter().map(|b| format!("{}/{}", b.board, b.key)).collect::<Vec<_>>()
    );
    let stuck = [&hidden[..], &[r#"<style select="*/shift" sticker="shift.png"/>"#]].concat();
    assert!(found(&stuck).is_empty());
    // none where the hiding is: blank there
    let dark = [&stuck[..], &[r#"<style select="@dark */shift" sticker="none"/>"#]].concat();
    assert_eq!(
        vec![vec!["dark".to_string()]],
        found(&dark).iter().map(|b| b.scenes.iter().cloned().collect::<Vec<_>>()).collect::<Vec<_>>()
    );
}

#[test]
fn a_sticker_is_of_063_but_none_is_not() {
    assert!(features::since063(&theme(&[r#"<style select="qwerty/q" sticker="q.png"/>"#])));
    assert!(!features::since063(&theme(&[r#"<style select="qwerty/q" sticker="none"/>"#])));
}
