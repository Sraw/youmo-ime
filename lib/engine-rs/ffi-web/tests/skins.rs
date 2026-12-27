//! A skin's and a pet's questions answered on the host; real skins' shapes through the module itself are web/theme-maker's
//! skin-import.test.mjs.
use std::cell::Cell;
use youmo_engine_web::skins::SkinPage;
use youmo_engine_web::web::Web;
use youmo_scene::built_in;
use youmo_scene::engine::measure::FixedMeasurer;
use youmo_zip::ZipWriter;

/// A page whose old text is told by its length, late once it was asked `left` times.
struct Page {
    left: Cell<i32>,
}

impl Page {
    fn new(left: i32) -> Page {
        Page { left: Cell::new(left) }
    }
}

impl SkinPage for Page {
    fn legacy_text(&self, bytes: &[u8]) -> String {
        format!("[General]\nskin_name=旧字{}\n", bytes.len())
    }

    fn late(&self) -> bool {
        self.left.set(self.left.get() - 1);
        self.left.get() < 0
    }
}

fn i32s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn blob(b: &[u8]) -> Vec<u8> {
    [&i32s(&[b.len() as i32])[..], b].concat()
}

fn text(s: &str) -> Vec<u8> {
    blob(s.as_bytes())
}

fn list(items: &[Vec<u8>]) -> Vec<u8> {
    [&i32s(&[items.len() as i32])[..], &items.concat()].concat()
}

fn files(all: &[(&str, &[u8])]) -> Vec<u8> {
    list(&all.iter().map(|(n, b)| [text(n), blob(b)].concat()).collect::<Vec<_>>())
}

fn ask_of(page: &Page, name: &str, rest: &[u8]) -> (String, Vec<u8>) {
    let a = Web::default().answer(&[&text(name)[..], rest].concat(), &FixedMeasurer, page);
    let n = i32::from_le_bytes(a[..4].try_into().unwrap()) as usize;
    (String::from_utf8(a[4..4 + n].to_vec()).unwrap(), a[4 + n..].to_vec())
}

fn ask(name: &str, rest: &[u8]) -> (String, Vec<u8>) {
    ask_of(&Page::new(i32::MAX), name, rest)
}

const PHONE: &[u8] =
    b"[RootView]\nBG_IMAGE=bg.png\n[KeyBg_Default]\nNORMAL=key.png\n[TextStyle_Qwerty]\nTEXT_COLOR=0xFF331100\n";

/// A Sogou phone skin, its name in the old encoding, and a picture it does not draw.
fn sogou() -> Vec<(&'static str, &'static [u8])> {
    vec![
        ("phoneTheme.ini", b"[General]\nskin_name=\xc4\xe3\n"),
        ("1080/status1/phoneSkin.ini", PHONE),
        ("1080/status1/bg.png", b"bg"),
        ("1080/status1/key.png", b"key"),
        ("1080/status1/other.png", b"other"),
        ("preview.png", b"shown before it is taken"),
    ]
}

fn image(name: &str, w: i32, h: i32, rgba: [u8; 4]) -> Vec<u8> {
    [text(name), vec![1], i32s(&[w, h]), blob(&rgba.repeat((w * h) as usize))].concat()
}

fn convert(decoded: &[Vec<u8>], layouts: bool) -> Vec<u8> {
    [files(&sogou()), list(decoded), text("warm.ssf"), vec![layouts.into()]].concat()
}

#[test]
fn a_conversion_asks_for_the_pictures_it_draws_then_answers_with_their_pixels() {
    let mut decoded: Vec<Vec<u8>> = Vec::new();
    let mut rounds = Vec::new();
    let (json, bytes) = loop {
        let (json, bytes) = ask("convertSkin", &convert(&decoded, true));
        let Some(wanted) = json.strip_prefix(r#"{"ok":false,"wanted":["#) else { break (json, bytes) };
        assert!(bytes.is_empty());
        rounds.push(wanted.to_string());
        for whole in ["1080/status1/bg.png", "1080/status1/key.png", "preview.png"] {
            if wanted.contains(whole) {
                decoded.push(image(
                    whole,
                    40,
                    30,
                    if whole.ends_with("bg.png") { [1, 2, 3, 255] } else { [9, 8, 7, 255] },
                ));
            }
        }
        assert!(rounds.len() < 5, "{rounds:?}");
    };
    assert!(!rounds.concat().contains("other.png"), "{rounds:?}");
    assert!(json.starts_with(r#"{"ok":true,"problems":[],"warnings":[],"name":"旧字"#), "{json}");
    let at = json.split(r#""name":"board.png","#).nth(1).expect(&json);
    assert!(at.starts_with(r#""width":40,"height":30,"at":[0,4800]"#), "{at}");
    assert!(json.contains(r#""name":"preview.png""#), "the preview, whose bytes the reader copies: {json}");
    assert_eq!(bytes[..8], [1, 2, 3, 255, 1, 2, 3, 255]);
}

#[test]
fn a_picture_not_read_is_none_and_one_of_another_length_too() {
    let key = image("1080/status1/key.png", 40, 30, [9, 8, 7, 255]);
    let none = [text("preview.png"), vec![0]].concat();
    let short = [text("1080/status1/bg.png"), vec![1], i32s(&[40, 30]), blob(&[0; 7])].concat();
    let (json, _) = ask("convertSkin", &convert(&[short, key, none], true));
    assert!(json.contains(r#""id":"IMAGES""#), "{json}");
}

#[test]
fn past_its_time_nothing_is_answered_but_that() {
    let decoded = [image("1080/status1/bg.png", 40, 30, [0; 4]), image("1080/status1/key.png", 4, 3, [0; 4])];
    for left in 0..4 {
        let (json, bytes) = ask_of(&Page::new(left), "convertSkin", &convert(&decoded, true));
        assert!(json.starts_with(r#"{"ok":false,"reason":"BROKEN","detail":"timed out""#), "{left}: {json}");
        assert!(bytes.is_empty());
    }
}

fn payload(name: &str, data: &[u8]) -> Vec<u8> {
    let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    [i32s(&[0, 4, 12]), blob(&name), blob(data)].concat()
}

#[test]
fn a_skins_files_are_told_by_name_and_a_containers_come_as_bytes() {
    let inside =
        [("me/phoneTheme.ini", &b"[General]"[..]), ("me/a.png", b"a"), ("me/a.png", b"twice"), ("__MACOSX/x", b"")];
    let (json, bytes) = ask("skinOpen", &[files(&inside), list(&[])].concat());
    assert!(
        json.ends_with(
            r#""entries":[{"name":"phoneTheme.ini","of":"me/phoneTheme.ini"},{"name":"a.png","of":"me/a.png"}]}"#
        ),
        "{json}"
    );
    assert!(bytes.is_empty());

    let sealed = files(&[("x.ssf", b"Skin\x03\0\0\0sealed")]);
    let given = |p: Vec<u8>| ask("skinOpen", &[sealed.clone(), list(&[[text("x.ssf"), p].concat()])].concat());
    let (json, bytes) = given([vec![1], blob(&payload("phoneTheme.ini", b"[General]"))].concat());
    assert!(json.ends_with(r#""entries":[{"name":"phoneTheme.ini","at":[0,9]}]}"#), "{json}");
    assert_eq!(bytes, b"[General]");
    assert!(given(vec![0]).0.contains(r#""reason":"UNPACKED_TOO_BIG""#));
    let none = ask("skinOpen", &[sealed.clone(), list(&[])].concat()).0;
    assert!(
        none.contains(r#""reason":"SOGOU_ENCRYPTED","detail":"","problems":[{"line":0,"message":"SOGOU_ENCRYPTED"}]"#),
        "{none}"
    );
}

#[test]
fn a_format_not_converted_is_told_by_name() {
    let names = |n: &[&str]| list(&n.iter().map(|n| text(n)).collect::<Vec<_>>());
    assert_eq!(ask("skinUnsupported", &[text("a.cskin"), names(&[])].concat()).0, r#""cang""#);
    assert_eq!(ask("skinUnsupported", &[text("a.ssf"), names(&[])].concat()).0, "null");
    assert!(ask("skinLimits", &[]).0.starts_with(r#"{"archiveBytes":67108864,"entries":5000,"#));
}

#[test]
fn a_skins_file_is_unpacked_its_old_names_read_by_the_page() {
    let zip = |name: &str| {
        let mut z = ZipWriter::new(Vec::new());
        z.deflated("a.txt", &b"hello"[..]).unwrap();
        z.deflated(name, &b"x"[..]).unwrap();
        z.finish().unwrap()
    };
    let unpack = |b: &[u8]| ask("skinUnpack", &[blob(b), text("x.zip")].concat());
    let (json, bytes) = unpack(&zip("b"));
    assert!(json.contains(r#""entries":[{"name":"a.txt","at":[0,5]},{"name":"b","at":[5,6]}]"#), "{json}");
    assert_eq!(bytes, b"hellox");
    // no UTF-8, and not said to be: the page's word for it, which has line breaks
    let mut old = zip("zz");
    for i in 0..old.len() - 4 {
        match &old[i..i + 4] {
            b"PK\x03\x04" => old[i + 7] &= !8,
            b"PK\x01\x02" => old[i + 9] &= !8,
            [b'z', b'z', ..] => old[i..i + 2].copy_from_slice(&[0xD6, 0xD0]),
            _ => {}
        }
    }
    let said = unpack(&old).0;
    assert!(said.contains("UNSAFE_NAME") && said.contains("旧字2"), "{said}");
    assert!(unpack(b"text").0.contains(r#""reason":"NOT_ZIP""#));
}

#[test]
fn a_picture_is_halved_and_one_that_is_none_said() {
    let (json, bytes) =
        ask("skinResized", &[i32s(&[2, 1]), blob(&[10, 0, 0, 255, 20, 0, 0, 255]), i32s(&[1, 0])].concat());
    assert_eq!((json.as_str(), &bytes[..]), (r#"{"width":1,"height":1}"#, &[15, 0, 0, 255][..]));
    assert!(ask("skinResized", &[i32s(&[2, 1]), blob(&[0; 4]), i32s(&[1, 1])].concat()).0.contains("not {width"));
}

#[test]
fn a_theme_3_0_keeps_half_a_surrogate_pair_in_its_name() {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonTest/data");
    let look = std::fs::read_to_string(from.join("look-3.0.json")).unwrap();
    let (json, _) = ask("convert30", &text(&look.replacen(r#""name": "full""#, r#""name": "a\ud800""#, 1)));
    assert!(json.contains(r#""name":"a\ud800","dark":true"#), "{}", &json[json.len() - 300..]);
    assert!(ask("convert30", &text("{\n \"version\": 3.0,")).0.starts_with(r#"{"ok":false,"problems":[{"line":2,"#));
}

fn state(name: &str, numbers: [i32; 3], looped: bool) -> Vec<u8> {
    [text(name), i32s(&numbers), vec![looped.into()]].concat()
}

#[test]
fn a_pets_frame_is_the_machines_and_its_sheets_fault_has_its_numbers() {
    let states = [state("idle", [4, 4, 4], true), state("typing", [2, 2, 10], false), state("hum", [1, 1, 1], false)];
    let at = |states: &[Vec<u8>], name: &str, ms: f64| {
        ask("petFrame", &[list(states), text(name), ms.to_le_bytes().to_vec()].concat()).0
    };
    assert_eq!(at(&states, "typing", 150.0), r#"{"state":"typing","frame":1,"next":200}"#);
    assert_eq!(at(&states, "hum", 0.0), r#"{"state":"idle","frame":0,"next":250}"#);
    assert_eq!(at(&[state("idle", [0, 0, 0], true)], "idle", 0.0), r#"{"state":"idle","frame":0,"next":null}"#);
    assert_eq!(at(&states[1..], "typing", 0.0), "null");
    let sheet = |w: i32, h: i32, bytes: i32| {
        ask("petSheet", &[state("idle", [4, 2, 8], true), i32s(&[w, h, bytes]), vec![0]].concat()).0
    };
    assert_eq!(sheet(64, 64, 1), "null");
    assert_eq!(sheet(65, 64, 1), r#"{"id":"columns","args":[65,2]}"#);
    assert_eq!(sheet(64, 65, 1), r#"{"id":"rows","args":[65,2]}"#);
    assert_eq!(sheet(0, 0, 1), r#"{"id":"no-image","args":[]}"#);
    assert_eq!(sheet(64, 64, 600_000), r#"{"id":"bytes","args":[600000]}"#);
}

#[test]
fn the_versions_hard_to_read_are_named_with_a_picture_and_without() {
    let theme = |xml: &str| [text(xml), vec![0; 9]].concat();
    let xml = built_in::theme("material").unwrap();
    assert_eq!(ask("lowContrast", &theme(xml)).0, r#"{"drawn":[],"bare":[]}"#);
}
