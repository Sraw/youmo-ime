//! What an import says to the user, in Android's sentences (`ThemePackDialogs.confirmText`, its exceptions).

use crate::{APP_VERSION, MAX_USER_LAYOUTS, Opened, Refused, names};
use std::io;
use youmo_backup::{Checks, ThemeFault};
use youmo_scene::skin::look::SkinNote;
use youmo_scene::skin::{Reason, format, limits};
use youmo_scene::theme::blank_keys::Blank;
use youmo_scene::theme::sound_file::{MAX_DECODED, MAX_FILES, Over};
use youmo_scene::theme::sound_key::SoundKey;
use youmo_scene::theme::{Theme, animated_webp, reader};

/// A file may hold any number of problems, or a line of any length; the question must stay readable.
const LISTED: usize = 5;
const LINE: usize = 80;

/// The language of the page a sentence is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Chinese,
    English,
}

impl Lang {
    fn of<'a>(self, chinese: &'a str, english: &'a str) -> &'a str {
        if self == Lang::English { english } else { chinese }
    }
}

// a sentence in both, which take the same things
macro_rules! say {
    ($l:expr, $chinese:literal, $english:literal $(, $a:expr)* $(,)?) => {
        match $l {
            Lang::Chinese => format!($chinese $(, $a)*),
            Lang::English => format!($english $(, $a)*),
        }
    };
}

/// What a platform's keyboard shows of a theme; the rest is said to be left out.
#[derive(Clone, Copy, Debug)]
pub struct Shows {
    /// how it is called: 「iPhone 键盘」
    pub keyboard: &'static str,
    pub picture: bool,
    pub sounds: bool,
    pub pet: bool,
    pub effects: bool,
    /// the boards a theme may bring that it has no place for
    pub no_boards: &'static [&'static str],
}

pub fn io(e: &io::Error) -> String {
    io_in(Lang::Chinese, e)
}

fn io_in(l: Lang, e: &io::Error) -> String {
    // the path is the app's own, of no use to the user; a theme's own file gone is named by the theme (store::lacking)
    match e.get_ref() {
        Some(file) if e.kind() == io::ErrorKind::NotFound => {
            say!(l, "主题缺了文件：{file}", "The theme lacks a file: {file}")
        }
        _ if youmo_backup::full(e) => say!(l, "存储空间不够", "Not enough storage space"),
        _ => say!(l, "读写失败（{:?}）", "Reading or writing failed ({:?})", e.kind()),
    }
}

fn cut(s: &str) -> String {
    let mut out: String = s.chars().take(LINE).collect();
    if out.len() < s.len() {
        out.push('…');
    }
    out
}

fn list(l: Lang, lines: &[String]) -> String {
    let mut out: String = lines.iter().take(LISTED).map(|l| format!("\n· {}", cut(l))).collect();
    if lines.len() > LISTED {
        out += &say!(l, "\n· 还有 {} 条", "\n· {} more", lines.len() - LISTED);
    }
    out
}

/// Author, version, licence and format, a line each.
pub fn info(l: Lang, theme: &Theme) -> String {
    let meta = theme.meta.as_ref();
    let line = |label: &str, v: Option<&String>| v.map(|v| say!(l, "{label}：{}", "{label}: {}", cut(v)));
    let format = match meta.and_then(|m| m.min_app.as_ref()).filter(|v| reader::newer(v, "0.6.0")) {
        Some(v) => say!(
            l,
            "主题格式 {}，需要 {} 或更新的版本",
            "Theme format {}, needs version {} or later",
            theme.version,
            cut(v)
        ),
        None => say!(l, "主题格式 {}", "Theme format {}", theme.version),
    };
    let lines = [
        line(l.of("作者", "Author"), meta.and_then(|m| m.author.as_ref())),
        line(l.of("版本", "Version"), meta.and_then(|m| m.version.as_ref())),
        line(l.of("许可", "License"), meta.and_then(|m| m.license.as_ref())),
        Some(format),
    ];
    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

fn versions(l: Lang, dark: &[bool]) -> String {
    dark.iter()
        .map(|d| if *d { l.of("深色", "dark") } else { l.of("浅色", "light") })
        .collect::<Vec<_>>()
        .join(l.of("和", " and "))
}

fn sound(l: Lang, k: &SoundKey) -> &'static str {
    match k {
        SoundKey::Letter => l.of("字母键", "letters"),
        SoundKey::Function => l.of("功能键", "function keys"),
        SoundKey::Space => l.of("空格", "space"),
        SoundKey::Enter => l.of("回车", "enter"),
        SoundKey::Backspace => l.of("退格", "backspace"),
    }
}

/// What the import of `o` asks with.
pub fn confirm(o: &Opened, shows: &Shows) -> String {
    confirm_in(Lang::Chinese, o, shows)
}

/// The same in `l`, which `shows` is in too.
pub fn confirm_in(l: Lang, o: &Opened, shows: &Shows) -> String {
    let keyboard = shows.keyboard;
    let mut out = vec![l.of(&o.info, &o.info_english).to_owned()];
    if o.replaces {
        out.push(say!(l, "会替换你已有的同名主题。", "Your theme of this name will be replaced."));
    }
    if !o.made.is_empty() {
        let names = o.made.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(l.of("、", ", "));
        out.push(if o.notes.is_some() {
            say!(l, "这个皮肤带 {} 块键位：{names}。勾上「一起导入」，导入后放进 外观 → 布局，要用时点它 → 用在…。", "Boards of keys this skin brings ({}): {names}. With “Import its layouts too” they are put in Look → Layouts: tap one there, then Use for…, to type on it.",
                o.made.len()
            )
        } else {
            say!(l, "这个主题带 {} 个布局：{names}，导入后在 外观 → 布局 里，要用时点它 → 用在…。", "Layouts this theme brings ({}): {names}. Imported with it, they are in Look → Layouts: tap one there, then Use for…, to type on it.", o.made.len())
        });
        let commits: usize = o.made.iter().map(|m| m.commits).sum();
        if commits > 0 {
            out.push(say!(
                l,
                "其中 {commits} 个动作直接输入布局里写的文字。",
                "Actions in them typing text written in the layout: {commits}."
            ));
        }
        // a skin's are said with why, in its notes
        if o.notes.is_none() {
            let lacking = o.made.iter().filter(|m| m.lacks > 0);
            out.extend(lacking.map(|m| {
                say!(
                    l,
                    "{} 缺 {} 样键（在 外观 → 布局 里照样能用）。",
                    "{} lacks keys: {} (it works all the same in Look → Layouts).",
                    m.name,
                    m.lacks
                )
            }));
        }
        let replaced = o.made.iter().filter(|m| m.replaces);
        out.extend(replaced.map(|m| {
            say!(
                l,
                "替换已有的『{}』（这个主题上次导入时做的，之后没改过）。",
                "Replaces your existing “{}” (the layout an earlier import of this theme made, unchanged since).",
                m.name
            )
        }));
        if o.no_room > 0 {
            out.push(say!(
                l,
                "外观 → 布局 已满（{MAX_USER_LAYOUTS} 个）：其中 {} 个放不进去。",
                "Look → Layouts is full ({MAX_USER_LAYOUTS}): {} of them will not be put in it.",
                o.no_room
            ));
        }
    } else if !o.layouts.is_empty() && o.not_made.is_empty() && o.used.is_empty() {
        out.push(say!(
            l,
            "主题带的布局跟着主题保存，{keyboard}暂时不用。",
            "The theme’s layouts are kept with it; {keyboard} does not use them yet."
        ));
    }
    let (kept, used): (Vec<&str>, Vec<&str>) =
        o.used.iter().map(String::as_str).partition(|b| shows.no_boards.contains(b));
    if !used.is_empty() {
        out.push(say!(
            l,
            "此主题包含自定义布局：{}（其中 {} 个动作直接输入布局里写的文字）。",
            "Keyboards of its own in this theme: {} (actions that type text written in them: {}).",
            used.join(", "),
            o.commits
        ));
    }
    if !kept.is_empty() {
        out.push(say!(
            l,
            "主题带的布局跟着主题保存，{keyboard}暂时不用：{}",
            "The theme’s layouts are kept with it; {keyboard} does not use these yet: {}",
            kept.join(", ")
        ));
    }
    if o.ignored > 0 {
        out.push(say!(l, "主题自带的布局里有 {} 处长按、角标、滑动的写法不起作用：0.6.1 起主题只管样子，这些由 按键 → 按键字符和快捷键 管。", "Long-press, corner and swipe settings written in its layouts do nothing ({} of them): from 0.6.1 a theme sets only how keys look; these are set under Keys → Key characters and shortcuts.",
            o.ignored
        ));
    }
    if !o.not_made.is_empty() {
        let names = o.not_made.join(", ");
        out.push(say!(l, "不会使用的布局（读不出、太大、缺键盘必需的键，或不是已有的键盘）：{names}", "Layouts not used (unreadable, too large, missing keys the keyboard needs, or not one of its keyboards): {names}"));
    }
    if o.picture && !shows.picture {
        out.push(say!(
            l,
            "带背景图：{keyboard}不显示背景图，只用主题的颜色和按键样子。",
            "It has a background picture: {keyboard} shows none, only the theme’s colours and the look of its keys."
        ));
    }
    if !o.sounds.is_empty() || o.key_sounds {
        let single = o.key_sounds.then_some(l.of("单个按键", "single keys"));
        let keys = o.sounds.iter().map(|k| sound(l, k)).chain(single).collect::<Vec<_>>().join(l.of("、", ", "));
        out.push(if shows.sounds {
            say!(l, "带按键音：{keys}。", "Key sounds of its own: {keys}.")
        } else {
            say!(
                l,
                "带按键音：{keys}（{keyboard}还不放主题自带的按键音）。",
                "Key sounds of its own: {keys} ({keyboard} does not play a theme’s sounds yet)."
            )
        });
    }
    if o.pet && !shows.pet {
        out.push(say!(l, "带宠物：{keyboard}还不显示宠物。", "It has a pet: {keyboard} does not show pets yet."));
    }
    if o.effects && !shows.effects {
        out.push(say!(
            l,
            "带按键特效：{keyboard}还不显示按键特效。",
            "It has key effects: {keyboard} does not show key effects yet."
        ));
    }
    // ours first: the theme's own may be many
    let mut warnings = Vec::new();
    if !o.low_contrast.is_empty() {
        warnings.push(say!(
            l,
            "按键上的字可能不易看清（{}版）",
            "The keys’ text may be hard to read on them ({} version)",
            versions(l, &o.low_contrast)
        ));
    }
    if !shows.picture && !o.low_unpictured.is_empty() {
        warnings.push(say!(
            l,
            "没有背景图时，按键上的字可能看不清（{}版）",
            "With no background picture, the keys’ text may be hard to read ({} version)",
            versions(l, &o.low_unpictured)
        ));
    }
    if shows.picture && o.drawn_still {
        warnings.push(say!(l, "动态背景图将显示为静态图：不是动画 WebP，或超过 {} MB、边长 {} 像素、{} 帧、每秒 {} 帧", "The animated picture is shown still: it is not an animated WebP, or is over {} MB, {} pixels a side, {} frames or {} frames a second",
            mb(animated_webp::MAX_BYTES),
            animated_webp::MAX_SIDE,
            animated_webp::MAX_FRAMES,
            1000 / animated_webp::MIN_FRAME_MS
        ));
    }
    warnings.extend(o.warnings.iter().cloned());
    if !warnings.is_empty() {
        out.push(say!(l, "注意：{}", "Note:{}", list(l, &warnings)));
    }
    if let Some(notes) = o.notes.as_ref().filter(|n| !n.is_empty()) {
        let checks = Checks::new(APP_VERSION);
        let notes: String = notes.iter().map(|(n, a)| format!("\n· {}", note(l, *n, a, &checks))).collect();
        out.push(say!(
            l,
            "从别的输入法的皮肤转换而来。以下没有转过来：{notes}",
            "Converted from another keyboard’s skin. Not carried over:{notes}"
        ));
    }
    out.join("\n")
}

fn mb(bytes: u64) -> u64 {
    bytes >> 20
}

/// [refused] where the web page that converts an encrypted Sogou skin may be told of.
pub fn refused_with_page(r: &Refused, name: &str) -> String {
    match r {
        Refused::Skin(e) if e.reason == Reason::SogouEncrypted && !cfg!(feature = "sealed-skins") => {
            "这个搜狗皮肤是加密的，这里导入不了。可以先在网页的主题制作页里转成 .theme，再导入".into()
        }
        _ => refused(r, name),
    }
}

/// Why `name` is not imported.
pub fn refused(r: &Refused, name: &str) -> String {
    refused_in(Lang::Chinese, r, name)
}

pub fn refused_in(l: Lang, r: &Refused, name: &str) -> String {
    use Refused::*;
    match r {
        Io(e) => io_in(l, e),
        Name => say!(
            l,
            "只能导入主题文件（.theme）和别的输入法的皮肤（百度 .bds、.bdi、.bda，讯飞 .it，搜狗 .ssf，FlorisBoard .flex，同文 .yaml，以及装着它们的 .zip）：{} 都不是。",
            "Only theme files (.theme) and other keyboards’ skins (Baidu .bds, .bdi, .bda, iFlytek .it, Sogou .ssf, FlorisBoard .flex, Trime .yaml, and a .zip with one of them) can be imported: {} is none of them.",
            if name.is_empty() { l.of("这个文件", "this file") } else { name }
        ),
        Skin(e) => match e.reason {
            Reason::NotZip | Reason::Broken => {
                say!(l, "皮肤文件损坏了，或者不是皮肤", "This skin file is damaged, or it is not a skin")
            }
            // most likely a theme exported under the old name
            Reason::Unknown if names::extension(name) == "zip" => {
                say!(
                    l,
                    "{name} 不是能转换的皮肤。以前导出的 .zip 主题改名成 .theme 就能导入。",
                    "{name} is no skin that can be converted. A theme once exported as .zip can be imported when renamed to .theme."
                )
            }
            Reason::Unknown => say!(
                l,
                "这个文件不是能转换的皮肤：能转换的是百度（.bds、.bdi、.bda）、讯飞（.it）、搜狗手机版（.ssf）的皮肤和 FlorisBoard（.flex）、同文（.yaml）的主题",
                "This file is no skin that can be converted: Baidu’s (.bds, .bdi, .bda), iFlytek’s (.it), Sogou’s phone skins (.ssf), FlorisBoard’s themes (.flex) and Trime’s (.yaml) are"
            ),
            Reason::TooBig => {
                say!(l, "皮肤文件超过 {} MB", "The skin file is over {} MB", mb(limits::MAX_ARCHIVE_BYTES as u64))
            }
            Reason::TooManyFiles => {
                say!(l, "主题里的文件超过 {} 个", "The theme has more than {} files", limits::MAX_ENTRIES)
            }
            Reason::UnpackedTooBig => {
                say!(l, "皮肤里的图片或文件解压后太大", "The skin’s pictures or files are too large unpacked")
            }
            Reason::Encrypted => say!(
                l,
                "皮肤里有加密或用读不了的方式压缩的文件",
                "The skin has files that are encrypted or packed in a way that cannot be read"
            ),
            Reason::UnsafeName => say!(
                l,
                "皮肤里有文件的名字指向皮肤以外的位置：{}",
                "The skin has a file named as a place outside it: {}",
                e.detail
            ),
            Reason::SogouEncrypted if cfg!(feature = "sealed-skins") => say!(
                l,
                "这个搜狗皮肤读不出来（文件可能不完整或是新的格式）",
                "This Sogou skin cannot be read (the file may be incomplete, or of a newer format)"
            ),
            Reason::SogouEncrypted => say!(
                l,
                "这个搜狗皮肤是加密的，导入不了：请换一个皮肤",
                "This Sogou skin is encrypted and cannot be imported: pick another skin"
            ),
            Reason::SogouPc => say!(
                l,
                "这是搜狗电脑版的皮肤：里面没有键盘可以转换",
                "This is a Sogou skin for computers: it has no keyboard to convert"
            ),
            Reason::NoKeyboard => say!(l, "皮肤里没找到键盘", "No keyboard was found in this skin"),
            Reason::Unusable => {
                say!(l, "这个皮肤转换出来的主题不能用", "The theme this skin was converted to cannot be used")
            }
            Reason::Unsupported => say!(
                l,
                "{} 暂不支持导入",
                "{} cannot be imported yet",
                match e.detail.as_str() {
                    format::SHOUXIN => l.of("手心输入法的皮肤", "Shouxin Input skins"),
                    format::GBOARD => l.of("Gboard 的主题", "Gboard themes"),
                    format::CANG => l.of("仓、元书输入法的皮肤", "Hamster (仓) and Yuanshu Input skins"),
                    format::APK => l.of("安装包（APK）里的主题", "Themes inside an app (APK)"),
                    other => other,
                }
            ),
        },
        NotZip => say!(l, "主题文件损坏了，或者不是主题", "This theme file is damaged, or it is not a theme"),
        Entries(n) => say!(l, "主题里的文件超过 {n} 个", "The theme has more than {n} files"),
        FileSize(n) => say!(l, "主题里有文件超过 {} MB", "A file in the theme is over {} MB", mb(*n)),
        TotalSize(n) => say!(l, "主题的文件合计超过 {} MB", "The theme’s files are over {} MB in all", mb(*n)),
        Folder(f) => say!(
            l,
            "主题里有文件夹 {f}：4.0 主题只能有它的文件和 layouts/",
            "The theme has a folder {f}: a theme 4.0 has only its files and layouts/"
        ),
        XmlInFolder => say!(
            l,
            "主题的 theme.xml 要放在压缩包最外层，不能在文件夹里",
            "The theme’s theme.xml must be at the top of the zip, not in a folder"
        ),
        XmlSize(n) => say!(l, "主题的 theme.xml 超过 {} KB", "The theme’s theme.xml is over {} KB", n >> 10),
        Layout(f) => say!(
            l,
            "主题的 layouts/ 里有 {f}，它不是布局（.xml）",
            "The theme’s layouts/ has {f}, which is no layout (.xml)"
        ),
        LayoutSize(n) => say!(l, "主题的某个布局超过 {} KB", "A layout of the theme is over {} KB", n >> 10),
        Font(f) => say!(l, "字体文件读不了：{f}", "The font file cannot be read: {f}"),
        NameTaken => say!(l, "主题名称与内置主题冲突", "The theme’s name is that of a built-in theme"),
        ThemeName(n) => say!(l, "{n} 不能用作这里的主题名", "{n} cannot be a theme’s name here"),
        TooMany(n) => {
            say!(l, "已经有 {n} 个主题包了：先删掉一个再导入", "There are already {n} theme packs: delete one first")
        }
        Theme(f) => match f {
            ThemeFault::Io(e) => io_in(l, e),
            ThemeFault::Newer(Some(v)) => say!(
                l,
                "这个主题需要本输入法 {v} 或更新的版本：更新后才能用",
                "This theme needs version {v} of this input method or newer: update it to use the theme"
            ),
            ThemeFault::Newer(None) => say!(
                l,
                "这个主题是更新版本的幽默输入法做的，更新输入法后才能用",
                "This theme was made by a newer version of Youmo IME: update it to use the theme"
            ),
            ThemeFault::NoXml => say!(
                l,
                "主题里没有 theme.xml。旧格式的主题要先在能读它的幽默输入法里导入、再导出，才能在这里用",
                "The theme has no theme.xml. One of the old format must first be imported and exported again by a Youmo IME that reads it"
            ),
            ThemeFault::Unread(p) => {
                say!(
                    l,
                    "主题的 theme.xml 读不了：\n{}",
                    "The theme’s theme.xml cannot be read:\n{}",
                    p.iter().take(LISTED).cloned().collect::<Vec<_>>().join("\n")
                )
            }
            ThemeFault::Missing(f) => {
                say!(l, "主题缺少它用到的文件：{f}", "The theme names a file it does not have: {f}")
            }
            ThemeFault::TooManyLayouts(n) => say!(l, "主题的布局超过 {n} 个", "The theme has more than {n} layouts"),
            ThemeFault::Blank(k) if *k == Blank::too_many().to_string() => {
                say!(
                    l,
                    "主题给键设的场景组合太多，没法逐一检查 Shift、退格、空格和回车会不会成空白键",
                    "The theme styles its keys in too many scenes together to check that Shift, Backspace, Space and Return stay visible"
                )
            }
            ThemeFault::Blank(k) => say!(
                l,
                "主题让 Shift、退格、空格或回车成了空白键（{k}：字藏了，键面又不是图片）",
                "The theme leaves Shift, Backspace, Space or Return blank ({k}: its label hidden and its face no image)"
            ),
            ThemeFault::Image(f) => say!(l, "主题里的图片读不了：{f}", "The theme’s image cannot be read: {f}"),
            ThemeFault::Size { file, side: 0, bytes } => {
                say!(l, "主题里的 {file} 超过 {} KB", "{file} in the theme is over {} KB", bytes >> 10)
            }
            ThemeFault::Size { file, side, bytes } => {
                say!(
                    l,
                    "主题里的图片 {file} 太大：边长最多 {side} 像素，文件最多 {} KB",
                    "The theme’s image {file} is too large: at most {side} pixels a side, and {} KB",
                    bytes >> 10
                )
            }
            ThemeFault::Icon { file, why } => say!(
                l,
                "主题的图标、贴纸或特效图片不合格（{file}）：{why}",
                "An icon, sticker or effect picture of the theme is not taken ({file}): {why}"
            ),
            ThemeFault::Sound { file, why } => {
                say!(
                    l,
                    "主题的按键音不合格（要 Ogg Vorbis、8/16 位 PCM 的 WAV 或 MP3，不超过 1 秒）：{file} {why}",
                    "A key sound of the theme is not taken (Ogg Vorbis, 8/16-bit PCM WAV or MP3, at most 1 s): {file} {why}"
                )
            }
            ThemeFault::Sounds(Over::Files) => {
                say!(l, "主题的按键音文件超过 {MAX_FILES} 个", "The theme has over {MAX_FILES} key sound files")
            }
            ThemeFault::Sounds(Over::Decoded) => say!(
                l,
                "主题的按键音太大：解码后加起来超过 {} MB",
                "The theme’s key sounds are too long together: over {} MB once decoded",
                MAX_DECODED >> 20
            ),
            ThemeFault::Pet { file, why } => {
                say!(l, "主题的宠物图片不合格（{file}）：{why}", "The theme’s pet picture is not taken ({file}): {why}")
            }
        },
    }
}

fn note(l: Lang, n: SkinNote, args: &[String], checks: &Checks) -> String {
    let name = |id: &str| checks.sources().layout(id).map_or(id.to_string(), |b| b.name.clone());
    let boards = || args.iter().map(|a| name(a)).collect::<Vec<_>>().join(l.of("、", ", "));
    let count = args.first().and_then(|a| a.parse::<u32>().ok());
    match n {
        SkinNote::Layout => say!(
            l,
            "按键的位置和大小（用本输入法自己的布局）",
            "The positions and sizes of its keys: the input method’s own layouts are used"
        ),
        SkinNote::LayoutSome => {
            say!(
                l,
                "部分键盘的按键位置（{}：皮肤里的键和本输入法的对不上，或排不下）",
                "The positions of keys on some keyboards ({}: the skin’s keys do not match its own, or do not fit)",
                boards()
            )
        }
        SkinNote::LayoutExtra => say!(
            l,
            "皮肤里有、本输入法没有的键（{}：数字行、工具栏等）",
            "The skin’s keys the input method does not have ({}: a number row, a toolbar and the like)",
            boards()
        ),
        SkinNote::LayoutLacks => {
            let mut lacking: Vec<String> = Vec::new();
            for a in args {
                let board = name(a.split('\t').next().unwrap_or_default());
                if !lacking.contains(&board) {
                    lacking.push(board);
                }
            }
            say!(
                l,
                "{}里皮肤没画的键，布局里也没放",
                "Keys the skin does not draw are left out of the layouts too ({})",
                lacking.join(l.of("、", ", "))
            )
        }
        SkinNote::Decoration => say!(l, "盖在键盘上的装饰图", "Pictures laid over the keyboard"),
        SkinNote::Animation => {
            say!(l, "按键动画里缩放、下沉以外的部分", "Key animations other than growing and sinking")
        }
        SkinNote::KeyboardAnimation => say!(l, "键盘出现时的动画", "The keyboard’s animation as it appears"),
        SkinNote::FrameAnimation => say!(l, "帧动画、GIF、Lottie 和视频", "Frame animations, GIFs, Lottie and videos"),
        SkinNote::TextSize => {
            say!(l, "单个按键的字号（已就近调整）", "Text sizes of single keys (the nearest one was used)")
        }
        SkinNote::Font => say!(
            l,
            "字体（只有字体名、没有字体文件，或字体文件读不出、太大）",
            "Its font (a font named with no font file, or a font file that does not open or is too large)"
        ),
        SkinNote::ToolbarIcons => {
            count.map_or(say!(l, "部分工具栏和候选栏的图标", "Some toolbar and candidate bar icons"), |c| {
                say!(
                    l,
                    "部分工具栏和候选栏的图标（{c} 个没对上）",
                    "Some toolbar and candidate bar icons ({c} not matched)"
                )
            })
        }
        SkinNote::KeyIcons => say!(
            l,
            "部分按键图标（读不出或太大，用了本输入法自带的）",
            "Some key icons (unreadable or too large: the input method’s own are used)"
        ),
        SkinNote::LetterImages => {
            say!(l, "部分画成图片的字母（只取了颜色）", "Some letters drawn as pictures (only their colour is used)")
        }
        SkinNote::Sound => {
            say!(l, "格式或长度不合要求的按键音", "A key sound of a format or length a theme does not take")
        }
        SkinNote::DarkPicture => say!(
            l,
            "深色版的背景图（太大或读不出，深色版用它的颜色）",
            "The dark version’s background picture (too large or unreadable: the dark version uses its colour)"
        ),
        SkinNote::NoDark => say!(
            l,
            "深色版（皮肤只有一套，深色版用它的颜色）",
            "A dark version (the skin has one look: the dark version uses its colours)"
        ),
        SkinNote::MorePeriods => {
            say!(l, "白天、夜间以外其他时段的样子", "Looks for times of day other than day and night")
        }
        SkinNote::Images => say!(
            l,
            "读不出、过大或文件里没有的图片",
            "Images that could not be read, were too large or are missing from the file"
        ),
        SkinNote::Includes => count.map_or(
            say!(
                l,
                "引用了同文自带或包里没有的配置",
                "Settings taken from Trime’s own files or from files not in the package"
            ),
            |c| {
                say!(
                    l,
                    "引用了同文自带或包里没有的配置（{c} 处）",
                    "Settings taken from Trime’s own files or from files not in the package ({c} of them)"
                )
            },
        ),
        SkinNote::MoreThemes => say!(
            l,
            "文件里其他的主题和配色（只取一套浅色、一套深色）",
            "The file’s other themes and colour schemes: one light and one dark are taken"
        ),
        SkinNote::Panels => say!(
            l,
            "本输入法自己画的面板的样子（剪贴板、表情、单手和悬浮模式）",
            "The looks of panels the input method draws its own way (clipboard, emoji, one-handed and floating modes)"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_and_a_long_line_are_cut() {
        assert_eq!(cut("短"), "短");
        assert_eq!(cut(&"长".repeat(81)), "长".repeat(80) + "…");
        let many: Vec<String> = (0..7).map(|i| i.to_string()).collect();
        assert_eq!(list(Lang::Chinese, &many), "\n· 0\n· 1\n· 2\n· 3\n· 4\n· 还有 2 条");
    }
}
