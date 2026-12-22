//! Kotlin BlankKeysTest: rule 5, the keys a theme leaves blank.
use std::collections::BTreeSet;
use std::rc::Rc;
use youmo_scene::layout::reader;
use youmo_scene::scene::KeyState;
use youmo_scene::theme::Theme;
use youmo_scene::theme::blank_keys::{self, Blank, Board};

fn read(rel: &str) -> String {
    std::fs::read_to_string(format!("{}/../../keyboard-scene/src/{rel}", env!("CARGO_MANIFEST_DIR"))).expect(rel)
}

fn qwerty_source() -> String {
    read("commonMain/layouts/qwerty.xml")
}

fn board(src: &str) -> Board {
    Board::new(reader::layout(src).or_null().expect("reads"))
}

fn theme(styles: &[&str]) -> Rc<Theme> {
    let s = read("commonTest/data/material-light.xml").replace("</theme>", &format!("{}\n</theme>", styles.join("\n")));
    Rc::new(youmo_scene::theme::reader::theme_plain(&s).or_null().expect("reads"))
}

fn boards() -> Vec<Board> {
    vec![board(&qwerty_source()), board(&qwerty_source().replacen(r#"id="qwerty""#, r#"id="other""#, 1))]
}

fn names(b: &[Blank]) -> BTreeSet<String> {
    b.iter().map(|x| format!("{}/{}", x.board, x.key)).collect()
}

fn set(s: &[&str]) -> BTreeSet<String> {
    s.iter().map(|x| x.to_string()).collect()
}

#[test]
fn a_theme_that_hides_nothing_leaves_nothing_blank() {
    assert_eq!(Vec::<Blank>::new(), blank_keys::find(&theme(&[]), &boards(), 100));
}

#[test]
fn a_key_hidden_with_no_image_is_found_on_every_board() {
    let b = blank_keys::find(&theme(&[r#"<style select="*/enter" hidden="true"/>"#]), &boards(), 100);
    assert_eq!(set(&["qwerty/enter", "other/enter"]), names(&b));
}

#[test]
fn two_boards_of_one_keyboard_id_are_each_asked() {
    let src = qwerty_source();
    let at = src.find(r#"<key id="backspace""#).expect("a backspace");
    let end = at + src[at..].find("/>").expect("closed") + 2;
    let mut twin = board(&format!("{}{}", &src[..at], &src[end..]));
    twin.id = "twin".into();
    assert_eq!("qwerty", twin.layout.id);
    let both = || {
        vec![board(&src), Board { layout: twin.layout.clone(), fragments: Vec::new(), id: "twin".into(), base: None }]
    };
    assert_eq!(
        set(&["qwerty/enter", "twin/enter"]),
        names(&blank_keys::find(&theme(&[r#"<style select="*/enter" hidden="true"/>"#]), &both(), 100))
    );
    assert_eq!(
        set(&["qwerty/backspace"]),
        names(&blank_keys::find(&theme(&[r#"<style select="*/backspace" hidden="true"/>"#]), &both(), 100))
    );
}

#[test]
fn a_boards_own_scene_is_asked_on_that_board_alone_and_always_there() {
    let pictured = theme(&[
        r#"<style select="@keyboard=qwerty */enter" hidden="true"/>"#,
        r#"<style select="qwerty/enter" fill="image(e.png, 1 1 1 1)"/>"#,
    ]);
    assert_eq!(Vec::<Blank>::new(), blank_keys::find(&pictured, &boards(), 100));
    let b = blank_keys::find(&theme(&[r#"<style select="@keyboard=qwerty */enter" hidden="true"/>"#]), &boards(), 100);
    assert_eq!(set(&["qwerty/enter"]), names(&b));
}

#[test]
fn a_state_the_styles_name_is_tried() {
    let b = blank_keys::find(&theme(&[r#"<style select="*/shift:locked" hidden="true"/>"#]), &boards(), 100);
    assert!(!b.is_empty() && b.iter().all(|x| x.key == "shift" && x.states.contains(&KeyState::Locked)), "{b:?}");
}

#[test]
fn too_many_scenes_together_are_refused_not_half_asked() {
    let mut styles: Vec<String> =
        (1..=20).map(|i| format!(r#"<style select="@im=m{i} */enter" hidden="true"/>"#)).collect();
    styles.extend(
        ["password", "url", "number", "email"]
            .iter()
            .map(|f| format!(r#"<style select="@field={f} */enter" hidden="true"/>"#)),
    );
    styles.extend((1..=20).map(|i| format!(r#"<style select="@keyboard=b{i} */enter" hidden="true"/>"#)));
    let refs: Vec<&str> = styles.iter().map(String::as_str).collect();
    assert_eq!(vec![Blank::too_many()], blank_keys::find(&theme(&refs), &boards(), 100));
}

// each list within its own limit, together a quarter of an hour
#[test]
fn many_selectors_in_many_scenes_and_states_are_refused_before_they_are_asked() {
    let of = |classes: usize| {
        let mut all = Vec::new();
        for im in ["pinyin", "english", "stroke"] {
            for form in ["flat", "dark", "split", "floating"] {
                all.push(format!("@im={im} @{form} key"));
            }
        }
        all.extend(["on", "selected", "locked", "shifted", "disabled"].map(|s| format!("key:{s}")));
        all.extend((0..classes).map(|i| format!("key.c{i}")));
        format!(r##"<style select="{}" fill="#ffffff"/>"##, all.join(","))
    };
    assert_eq!(Vec::<Blank>::new(), blank_keys::find(&theme(&[&of(0)]), &boards(), 100));
    assert_eq!(vec![Blank::too_many()], blank_keys::find(&theme(&[&of(5000)]), &boards(), 100));
}

// more than a real theme by far, checked in a moment: the first by its keys, the second in scenes of one board each
#[test]
fn many_keys_or_boards_styled_singly_are_checked() {
    let forms = ["compact", "landscape", "floating", "split", "one-handed", "dark", "flat"];
    let mut keys: Vec<String> = ["key:locked", "key:shifted"].map(String::from).to_vec();
    for im in ["pinyin", "english", "stroke", "wubi"] {
        for form in forms {
            keys.extend(('a'..='z').map(|k| format!("@im={im} @{form} */{k}")));
        }
    }
    let mut on_boards: Vec<String> = ('a'..='z').flat_map(|k| (0..8).map(move |i| format!("b{i}/{k}"))).collect();
    for im in ["pinyin", "english", "stroke", "wubi", "cangjie"] {
        for board in ["qwerty", "other", "b2", "b3", "b4", "b5"] {
            for form in ["dark", "landscape"] {
                on_boards
                    .extend(["locked", "shifted", "on"].map(|s| format!("@im={im} @keyboard={board} @{form} key:{s}")));
            }
        }
    }
    for all in [keys, on_boards] {
        let style = format!(r##"<style select="{}" fill="#ffffff"/>"##, all.join(","));
        assert_eq!(Vec::<Blank>::new(), blank_keys::find(&theme(&[&style]), &boards(), 100), "{}", all.len());
    }
}

// a file of 9 KB that takes seconds: six input methods, five forms and four fields together, in five states
#[test]
fn a_small_theme_of_every_scene_together_is_refused() {
    let mut all: Vec<String> =
        ["on", "selected", "locked", "shifted", "disabled"].iter().map(|s| format!("key:{s}")).collect();
    for im in ["pinyin", "shuangpin", "english", "table", "wubi", "stroke"] {
        for form in ["flat", "floating", "split", "one-handed", "dark"] {
            all.extend(["password", "url", "number", "email"].map(|f| format!("@im={im} @{form} @field={f} key")));
        }
    }
    let style = format!(r##"<style select="{}" fill="#ffffff"/>"##, all.join(","));
    assert_eq!(vec![Blank::too_many()], blank_keys::find(&theme(&[&style]), &boards(), 100));
}
