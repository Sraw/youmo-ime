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
    // the path is the app's own, of no use to the user; a theme's own file gone is named by the theme (store::lacking)
    match e.get_ref() {
        Some(file) if e.kind() == io::ErrorKind::NotFound => format!("主题缺了文件：{file}"),
        _ if youmo_backup::full(e) => "存储空间不够".into(),
        _ => format!("读写失败（{:?}）", e.kind()),
    }
}

fn cut(s: &str) -> String {
    let mut out: String = s.chars().take(LINE).collect();
    if out.len() < s.len() {
        out.push('…');
    }
    out
}

fn list(lines: &[String]) -> String {
    let mut out: String = lines.iter().take(LISTED).map(|l| format!("\n· {}", cut(l))).collect();
    if lines.len() > LISTED {
        out += &format!("\n· 还有 {} 条", lines.len() - LISTED);
    }
    out
}

/// Author, version, licence and format, a line each.
pub fn info(theme: &Theme) -> String {
    let meta = theme.meta.as_ref();
    let line = |label: &str, v: Option<&String>| v.map(|v| format!("{label}：{}", cut(v)));
    let format = match meta.and_then(|m| m.min_app.as_ref()).filter(|v| reader::newer(v, "0.6.0")) {
        Some(v) => format!("主题格式 {}，需要 {} 或更新的版本", theme.version, cut(v)),
        None => format!("主题格式 {}", theme.version),
    };
    let lines = [
        line("作者", meta.and_then(|m| m.author.as_ref())),
        line("版本", meta.and_then(|m| m.version.as_ref())),
        line("许可", meta.and_then(|m| m.license.as_ref())),
        Some(format),
    ];
    lines.into_iter().flatten().collect::<Vec<_>>().join("\n")
}

fn versions(dark: &[bool]) -> String {
    dark.iter().map(|d| if *d { "深色" } else { "浅色" }).collect::<Vec<_>>().join("和")
}

fn sound(k: &SoundKey) -> &'static str {
    match k {
        SoundKey::Letter => "字母键",
        SoundKey::Function => "功能键",
        SoundKey::Space => "空格",
        SoundKey::Enter => "回车",
        SoundKey::Backspace => "退格",
    }
}

/// What the import of `o` asks with.
pub fn confirm(o: &Opened, shows: &Shows) -> String {
    let keyboard = shows.keyboard;
    let mut out = vec![o.info.clone()];
    if o.replaces {
        out.push("会替换你已有的同名主题。".into());
    }
    if !o.made.is_empty() {
        let names = o.made.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join("、");
        out.push(if o.notes.is_some() {
            format!(
                "这个皮肤带 {} 块键位：{names}。勾上「一起导入」，导入后放进 外观 → 布局，要用时点它 → 用在…。",
                o.made.len()
            )
        } else {
            format!("这个主题带 {} 个布局：{names}，导入后在 外观 → 布局 里，要用时点它 → 用在…。", o.made.len())
        });
        let commits: usize = o.made.iter().map(|m| m.commits).sum();
        if commits > 0 {
            out.push(format!("其中 {commits} 个动作直接输入布局里写的文字。"));
        }
        // a skin's are said with why, in its notes
        if o.notes.is_none() {
            let lacking = o.made.iter().filter(|m| m.lacks > 0);
            out.extend(lacking.map(|m| format!("{} 缺 {} 样键（在 外观 → 布局 里照样能用）。", m.name, m.lacks)));
        }
        let replaced = o.made.iter().filter(|m| m.replaces);
        out.extend(replaced.map(|m| format!("替换已有的『{}』（这个主题上次导入时做的，之后没改过）。", m.name)));
        if o.no_room > 0 {
            out.push(format!("外观 → 布局 已满（{MAX_USER_LAYOUTS} 个）：其中 {} 个放不进去。", o.no_room));
        }
    } else if !o.layouts.is_empty() && o.not_made.is_empty() && o.used.is_empty() {
        out.push(format!("主题带的布局跟着主题保存，{keyboard}暂时不用。"));
    }
    let (kept, used): (Vec<&str>, Vec<&str>) =
        o.used.iter().map(String::as_str).partition(|b| shows.no_boards.contains(b));
    if !used.is_empty() {
        out.push(format!(
            "此主题包含自定义布局：{}（其中 {} 个动作直接输入布局里写的文字）。",
            used.join(", "),
            o.commits
        ));
    }
    if !kept.is_empty() {
        out.push(format!("主题带的布局跟着主题保存，{keyboard}暂时不用：{}", kept.join(", ")));
    }
    if o.ignored > 0 {
        out.push(format!(
            "主题自带的布局里有 {} 处长按、角标、滑动的写法不起作用：0.6.1 起主题只管样子，这些由 按键 → 按键字符和快捷键 管。",
            o.ignored
        ));
    }
    if !o.not_made.is_empty() {
        let names = o.not_made.join(", ");
        out.push(format!("不会使用的布局（读不出、太大、缺键盘必需的键，或不是已有的键盘）：{names}"));
    }
    if o.picture && !shows.picture {
        out.push(format!("带背景图：{keyboard}不显示背景图，只用主题的颜色和按键样子。"));
    }
    if !o.sounds.is_empty() || o.key_sounds {
        let single = o.key_sounds.then_some("单个按键");
        let keys = o.sounds.iter().map(sound).chain(single).collect::<Vec<_>>().join("、");
        out.push(if shows.sounds {
            format!("带按键音：{keys}。")
        } else {
            format!("带按键音：{keys}（{keyboard}还不放主题自带的按键音）。")
        });
    }
    if o.pet && !shows.pet {
        out.push(format!("带宠物：{keyboard}还不显示宠物。"));
    }
    if o.effects && !shows.effects {
        out.push(format!("带按键特效：{keyboard}还不显示按键特效。"));
    }
    // ours first: the theme's own may be many
    let mut warnings = Vec::new();
    if !o.low_contrast.is_empty() {
        warnings.push(format!("按键上的字可能不易看清（{}版）", versions(&o.low_contrast)));
    }
    if !shows.picture && !o.low_unpictured.is_empty() {
        warnings.push(format!("没有背景图时，按键上的字可能看不清（{}版）", versions(&o.low_unpictured)));
    }
    if shows.picture && o.drawn_still {
        warnings.push(format!(
            "动态背景图将显示为静态图：不是动画 WebP，或超过 {} MB、边长 {} 像素、{} 帧、每秒 {} 帧",
            mb(animated_webp::MAX_BYTES),
            animated_webp::MAX_SIDE,
            animated_webp::MAX_FRAMES,
            1000 / animated_webp::MIN_FRAME_MS
        ));
    }
    warnings.extend(o.warnings.iter().cloned());
    if !warnings.is_empty() {
        out.push(format!("注意：{}", list(&warnings)));
    }
    if let Some(notes) = o.notes.as_ref().filter(|n| !n.is_empty()) {
        let checks = Checks::new(APP_VERSION);
        let notes: String = notes.iter().map(|(n, a)| format!("\n· {}", note(*n, a, &checks))).collect();
        out.push(format!("从别的输入法的皮肤转换而来。以下没有转过来：{notes}"));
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
    use Refused::*;
    match r {
        Io(e) => io(e),
        Name => format!(
            "只能导入主题文件（.theme）和别的输入法的皮肤（百度 .bds、.bdi、.bda，讯飞 .it，搜狗 .ssf，FlorisBoard .flex，同文 .yaml，以及装着它们的 .zip）：{} 都不是。",
            if name.is_empty() { "这个文件" } else { name }
        ),
        Skin(e) => match e.reason {
            Reason::NotZip | Reason::Broken => "皮肤文件损坏了，或者不是皮肤".into(),
            // most likely a theme exported under the old name
            Reason::Unknown if names::extension(name) == "zip" => {
                format!("{name} 不是能转换的皮肤。以前导出的 .zip 主题改名成 .theme 就能导入。")
            }
            Reason::Unknown => "这个文件不是能转换的皮肤：能转换的是百度（.bds、.bdi、.bda）、讯飞（.it）、搜狗手机版（.ssf）的皮肤和 FlorisBoard（.flex）、同文（.yaml）的主题".into(),
            Reason::TooBig => format!("皮肤文件超过 {} MB", mb(limits::MAX_ARCHIVE_BYTES as u64)),
            Reason::TooManyFiles => format!("主题里的文件超过 {} 个", limits::MAX_ENTRIES),
            Reason::UnpackedTooBig => "皮肤里的图片或文件解压后太大".into(),
            Reason::Encrypted => "皮肤里有加密或用读不了的方式压缩的文件".into(),
            Reason::UnsafeName => format!("皮肤里有文件的名字指向皮肤以外的位置：{}", e.detail),
            Reason::SogouEncrypted if cfg!(feature = "sealed-skins") => "这个搜狗皮肤读不出来（文件可能不完整或是新的格式）".into(),
            Reason::SogouEncrypted => "这个搜狗皮肤是加密的，导入不了：请换一个皮肤".into(),
            Reason::SogouPc => "这是搜狗电脑版的皮肤：里面没有键盘可以转换".into(),
            Reason::NoKeyboard => "皮肤里没找到键盘".into(),
            Reason::Unusable => "这个皮肤转换出来的主题不能用".into(),
            Reason::Unsupported => format!(
                "{} 暂不支持导入",
                match e.detail.as_str() {
                    format::SHOUXIN => "手心输入法的皮肤",
                    format::GBOARD => "Gboard 的主题",
                    format::CANG => "仓、元书输入法的皮肤",
                    format::APK => "安装包（APK）里的主题",
                    other => other,
                }
            ),
        },
        NotZip => "主题文件损坏了，或者不是主题".into(),
        Entries(n) => format!("主题里的文件超过 {n} 个"),
        FileSize(n) => format!("主题里有文件超过 {} MB", mb(*n)),
        TotalSize(n) => format!("主题的文件合计超过 {} MB", mb(*n)),
        Folder(f) => format!("主题里有文件夹 {f}：4.0 主题只能有它的文件和 layouts/"),
        XmlInFolder => "主题的 theme.xml 要放在压缩包最外层，不能在文件夹里".into(),
        XmlSize(n) => format!("主题的 theme.xml 超过 {} KB", n >> 10),
        Layout(f) => format!("主题的 layouts/ 里有 {f}，它不是布局（.xml）"),
        LayoutSize(n) => format!("主题的某个布局超过 {} KB", n >> 10),
        Font(f) => format!("字体文件读不了：{f}"),
        NameTaken => "主题名称与内置主题冲突".into(),
        ThemeName(n) => format!("{n} 不能用作这里的主题名"),
        TooMany(n) => format!("已经有 {n} 个主题包了：先删掉一个再导入"),
        Theme(f) => match f {
            ThemeFault::Io(e) => io(e),
            ThemeFault::Newer(Some(v)) => format!("这个主题需要本输入法 {v} 或更新的版本：更新后才能用"),
            ThemeFault::Newer(None) => "这个主题是更新版本的幽默输入法做的，更新输入法后才能用".into(),
            ThemeFault::NoXml => "主题里没有 theme.xml。旧格式的主题要先在能读它的幽默输入法里导入、再导出，才能在这里用".into(),
            ThemeFault::Unread(p) => {
                format!("主题的 theme.xml 读不了：\n{}", p.iter().take(LISTED).cloned().collect::<Vec<_>>().join("\n"))
            }
            ThemeFault::Missing(f) => format!("主题缺少它用到的文件：{f}"),
            ThemeFault::TooManyLayouts(n) => format!("主题的布局超过 {n} 个"),
            ThemeFault::Blank(k) if *k == Blank::too_many().to_string() => {
                "主题给键设的场景组合太多，没法逐一检查 Shift、退格、空格和回车会不会成空白键".into()
            }
            ThemeFault::Blank(k) => format!("主题让 Shift、退格、空格或回车成了空白键（{k}：字藏了，键面又不是图片）"),
            ThemeFault::Image(f) => format!("主题里的图片读不了：{f}"),
            ThemeFault::Size { file, side: 0, bytes } => format!("主题里的 {file} 超过 {} KB", bytes >> 10),
            ThemeFault::Size { file, side, bytes } => {
                format!("主题里的图片 {file} 太大：边长最多 {side} 像素，文件最多 {} KB", bytes >> 10)
            }
            ThemeFault::Icon { file, why } => format!("主题的图标、贴纸或特效图片不合格（{file}）：{why}"),
            ThemeFault::Sound { file, why } => {
                format!("主题的按键音不合格（要 Ogg Vorbis、8/16 位 PCM 的 WAV 或 MP3，不超过 1 秒）：{file} {why}")
            }
            ThemeFault::Sounds(Over::Files) => format!("主题的按键音文件超过 {MAX_FILES} 个"),
            ThemeFault::Sounds(Over::Decoded) => format!("主题的按键音太大：解码后加起来超过 {} MB", MAX_DECODED >> 20),
            ThemeFault::Pet { file, why } => format!("主题的宠物图片不合格（{file}）：{why}"),
        },
    }
}

fn note(n: SkinNote, args: &[String], checks: &Checks) -> String {
    let name = |id: &str| checks.sources().layout(id).map_or(id.to_string(), |l| l.name.clone());
    let boards = || args.iter().map(|a| name(a)).collect::<Vec<_>>().join("、");
    let count = args.first().and_then(|a| a.parse::<u32>().ok());
    match n {
        SkinNote::Layout => "按键的位置和大小（用本输入法自己的布局）".into(),
        SkinNote::LayoutSome => {
            format!("部分键盘的按键位置（{}：皮肤里的键和本输入法的对不上，或排不下）", boards())
        }
        SkinNote::LayoutExtra => format!("皮肤里有、本输入法没有的键（{}：数字行、工具栏等）", boards()),
        SkinNote::LayoutLacks => {
            let mut lacking: Vec<String> = Vec::new();
            for a in args {
                let board = name(a.split('\t').next().unwrap_or_default());
                if !lacking.contains(&board) {
                    lacking.push(board);
                }
            }
            format!("{}里皮肤没画的键，布局里也没放", lacking.join("、"))
        }
        SkinNote::Decoration => "盖在键盘上的装饰图".into(),
        SkinNote::Animation => "按键动画里缩放、下沉以外的部分".into(),
        SkinNote::KeyboardAnimation => "键盘出现时的动画".into(),
        SkinNote::FrameAnimation => "帧动画、GIF、Lottie 和视频".into(),
        SkinNote::TextSize => "单个按键的字号（已就近调整）".into(),
        SkinNote::Font => "字体（只有字体名、没有字体文件，或字体文件读不出、太大）".into(),
        SkinNote::ToolbarIcons => count.map_or("部分工具栏和候选栏的图标".into(), |c| {
            format!("部分工具栏和候选栏的图标（{c} 个没对上）")
        }),
        SkinNote::KeyIcons => "部分按键图标（读不出或太大，用了本输入法自带的）".into(),
        SkinNote::LetterImages => "部分画成图片的字母（只取了颜色）".into(),
        SkinNote::Sound => "格式或长度不合要求的按键音".into(),
        SkinNote::DarkPicture => "深色版的背景图（太大或读不出，深色版用它的颜色）".into(),
        SkinNote::NoDark => "深色版（皮肤只有一套，深色版用它的颜色）".into(),
        SkinNote::MorePeriods => "白天、夜间以外其他时段的样子".into(),
        SkinNote::Images => "读不出、过大或文件里没有的图片".into(),
        SkinNote::Includes => count.map_or("引用了同文自带或包里没有的配置".into(), |c| {
            format!("引用了同文自带或包里没有的配置（{c} 处）")
        }),
        SkinNote::MoreThemes => "文件里其他的主题和配色（只取一套浅色、一套深色）".into(),
        SkinNote::Panels => "本输入法自己画的面板的样子（剪贴板、表情、单手和悬浮模式）".into(),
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
        assert_eq!(list(&many), "\n· 0\n· 1\n· 2\n· 3\n· 4\n· 还有 2 条");
    }
}
