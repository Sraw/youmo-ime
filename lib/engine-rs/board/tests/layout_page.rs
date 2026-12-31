//! 布局's page as a platform without the 14 and 18 keys, nor nine keys but pinyin's, has it.

use std::time::{Duration, Instant};
use youmo_board::im_keyboards::{self, ImKeyboard};
use youmo_board::layout_page::{self, Ask, Entry, Here, Opened, Page, Puts, Settings, export_name};
use youmo_board::panel_layouts::Panel;
use youmo_engine::runtime::im;

const HERE: Here = Here {
    keyboard: "这个键盘",
    has: |slot, k| k == ImKeyboard::Full || (k == ImKeyboard::NineKeys && slot == im::PINYIN),
    acts: |_| true,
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

// [text] as `charset` saves it, each character not ASCII taken for 键 first
fn saved_as(text: &str, encoded: impl Fn(char) -> Vec<u8>) -> Vec<u8> {
    text.chars().map(|c| if c.is_ascii() { c } else { '键' }).flat_map(encoded).collect()
}

fn utf16(to: fn(u16) -> [u8; 2]) -> impl Fn(char) -> Vec<u8> {
    move |c| to(u32::from(c) as u16).to_vec()
}

fn gbk(c: char) -> Vec<u8> {
    if c == '键' { vec![0xBC, 0xFC] } else { vec![c as u8] }
}

// @Uat("ST-538")
#[test]
fn a_file_in_another_charset_is_the_same_layout_kept_as_utf8() {
    let p = page(vec![], &Settings::new());
    let said = example("azerty").replacen("encoding=\"UTF-8\"", "encoding='gbk'", 1);
    assert!(said.contains("encoding='gbk'"));
    let kept = String::from_utf8(saved_as(&said.replacen("gbk", "UTF-8", 1), |c| c.to_string().into())).unwrap();
    let little = saved_as(&said, utf16(u16::to_le_bytes));
    let big = saved_as(&said, utf16(u16::to_be_bytes));
    for bytes in [
        saved_as(&said, |c| c.to_string().into()),
        [b"\xEF\xBB\xBF", kept.as_bytes()].concat(),
        saved_as(&said, gbk),
        [b"\xFF\xFE", &little[..]].concat(),
        [b"\xFE\xFF", &big[..]].concat(),
        little,
        big,
    ] {
        let Opened::Ok { id, text, .. } = p.open_file(&bytes, None) else { panic!("refused: {:x?}", &bytes[..8]) };
        assert_eq!((id.as_str(), text.as_str()), ("azerty", kept.as_str()));
    }
}

#[test]
fn a_file_that_is_no_text_or_too_large_once_utf8_is_refused() {
    let p = page(vec![], &Settings::new());
    let refused = |bytes: &[u8]| match p.open_file(bytes, None) {
        Opened::Refused { said, .. } => said,
        Opened::Ok { .. } => panic!("taken"),
    };
    let cut = [&saved_as(&example("azerty"), gbk)[..], b"\xBC"].concat();
    for no_text in [&b"PK\x03\x04\x14\0\x06\0"[..], b"\xFF\xD8\xFF\xE0\0\x10JFIF", &cut] {
        assert_eq!(refused(no_text), "这个文件不是布局（不是文本文件）");
    }
    let long = saved_as(&(example("azerty") + "<!--" + &"键".repeat(50_000) + "-->"), gbk);
    assert!(long.len() < 128 << 10);
    assert!(refused(&long).contains("128 KB"), "{}", refused(&long));
}

#[test]
fn an_import_is_asked_about_then_used_where_ticked() {
    let mut set = Settings::new();
    let text = example("azerty");
    let before = page(vec![], &set);
    let Opened::Ok { id, title, said, .. } = before.open(&text, None) else { panic!("refused") };
    assert_eq!(id, "azerty");
    assert!(title.starts_with("导入布局 ") && said.contains("能用在：拼音、双拼、英文"), "{title} {said}");
    let saved = before.saved("azerty", &text);
    assert!(saved.said.starts_with("已导入 "));
    put(&mut set, saved.puts);
    let p = page(azerty(), &set);
    assert_eq!(p.card(&p.entries[0]).used, "");
    let Ask::Many { title, slots } = p.ask("azerty", true) else { panic!("not asked") };
    assert_eq!(title, "现在就用在");
    let asked: Vec<&str> = slots.iter().map(|s| s.id).collect();
    assert!(
        asked.starts_with(&[im::PINYIN, im::SHUANGPIN, im::ENGLISH])
            && slots.iter().all(|s| !s.on && s.refused.is_empty())
    );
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
    // the other layouts' gestures wait for it: said till they are moved
    assert!(waits.info("azerty").1.contains("删掉它就能存"));
    let mut moved = set.clone();
    let (lists, swipes) = youmo_board::file_gestures::moved("", "", &[]).unwrap();
    moved.extend([("key_lists".to_string(), lists), ("key_swipes".into(), swipes)]);
    let waits = page(vec![Entry::of("azerty", None, "", "0.7.2")], &moved);
    assert_eq!(waits.info("azerty").1, "这个布局的文件暂时读不出，稍后再打开这一页。");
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
    const EVERY: Here = Here { keyboard: "这个键盘", has: |_, _| true, acts: |_| true, lacks: &[] };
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

// @Uat("KB-495")
#[test]
fn a_layout_without_a_letter_of_every_table_lists_the_tables_greyed_with_why() {
    const WITH_TABLES: Here = Here { has: |_, k| k == ImKeyboard::Full, ..HERE };
    let whole = example("azerty");
    let cut = |t: &str, id: &str| {
        let from = t.find(&format!("<key id=\"{id}\"")).unwrap();
        let open = from + t[from..].find('>').unwrap() + 1;
        let to = if t[..open].ends_with("/>") { open } else { from + t[from..].find("</key>").unwrap() + 6 };
        format!("{}{}", &t[..from], &t[to..])
    };
    let table = |text: &str| {
        let set = Settings::new();
        let p = Page::new(vec![entry("azerty", text)], set, "XIAOHE", "0.7.2", &WITH_TABLES);
        let Ask::Many { slots, .. } = p.ask("azerty", false) else { panic!("not asked") };
        assert!(slots.iter().all(|s| !s.on));
        let why = |t: &str| slots.iter().find(|s| s.id == t).expect("each table a row").refused.clone();
        im::TABLES.map(why)
    };
    assert_eq!(table(&whole), [""; 5]);
    // 二笔's `;` alone: `*` is no key of a code
    assert_eq!(table(&cut(&cut(&whole, "semicolon"), "star")), ["", "", "", "缺 ; 键", ""]);
    assert_eq!(table(&cut(&whole, "c")), ["缺 C 键"; 5]);
}

// @Uat("SP-110")
#[test]
fn a_layout_of_its_own_groups_is_shuangpins_where_every_key_of_the_scheme_is_on_it() {
    use youmo_board::im_keyboards::{self, Chosen, CustomChoice, Layout, TypedWith};
    use youmo_engine::runtime::im;
    let of = |groups: &str| CustomChoice {
        id: "my-17".into(),
        name: "17".into(),
        family: "grouped".into(),
        based_on: Some("k18".into()),
        groups: groups.split(' ').map(String::from).collect(),
        drawn: true,
        table_keys: String::new(),
        stamp: String::new(),
        pads: vec![],
    };
    let xiaohe17 = "qw er ty u i op as d fg h jk l z xc vb n m";
    let (whole, semicolon) = (of(xiaohe17), of(&xiaohe17.replace(" l ", " l; ")));
    let (no_v, wq14) = (of(&xiaohe17.replace("vb", "b")), of("wq er ty ui op as df gh jk l zx cv bn m"));
    for (layout, ms) in [(&whole, false), (&semicolon, true), (&wq14, false)] {
        for scheme in ["XIAOHE", "ZIRANMA", "SHOUDAO"] {
            assert_eq!(vec![im::PINYIN, im::SHUANGPIN], im_keyboards::usable_by(layout, scheme), "{scheme}");
        }
        assert_eq!(ms, im_keyboards::usable(im::SHUANGPIN, layout, "MICROSOFT"));
        assert!(!im_keyboards::usable(im::SHUANGPIN, layout, "LUAN17"), "its keys are its own 17");
    }
    assert_eq!(vec![im::PINYIN], im_keyboards::usable_by(&no_v, "XIAOHE"), "zh is on none of its keys");
    let chosen = Chosen {
        shuangpin: ImKeyboard::Custom,
        layouts: vec![(im::SHUANGPIN.into(), "my-17".into())],
        customs: vec![("my-17".into(), whole.clone())],
        ..Chosen::default()
    };
    let shown = im_keyboards::shown(im::SHUANGPIN, &chosen, "XIAOHE", false);
    assert_eq!((Layout::Shuangpin14, Some(&whole)), (shown.layout, shown.custom));
    // 微软 falls to its base, the 18 keys, the choice stored so
    let ms = im_keyboards::shown(im::SHUANGPIN, &chosen, "MICROSOFT", false);
    assert_eq!((Layout::Shuangpin18, None), (ms.layout, ms.custom));
    let kept = im_keyboards::fallback(im::SHUANGPIN, ImKeyboard::Custom, "MICROSOFT", Some(&whole));
    assert_eq!(Some(ImKeyboard::Keys18), kept);
    // retyped on the same groups alone
    let TypedWith { groups, .. } = im_keyboards::typed_with(im::SHUANGPIN, &chosen, "XIAOHE");
    assert_eq!(Some(whole.groups.clone()), groups);
}

// @Uat("KB-265")
#[test]
fn a_luan17_layout_is_shuangpins_under_luan17_alone() {
    use youmo_board::im_keyboards::{self, Chosen, Layout};
    const EVERY: Here = Here { keyboard: "这个键盘", has: |_, _| true, acts: |_| true, lacks: &[] };
    let app = format!("{}/../../keyboard-scene/src/commonMain/layouts/luan17.xml", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(app)
        .unwrap()
        .replacen("id=\"luan17\"", "id=\"my-17\" based-on=\"luan17\"", 1)
        .replacen("family=\"letters\"", "family=\"luan17\"", 1);
    let under = |scheme: &str| {
        Page::new(vec![Entry::of("my-17", Some(text.clone()), "1", "0.7.3")], Settings::new(), scheme, "0.7.3", &EVERY)
    };
    let Opened::Ok { said, .. } = under("LUAN17").open(&text, None) else { panic!("refused") };
    assert!(said.contains("能用在：双拼的键盘"), "{said}");
    // asked for 双拼 under 乱序17; told to choose 乱序17 under another
    assert!(matches!(under("LUAN17").ask("my-17", true), Ask::One { slot: im::SHUANGPIN, .. }));
    let Ask::Nothing(said) = under("XIAOHE").ask("my-17", true) else { panic!("asked under 小鹤") };
    assert_eq!(said, "双拼方案是乱序17 时才能用「乱序17」");
    let c = Entry::of("my-17", Some(text.clone()), "1", "0.7.3").choice.unwrap();
    assert!(c.drawn);
    assert_eq!(vec![im::SHUANGPIN], im_keyboards::usable_by(&c, "LUAN17"));
    assert!(im_keyboards::usable_by(&c, "XIAOHE").is_empty() && im_keyboards::usable_by(&c, "MICROSOFT").is_empty());
    assert_eq!((ImKeyboard::Full, ImKeyboard::Full), (im_keyboards::typed_as(&c), im_keyboards::base_of(Some(&c))));
    let chosen = Chosen {
        shuangpin: ImKeyboard::Custom,
        layouts: vec![(im::SHUANGPIN.into(), "my-17".into())],
        customs: vec![("my-17".into(), c.clone())],
        ..Chosen::default()
    };
    assert_eq!(
        im_keyboards::Shown { layout: Layout::Shuangpin17, custom: Some(&c) },
        im_keyboards::shown(im::SHUANGPIN, &chosen, "LUAN17", false)
    );
    assert!(im_keyboards::offers(im::SHUANGPIN, "LUAN17", std::slice::from_ref(&c)));
    assert!(!im_keyboards::offers(im::SHUANGPIN, "LUAN17", &[]));
    // under 小鹤 the full keyboard is drawn and nothing stored: it waits for 乱序17
    assert_eq!(
        im_keyboards::Shown { layout: Layout::Text, custom: None },
        im_keyboards::shown(im::SHUANGPIN, &chosen, "XIAOHE", false)
    );
    assert_eq!(None, im_keyboards::fallback(im::SHUANGPIN, ImKeyboard::Custom, "XIAOHE", Some(&c)));
    assert!(im_keyboards::after_replace(&chosen, "my-17", &c, "XIAOHE").is_empty());
    // another layout chosen for 双拼 still waits under 乱序17: the app's drawn
    let azerty = Entry::of("azerty", Some(example("azerty")), "1", "0.7.3").choice.unwrap();
    let other = Chosen { customs: vec![("my-17".into(), azerty)], ..chosen.clone() };
    assert_eq!(
        im_keyboards::Shown { layout: Layout::Shuangpin17, custom: None },
        im_keyboards::shown(im::SHUANGPIN, &other, "LUAN17", false)
    );
    // 键盘 under 乱序17: the app's 乱序17, then the user's
    let set = settings(&[("shuangpin_keyboard", "Custom"), ("shuangpin_keyboard_layout", "my-17")]);
    let p =
        Page::new(vec![Entry::of("my-17", Some(text.clone()), "1", "0.7.3")], set.clone(), "LUAN17", "0.7.3", &EVERY);
    let (choices, now) = p.keyboards(im::SHUANGPIN).expect("a choice under 乱序17");
    assert_eq!(
        choices,
        vec![("Full".to_string(), "乱序17".to_string()), ("custom:my-17".to_string(), "乱序17（自定义）".to_string())]
    );
    assert_eq!(now, "custom:my-17");
    // none of the user's: no choice, as before
    assert!(Page::new(vec![], Settings::new(), "LUAN17", "0.7.3", &EVERY).keyboards(im::SHUANGPIN).is_none());
    // a layout chosen under another scheme, waiting, and none of 乱序17's: still no choice, the waiting one kept
    let waiting = settings(&[("shuangpin_keyboard", "Custom"), ("shuangpin_keyboard_layout", "azerty")]);
    let az = vec![Entry::of("azerty", Some(example("azerty")), "1", "0.7.3")];
    assert!(Page::new(az, waiting, "LUAN17", "0.7.3", &EVERY).keyboards(im::SHUANGPIN).is_none());
    // 乱序17 picked over one of the app's keyboards stores nothing (it stays for the other schemes); over the user's, it is stored
    let k18 = settings(&[("shuangpin_keyboard", "Keys18")]);
    let mine = || vec![Entry::of("my-17", Some(text.clone()), "1", "0.7.3")];
    assert!(Page::new(mine(), k18, "LUAN17", "0.7.3", &EVERY).choose(im::SHUANGPIN, "Full").is_empty());
    let back = Page::new(mine(), set, "LUAN17", "0.7.3", &EVERY).choose(im::SHUANGPIN, "Full");
    assert!(back.iter().any(|(k, v)| *k == "shuangpin_keyboard" && v == "Full"), "{back:?}");
    assert_eq!(p.card(&p.entries[0]).used, "用在：双拼");
}

// @Uat("SP-94")
#[test]
fn under_luan17_a_layout_waiting_for_another_scheme_is_not_listed_and_picking_luan17_keeps_it() {
    const EVERY: Here = Here { keyboard: "这个键盘", has: |_, _| true, acts: |_| true, lacks: &[] };
    let app = format!("{}/../../keyboard-scene/src/commonMain/layouts/luan17.xml", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(app)
        .unwrap()
        .replacen("id=\"luan17\"", "id=\"my-17\" based-on=\"luan17\"", 1)
        .replacen("family=\"letters\"", "family=\"luan17\"", 1);
    let files = || {
        vec![
            Entry::of("my-17", Some(text.clone()), "1", "0.7.3"),
            Entry::of("azerty", Some(example("azerty")), "1", "0.7.3"),
        ]
    };
    let mut set = settings(&[
        ("shuangpin_keyboard", "Custom"),
        ("shuangpin_keyboard_layout", "azerty"),
        ("keyboard_layouts_offered", "@1\nshuangpin azerty my-17"),
    ]);
    let p = Page::new(files(), set.clone(), "LUAN17", "0.7.3", &EVERY);
    let (choices, now) = p.keyboards(im::SHUANGPIN).expect("乱序17's own and the user's made from it");
    assert_eq!(
        choices,
        vec![("Full".to_string(), "乱序17".to_string()), ("custom:my-17".to_string(), "乱序17（自定义）".to_string())]
    );
    assert_eq!(now, "Full");
    assert!(p.choose(im::SHUANGPIN, "Full").is_empty());
    // a file gone is no more 乱序17's than the waiting one
    let gone = Page::new(vec![files().remove(0)], set.clone(), "LUAN17", "0.7.3", &EVERY);
    assert_eq!(gone.keyboards(im::SHUANGPIN).map(|k| k.1).as_deref(), Some("Full"));
    assert!(gone.choose(im::SHUANGPIN, "Full").is_empty());
    // the user's 乱序17 picked, then 乱序17's own: that one is stored over
    put(&mut set, p.choose(im::SHUANGPIN, "custom:my-17"));
    let p = Page::new(files(), set.clone(), "LUAN17", "0.7.3", &EVERY);
    put(&mut set, p.choose(im::SHUANGPIN, "Full"));
    assert_eq!(set["shuangpin_keyboard"], "Full");
}

// @Uat("ST-164")
#[test]
fn the_full_keyboard_picked_over_a_layout_whose_file_is_gone_is_stored() {
    let set = settings(&[("english_keyboard", "Custom"), ("english_keyboard_layout", "azerty")]);
    let p = page(vec![], &set);
    let (choices, now) = p.keyboards(im::ENGLISH).expect("全键盘 and the one gone");
    assert_eq!((choices.len(), now.as_str()), (2, "custom:azerty"));
    assert_eq!(choices[1].1, "azerty（读不出，暂用 全键盘）");
    let puts = p.choose(im::ENGLISH, "Full");
    assert!(puts.iter().any(|(k, v)| *k == "english_keyboard" && v == "Full"), "{puts:?}");
}

// every platform's 用在… is usable_by's slots, and its keyboard draws what shown says
// @Uat("TBL-135")
#[test]
fn a_layout_is_drawn_in_every_slot_it_is_offered_for() {
    const ALL: Here = Here { keyboard: "这个键盘", has: |_, _| true, acts: |_| true, lacks: &[] };
    for (id, text) in [("azerty", example("azerty")), ("k17", example("k17"))] {
        let page = |set: &Settings| Page::new(vec![entry(id, &text)], set.clone(), "XIAOHE", "0.8.1", &ALL);
        let choice = entry(id, &text).choice.unwrap();
        let Ask::Many { slots, .. } = page(&Settings::new()).ask(id, true) else { panic!("{id} not asked") };
        let slots: Vec<&str> = slots.iter().map(|s| s.id).collect();
        assert_eq!(slots, im_keyboards::usable_by(&choice, "XIAOHE"), "{id}");
        for slot in slots {
            let mut set = Settings::new();
            let puts = page(&set).ticked(id, &[slot], &[slot], true);
            put(&mut set, puts);
            let chosen = layout_page::chosen(&set, |_| Some(choice.clone()));
            let shown = im_keyboards::shown(slot, &chosen, "XIAOHE", false);
            assert_eq!(shown.custom.map(|c| c.id.as_str()), Some(id), "{id} for {slot}");
        }
    }
}

// 九键's settings go with the keys drawn, not with the app's own nine keys alone
#[test]
fn a_nine_key_layout_of_the_users_is_the_nine_keys() {
    let text = std::fs::read_to_string(format!(
        "{}/../../keyboard-scene/src/commonMain/layouts/nine.xml",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .replace("id=\"nine\" name=\"九键\"", "id=\"my9\" name=\"我的九键\"");
    let nine =
        |set: &[(&str, &str)]| page(vec![entry("my9", &text), entry("azerty", &example("azerty"))], &settings(set));
    let own = nine(&[("pinyin_keyboard", "Custom"), ("pinyin_keyboard_layout", "my9")]);
    assert_eq!(own.keyboards(im::PINYIN).unwrap().1, "custom:my9");
    assert!(own.nine_drawn(im::PINYIN) && !own.nine_drawn(im::ENGLISH));
    assert!(nine(&[("pinyin_keyboard", "NineKeys")]).nine_drawn(im::PINYIN));
    let named = |page: &Page| format!("{:?}", page.drawn(im::PINYIN));
    assert_eq!((named(&own), named(&nine(&[]))), ("PinyinNine".into(), "Text".into()));
    assert!(!nine(&[("pinyin_keyboard", "Custom"), ("pinyin_keyboard_layout", "azerty")]).nine_drawn(im::PINYIN));
}

#[test]
fn every_letter_keyboard_goes_by_a_style_of_its_own() {
    let mut set = settings(&[("pinyin_keyboard", "Custom"), ("pinyin_keyboard_layout", "azerty")]);
    let none =
        example("azerty").replace("on-split=\"split\"", "on-split=\"none\"").replace("id=\"azerty\"", "id=\"whole\"");
    let entries = || vec![entry("azerty", &example("azerty")), entry("whole", &none), entry("broken", "<keyboard")];
    let p = page(entries(), &set);
    let methods = [im::PINYIN, im::STROKE].map(String::from);
    let of = |p: &Page| -> Vec<(String, String, bool)> {
        p.style_boards(&methods).into_iter().map(|b| (b.board, b.name, b.splits)).collect()
    };
    let shown = of(&p);
    assert_eq!(shown.iter().map(|b| b.0.as_str()).take(8).collect::<Vec<_>>(), youmo_board::board_styles::BOARDS);
    assert_eq!((shown[0].1.as_str(), shown[5].1.as_str()), ("26 键", "笔画（在用）"));
    let name = p.entry("azerty").unwrap().name();
    assert_eq!(shown[8..], [("azerty".into(), format!("{name}（自定义）（在用）"), true)], "whole: no method has it");
    assert_eq!(p.splitting(), ["azerty"], "neither one that takes no split nor one that does not read");
    set.insert("english_keyboard_layout".into(), "whole".into());
    set.insert("english_keyboard".into(), "Custom".into());
    let shown = of(&page(entries(), &set));
    assert!(shown.iter().any(|b| b.0 == "whole" && !b.2), "{shown:?}");
    // a table's keys are those keys
    for (keyboard, board) in [("Keys18", "k18"), ("Keys14", "k14"), ("NineKeys", "nine")] {
        let p = page(entries(), &settings(&[("wubi_keyboard", keyboard)]));
        let used = p.style_boards(&[im::WUBI.into()]).into_iter().filter(|b| b.name.ends_with("（在用）"));
        assert_eq!(used.map(|b| b.board).collect::<Vec<_>>(), [board]);
    }
}
