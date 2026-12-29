//! The Scene for ArkTS: youmo-scene's `wire`, the same bytes the Android painter reads, with N-API's shapes in and out
//! (`ohos` exports them). Plain Rust, so the host's tests run it.
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};
use youmo_board::motion::Settings;
use youmo_board::popup_motion::{self, Moves, Popup};
use youmo_board::shortcut::KeyCommand;
use youmo_scene::engine::measure::TextMetrics;
use youmo_scene::shape::Rect;
use youmo_scene::theme::Argb;
use youmo_scene::theme::animated_webp;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::wire::{self, LayoutText, Sizes, ThemeText};
use youmo_typist::typist::{self, Level};

/// A text measured by ArkTS: `TextMeasurer.measure` with its letter spacing (0: none) and the answer, one of a
/// batch told at once.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct SceneSize {
    pub text: String,
    pub font: String,
    pub weight: i32,
    pub size: f64,
    pub letter_spacing: f64,
    pub advance: f64,
    pub ink_left: f64,
    pub ink_top: f64,
    pub ink_right: f64,
    pub ink_bottom: f64,
    pub top: f64,
    pub bottom: f64,
}

/// [system_light], [system_dark]: the system's colours by name, as ARGB.
pub fn theme(
    text: String,
    dark: bool,
    system_light: HashMap<String, i32>,
    system_dark: HashMap<String, i32>,
    files_in: Option<String>,
) -> ThemeText {
    let colors = |m: HashMap<String, i32>| m.into_iter().map(|(k, v)| (k, Argb(v))).collect();
    ThemeText::new(text, dark, SystemColors { light: colors(system_light), dark: colors(system_dark) }, files_in)
}

pub fn tell(sizes: &Sizes, batch: Vec<SceneSize>) {
    sizes.tell(batch.into_iter().map(|s| {
        let m = TextMetrics {
            advance: s.advance,
            ink: Rect::new(s.ink_left, s.ink_top, s.ink_right, s.ink_bottom),
            top: s.top,
            bottom: s.bottom,
        };
        ((s.text, s.font, s.weight, s.size, s.letter_spacing), m)
    }));
}

static PANICS: AtomicU32 = AtomicU32::new(0);

thread_local! {
    // the last panic's place and backtrace on this thread, as the hook saw it, for [said] to log
    static LAST: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// The scene calls that panicked so far, caught and answered as refusals, as Android's `scene_panics`.
pub fn panics() -> u32 {
    PANICS.load(Ordering::Relaxed)
}

// as the Android binding's error::hook_panics: the place and trace kept for the catch, the hook before still told
fn hook_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let place = info.location().map_or_else(|| "?".to_string(), |l| format!("{}:{}", l.file(), l.line()));
            let trace = std::backtrace::Backtrace::force_capture();
            let _ = LAST.try_with(|l| *l.borrow_mut() = Some((place, format!("{info}\n{trace}"))));
            before(info);
        }));
    });
}

// counted and logged with its place (public: a source line, never typed text) and trace, as the other doors' are
fn said(payload: &(dyn Any + Send)) -> String {
    PANICS.fetch_add(1, Ordering::Relaxed);
    let message = match (payload.downcast_ref::<&str>(), payload.downcast_ref::<String>()) {
        (Some(s), _) => s.to_string(),
        (_, Some(s)) => s.clone(),
        _ => "a panic".to_string(),
    };
    let (place, trace) = LAST.try_with(|l| l.borrow_mut().take()).ok().flatten().unwrap_or_default();
    typist::to_sink(Level::Error, &format!("scene panic at {place}"), &format!("{message}\n{trace}"));
    message
}

/// `wire::build`: the scene's bytes, the problems that refused it, or the texts to be told first.
pub fn build(theme: &ThemeText, layout: &LayoutText, env: &str, sizes: &Sizes) -> Vec<u8> {
    hook_panics();
    wire::build(theme, layout, env, sizes, &said)
}

/// The theme's fonts by name, each a file in its `files_in`.
pub fn fonts(theme: &ThemeText) -> HashMap<String, String> {
    wire::theme_files(theme).0.into_iter().collect()
}

/// The theme's icons by name, each a file in its `files_in`.
pub fn icons(theme: &ThemeText) -> HashMap<String, String> {
    wire::theme_files(theme).1.into_iter().collect()
}

/// The theme's colours by name as 0xAARRGGBB, for the panels and bar a host draws itself.
pub fn colors(theme: &ThemeText) -> HashMap<String, u32> {
    wire::theme_colors(theme).into_iter().map(|(name, c)| (name, c.0 as u32)).collect()
}

/// The theme's picture for this light or dark: its portrait and landscape cuts' files, blur in dp, brightness in %.
pub fn picture(theme: &ThemeText) -> Option<(Option<String>, Option<String>, f64, f64)> {
    let cut = |cuts: &[(String, String)], o: &str| cuts.iter().find(|(k, _)| k == o).map(|(_, f)| f.clone());
    wire::theme_picture(theme).map(|p| (cut(&p.cuts, "portrait"), cut(&p.cuts, "landscape"), p.blur_dp, p.brightness))
}

/// The animated file that picture is cut from, where the theme has it move.
pub fn moving_picture(theme: &ThemeText) -> Option<String> {
    wire::theme_picture(theme).filter(|p| p.animated).map(|p| p.src)
}

pub fn moving_frames(file: &str) -> Option<animated_webp::Header> {
    animated_webp::plays(&mut std::fs::File::open(file).ok()?)
}

/// The bar's own ground, as Android's SceneBar.background: a colour, or the picture's part under it (blur in dp,
/// brightness in %, a colour over it, the colour without the picture); none where the keyboard's shows through.
#[derive(Debug, PartialEq)]
pub enum BarBase {
    Solid(u32),
    Picture { blur_dp: f64, brightness: f64, over: Option<u32>, fallback: u32 },
}

/// Handwriting on the keys drawn: its ink, and the alpha of what is on the keys under it.
pub fn written(theme: &ThemeText, scenes: Vec<String>) -> Option<(u32, f64, f64)> {
    let (color, width_dp) = wire::theme_ink(theme, &scenes.into_iter().collect())?;
    Some((color.0 as u32, width_dp, youmo_scene::engine::written_keys::LETTERS_FADED))
}

/// [scenes]: the window's (compact, landscape, floating, one-handed, split, flat); `dark` comes from the theme.
pub fn bar_base(theme: &ThemeText, scenes: Vec<String>) -> Option<BarBase> {
    use youmo_scene::engine::bar_look::Base;
    wire::theme_bar_base(theme, &scenes.into_iter().collect()).map(|b| match b {
        Base::Solid(c) => BarBase::Solid(c.0 as u32),
        Base::Picture { blur_dp, brightness, over, fallback } => {
            BarBase::Picture { blur_dp, brightness, over: over.map(|c| c.0 as u32), fallback: fallback.0 as u32 }
        }
    })
}

/// A named key's built-in long-press list: its items' texts and how each types (`key`, `as-is`, `keypad:<digit>`,
/// `action:<name>`), how many are its row, and the first (swiped, and in focus as the list opens; -1: none).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct KeyList {
    pub name: String,
    pub items: Vec<String>,
    pub commits: Vec<String>,
    pub row: i32,
    pub first: i32,
    pub focus: i32,
    /// By item, the text of variables it was filled in from ("": none); none where no item has any.
    pub templates: Option<Vec<String>>,
    /// Its popup is centred ([PopupKeys](crate::popups_door::PopupKeys)); none: no.
    pub centred: Option<bool>,
}

pub(crate) fn commit_name(commit: &youmo_scene::keys::Commit) -> String {
    use youmo_scene::keys::Commit;
    match commit {
        Commit::AsKey => "key".to_string(),
        Commit::AsIs => "as-is".to_string(),
        Commit::Keypad(d) => format!("keypad:{d}"),
        Commit::Action(a) => format!("action:{a}"),
    }
}

pub fn key_lists(layout: &LayoutText, caps: bool, semicolon: bool) -> Vec<KeyList> {
    wire::key_lists_of(layout, caps, semicolon, false)
        .into_iter()
        .map(|(name, l)| {
            let items = l.items();
            let first = l.first.as_ref().and_then(|f| items.iter().position(|i| i == f)).map_or(-1, |i| i as i32);
            let centred = youmo_scene::keys::nine_one::is(&youmo_scene::keys::KeyId::of(&name)).then_some(true);
            KeyList {
                name,
                commits: items.iter().map(|i| commit_name(&i.commit)).collect(),
                items: items.into_iter().map(|i| i.text).collect(),
                row: l.row.len() as i32,
                first,
                focus: l.focus,
                templates: None,
                centred,
            }
        })
        .collect()
}

/// What a swipe does here: IME Kit undoes nothing (its ExtendAction is select all, cut, copy and paste).
pub const DONE: [KeyCommand; 67] = [
    KeyCommand::SelectAll,
    KeyCommand::Copy,
    KeyCommand::Cut,
    KeyCommand::Paste,
    KeyCommand::Clear,
    KeyCommand::Restore,
    KeyCommand::RepeatCommit,
    KeyCommand::CursorLeft,
    KeyCommand::CursorRight,
    KeyCommand::CursorUp,
    KeyCommand::CursorDown,
    KeyCommand::FieldStart,
    KeyCommand::FieldEnd,
    KeyCommand::SelectToStart,
    KeyCommand::SelectToEnd,
    KeyCommand::EditMenu,
    KeyCommand::SwipeSelect,
    KeyCommand::SwitchInputMethod,
    KeyCommand::ChooseInputMethod,
    KeyCommand::Panel,
    KeyCommand::Clipboard,
    KeyCommand::QuickInput,
    KeyCommand::Emoji,
    KeyCommand::Voice,
    KeyCommand::HideKeyboard,
    KeyCommand::Symbols,
    KeyCommand::NumberPad,
    KeyCommand::Chaizi,
    KeyCommand::TradSimp,
    KeyCommand::FullWidth,
    KeyCommand::Punctuation,
    KeyCommand::CandidateReading,
    KeyCommand::Handwriting,
    KeyCommand::Floating,
    KeyCommand::ChooseKeyboard,
    KeyCommand::StrokeHeng,
    KeyCommand::StrokeShu,
    KeyCommand::StrokePie,
    KeyCommand::StrokeDian,
    KeyCommand::StrokeZhe,
    KeyCommand::FilterKind,
    KeyCommand::Singles,
    KeyCommand::Tone1,
    KeyCommand::Tone2,
    KeyCommand::Tone3,
    KeyCommand::Tone4,
    KeyCommand::Toolbar,
    KeyCommand::Candidate2,
    KeyCommand::Candidate3,
    KeyCommand::NewLine,
    KeyCommand::DeleteWord,
    KeyCommand::Kaomoji,
    KeyCommand::ClipboardFavorites,
    KeyCommand::SwitchLanguage,
    KeyCommand::ImPinyin,
    KeyCommand::ImShuangpin,
    KeyCommand::ImWubi,
    KeyCommand::ImCangjie,
    KeyCommand::ImZiranma,
    KeyCommand::ImErbi,
    KeyCommand::ImWubiPinyin,
    KeyCommand::ImStroke,
    KeyCommand::ImEnglish,
    KeyCommand::OneHanded,
    KeyCommand::KeySound,
    KeyCommand::KeyVibration,
    KeyCommand::VoiceBoard,
];

/// Those of `commands` [DONE] here, and the one `stored`: another platform's is kept, and shown as what it is.
pub fn offered_here(commands: impl IntoIterator<Item = KeyCommand>, stored: Option<&str>) -> Vec<String> {
    let commands = commands.into_iter().filter(|c| DONE.contains(c) || Some(c.key()) == stored);
    commands.map(|c| c.key().to_string()).collect()
}

/// `youmo_backup::undone` by what this keyboard does; `buttons`: the bar's here.
pub fn undone_here(settings: &str, from: &str, layouts: &std::path::Path, buttons: &[String]) -> youmo_backup::Undone {
    youmo_backup::undone(settings, from, layouts, &youmo_backup::Does { commands: &DONE, buttons })
}

/// `wire::popup`: the popup's scene or numbers, the problems that refused it, or the texts to be told first.
pub fn popup(theme: &ThemeText, env: &str, sizes: &Sizes, ask: wire::PopupAsk) -> Vec<u8> {
    hook_panics();
    wire::popup(theme, env, sizes, ask, &said)
}

/// How a popup comes and goes: the theme's way where `themes` lets it play, else the app's own unless `still`.
pub fn popup_moves(theme: &ThemeText, env: &str, widget: &str, since: i64, themes: bool, still: bool) -> Moves {
    hook_panics();
    let Some(popup) = Popup::of(widget) else { return Moves::default() };
    let motion = themes.then(|| wire::popup_motion(theme, env, widget, &said)).flatten();
    popup_motion::shown(popup, motion.as_ref(), since, &Settings { disabled: still, ..Settings::default() })
}

/// A theme's SVG icon as the painter's icon data: its view box, and each path's outline, own colour, rule and alpha.
#[derive(Debug, PartialEq)]
pub struct Svg {
    pub width: f64,
    pub height: f64,
    pub x: f64,
    pub y: f64,
    pub paths: Vec<(String, Option<u32>, bool, f64)>,
}

/// None when the file is not an icon the theme may give (`SvgSubset`): the app's own is drawn instead, as on Android.
pub fn svg(text: &str) -> Option<Svg> {
    use youmo_scene::parsed::Parsed;
    use youmo_scene::theme::shape_path::Segment;
    use youmo_scene::theme::svg_subset;
    let Parsed::Ok { value: icon, .. } = svg_subset::read(text) else { return None };
    let d = |segments: &[Segment]| {
        let mut d = String::new();
        for s in segments {
            d.push_str(&match *s {
                Segment::Move(x, y) => format!("M{x} {y}"),
                Segment::Line(x, y) => format!("L{x} {y}"),
                Segment::Quad(cx, cy, x, y) => format!("Q{cx} {cy} {x} {y}"),
                Segment::Cubic(a, b, c, e, x, y) => format!("C{a} {b} {c} {e} {x} {y}"),
                Segment::Close => "Z".to_string(),
            });
        }
        d
    };
    let paths = icon.paths.iter().map(|p| (d(&p.segments), p.color.map(|c| c.0 as u32), p.even_odd, p.alpha)).collect();
    Some(Svg { width: icon.width, height: icon.height, x: icon.x, y: icon.y, paths })
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_board::key_slots;
    use youmo_scene::built_in;
    use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};

    const ENV: &str = r#"{"width":1080.0,"height":720.0,"density":2.625}"#;

    /// The texts a tag-2 answer asks for, measured by the fixed measurer, as ArkTS would tell them.
    fn i32_(b: &mut &[u8]) -> i32 {
        let v = i32::from_le_bytes(b[..4].try_into().unwrap());
        *b = &b[4..];
        v
    }

    fn measured(out: &[u8]) -> Vec<SceneSize> {
        let mut b = &out[2..];
        let n = i32_(&mut b);
        let mut sizes = Vec::new();
        for _ in 0..n {
            let mut s = || {
                let k = i32_(&mut b) as usize;
                let v = String::from_utf8(b[..k].to_vec()).unwrap();
                b = &b[k..];
                v
            };
            let (text, font) = (s(), s());
            let weight = i32_(&mut b);
            let size = f64::from_le_bytes(b[..8].try_into().unwrap());
            let ls = f64::from_le_bytes(b[8..16].try_into().unwrap());
            b = &b[16..];
            let x = FixedMeasurer.measure_spaced(&text, &font, weight, size, ls);
            sizes.push(SceneSize {
                text,
                font,
                weight,
                size,
                letter_spacing: ls,
                advance: x.advance,
                ink_left: x.ink.left,
                ink_top: x.ink.top,
                ink_right: x.ink.right,
                ink_bottom: x.ink.bottom,
                top: x.top,
                bottom: x.bottom,
            });
        }
        assert!(b.is_empty());
        sizes
    }

    #[test]
    fn a_build_told_its_sizes_in_batches_is_the_wire_scene() {
        let pixel = built_in::theme("pixel").unwrap();
        let qwerty = built_in::layout("qwerty").unwrap();
        let light = HashMap::from([("accent".to_string(), 0xFF336699u32 as i32)]);
        let t = theme(pixel.into(), false, light.clone(), HashMap::new(), None);
        let l = LayoutText::new(qwerty.into(), HashMap::new());
        let sizes = Sizes::default();
        let mut told = Vec::new();
        let mut out = build(&t, &l, ENV, &sizes);
        let mut rounds = 0;
        while out[..2] == [wire::FORMAT, 2] {
            let batch = measured(&out);
            told.extend(batch.iter().map(|s| (s.text.clone(), s.font.clone(), s.weight, s.size, s.letter_spacing)));
            tell(&sizes, batch);
            out = build(&t, &l, ENV, &sizes);
            rounds += 1;
            assert!(rounds < 8, "{rounds} rounds");
        }
        assert!(rounds >= 1);
        assert_eq!(out[..2], [wire::FORMAT, 0]);

        // the same theme, layout and sizes straight through youmo-scene give the same bytes
        let system = SystemColors { light: vec![("accent".to_string(), Argb(0xFF336699u32 as i32))], dark: Vec::new() };
        let wt = ThemeText::new(pixel.into(), false, system, None);
        let ws = Sizes::default();
        ws.tell(told.into_iter().map(|(text, font, w, size, ls)| {
            let x = FixedMeasurer.measure_spaced(&text, &font, w, size, ls);
            ((text, font, w, size, ls), x)
        }));
        assert_eq!(wire::build(&wt, &l, ENV, &ws, &|_| String::new()), out);
    }

    #[test]
    fn a_named_keys_list_is_its_built_in_one_with_its_first() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let lists = key_lists(&l, false, false);
        let q = lists.iter().find(|k| k.name == "full/q").unwrap();
        assert_eq!((q.items.clone(), q.row, q.first), (vec!["1".to_string(), "Q".to_string()], 0, 0));
        assert_eq!(q.items.len(), q.commits.len());
        let caps = key_lists(&l, true, false);
        assert_eq!(caps.iter().find(|k| k.name == "full/q").unwrap().items, ["1", "q"], "{caps:?}");
        let marks = key_slots::marks(&l, HashMap::new(), "", 0, (true, true), &DONE).unwrap();
        assert!(marks.contains("\"full/q:up\": {\"symbol\": \"1\"}"), "{marks}");
    }

    #[test]
    fn the_18_keys_l_lists_the_semicolon_where_the_scheme_types_it() {
        let file = |id: &str| built_in::layout(id).unwrap().to_string();
        let k18 = LayoutText::new(file("k18"), HashMap::from([("grouped-bottom".into(), file("grouped-bottom"))]));
        let l = |semicolon| {
            let lists = key_lists(&k18, false, semicolon);
            let l = lists.into_iter().find(|k| k.items.iter().any(|i| i.eq_ignore_ascii_case("l"))).unwrap();
            (l.items, l.row)
        };
        // the symbols of `;` come with its key
        assert_ne!(l(false), l(true));
        assert!(l(true).0[..l(true).1 as usize].contains(&";".to_string()), "{:?} {:?}", l(false), l(true));
        assert!(!l(false).0[..l(false).1 as usize].contains(&";".to_string()), "{:?} {:?}", l(false), l(true));
    }

    /// The bytes the ArkTS and Swift readers' tests read, by their constant's name.
    fn copied(name: &str) -> String {
        let ets = format!("{}/../../../harmony/entry/src/test/SceneBytes.test.ets", env!("CARGO_MANIFEST_DIR"));
        let ets = std::fs::read_to_string(ets).unwrap();
        let at = ets.find(&format!("const {name} =")).unwrap();
        let end = at + ets[at..].find(';').unwrap();
        ets[at..end].split('\'').skip(1).step_by(2).collect()
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn a_preview_is_a_popup_scene_once_its_sizes_are_told() {
        let t = theme(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        let sizes = Sizes::default();
        let ask = || wire::PopupAsk::Preview { text: "q".into(), key_width: 100.0, size: None };
        let mut out = popup(&t, ENV, &sizes, ask());
        let lacking = out.clone();
        while out[..2] == [wire::FORMAT, 2] {
            tell(&sizes, measured(&out));
            out = popup(&t, ENV, &sizes, ask());
        }
        // tag 0, then the answer's own: 0, a scene
        assert_eq!(out[..3], [wire::FORMAT, 0, 0]);

        // contract: SceneBytes.test.ets's LACKING_Q/PREVIEW_Q are these very bytes: a change here is to be copied there
        assert_eq!(hex(&lacking), copied("LACKING_Q"));
        assert_eq!(hex(&out), copied("PREVIEW_Q"));
    }

    #[test]
    fn a_keys_own_sound_is_in_the_bytes_the_hosts_read() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let own =
            r#"<sounds><sound key="keys" src="keys.wav"><key select="t/a" src="own.wav"/></sound></sounds></theme>"#;
        let t = theme(pixel.replacen("</theme>", own, 1), false, HashMap::new(), HashMap::new(), None);
        let keys = r#"<keyboard xmlns="https://youmo-ime/layout/1" id="t" name="t" family="letters" columns="100"><row><key id="a" width="50" send="a"/><key id="b" width="50" send="b"/></row></keyboard>"#;
        let out = build(&t, &LayoutText::new(keys.into(), HashMap::new()), ENV, &Sizes::default());
        assert_eq!(out[..2], [wire::FORMAT, 0], "{}", String::from_utf8_lossy(&out));
        // contract: SceneBytes.test.ets's OWN_SOUND_A is these very bytes: a change here is to be copied there
        assert_eq!(hex(&out), copied("OWN_SOUND_A"));
    }

    #[test]
    fn fonts_and_icons_are_the_themes_files_in_its_directory() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let text = pixel.replacen("<style", "<font name=\"z\" src=\"z.ttf\"/>\n  <style", 1).replacen(
            "</theme>",
            "<icon name=\"backspace\" src=\"b.png\"/>\n</theme>",
            1,
        );
        let t = theme(text, false, HashMap::new(), HashMap::new(), Some("/d/".into()));
        assert_eq!(fonts(&t), HashMap::from([("z".to_string(), "/d/z.ttf".to_string())]));
        assert_eq!(icons(&t), HashMap::from([("backspace".to_string(), "/d/b.png".to_string())]));
        let none = theme("<x/>".into(), false, HashMap::new(), HashMap::new(), None);
        assert!(fonts(&none).is_empty() && icons(&none).is_empty());
    }

    #[test]
    fn the_bar_lets_the_keyboard_show_through_unless_filled() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        assert_eq!(bar_base(&theme(pixel.clone(), false, HashMap::new(), HashMap::new(), None), vec![]), None);
        let solid = pixel.replacen(
            "<style select=\"bar\" fill=\"transparent\"/>",
            "<style select=\"bar\" fill=\"#ff102030\"/>",
            1,
        );
        assert_eq!(
            bar_base(&theme(solid, false, HashMap::new(), HashMap::new(), None), vec![]),
            Some(BarBase::Solid(0xff102030))
        );
        let picture = pixel
            .replacen(
                "<style",
                "<picture src=\"b.png\" blur=\"4dp\" brightness=\"80%\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>\n  <style",
                1,
            )
            .replacen("<style select=\"bar\" fill=\"transparent\"/>", "<style select=\"bar\" fill=\"picture\"/>", 1);
        let base = bar_base(&theme(picture, false, HashMap::new(), HashMap::new(), None), vec![]);
        assert!(
            matches!(base, Some(BarBase::Picture { blur_dp, brightness, over: None, .. }) if blur_dp == 4.0 && brightness == 80.0)
        );
    }

    #[test]
    fn the_bar_takes_the_windows_scenes_and_dark_from_the_theme() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let text = pixel.replacen(
            "<style select=\"bar\" fill=\"transparent\"/>",
            "<style select=\"bar\" fill=\"transparent\"/>\n  <style select=\"@dark bar\" fill=\"#ff010203\"/>\n  <style select=\"@landscape bar\" fill=\"#ff040506\"/>",
            1,
        );
        let base = |dark, scenes: &[&str]| {
            let t = theme(text.clone(), dark, HashMap::new(), HashMap::new(), None);
            bar_base(&t, scenes.iter().map(|s| s.to_string()).collect())
        };
        assert_eq!(base(false, &[]), None);
        assert_eq!(base(true, &[]), Some(BarBase::Solid(0xff010203)));
        assert_eq!(base(false, &["landscape"]), Some(BarBase::Solid(0xff040506)));
    }

    #[test]
    fn the_picture_is_its_cuts_in_the_themes_directory() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let text = pixel.replacen(
            "<style",
            "<picture src=\"b.png\" blur=\"4dp\" brightness=\"80%\"><cut orientation=\"portrait\" file=\"p.png\"/></picture>\n  <style",
            1,
        );
        let t = theme(text, false, HashMap::new(), HashMap::new(), Some("/d/".into()));
        assert_eq!(picture(&t), Some((Some("/d/p.png".into()), None, 4.0, 80.0)));
        let none = theme(pixel, false, HashMap::new(), HashMap::new(), None);
        assert_eq!(picture(&none), None);
    }

    // @Uat("ST-693")
    #[test]
    fn a_moving_picture_is_its_own_file_in_the_themes_directory() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let of = |animated: &str| {
            let picture = format!(
                "<picture src=\"b.webp\"{animated}><cut orientation=\"portrait\" file=\"p.png\"/></picture>\n  <style"
            );
            let t = pixel.replacen("<style", &picture, 1);
            moving_picture(&theme(t, false, HashMap::new(), HashMap::new(), Some("/d/".into())))
        };
        assert_eq!(of(" animated=\"true\""), Some("/d/b.webp".into()));
        assert_eq!(of(""), None);
    }

    #[test]
    fn an_svg_icon_is_its_view_box_and_paths() {
        let text = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="2 4 20 10">
            <path d="M2 4h20v10z" fill="#ff0000" fill-rule="evenodd" opacity="0.5"/><path d="M3 5L4 6Z"/></svg>"##;
        let s = svg(text).unwrap();
        assert_eq!((s.width, s.height, s.x, s.y), (20.0, 10.0, 2.0, 4.0));
        assert_eq!(s.paths[0], ("M2 4L22 4L22 14Z".to_string(), Some(0xFFFF0000), true, 0.5));
        assert_eq!(s.paths[1], ("M3 5L4 6Z".to_string(), None, false, 1.0));
        assert!(svg("<svg><circle r=\"1\"/></svg>").is_none());
    }

    #[test]
    fn a_swipe_that_does_nothing_here_draws_no_mark() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let marks = key_slots::marks(&l, HashMap::new(), "", 0, (true, true), &DONE).unwrap();
        for (key, mark) in [("z", "{}"), ("y", "{}"), ("x", r#"{"icon": "content-cut"}"#)] {
            assert!(marks.contains(&format!("\"full/{key}:down\": {mark}")), "{key}");
        }
        assert!(marks.contains("\"delete-sweep\"") && marks.contains("\"restore\""));
    }

    #[test]
    fn colors_are_the_themes_for_light_or_dark() {
        let pixel: String = built_in::theme("pixel").unwrap().into();
        let light = theme(pixel.clone(), false, HashMap::new(), HashMap::new(), None);
        let dark = theme(pixel, true, HashMap::new(), HashMap::new(), None);
        assert_eq!(colors(&light).get("bar"), Some(&0xFFEEEEEE));
        assert_eq!(colors(&dark).get("bar"), Some(&0xFF373737));
    }

    #[test]
    fn a_refused_layout_answers_its_problems() {
        let t = theme(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        let l = LayoutText::new("<keyboard/>".into(), HashMap::new());
        assert_eq!(build(&t, &l, ENV, &Sizes::default())[..2], [wire::FORMAT, 1]);
    }
}
