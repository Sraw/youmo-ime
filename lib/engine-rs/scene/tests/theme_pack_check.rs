//! Kotlin ThemePackCheckTest (ime-core): what a theme pack names, each by what it is, and its words hard to read.
//! The Kotlin test's theme is the default look's; here the test data's material-light, which names no file either.
use std::path::PathBuf;
use std::rc::Rc;
use youmo_scene::layout::reader;
use youmo_scene::theme::blank_keys::{Blank, Board};
use youmo_scene::theme::model::Theme;
use youmo_scene::theme::pack_check::{self, Files};

fn src() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(src().join(path)).unwrap()
}

fn theme(styles: &str, meta: &str, before: &str, after: &str, colors: &[(&str, &str)]) -> Theme {
    let mut xml = read("commonTest/data/material-light.xml");
    for (name, value) in colors {
        let head = format!("<color name=\"{name}\" value=\"");
        let i = xml.find(&head).unwrap() + head.len();
        let end = i + xml[i..].find('"').unwrap();
        xml.replace_range(i..end, value);
    }
    let first = xml.find("<style ").unwrap();
    xml.insert_str(first, before);
    let xml =
        xml.replace("<colors>", &format!("{meta}<colors>")).replace("</theme>", &format!("{styles}{after}</theme>"));
    youmo_scene::theme::reader::theme_plain(&xml).or_null().expect("reads")
}

fn set(items: &[&str]) -> std::collections::BTreeSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_files_a_theme_names_are_each_by_what_they_are() {
    let t = theme(
        r#"<style select="key.enter" fill="image(e.png, 1 2 3 4)"/><style select="key:pressed" fill="image(p.png, 1 1 1 1, 2x)" effect="particles(s.png, 6, 12dp, 300ms)"/><style select="key.space:pressed" effect="ripple-image(r.webp, 80%, 300ms)"/>"#,
        r#"<meta author="a" preview="pre.png"/>"#,
        r#"<picture src="src.jpg"><cut orientation="portrait" file="p.webp"/><cut orientation="landscape" file="l.webp"/></picture><font name="f" src="f.ttf"/>"#,
        r#"<icon name="i" src="i.svg"/><sounds><sound key="letter" src="t.wav"/><sound key="future" src="f.ogg"/></sounds>"#,
        &[],
    );
    let f = pack_check::files(&t);
    assert_eq!(set(&["t.wav", "f.ogg"]), f.sounds);
    assert_eq!(set(&["p.webp", "l.webp"]), f.pictures);
    assert_eq!(Some("src.jpg".to_string()), f.source);
    assert_eq!(set(&["e.png", "p.png"]), f.images);
    assert_eq!(set(&["f.ttf"]), f.fonts);
    assert_eq!(set(&["i.svg"]), f.icons);
    assert_eq!(Some("pre.png".to_string()), f.preview);
    assert_eq!(set(&["s.png", "r.webp"]), f.effects);
    assert_eq!(
        set(&[
            "p.webp", "l.webp", "src.jpg", "e.png", "p.png", "f.ttf", "i.svg", "s.png", "r.webp", "t.wav", "f.ogg",
            "pre.png"
        ]),
        f.all()
    );
    assert_eq!(Files::default(), pack_check::files(&theme("", "", "", "", &[])));
}

#[test]
fn the_dark_picture_and_the_stickers_are_listed() {
    let t = theme(
        r#"<style select="qwerty/q" sticker="q.png"/><style select="qwerty/q:pressed" sticker="q-p.webp"/><style select="qwerty/w" sticker="none"/>"#,
        "",
        r#"<picture src="a.jpg"><cut orientation="portrait" file="a-p.png"/></picture><picture variant="dark" src="d.jpg"><cut orientation="portrait" file="d-p.png"/></picture>"#,
        "",
        &[],
    );
    let f = pack_check::files(&t);
    assert_eq!(set(&["d.jpg", "d-p.png"]), f.dark_pictures);
    assert_eq!(set(&["q.png", "q-p.webp"]), f.stickers);
    assert_eq!(set(&["a.jpg", "a-p.png", "d.jpg", "d-p.png", "q.png", "q-p.webp"]), f.all());
    assert_eq!(set(&["a.jpg", "a-p.png", "d.jpg", "d-p.png"]), f.required());
}

#[test]
fn a_packs_own_board_is_asked_by_role() {
    let fragments = vec![(
        "grouped-bottom".to_string(),
        reader::fragment(&read("commonMain/layouts/grouped-bottom.xml")).or_null().unwrap(),
    )];
    let text = read("commonMain/layouts/qwerty.xml").replace("id=\"enter\"", "id=\"go\"");
    let mut own = Board::new(reader::layout(&text).or_null().unwrap());
    own.fragments = fragments;
    let styles = r##"<style select="*/enter" fill="image(e.png, 0 0 0 0, 3x)"/><style select="qwerty/go" fill="#ffffffff"/><style select="*/enter label, */enter icon" hidden="true"/>"##;
    let found = pack_check::hides_required(&Rc::new(theme(styles, "", "", "", &[])), &[own]);
    assert_eq!(vec!["qwerty/go"], found.iter().map(|b| format!("{}/{}", b.board, b.key)).collect::<Vec<_>>());
}

#[test]
fn words_hard_to_read_on_their_keys_are_found_by_version() {
    assert!(pack_check::low_contrast(&theme("", "", "", "", &[("keyText", "#000000"), ("key", "#ffffff")])).is_empty());
    assert_eq!(
        vec![false],
        pack_check::low_contrast(&theme("", "", "", "", &[("keyText", "#777777"), ("key", "#888888")]))
    );
}

#[test]
fn without_its_picture_a_key_is_over_the_background() {
    let glass = theme("", "", "", "", &[("keyText", "#ffffff"), ("key", "#80000000"), ("background", "#ffffff")]);
    assert!(pack_check::low_contrast(&glass).is_empty());
    // half black over white: 128 grey, 3.9:1; a quarter: 1.8:1
    assert!(pack_check::low_contrast_bare(&glass).is_empty());
    let clear = theme("", "", "", "", &[("keyText", "#ffffff"), ("key", "#40000000"), ("background", "#ffffff")]);
    assert_eq!(
        (Vec::<bool>::new(), vec![false]),
        (pack_check::low_contrast(&clear), pack_check::low_contrast_bare(&clear))
    );
}

#[test]
fn the_contrast_ratio_is_wcags() {
    assert!((pack_check::contrast_ratio(0xff000000_u32 as i32, 0xffffffff_u32 as i32) - 21.0).abs() < 1e-9);
    // a translucent accent reads as what it makes of the background: 3.2:1 drawn, not 9:1
    let r = pack_check::contrast_ratio(0x990d47a1_u32 as i32, 0xffffffff_u32 as i32);
    assert!((r - 3.2).abs() <= 0.1, "{r}");
    assert!((pack_check::contrast_ratio(0xff4285f4_u32 as i32, 0xff4285f4_u32 as i32) - 1.0).abs() <= 0.0001);
}

// the app's boards, as keyboard-scene has them
fn app_boards() -> Vec<Board> {
    let fragments = vec![(
        "grouped-bottom".to_string(),
        reader::fragment(&read("commonMain/layouts/grouped-bottom.xml")).or_null().unwrap(),
    )];
    let mut files: Vec<PathBuf> = std::fs::read_dir(src().join("commonMain/layouts"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().is_some_and(|n| n != "grouped-bottom.xml"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|f| {
            let mut b = Board::new(reader::layout(&std::fs::read_to_string(f).unwrap()).or_null().unwrap());
            b.fragments = fragments.clone();
            b
        })
        .collect()
}

#[test]
fn keys_left_blank_are_found_as_the_engine_draws_them() {
    let boards = app_boards();
    let found = |style: &str| pack_check::hides_required(&Rc::new(theme(style, "", "", "", &[])), &boards).len();
    assert_eq!(0, found(""));
    // every key, the function keys, the space, by role or by name: found
    for style in [
        r#"<style select="key" hidden="true"/>"#,
        r#"<style select="key.function" hidden="true"/>"#,
        r#"<style select="key[role=space] label" hidden="true"/>"#,
        r#"<style select="*/backspace" hidden="true"/>"#,
        r#"<style select="qwerty/shift icon" hidden="true"/>"#,
        r#"<style select="qwerty/*" hidden="true"/>"#,
        r#"<style select="key.letter, key.enter" hidden="true"/>"#,
    ] {
        assert_eq!(1, found(style), "{style}");
    }
    // the letters, a key of no such role, a mark, or not hidden: not
    for style in [
        r#"<style select="key.letter" hidden="true"/>"#,
        r#"<style select="qwerty/q" hidden="true"/>"#,
        r#"<style select="*/comma" hidden="true"/>"#,
        r#"<style select="key mark" hidden="true"/>"#,
        r#"<style select="key" hidden="false"/>"#,
    ] {
        assert_eq!(0, found(style), "{style}");
    }
    // Return's face an image of its own everywhere: its label hidden is no blank key
    let img = r#"<style select="*/enter" fill="image(e.png, 0 0 0 0, 3x)"/>"#;
    let hide = r#"<style select="*/enter label, */enter icon" hidden="true"/>"#;
    assert_eq!(0, found(&format!("{img}{hide}")));
    // an image only pressed, or on another key: blank
    assert_eq!(1, found(&format!(r#"<style select="*/enter:pressed" fill="image(e.png, 0 0 0 0, 3x)"/>{hide}"#)));
    assert_eq!(1, found(&format!(r#"<style select="*/space" fill="image(e.png, 0 0 0 0, 3x)"/>{hide}"#)));
    // the image not the face that wins: a later tie, a board's own key, scenes, flat, a class the key has
    for over in [
        r##"<style select="*/enter" fill="#ffffffff"/>"##,
        r##"<style select="qwerty/enter" fill="#ffffffff"/>"##,
        r##"<style select="@dark */enter" fill="#ffffffff"/>"##,
        r##"<style select="@dark @landscape */enter" fill="#ffffffff"/>"##,
        r##"<style select="@dark qwerty/*" fill="#ffffffff"/>"##,
        r##"<style select="@flat */enter" fill="#00000000"/>"##,
        r##"<style select="*/enter.enter" fill="#ffffffff"/>"##,
    ] {
        assert_eq!(1, found(&format!("{img}{over}{hide}")), "{over}");
    }
    // Shift locked, and two states at once
    let shift = r#"<style select="*/shift" fill="image(s.png, 0 0 0 0, 3x)"/><style select="*/shift label, */shift icon" hidden="true"/>"#;
    assert_eq!(0, found(shift));
    assert_eq!(1, found(&format!(r##"{shift}<style select="*/shift:locked" fill="#ffffffff"/>"##)));
    assert_eq!(1, found(&format!(r##"{shift}<style select="*/shift:locked:on" fill="#ffffffff"/>"##)));
    // four scenes at once, however many scenes the rest of the theme names (the keyboard's: no key's)
    let padding: String =
        (1..=6).map(|i| format!(r##"<style select="@im=x{i} keyboard" fill="#ff000000"/>"##)).collect();
    let four = r##"<style select="@dark @landscape @compact @flat */enter" fill="#ffffffff"/>"##;
    assert_eq!(1, found(&format!("{img}{padding}{four}{hide}")));
    // scenes that cannot be at once: no blank there
    let apart = r##"<style select="@floating */enter" fill="#ffffffff"/><style select="@split */enter label, @split */enter icon" hidden="true"/>"##;
    assert_eq!(0, found(&format!("{img}{apart}")));
    let ims = r##"<style select="@im=a */enter" fill="#ffffffff"/><style select="@im=b */enter label, @im=b */enter icon" hidden="true"/>"##;
    assert_eq!(0, found(&format!("{img}{ims}")));
    // too many to try: refused as such, not let through, and soon
    let comma = |scene: String| format!(r##"<style select="@{scene} */comma" fill="#ff000000"/>"##);
    let scenes: Vec<String> = (1..=10)
        .flat_map(|i| [format!("im=s{i}"), format!("keyboard=k{i}")])
        .chain(["dark", "flat", "compact", "landscape"].map(String::from))
        .collect();
    let start = std::time::Instant::now();
    let too_many = |styles: &str| pack_check::hides_required(&Rc::new(theme(styles, "", "", "", &[])), &boards);
    assert_eq!(vec![Blank::too_many()], too_many(&scenes.into_iter().map(comma).collect::<String>()));
    let many2: String =
        (1..=120).map(|i| comma(format!("im=x{i}"))).chain((1..=40).map(|i| comma(format!("keyboard=k{i}")))).collect();
    assert_eq!(vec![Blank::too_many()], too_many(&many2));
    assert!(start.elapsed().as_millis() < CHECK_BUDGET_MS, "{:?}", start.elapsed());
}

// Kotlin's budget for an import's check, here in a debug build
const CHECK_BUDGET_MS: u128 = 3000;

// the worst a pack can ask short of refusal: the largest built-in theme with scene sets near the cap
#[test]
fn the_check_takes_little_time_at_its_worst() {
    let scenes: Vec<String> = (1..=4)
        .flat_map(|i| [format!("im=s{i}"), format!("keyboard=k{i}")])
        .chain(["dark", "flat", "landscape", "compact", "split"].map(String::from))
        .collect();
    let styles: String =
        scenes.iter().map(|s| format!(r##"<style select="@{s} */comma" fill="#ff000000"/>"##)).collect();
    let xml = read("commonMain/themes/amoled-black.xml").replace("</theme>", &format!("{styles}</theme>"));
    let t = Rc::new(youmo_scene::theme::reader::theme_plain(&xml).or_null().expect("reads"));
    let boards = app_boards();
    pack_check::hides_required(&t, &boards);
    let start = std::time::Instant::now();
    assert_eq!(Vec::<Blank>::new(), pack_check::hides_required(&t, &boards));
    assert!(start.elapsed().as_millis() < CHECK_BUDGET_MS, "{:?}", start.elapsed());
}
