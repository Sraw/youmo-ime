//! 布局's page as a platform without the 14 and 18 keys, nor nine keys but pinyin's, has it.

use std::time::{Duration, Instant};
use youmo_board::im_keyboards::ImKeyboard;
use youmo_board::layout_page::{Ask, Entry, Here, Opened, Page, Puts, Settings, export_name};
use youmo_board::panel_layouts::Panel;
use youmo_engine::runtime::im;

const HERE: Here = Here {
    keyboard: "这个键盘",
    has: |slot, k| k == ImKeyboard::Full || (k == ImKeyboard::NineKeys && slot == im::PINYIN),
    acts: |gesture, _| gesture != "menu",
    lacks: &[],
};

fn example(id: &str) -> String {
    let path = format!("{}/../../../web/theme-maker/examples/layouts/{id}.layout", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

fn entry(id: &str, text: &str) -> Entry {
    Entry::of(id, Some(text.into()), "1", "0.7.2")
}

fn settings(set: &[(&str, &str)]) -> Settings {
    set.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn page(entries: Vec<Entry>, set: &Settings) -> Page<'static> {
    Page::new(entries, set.clone(), "XIAOHE", "0.7.2", &HERE)
}

fn put(set: &mut Settings, puts: Puts) {
    set.extend(puts.into_iter().map(|(k, v)| (k.to_string(), v)));
}

fn azerty() -> Vec<Entry> {
    vec![entry("azerty", &example("azerty"))]
}

#[test]
fn an_import_is_asked_about_then_used_where_ticked() {
    let mut set = Settings::new();
    let text = example("azerty");
    let before = page(vec![], &set);
    let Opened::Ok { id, title, said } = before.open(&text, None) else { panic!("refused") };
    assert_eq!(id, "azerty");
    assert!(title.starts_with("导入布局 ") && said.contains("能用在：拼音、双拼、英文"), "{title} {said}");
    let saved = before.saved("azerty", &text);
    assert!(saved.said.starts_with("已导入 "));
    put(&mut set, saved.puts);
    let p = page(azerty(), &set);
    assert_eq!(p.card(&p.entries[0]).used, "");
    let Ask::Many { title, slots } = p.ask("azerty", true) else { panic!("not asked") };
    assert_eq!(title, "现在就用在");
    let asked: Vec<&str> = slots.iter().map(|s| s.0).collect();
    assert!(asked.starts_with(&[im::PINYIN, im::SHUANGPIN, im::ENGLISH]) && slots.iter().all(|s| !s.2));
    put(&mut set, p.ticked("azerty", &asked, &[im::PINYIN, im::ENGLISH], true));
    assert_eq!((set["pinyin_keyboard"].as_str(), set["pinyin_keyboard_layout"].as_str()), ("Custom", "azerty"));
    assert!(!set.contains_key("shuangpin_keyboard"));

    let p = page(azerty(), &set);
    assert_eq!(p.card(&p.entries[0]).used, "用在：拼音、英文");
    let name = p.entries[0].name().to_string();
    let (choices, now) = p.keyboards(im::PINYIN).unwrap();
    assert_eq!(choices.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Full", "NineKeys", "custom:azerty"]);
    assert_eq!((choices[2].1.clone(), now.as_str()), (format!("{name}（自定义）"), "custom:azerty"));
    assert!(p.keyboards(im::SHUANGPIN).is_none() && p.keyboards(im::STROKE).is_none());
    // the same file again
    assert_eq!(p.saved("azerty", &text).said, format!("已更新 {name}，拼音、英文 照常用它"));
    let asked = p.delete_asked("azerty");
    assert!(asked.contains("拼音、英文正在用它，删掉后拼音换回 全键盘、英文换回 全键盘。"), "{asked}");

    put(&mut set, p.choose(im::PINYIN, "NineKeys"));
    let p = page(azerty(), &set);
    assert_eq!(p.keyboards(im::PINYIN).unwrap().1, "NineKeys");
    assert_eq!(p.keyboards(im::PINYIN).unwrap().0.len(), 3, "still listed");
    put(&mut set, p.choose(im::PINYIN, "custom:azerty"));
    let gone = page(azerty(), &set).deleted("azerty");
    put(&mut set, gone);
    assert_eq!((set["pinyin_keyboard"].as_str(), set["english_keyboard"].as_str()), ("Full", "Full"));
    assert_eq!(set["keyboard_layouts_offered"], "@1");
}

#[test]
fn a_board_this_keyboard_has_not_is_kept_but_not_used() {
    let text = example("k17");
    let p = page(vec![entry("k17", &text)], &Settings::new());
    assert!(matches!(p.ask("k17", false), Ask::Nothing(s) if s.starts_with("没有输入法能用")));
    let Opened::Ok { said, .. } = page(vec![], &Settings::new()).open(&text, None) else { panic!("refused") };
    assert!(said.contains("这个键盘还没有它的这种键盘，现在用不了"), "{said}");
    // a backup's choice of it
    let set = settings(&[("pinyin_keyboard", "Custom"), ("pinyin_keyboard_layout", "k17")]);
    let p = page(vec![entry("k17", &text)], &set);
    assert_eq!(p.card(&p.entries[0]).used, "用在：拼音（读不出，暂用内置的）");
    let (choices, now) = p.keyboards(im::PINYIN).unwrap();
    assert_eq!(now, "custom:k17");
    assert!(choices[2].1.ends_with("（这里用不了，暂用 全键盘）"), "{choices:?}");
    // the letters a layout in use had, replaced by keys not typed on here
    let set = settings(&[("pinyin_keyboard", "Custom"), ("pinyin_keyboard_layout", "azerty")]);
    let p = page(azerty(), &set);
    let other = text.replace("id=\"k17\"", "id=\"azerty\"").replace("k17/", "azerty/");
    let Opened::Ok { said, .. } = p.open(&other, None) else { panic!("refused") };
    assert!(said.contains("这一版拼音用不了，导入后拼音换回 全键盘。"), "{said}");
    assert!(p.saved("azerty", &other).puts.iter().any(|(k, _)| *k == "pinyin_keyboard"));
}

#[test]
fn a_panel_has_one_layout_for_every_input_method() {
    let number = || vec![entry("big-number", &example("big-number"))];
    let mut set = Settings::new();
    let p = page(number(), &set);
    assert_eq!(p.built_in("number", "数字键盘").used, "用在：数字键盘");
    assert!(matches!(p.ask("big-number", true), Ask::Panel { panel: Panel::Number, .. }));
    let used = p.use_panel(Panel::Number, "big-number");
    assert!(used.said.starts_with("数字键盘现在用「"));
    put(&mut set, used.puts);
    let p = page(number(), &set);
    assert_eq!((p.built_in("number", "").used, p.card(&p.entries[0]).used), (String::new(), "用在：数字键盘".into()));
    assert!(p.use_panel(Panel::Symbols, "big-number").puts.is_empty());
    assert_eq!(page(vec![], &set).built_in("number", "").used, "用在：数字键盘（选的布局不见了，暂用内置的）");
    put(&mut set, p.deleted("big-number"));
    assert_eq!(set["number_keyboard_layout"], "");
}

#[test]
fn one_that_does_not_read_is_said_so_and_only_deleted() {
    let set = settings(&[("english_keyboard", "Custom"), ("english_keyboard_layout", "azerty")]);
    let p = page(vec![entry("azerty", "<keyboard")], &set);
    let card = p.card(&p.entries[0]);
    assert_eq!((card.name.as_str(), card.action), ("azerty（读不出）", ""));
    assert_eq!(p.keyboards(im::ENGLISH).unwrap().0[1].1, "azerty（读不出，暂用 全键盘）");
    assert_eq!(p.info("azerty").1, "这个布局的文件读不出，只能删除。");
    let waits = page(vec![Entry::of("azerty", None, "", "0.7.2")], &set);
    assert!(waits.info("azerty").1.contains("稍后"));
    // under another file's id
    assert!(entry("mine", &example("azerty")).layout.is_none());
    let Opened::Refused { title, said } = p.open("<keyboard", None) else { panic!("taken") };
    assert!(title == "这个布局导入不了" && said.starts_with("· ") && said.contains("读不进来："), "{said}");
    let later = example("azerty").replacen("id=\"azerty\"", "id=\"nine\"", 1);
    assert!(matches!(p.open(&later, None), Opened::Refused { .. }));
}

// a debug build's; a few ms in the keyboard's
const ENTRY_MOST: Duration = Duration::from_secs(1);

// of a few tries: the machine may be busy
fn shortest(f: impl Fn()) -> Duration {
    let mut took = Duration::MAX;
    for _ in 0..5 {
        let t = Instant::now();
        f();
        took = took.min(t.elapsed());
        if took < ENTRY_MOST {
            break;
        }
    }
    took
}

/// Files cut, doubled, nested and spliced: each is refused or read, none throws, and none takes long.
#[test]
fn a_crafted_file_is_refused_or_read() {
    let deep = |t: &str, n: usize| format!("<keyboard id=\"a\" name=\"a\" family=\"letters\">{}", t.repeat(n));
    let mut files =
        vec![deep("<row>", 12_000), deep("<key id=\"a\">", 5_000), deep("<row/>", 10_000), "&".repeat(60_000)];
    files.push(format!("<!DOCTYPE a [<!ENTITY b \"{}\">]><keyboard id=\"a\">&b;&b;</keyboard>", "x".repeat(9_000)));
    for name in ["azerty", "k17", "big-number"] {
        let text = example(name);
        let chars: Vec<char> = text.chars().collect();
        for i in 1..24 {
            let at = chars.len() * i / 24;
            let (a, b): (String, String) = (chars[..at].iter().collect(), chars[at..].iter().collect());
            files.extend([a.clone(), format!("{b}{a}"), format!("{a}{}{b}", "<gap/>".repeat(40))]);
        }
        for n in ["0", "-1", "99999999999", "NaN", "1e308"] {
            files.push(text.replace("width=\"", &format!("width=\"{n}")));
            files.push(text.replace("weight=\"", &format!("weight=\"{n}")));
        }
    }
    let p = page(vec![], &Settings::new());
    for f in files {
        let t = Instant::now();
        _ = p.open(&f, None);
        assert!(t.elapsed().as_secs() < 20, "{}", &f[..f.len().min(80)].escape_debug());
        // on the keyboard's main thread, at its start
        let cpu = shortest(|| _ = entry("azerty", &f));
        assert!(cpu < ENTRY_MOST, "{cpu:?}: {}", f[..f.len().min(80)].escape_debug());
    }
}

#[test]
fn a_file_is_named_by_what_a_name_may_hold() {
    assert_eq!(export_name("a/b:c"), "a_b_c.layout");
    assert_eq!(export_name("..\u{202e}"), "layout.layout");
}

#[test]
fn a_zhuyin_layout_is_pinyins_and_typed_in_zhuyin() {
    use youmo_board::im_keyboards::{self, Chosen, CustomChoice, Layout};
    const EVERY: Here = Here { keyboard: "这个键盘", has: |_, _| true, acts: |_, _| true, lacks: &[] };
    for (id, typed, layout) in [
        ("zhuyin", ImKeyboard::ZhuyinFull, Layout::ZhuyinFull),
        ("zhuyin-nine", ImKeyboard::ZhuyinNine, Layout::ZhuyinNine),
    ] {
        let app = format!("{}/../../keyboard-scene/src/commonMain/layouts/{id}.xml", env!("CARGO_MANIFEST_DIR"));
        let mine = format!("my-{id}");
        let text = std::fs::read_to_string(app).unwrap().replacen(
            &format!("id=\"{id}\""),
            &format!("id=\"{mine}\" based-on=\"{id}\""),
            1,
        );
        let Opened::Ok { said, .. } = Page::new(vec![], Settings::new(), "XIAOHE", "0.7.3", &EVERY).open(&text, None)
        else {
            panic!("{id} refused")
        };
        assert!(said.contains("能用在：拼音的键盘"), "{said}");
        // a keyboard without the app's 注音 boards keeps it, unused
        let Opened::Ok { said, .. } = page(vec![], &Settings::new()).open(&text, None) else { panic!("{id} refused") };
        assert!(said.contains("这个键盘还没有它的这种键盘，现在用不了"), "{said}");
        let c = Entry::of(&mine, Some(text.clone()), "1", "0.7.3").choice.unwrap();
        assert!(c.drawn, "{id}");
        assert_eq!(vec![im::PINYIN], im_keyboards::usable_by(&c, "XIAOHE"));
        assert_eq!((typed, typed), (im_keyboards::typed_as(&c), im_keyboards::base_of(Some(&c))));
        let chosen = Chosen {
            pinyin: ImKeyboard::Custom,
            layouts: vec![(im::PINYIN.into(), mine.clone())],
            customs: vec![(mine.clone(), c.clone())],
            ..Chosen::default()
        };
        assert_eq!(
            im_keyboards::Shown { layout, custom: Some(&c) },
            im_keyboards::shown(im::PINYIN, &chosen, "XIAOHE", false)
        );
        // refused under a later rule: its base, the app's 注音 board
        let refused = CustomChoice { drawn: false, ..c.clone() };
        assert_eq!(typed, im_keyboards::effective(im::PINYIN, ImKeyboard::Custom, "XIAOHE", Some(&refused)));
    }
}
