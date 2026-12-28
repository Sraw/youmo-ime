//! Themes and skins in through their files, out again, and the keyboard's copies.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use youmo_backup::{THEME_FILES, ThemeFault};
use youmo_scene::engine::bar_look;
use youmo_scene::engine::env::{Env, Texts};
use youmo_scene::engine::key_style_choice;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::keys::default_marks;
use youmo_scene::layout::{pack_layouts, reader as layout_reader};
use youmo_scene::parsed::Parsed;
use youmo_scene::scene::Op;
use youmo_scene::skin::Reason;
use youmo_scene::skin::look::SkinNote;
use youmo_scene::skin::pixels::Pixels;
use youmo_scene::theme::Theme;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::{animated_webp, raster_icon, reader};
use youmo_themes::png::png;
use youmo_themes::{
    APP_VERSION, Codec, Copy, Drawn, Import, Layouts, Opened, Refused, delete, drawn, export, file_names, give_up,
    list, may_try, open, open_here, place, ready, refusal, refuse, said, to_draw, tried,
};
use youmo_zip::{ZipWriter, crc32_update};

const IPHONE: said::Shows = said::Shows {
    keyboard: "iPhone 键盘",
    picture: false,
    sounds: false,
    pet: false,
    effects: false,
    no_boards: &["wide-pad"],
};

/// Images by their headers, fonts by their first byte, a cipher that is none.
struct Plain;

impl Codec for Plain {
    fn image_size(&self, file: &Path) -> Option<(u32, u32)> {
        let b = fs::read(file).ok()?;
        if b.starts_with(&[0xFF, 0xD8]) {
            return Some((1, 1));
        }
        raster_icon::header(&b).map(|h| (h.width as u32, h.height as u32))
    }
    fn font_reads(&self, file: &Path) -> bool {
        fs::read(file).is_ok_and(|b| b.first() == Some(&0))
    }
    fn image(&self, _: &[u8], _: u64) -> Option<Pixels> {
        None
    }
    #[cfg(feature = "sealed-skins")]
    fn unseal(&self, _: &[u8]) -> Option<Box<dyn std::io::Read>> {
        None
    }
}

struct Phone(tempfile::TempDir);

impl Phone {
    fn new() -> Phone {
        Phone(tempfile::tempdir().unwrap())
    }
    fn themes(&self) -> PathBuf {
        self.0.path().join("themes")
    }
    fn file(&self, name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let out = self.0.path().join(name);
        let mut z = ZipWriter::new(File::create(&out).unwrap());
        for (n, b) in files {
            z.deflated(n, *b).unwrap();
        }
        z.finish().unwrap();
        out
    }
    fn open(&self, file: &Path) -> Result<Opened, Refused> {
        open(file, &file.file_name().unwrap().to_string_lossy(), &self.themes(), Import::default(), &Plain)
    }
    fn place(&self, o: &Opened) {
        assert_eq!(place(&self.themes(), &o.dir, None, None).unwrap().0, o.id);
    }
    /// Nothing of a refused file stays.
    fn refused(&self, name: &str, files: &[(&str, &[u8])]) -> Refused {
        let r = self.open(&self.file(name, files)).expect_err(name);
        assert!(fs::read_dir(self.themes()).is_ok_and(|d| d.count() == 0) || !self.themes().exists(), "{r:?}");
        r
    }
    fn said(&self, files: &[(&str, &[u8])]) -> String {
        said::refused(&self.refused("a.theme", files), "a.theme")
    }
}

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(path)
}

fn example(dir: &str) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<_> = fs::read_dir(repo(dir))
        .unwrap()
        .flatten()
        .filter(|f| f.path().is_file())
        .map(|f| (f.file_name().to_string_lossy().into_owned(), fs::read(f.path()).unwrap()))
        .collect();
    out.sort();
    out
}

fn refs(files: &[(String, Vec<u8>)]) -> Vec<(&str, &[u8])> {
    files.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect()
}

/// The built-in pixel theme under another name, `more` before its styles.
fn pixel(name: &str, more: &str) -> String {
    let text = youmo_scene::built_in::theme("pixel").unwrap();
    let named = text.replacen("name=\"pixel\"", &format!("name=\"{name}\""), 1);
    assert_ne!(named, text);
    named.replacen("<style", &format!("{more}<style"), 1)
}

/// Each file by its path, its bytes by their checksum.
fn tree(dir: &Path) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for f in fs::read_dir(dir).unwrap().flatten() {
        let n = f.file_name().to_string_lossy().into_owned();
        if f.path().is_dir() {
            out.extend(tree(&f.path()).into_iter().map(|(k, v)| (format!("{n}/{k}"), v)));
        } else {
            out.insert(n, crc32_update(0, &fs::read(f.path()).unwrap()));
        }
    }
    out
}

#[test]
fn a_theme_comes_in_whole_and_goes_out_the_same() {
    let p = Phone::new();
    let mut files = example("uat/fixtures/theme-sounds-icons");
    files.retain(|(n, _)| n != "README.md" && n != "short.mp3");
    let xml = files.iter_mut().find(|(n, _)| n == "theme.xml").unwrap();
    let text = String::from_utf8(xml.1.clone()).unwrap();
    let effects = "<style select=\"key.space:pressed\" effect=\"ripple-image(r.png, 80%, 300ms)\"/>";
    xml.1 = text
        .replacen("<style", &format!("<style select=\"qwerty/q\" sticker=\"s.png\"/>{effects}<style"), 1)
        .into_bytes();
    files.push(("s.png".into(), png(&Pixels::new(4, 4))));
    files.push(("r.png".into(), png(&Pixels::new(4, 4))));
    files.push(("layouts/qwerty.xml".into(), youmo_scene::built_in::layout("qwerty").unwrap().into()));
    let mut with = refs(&files);
    with.extend([("nobody.txt", &b"x"[..]), ("__MACOSX/._theme.xml", b"x"), (".drawn", b"x")]);
    let o = p.open(&p.file("a.theme", &with)).unwrap();
    assert!(!o.replaces && !o.picture && o.layouts == ["qwerty.xml"], "{o:?}");
    let said = said::confirm(&o, &IPHONE);
    assert!(said.contains("带按键音：") && said.contains("（iPhone 键盘还不放主题自带的按键音）。"), "{said}");
    assert!(said.contains("主题带的布局跟着主题保存，iPhone 键盘暂时不用。"), "{said}");
    p.place(&o);
    let dir = p.themes().join(&o.id);
    let given: BTreeMap<String, u32> = files.iter().map(|(n, b)| (n.clone(), crc32_update(0, b))).collect();
    assert_eq!(tree(&dir), given);

    let l = list(&p.themes()).unwrap();
    assert_eq!((l.len(), l[0].name.as_str(), l[0].readable, l[0].drawn), (1, o.name.as_str(), true, false));
    assert!(drawn(&dir).is_none(), "no copies yet");
    let d = to_draw(&dir).unwrap().unwrap();
    assert_eq!(d.stickers, ["s.png"]);
    assert_eq!(d.effects, ["r.png"]);
    let copies = vec![Copy { file: "a b.png".into(), width: 9, height: 8 }];
    let d = Drawn { light: d.light, dark: d.dark, copies };
    ready(&dir, &d).unwrap();
    assert_eq!(drawn(&dir), Some(d));

    let out = p.0.path().join("out.theme");
    export(&dir, &out).unwrap();
    let again = p.open(&out).unwrap();
    assert!(again.replaces && said::confirm(&again, &IPHONE).contains("会替换你已有的同名主题。"));
    assert_eq!(tree(&again.dir), given, "an export has all of it, and not the copies");
    p.place(&again);
    assert!(drawn(&dir).is_none(), "another import's copies are not this one's");
    delete(&p.themes(), &o.id).unwrap();
    assert!(list(&p.themes()).unwrap().is_empty());
}

#[test]
fn a_file_missing_from_a_theme_leaves_no_export() {
    let p = Phone::new();
    let dir = p.themes().join("a");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("theme.xml"), pixel("a", "<font name=\"z\" src=\"z.ttf\"/>\n")).unwrap();
    let out = p.0.path().join("out.theme");
    let e = export(&dir, &out).unwrap_err();
    assert!(!out.exists());
    assert_eq!(said::io(&e), "主题缺了文件：z.ttf");
    assert_eq!(list(&p.themes()).unwrap().iter().map(|l| l.readable).collect::<Vec<_>>(), [false]);
    assert_eq!(file_names(&dir).unwrap().fonts, ["z.ttf"]);
    fs::write(dir.join("theme.xml"), "<x").unwrap();
    assert!(file_names(&dir).is_none());
    assert_eq!(list(&p.themes()).unwrap()[0].name, "a", "still there to be deleted");
}

#[test]
fn the_apps_own_packs_open_as_its_own_alone() {
    let p = Phone::new();
    for (id, name) in [("suya", "素雅"), ("dopamine", "多巴胺"), ("liquid-glass", "液态玻璃")] {
        let file = repo(&format!("app/src/main/res/raw/builtin_theme_{}.theme", id.replace('-', "_")));
        assert!(matches!(p.open(&file), Err(Refused::NameTaken)), "{id}");
        let own = Import { built_in: true, ..Import::default() };
        let o = open_here(&file, "x.theme", &p.themes(), own, &Plain).unwrap();
        assert_eq!(o.name, name);
        assert_eq!(place(&p.themes(), &o.dir, Some(id), None).unwrap().0, id);
        assert!(p.themes().join(id).is_dir());
    }
    for name in ["suya", "素雅", "pixel2#dark"] {
        let files: &[(&str, &[u8])] =
            &[("theme.xml", pixel(name, "").as_bytes())].map(|(n, b)| (n, b.to_vec().leak() as &[u8]));
        let r = p.open(&p.file("a.theme", files)).unwrap_err();
        assert_eq!(said::refused(&r, "a.theme"), "主题名称与内置主题冲突", "{name}");
    }
}

#[test]
fn what_the_keyboard_leaves_out_is_said() {
    let p = Phone::new();
    let o = p.open(&p.file("a.theme", &refs(&example("web/theme-maker/examples/picture")))).unwrap();
    let said = said::confirm(&o, &IPHONE);
    assert!(said.contains("带背景图：iPhone 键盘不显示背景图"), "{said}");
    assert!(!said::confirm(&o, &said::Shows { picture: true, ..IPHONE }).contains("背景图"));
    let all = Opened { pet: true, effects: true, ..o };
    let said = said::confirm(&all, &IPHONE);
    assert!(said.contains("带宠物：iPhone 键盘还不显示宠物。"), "{said}");
    assert!(said.contains("带按键特效：iPhone 键盘还不显示按键特效。"), "{said}");

    // a press effect, as a theme has it
    let effect = pixel("b", "")
        .replace("</theme>", "<style select=\"key\" effect=\"ripple-image(r.png, 80%, 300ms)\"/></theme>");
    let o =
        p.open(&p.file("b.theme", &[("theme.xml", effect.as_bytes()), ("r.png", &png(&Pixels::new(4, 4)))])).unwrap();
    assert!(o.effects && !o.pet);
}

// @Uat("ST-693")
#[test]
fn a_moving_picture_past_its_limits_is_said_to_be_drawn_still() {
    let p = Phone::new();
    let said = |name: &str, moving: &[u8]| {
        let picture =
            "<picture src=\"b.webp\" animated=\"true\"><cut orientation=\"portrait\" file=\"s.png\"/></picture>\n";
        let (theme, still) = (pixel(name, picture), png(&Pixels::new(4, 4)));
        let files: &[(&str, &[u8])] = &[("theme.xml", theme.as_bytes()), ("b.webp", moving), ("s.png", &still)];
        let o = p.open(&p.file(&format!("{name}.theme"), files)).unwrap();
        said::confirm(&o, &said::Shows { picture: true, ..IPHONE })
    };
    assert!(!said("a", &animated_webp::sample(720, 480, &[50, 50], 0)).contains("动态背景图"));
    let past = said("b", &animated_webp::sample(1080, 720, &[50, 50], 0));
    assert!(
        past.contains("动态背景图将显示为静态图：不是动画 WebP，或超过 4 MB、边长 720 像素、300 帧、每秒 20 帧"),
        "{past}"
    );
}

#[test]
fn letters_lost_without_the_picture_are_warned_of() {
    let p = Phone::new();
    let jpg = [0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0, 9, 0, 9, 3, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0];
    // white letters on keys seen through, over a light background
    let theme = |name: &str, fill: &str| {
        let text = pixel(name, "<picture src=\"b.jpg\"><cut orientation=\"portrait\" file=\"b.jpg\"/></picture>\n");
        let at = text.find("<colors").unwrap();
        let end = at + text[at..].find("</colors>").unwrap();
        let mut colors = text[at..end].to_string();
        for (c, to) in [("keyText", "#ffffffff"), ("key", "#20000000"), ("background", "#fff0f0f0")] {
            let i = colors.find(&format!("name=\"{c}\"")).unwrap();
            let v = i + colors[i..].find("value=\"").unwrap() + 7;
            let e = v + colors[v..].find('"').unwrap();
            colors.replace_range(v..e, to);
        }
        let style = format!("<style select=\"keyboard\" fill=\"{fill}\"/></theme>");
        format!("{}{colors}{}", &text[..at], &text[end..]).replace("</theme>", &style)
    };
    let low = |name: &str, fill: &str| {
        let xml = theme(name, fill);
        let o = p.open(&p.file("a.theme", &[("theme.xml", xml.as_bytes()), ("b.jpg", &jpg)])).unwrap();
        let said = said::confirm(&o, &IPHONE).contains("没有背景图时，按键上的字可能看不清");
        assert_eq!(said, o.low_unpictured.contains(&false));
        assert!(!said::confirm(&o, &said::Shows { picture: true, ..IPHONE }).contains("没有背景图时"));
        said
    };
    assert!(low("a", "picture"));
    assert!(!low("b", "picture(0dp, 100%, #e0000000)"), "a dark layer over the picture is drawn without it too");
}

#[test]
fn what_is_no_theme_is_refused_and_leaves_nothing() {
    let p = Phone::new();
    let ok = pixel("a", "");
    let refused = |name: &str, files: &[(&str, &[u8])]| p.refused(name, files);
    assert!(matches!(refused("a.txt", &[]), Refused::Name));
    assert!(matches!(refused("a.theme", &[]), Refused::NotZip));
    assert!(matches!(refused("a.theme", &[("old.json", b"{}")]), Refused::Theme(ThemeFault::NoXml)));
    assert!(matches!(refused("a.theme", &[("x/theme.xml", b"x")]), Refused::XmlInFolder));
    assert!(matches!(refused("a.theme", &[("theme.xml", b"x"), ("x/a.png", b"x")]), Refused::Folder(f) if f == "x"));
    assert!(matches!(refused("a.theme", &[("../theme.xml", b"x")]), Refused::NotZip));
    assert!(matches!(refused("a.theme", &[("theme.xml", b"<x/>")]), Refused::Theme(ThemeFault::Unread(_))));
    let later = ok.replacen("version=\"4.0\"", "version=\"5.0\"", 1);
    assert!(matches!(refused("a.theme", &[("theme.xml", later.as_bytes())]), Refused::Theme(ThemeFault::Newer(_))));
    assert!(matches!(refused("a.zip", &[("a.txt", b"x")]), Refused::Skin(e) if e.reason == Reason::Unknown));
    assert_eq!(p.said(&[("theme.xml", pixel("../a", "").as_bytes())]), "../a 不能用作这里的主题名");
    let font = pixel("a", "<font name=\"z\" src=\"z.ttf\"/>\n");
    assert_eq!(p.said(&[("theme.xml", font.as_bytes())]), "主题缺少它用到的文件：z.ttf");
    assert_eq!(p.said(&[("theme.xml", font.as_bytes()), ("z.ttf", b"bad")]), "字体文件读不了：z.ttf");
}

#[test]
fn a_name_that_says_enough_is_not_read() {
    let p = Phone::new();
    let nowhere = p.0.path().join("a.apk");
    assert!(matches!(p.open(&nowhere), Err(Refused::Skin(e)) if e.reason == Reason::Unsupported));
}

#[test]
fn each_limit_takes_what_is_at_it_and_no_more() {
    let p = Phone::new();
    let ok = pixel("a", "");
    let xml = ("theme.xml", ok.as_bytes());
    let opens = |files: &[(&str, &[u8])]| give_up(&p.themes(), &p.open(&p.file("a.theme", files)).unwrap().dir);

    let names: Vec<String> = (0..THEME_FILES).map(|i| format!("f{i}")).collect();
    let many: Vec<(&str, &[u8])> = std::iter::once(xml).chain(names.iter().map(|n| (n.as_str(), &b""[..]))).collect();
    opens(&many[..THEME_FILES as usize]);
    assert!(matches!(p.refused("a.theme", &many), Refused::Entries(300)));

    let file = vec![0; (32 << 20) + 1];
    opens(&[xml, ("a", &file[1..])]);
    assert!(matches!(p.refused("a.theme", &[xml, ("a", &file)]), Refused::FileSize(s) if s == 32 << 20));
    let rest = &file[..(32 << 20) - ok.len()];
    opens(&[xml, ("a", &file[1..]), ("b", rest)]);
    assert!(
        matches!(p.refused("a.theme", &[xml, ("a", &file[1..]), ("b", rest), ("c", b"x")]), Refused::TotalSize(s) if s == 64 << 20)
    );

    // in letters of three bytes: the reader has a limit of its own on their number
    let long = |n: usize| {
        let room = n - ok.len() - 7;
        ok.replace("</theme>", &format!("<!--{}{}--></theme>", "字".repeat(room / 3), &"xx"[..room % 3]))
    };
    opens(&[("theme.xml", long(1 << 20).as_bytes())]);
    assert!(matches!(p.refused("a.theme", &[("theme.xml", long((1 << 20) + 1).as_bytes())]), Refused::XmlSize(_)));

    let board = vec![b' '; pack_layouts::MAX_BYTES + 1];
    opens(&[xml, ("layouts/a.xml", &board[1..])]);
    assert!(matches!(p.refused("a.theme", &[xml, ("layouts/a.xml", &board)]), Refused::LayoutSize(_)));
    assert!(matches!(p.refused("a.theme", &[xml, ("layouts/a.txt", b"")]), Refused::Layout(_)));
    let boards: Vec<String> = (0..17).map(|i| format!("layouts/b{i}.xml")).collect();
    let boards: Vec<(&str, &[u8])> =
        std::iter::once(xml).chain(boards.iter().map(|n| (n.as_str(), &b""[..]))).collect();
    opens(&boards[..17]);
    assert!(matches!(p.refused("a.theme", &boards), Refused::Theme(ThemeFault::TooManyLayouts(16))));

    for i in 0..99 {
        fs::create_dir_all(p.themes().join(format!("t{i}"))).unwrap();
    }
    let o = p.open(&p.file("a.theme", &[xml])).unwrap();
    p.place(&o);
    opens(&[xml]);
    let b = p.file("b.theme", &[("theme.xml", pixel("b", "").as_bytes())]);
    assert!(matches!(p.open(&b), Err(Refused::TooMany(100))), "the hundredth may be replaced, not followed");
}

#[test]
fn a_skin_becomes_a_theme_of_its_look_and_of_its_keys_where_they_are_wanted() {
    let p = Phone::new();
    let file = p.0.path().join("my.trime.yaml");
    let rows = ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
        .map(|r| r.chars().map(|c| format!("      - {{click: {c}}}\n")).collect::<String>());
    let yaml = format!(
        "config_version: \"1\"\nname: 我的同文\nstyle:\n  color_scheme: day\npreset_color_schemes:\n  day:\n    name: 白天\n    \
         back_color: 0xEEEEEE\n    key_back_color: 0xFFFFFF\n    key_text_color: 0x202020\npreset_keyboards:\n  default:\n    \
         name: 默认\n    width: 10\n    keys:\n{}",
        rows.concat()
    );
    fs::write(&file, yaml).unwrap();
    let o = p.open(&file).unwrap();
    assert!(o.light && o.layouts.is_empty(), "{o:?}");
    assert!(o.notes.as_ref().unwrap().iter().any(|(n, _)| *n == SkinNote::Layout), "{:?}", o.notes);
    let said = said::confirm(&o, &IPHONE);
    assert!(said.contains("从别的输入法的皮肤转换而来。以下没有转过来：\n· 按键的位置和大小"), "{said}");
    p.place(&o);
    assert!(list(&p.themes()).unwrap()[0].readable);

    let none = Layouts::default();
    let how = Import { layouts: Some(&none), built_in: false };
    for taken in [None, Some(&none)] {
        let o = open_here(&file, "my.trime.yaml", &p.themes(), how, &Plain).unwrap();
        let has = !o.layouts.is_empty();
        let (id, made) = place(&p.themes(), &o.dir, None, taken).unwrap();
        let dir = p.themes().join(id);
        assert_eq!(made.is_empty(), taken.is_none() || o.made.is_empty());
        assert_eq!(dir.join("layouts").exists(), has && taken.is_some());
        assert!(!dir.join(".with-layouts").exists());
    }
}

// @Uat("ST-101")
#[test]
fn a_skin_of_a_built_ins_name_is_told_apart_and_a_theme_of_it_refused() {
    let p = Phone::new();
    let file = p.0.path().join("my.trime.yaml");
    let old = youmo_backup::OLD_BUILT_IN.map(|n| (n, format!("{n}（皮肤）")));
    let names = [
        ("奶油", "奶油（皮肤）"),
        ("suya", "suya（皮肤）"),
        ("nord", "nord（皮肤）"),
        ("我的奶油", "我的奶油"),
        ("\u{85}a", "a"),
    ];
    for (name, listed) in names.into_iter().chain(old.iter().map(|(n, l)| (*n, l.as_str()))) {
        let yaml = format!(
            "name: {name}\nstyle:\n  color_scheme: day\npreset_color_schemes:\n  day:\n    back_color: 0xEEEEEE\n    \
             key_back_color: 0xFFFFFF\n    key_text_color: 0x202020\n"
        );
        fs::write(&file, yaml).unwrap();
        let o = p.open(&file).unwrap();
        assert_eq!(o.name, listed);
        p.place(&o);
        // a second time it replaces itself, not another
        assert!(p.open(&file).unwrap().replaces);
    }
    let long = youmo_scene::skin::theme::SkinConversion {
        name: "奶".repeat(64),
        theme_xml: format!("<theme xmlns=\"x\" name=\"{}\" variants=\"light\">", "奶".repeat(64)),
        files: Vec::new(),
        notes: Default::default(),
        layouts: Default::default(),
        theme_xml_with_layouts: String::new(),
    }
    .told_apart();
    assert_eq!(long.name, format!("{}（皮肤）", "奶".repeat(60)));
    assert!(long.theme_xml.contains(&format!("name=\"{}\" variants", long.name)));
}

#[test]
fn a_themes_boards_become_the_users_layouts_and_never_write_over_a_changed_one() {
    let p = Phone::new();
    let qwerty = youmo_scene::built_in::layout("qwerty").unwrap();
    let file =
        p.file("a.theme", &[("theme.xml", pixel("a", "").as_bytes()), ("layouts/qwerty.xml", qwerty.as_bytes())]);
    let take = |l: &Layouts| {
        let o = open_here(&file, "a.theme", &p.themes(), Import { layouts: Some(l), built_in: false }, &Plain).unwrap();
        let said = said::confirm(&o, &IPHONE);
        assert!(said.contains("这个主题带 1 个布局"), "{said}");
        assert_eq!(said.contains("外观 → 布局 已满（100 个）：其中 1 个放不进去。"), o.no_room == 1);
        place(&p.themes(), &o.dir, None, Some(l)).unwrap().1
    };
    let mut l = Layouts::default();
    let first = take(&l).remove(0);
    assert!(!first.replaces);

    l.texts = BTreeMap::from([(first.id.clone(), first.text.clone())]);
    l.made = BTreeMap::from([(first.id.clone(), first.hash.clone())]);
    let again = take(&l).remove(0);
    assert!(again.replaces && again.id == first.id);

    // written by an import cut short, or brought by a backup: no hash of it here
    l.made.clear();
    let same = take(&l).remove(0);
    assert!(same.replaces && same.id == first.id);

    l.texts.insert(first.id.clone(), first.text.replace("</keyboard>", "\n</keyboard>"));
    let beside = take(&l).remove(0);
    assert_eq!((beside.replaces, beside.id), (false, format!("{}-2", first.id)));

    l.texts.extend((0..99).map(|i| (format!("l{i}"), String::new())));
    assert!(take(&l).is_empty(), "no room");
}

#[test]
fn the_boards_a_theme_draws_itself_are_said_and_those_the_keyboard_does_not() {
    let p = Phone::new();
    let app = |id: &str| youmo_scene::built_in::layout(id).unwrap().to_string();
    let held = app("zhuyin").replacen("<key ", "<key long-press=\"commit:no\" ", 1);
    let lacks = app("stroke").replace("role=\"backspace\"", "role=\"reset\"");
    let files = [
        ("theme.xml", pixel("a", "")),
        ("layouts/emoji.xml", app("emoji").replacen("send=\".\"", "send=\"commit:.\"", 1)),
        ("layouts/grouped-bottom.xml", app("grouped-bottom")),
        ("layouts/stroke.xml", lacks),
        ("layouts/wide-pad.xml", app("wide-pad")),
        ("layouts/zhuyin.xml", held),
    ];
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, t)| (*n, t.as_bytes())).collect();
    let file = p.file("a.theme", &files);
    let l = Layouts::default();
    let o = open_here(&file, "a.theme", &p.themes(), Import { layouts: Some(&l), built_in: false }, &Plain).unwrap();
    assert_eq!(o.used, ["emoji", "wide-pad", "zhuyin"]);
    assert_eq!(o.not_made, ["stroke"], "keys lacking; the bottom row is zhuyin's");
    assert!(o.made.is_empty() && o.ignored > 0, "{o:?}");
    let said = said::confirm(&o, &IPHONE);
    for line in [
        "此主题包含自定义布局：emoji, zhuyin（其中 5 个动作直接输入布局里写的文字）。",
        "主题带的布局跟着主题保存，iPhone 键盘暂时不用：wide-pad",
        "主题自带的布局里有 1 处长按、角标、滑动的写法不起作用",
        "不会使用的布局（读不出、太大、缺键盘必需的键，或不是已有的键盘）：stroke",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    let alone = p.file("b.theme", &[files[0], files[2]]);
    let o = open_here(&alone, "b.theme", &p.themes(), Import { layouts: Some(&l), built_in: false }, &Plain).unwrap();
    assert_eq!((o.used.len(), o.not_made), (0, vec!["grouped-bottom".to_string()]), "a row no board includes");
}

#[test]
fn a_board_that_would_cost_too_much_is_said_not_to_be_used() {
    let p = Phone::new();
    let asks = (0..1500).map(|i| format!("ime=a{i}")).collect::<Vec<_>>().join(", ");
    let app = |id: &str| youmo_scene::built_in::layout(id).unwrap();
    let included = format!("<include src=\"grouped-bottom\" when=\"{asks}\"/></keyboard>");
    let emoji = app("emoji").replace("</keyboard>", &included);
    let bottom = app("grouped-bottom").replacen("<row", &format!("<row when=\"{asks}\""), 1);
    let theme = pixel("a", "");
    let files = [("theme.xml", &theme), ("layouts/emoji.xml", &emoji), ("layouts/grouped-bottom.xml", &bottom)];
    let file = p.file("a.theme", &files.map(|(n, t)| (n, t.as_bytes())));
    let l = Layouts::default();
    let o = open_here(&file, "a.theme", &p.themes(), Import { layouts: Some(&l), built_in: false }, &Plain).unwrap();
    assert_eq!((o.used.len(), &o.not_made[..]), (0, &["emoji".to_string(), "grouped-bottom".into()][..]));
    assert!(said::confirm(&o, &IPHONE).contains("太大"), "{o:?}");
}

// as they are drawn: what a held key writes is the app's to say, in a fragment too, and a fragment of the user's
// layouts alone is told with those
#[test]
fn a_fragments_texts_are_counted_as_they_are_drawn() {
    let p = Phone::new();
    let app = |id: &str| youmo_scene::built_in::layout(id).unwrap().to_string();
    let bottom = app("grouped-bottom").replacen("<key ", "<key long-press=\"commit:no\" ", 1);
    let l = Layouts::default();
    let commits = |board: &str, bottom: &str| {
        let theme = pixel("a", "");
        let name = format!("layouts/{board}.xml");
        let (text, bottom) = (app(board), bottom.to_string());
        let files = [("theme.xml", &theme), (&name, &text), ("layouts/grouped-bottom.xml", &bottom)];
        let file = p.file("a.theme", &files.map(|(n, t)| (n, t.as_bytes())));
        let how = Import { layouts: Some(&l), built_in: false };
        let o = open_here(&file, "a.theme", &p.themes(), how, &Plain).unwrap();
        assert!(o.not_made.is_empty(), "{o:?}");
        o.commits
    };
    assert_eq!(commits("zhuyin", &bottom), commits("zhuyin", &app("grouped-bottom")));
    assert_eq!(commits("k18", &app("grouped-bottom")), 0);
}

#[test]
fn a_board_that_is_no_text_is_said_not_to_be_made() {
    let p = Phone::new();
    let file = p.file("a.theme", &[("theme.xml", pixel("a", "").as_bytes()), ("layouts/qwerty.xml", b"\xff\xfe<k")]);
    let l = Layouts::default();
    let o = open_here(&file, "a.theme", &p.themes(), Import { layouts: Some(&l), built_in: false }, &Plain).unwrap();
    assert_eq!(o.not_made, ["qwerty"]);
    assert!(said::confirm(&o, &IPHONE).contains("qwerty"));
}

#[test]
fn a_file_of_no_name_is_said_to_be_this_file() {
    assert!(said::refused(&Refused::Name, "").contains("：这个文件 都不是"));
    assert!(said::refused(&Refused::Name, "a.txt").contains("：a.txt 都不是"));
}

#[test]
fn only_one_versions_images_count_at_a_time() {
    let p = Phone::new();
    let styles = "<style select=\"key\" fill=\"image(day.png, 1 1 1 1)\"/><style select=\"@dark key\" fill=\"image(night.png, 1 1 1 1)\"/>\
                  <style select=\"key.space\" fill=\"image(both.png, 1 1 1 1)\"/></theme>";
    let image = png(&Pixels::new(4, 4));
    let xml = pixel("a", "").replace("</theme>", styles);
    let files: &[(&str, &[u8])] =
        &[("theme.xml", xml.as_bytes()), ("day.png", &image), ("night.png", &image), ("both.png", &image)];
    let d = to_draw(&p.open(&p.file("a.theme", files)).unwrap().dir).unwrap().unwrap();
    assert_eq!(d.images, ["both.png", "day.png", "night.png"]);
    assert_eq!(
        (d.light_images, d.dark_images),
        (vec!["both.png".into(), "day.png".into()], vec!["both.png".to_string(), "night.png".into()])
    );
}

#[test]
fn the_copies_are_tried_twice_and_again_under_another_rule() {
    let d = tempfile::tempdir().unwrap();
    assert!(may_try(d.path()).unwrap());
    assert!(may_try(d.path()).unwrap(), "once may be the user's doing");
    assert!(!may_try(d.path()).unwrap());
    fs::write(d.path().join(".tried"), "1 2").unwrap();
    assert!(may_try(d.path()).unwrap(), "another rule's");
    tried(d.path()).unwrap();
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn a_refused_theme_is_not_tried_again_until_another_rule() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(refusal(d.path()), None);
    refuse(d.path(), "主题的按键图片太多太大").unwrap();
    assert_eq!(refusal(d.path()).as_deref(), Some("主题的按键图片太多太大"));
    assert!(!may_try(d.path()).unwrap());
    assert!(!may_try(d.path()).unwrap(), "said again, not counted");
    fs::write(d.path().join(".tried"), "1 - 太大").unwrap();
    assert_eq!(refusal(d.path()), None, "another rule's");
    assert!(may_try(d.path()).unwrap());
}

#[test]
fn this_build_reads_the_themes_of_the_apps_own_version() {
    let kt = fs::read_to_string(repo("build-logic/convention/src/main/kotlin/Versions.kt")).unwrap();
    let base = kt.split("baseVersionName = \"").nth(1).unwrap().split('"').next().unwrap();
    assert!(!reader::newer(base, APP_VERSION), "{base} past {APP_VERSION}");
    let boards: BTreeSet<&str> = ["qwerty", "nine", "symbols", "number"].into();
    assert!(boards.iter().all(|b| youmo_scene::built_in::layout(b).is_some()), "what ThemePrep draws");
}

/// An encrypted Sogou skin (`Skin`, a version, cipher text): iOS and HarmonyOS build without `sealed-skins`, which
/// refuses it as such, with nothing of it kept and no key in the library.
// @Uat("ST-406")
#[test]
fn an_encrypted_sogou_skin() {
    let p = Phone::new();
    let file = p.0.path().join("a.ssf");
    let mut sealed = b"Skin\x01\x00\x00\x00".to_vec();
    sealed.extend([7u8; 32]);
    fs::write(&file, &sealed).unwrap();
    let r = p.open(&file).unwrap_err();
    assert!(matches!(&r, Refused::Skin(e) if e.reason == Reason::SogouEncrypted), "{r:?}");
    assert!(!p.themes().exists() || fs::read_dir(p.themes()).unwrap().count() == 0);
    #[cfg(not(feature = "sealed-skins"))]
    {
        assert_eq!(said::refused(&r, "a.ssf"), "这个搜狗皮肤是加密的，导入不了：请换一个皮肤");
        let page = said::refused_with_page(&r, "a.ssf");
        assert_eq!(page, "这个搜狗皮肤是加密的，这里导入不了。可以先在网页的主题制作页里转成 .theme，再导入");
    }
    // with it the codec is asked to open the cipher text past the header (Plain's opens none)
    #[cfg(feature = "sealed-skins")]
    assert_eq!(said::refused(&r, "a.ssf"), "这个搜狗皮肤读不出来（文件可能不完整或是新的格式）");
}

#[cfg(feature = "sealed-skins")]
#[test]
fn with_sealed_skins_the_codec_opens_the_cipher_text() {
    use std::sync::Mutex;
    struct Asked(Mutex<Vec<Vec<u8>>>);
    impl Codec for Asked {
        fn image_size(&self, _: &Path) -> Option<(u32, u32)> {
            None
        }
        fn font_reads(&self, _: &Path) -> bool {
            false
        }
        fn image(&self, _: &[u8], _: u64) -> Option<Pixels> {
            None
        }
        fn unseal(&self, sealed: &[u8]) -> Option<Box<dyn std::io::Read>> {
            self.0.lock().unwrap().push(sealed.to_vec());
            None
        }
    }
    let p = Phone::new();
    let file = p.0.path().join("a.ssf");
    fs::write(&file, [b"Skin\x01\x00\x00\x00".as_slice(), &[7u8; 32]].concat()).unwrap();
    let asked = Asked(Mutex::new(Vec::new()));
    assert!(open(&file, "a.ssf", &p.themes(), Import::default(), &asked).is_err());
    assert_eq!(*asked.0.lock().unwrap(), vec![vec![7u8; 32]]);
}

// @Uat("ST-530")
#[test]
fn a_themes_single_keys_sounds_come_in_and_too_many_are_refused() {
    let p = Phone::new();
    let example = example("uat/fixtures/theme-sounds-icons");
    let of = |name: &str| example.iter().find(|(n, _)| n == name).unwrap().1.clone();
    let text = String::from_utf8(of("theme.xml")).unwrap();
    // the last: its comment names one too
    let (before, rest) = text.rsplit_once("<sounds>").unwrap();
    let after = rest.split_once("</sounds>").unwrap().1;
    let wav = example.iter().find(|(n, _)| n.ends_with(".wav")).unwrap().1.clone();
    let mut files: Vec<_> =
        example.iter().filter(|(n, _)| n.ends_with(".svg") || n.ends_with(".png")).cloned().collect();
    let names: Vec<String> = (0..65).map(|i| format!("k{i}.wav")).collect();
    files.extend(names.iter().map(|n| (n.clone(), wav.clone())));
    let theme = |count: usize| {
        let keys: String = names[..count]
            .iter()
            .map(|n| format!("<key select=\"qwerty/{}\" src=\"{n}\"/>", &n[..n.len() - 4]))
            .collect();
        format!("{before}<sounds><sound key=\"keys\" src=\"k0.wav\">{keys}</sound></sounds>{after}")
    };
    let open = |xml: String, name: &str| {
        let mut files = files.clone();
        files.push(("theme.xml".into(), xml.into_bytes()));
        p.open(&p.file(name, &refs(&files)))
    };
    let o = open(theme(64), "a.theme").unwrap();
    assert!(o.key_sounds && o.sounds.is_empty());
    assert!(said::confirm(&o, &IPHONE).contains("带按键音：单个按键"));
    assert_eq!("主题的按键音文件超过 64 个", said::refused(&open(theme(65), "b.theme").unwrap_err(), "b.theme"));
}

/// A Trime theme of `style`'s lines more, its font of `font`'s bytes.
fn trime_with(style: &str, font: &[u8]) -> Vec<(String, Vec<u8>)> {
    let yaml = format!(
        "name: 甲\nstyle:\n  color_scheme: day\n  key_font: k.ttf\n{style}preset_color_schemes:\n  day:\n    \
         back_color: 0xEEEEEE\n    key_back_color: 0xFFFFFF\n    key_text_color: 0x202020\n"
    );
    vec![("a.trime.yaml".into(), yaml.into_bytes()), ("fonts/k.ttf".into(), font.to_vec())]
}

#[test]
fn a_skins_font_the_system_does_not_open_is_left_out() {
    let p = Phone::new();
    let open = |font: &[u8]| p.open(&p.file("a.zip", &refs(&trime_with("", font)))).unwrap();
    let kept = open(&[0]);
    assert!(kept.dir.join("skin-k.ttf").is_file());
    let left = open(b"\x01 no font");
    assert!(left.notes.as_ref().unwrap().iter().any(|(n, _)| *n == SkinNote::Font), "{:?}", left.notes);
    let files: Vec<_> = fs::read_dir(&left.dir).unwrap().map(|f| f.unwrap().file_name()).collect();
    assert!(
        !files.iter().any(|f| f.to_string_lossy().contains("font") || f.to_string_lossy().ends_with(".ttf")),
        "{files:?}"
    );
}

#[test]
fn a_font_that_is_not_written_is_the_storages_failure() {
    let p = Phone::new();
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(".font")).unwrap();
    let skin = fs::read(p.file("a.zip", &refs(&trime_with("", &[0])))).unwrap();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let end = youmo_themes::skins::write(skin, "a.zip", dir.path(), true, &Plain, until, |_| false);
    assert!(matches!(end, Err(Refused::Io(_))));
}

#[test]
fn a_skin_of_corners_no_theme_may_have_is_a_theme() {
    let p = Phone::new();
    for r in ["25", "50", "NaN"] {
        let files = trime_with(&format!("  round_corner: {r}\n"), &[0]);
        assert!(p.open(&p.file("a.zip", &refs(&files))).unwrap().light, "{r}");
    }
}

/// [Plain], its pictures 8 by 8, that lets the import go at the `after`th picture asked for.
struct LetGo {
    after: usize,
    asked: std::sync::atomic::AtomicUsize,
}

impl Codec for LetGo {
    fn image_size(&self, file: &Path) -> Option<(u32, u32)> {
        Plain.image_size(file)
    }
    fn font_reads(&self, file: &Path) -> bool {
        Plain.font_reads(file)
    }
    fn image(&self, _: &[u8], _: u64) -> Option<Pixels> {
        self.asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(Pixels::filled(8, 8, -1))
    }
    fn let_go(&self) -> bool {
        self.asked.load(std::sync::atomic::Ordering::Relaxed) >= self.after
    }
}

// @Uat("ST-734")
#[test]
fn a_skin_let_go_stops_and_leaves_nothing() {
    let p = Phone::new();
    let yaml = "name: 乙\nstyle:\n  color_scheme: day\npreset_color_schemes:\n  day:\n    back_color: a.png\n    \
                key_back_color: b.png\n    key_text_color: 0x202020\n    hilited_key_back_color: c.png\n";
    let files: [(&str, &[u8]); 4] = [
        ("a.trime.yaml", yaml.as_bytes()),
        ("backgrounds/a.png", b"1"),
        ("backgrounds/b.png", b"2"),
        ("backgrounds/c.png", b"3"),
    ];
    let file = p.file("a.zip", &files);
    let open_file = |file: &Path, after| {
        let codec = LetGo { after, asked: Default::default() };
        let o = open(file, "a.zip", &p.themes(), Import::default(), &codec);
        (o, codec.asked.into_inner())
    };
    let (o, all) = open_file(&file, usize::MAX);
    assert!(all >= 3, "{all}");
    give_up(&p.themes(), &o.unwrap().dir);
    let (o, asked) = open_file(&file, 1);
    assert!(matches!(o, Err(Refused::Skin(e)) if e.reason == Reason::Broken));
    assert_eq!(asked, 1);
    let own = ["a.png", "b.png", "c.png"].iter().fold(yaml.to_string(), |y, n| y.replace(n, "0x808080"));
    let colours = p.file("b.zip", &[("a.trime.yaml", own.as_bytes())]);
    give_up(&p.themes(), &open_file(&colours, 1).0.unwrap().dir);
    assert!(open_file(&colours, 0).0.is_err());
    assert_eq!(fs::read_dir(p.themes()).unwrap().count(), 0);
}

fn over(top: Argb, under: Argb) -> Argb {
    let a = f64::from(top.alpha()) / 255.0;
    let mix = |t: i32, u: i32| (f64::from(t) * a + f64::from(u) * (1.0 - a)).round() as i32;
    Argb::of(255, mix(top.red(), under.red()), mix(top.green(), under.green()), mix(top.blue(), under.blue()))
}

// what each key's texts and icons are drawn in, as it rests and pressed
fn inks(theme: &Rc<Theme>, layout: &str, flat: bool) -> (Vec<(String, Argb)>, Option<Argb>) {
    let mut env = Env::new(1080.0, 720.0, 2.625);
    env.input.lang_key = true;
    env.texts = Texts { ime_name: "拼音".into(), return_label: "往".into(), ..Texts::default() };
    env.dark = theme.dark;
    env.flat = flat;
    env.key_style = key_style_choice::over(if flat { "Off" } else { "" }, "", "", "");
    let read = |id: &str| layout_reader::layout(youmo_scene::built_in::layout(id).unwrap());
    let Parsed::Ok { value: board, .. } = read(layout) else { panic!("{layout}") };
    let fragments: Vec<_> = youmo_scene::built_in::LAYOUTS
        .iter()
        .filter_map(|(id, text)| match layout_reader::fragment(text) {
            Parsed::Ok { value, .. } => Some((id.to_string(), value)),
            Parsed::Failed(_) => None,
        })
        .collect();
    let marks = default_marks::variant_of(&board, None);
    env.marks.shortcuts =
        default_marks::shortcuts(&marks, &Vec::new(), true, &default_marks::nodes(&board, &fragments));
    let built = SceneBuilder::new(theme.clone(), &env, &FixedMeasurer, &Material, None).build(&board, &fragments);
    let Parsed::Ok { value: scene, .. } = built else { panic!("{built:?}") };
    let mut out = Vec::new();
    for k in &scene.keys {
        for (states, ops) in &k.faces {
            for op in ops {
                match op {
                    Op::Text(t) => out.push((format!("{} {states:?} {}", k.id, t.text), t.color)),
                    Op::Icon { name, tint, raster: false, .. } => {
                        out.push((format!("{} {states:?} {name}", k.id), *tint));
                    }
                    _ => {}
                }
            }
        }
    }
    let base = scene.base.iter().find_map(|o| if let Op::Fill { color, .. } = o { Some(*color) } else { None });
    (out, base)
}

// 0.8.0 left 多巴胺's white letters on its cream board, and 天青's word on Return
#[test]
fn every_built_in_theme_reads_without_its_key_faces() {
    let p = Phone::new();
    let mut unread = Vec::new();
    let packs = fs::read_dir(repo("app/src/main/res/raw")).unwrap().map(|f| f.unwrap().path());
    for file in packs.filter(|f| f.extension().is_some_and(|e| e == "theme")) {
        let id = file.file_stem().unwrap().to_string_lossy().replace("builtin_theme_", "");
        let import = Import { built_in: true, ..Import::default() };
        let o = open_here(&file, "x.theme", &p.themes(), import, &Plain).unwrap();
        let text = fs::read_to_string(o.dir.join("theme.xml")).unwrap();
        let Parsed::Ok { value: read, .. } = youmo_scene::theme::reader::theme_plain(&text) else { panic!("{}", id) };
        for theme in [read.variant(false), read.variant(true)] {
            let (theme, dark) = (Rc::new(theme.clone()), theme.dark);
            for layout in ["qwerty", "nine", "k18"] {
                let (was, _) = inks(&theme, layout, false);
                let (now, base) = inks(&theme, layout, true);
                assert_eq!(was.len(), now.len(), "{} {layout}", id);
                let under = theme.colors.iter().find(|(n, _)| n == "background").unwrap().1;
                let ground = base.map_or(under, |c| over(c, under));
                let reads = |c: Argb| bar_look::contrast(over(c, ground), ground) >= 2.0;
                for ((of, was), (_, now)) in was.iter().zip(&now) {
                    if now.transparent() && was.transparent() || reads(*was) && was == now {
                        continue;
                    }
                    if !reads(*now) || reads(*was) {
                        unread.push(format!("{} {dark} {layout} {of}: {was:?} {now:?} on {ground:?}", id));
                    }
                }
            }
        }
    }
    assert!(unread.is_empty(), "{} {:#?}", unread.len(), &unread[..unread.len().min(12)]);
}
