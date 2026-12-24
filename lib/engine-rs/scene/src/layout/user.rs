//! A layout of the user's from its file's text: Kotlin `LayoutImport`, `CustomLayoutChoices`, `LayoutThumbnail` and the
//! app's `CustomLayouts`, which read it, hold it to the app's boards and draw it. The file is not trusted.
use super::check::{self, Finding, Report, Sources};
use super::key_data::{self, Mode};
use super::model::{Fragment, Key, KeyAttrs, Layout, Part, Text};
use super::reader;
use crate::built_in;
use crate::engine::measure::{FixedMeasurer, Material};
use crate::engine::scene_builder::SceneBuilder;
use crate::kt::OMap;
use crate::shape::Rect;
use crate::theme::model::Theme;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::OnceLock;

/// Boards no keyboard is, only included in one.
const FRAGMENTS: [&str; 1] = ["grouped-bottom"];

/// `CustomLayouts.sources`: the app's boards and fragments.
pub fn sources() -> &'static Sources {
    static S: OnceLock<Sources> = OnceLock::new();
    S.get_or_init(|| {
        let of = |fragment: bool| {
            built_in::LAYOUTS
                .iter()
                .filter(|(id, _)| FRAGMENTS.contains(id) == fragment)
                .map(|(id, t)| (id.to_string(), t.to_string()))
                .collect()
        };
        Sources::new(of(false), of(true))
    })
}

/// Its byte-order mark aside, as the check reads it.
pub fn read(text: &str) -> Option<Layout> {
    reader::layout(text.strip_prefix('\u{feff}').unwrap_or(text)).or_null()
}

/// [text]'s strict check, as an import asks it; not [strict], one already taken. [theme]: told of the keys it leaves blank.
pub fn report(text: &str, theme: Option<&Rc<Theme>>, strict: bool) -> Report {
    // a layout newer than this build is refused, as Android refuses one newer than itself
    check::check(text, sources(), crate::APP_VERSION, theme, strict)
}

/// `CustomChoice`'s name: what is not shown left out, its id where nothing is left.
pub fn name(layout: &Layout) -> String {
    let name = check::plain(&layout.name);
    if name.trim().is_empty() { layout.id.clone() } else { name }
}

/// Why it is not drawn; empty where it is.
pub fn problems(layout: &Layout) -> Vec<Finding> {
    let mut found = check::loaded(layout, sources(), crate::APP_VERSION);
    if found.is_empty() && fragments(layout).is_none() {
        found.push(Finding::new(0, "include", vec![String::new()]));
    }
    found
}

/// The board drawn in its place where it cannot be.
pub fn base(layout: &Layout) -> Option<String> {
    check::base_id(layout, sources())
}

/// The app's fragments it includes; none where one is not the app's.
fn fragments(layout: &Layout) -> Option<OMap<String, Fragment>> {
    let mut out: OMap<String, Fragment> = Vec::new();
    for p in &layout.parts {
        if let Part::Include(i) = p
            && !out.iter().any(|(src, _)| *src == i.src)
        {
            out.push((i.src.clone(), sources().fragment(&i.src)?.clone()));
        }
    }
    Some(out)
}

/// [layout] as the keyboard draws it: what its keys do held or swiped is the app's keys' of their names (`KeyData.of`).
pub fn held(layout: &Layout) -> Option<(Layout, OMap<String, Fragment>)> {
    let fragments = fragments(layout)?;
    let shape = base(layout);
    let held = key_data::of(&layout.id, layout, &fragments, Mode::Own, layout.based_on.as_deref(), shape.as_deref());
    Some((held.layout, held.fragments))
}

/// What a key does on `gesture`: a tap (`send`), `swipe-up`, `swipe-down`, `long-press`, `double-tap`, a long press's
/// `item` or a `menu`'s. `key` its label, else its id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyAct {
    pub key: String,
    pub gesture: String,
    pub action: String,
}

/// What [layout]'s own keys do that its base's keys of their ids do not, held and swiped as the app's keys of their names:
/// for a platform that says what it does not do yet.
pub fn new_acts(layout: &Layout) -> Vec<KeyAct> {
    let Some((held, _)) = held(layout) else { return Vec::new() };
    let base = base(layout).and_then(|b| sources().layout(&b));
    let fragments = base.map(|b| check::base_fragments(b, sources())).unwrap_or_default();
    let mut theirs = HashSet::new();
    let cells = base.map(|b| check::cells(b, &fragments)).unwrap_or_default();
    for k in check::keys_in(&cells) {
        theirs.extend(acts_of(k, &KeyAttrs::default()).into_iter().map(|(g, a)| (k.id.clone(), g, a)));
    }
    let mut out = Vec::new();
    for row in check::own_rows(&held) {
        let under = row.defaults.over(&held.defaults);
        for k in row.cells.iter().filter_map(check::as_key) {
            for (gesture, action) in acts_of(k, &under) {
                if theirs.contains(&(k.id.clone(), gesture.clone(), action.clone())) {
                    continue;
                }
                let label = match &k.attrs.label {
                    Some(Text::Literal(t)) => check::plain(t),
                    _ => String::new(),
                };
                out.push(KeyAct { key: if label.trim().is_empty() { k.id.clone() } else { label }, gesture, action });
            }
        }
    }
    out
}

fn acts_of(k: &Key, under: &KeyAttrs) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::iter::once(&k.attrs.over(under))
        .chain(k.variants.iter().map(|v| &v.attrs))
        .flat_map(|a| a.actions.iter())
        .filter(|(g, _)| check::ACTION_ATTRS.contains(&g.as_str()))
        .cloned()
        .collect();
    // an item without a send= types its text, as every platform does
    out.extend(k.popup.iter().flat_map(|p| &p.items).filter_map(|(_, send)| Some(("item".into(), send.clone()?))));
    out.extend(k.menu.iter().map(|m| ("menu".into(), m.action.clone())));
    out
}

/// A key's place on the thumbnail, its sides shares of the board (0 to 1); `kind` letter, space, enter or function.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub bounds: Rect,
    pub kind: &'static str,
}

/// None where the engine builds no scene of it.
pub fn cells(layout: &Layout) -> Vec<Cell> {
    let pads = match layout.family.as_str() {
        "number" => layout.pads.clone().unwrap_or_else(|| vec!["full".into()]),
        _ => Vec::new(),
    };
    let Some(fragments) = fragments(layout) else { return Vec::new() };
    let scenes = check::scenes(layout, &[], &pads);
    let Some(first) = scenes.first() else { return Vec::new() };
    let theme = check::plain_theme();
    let built = SceneBuilder::new(theme, &first.env, &FixedMeasurer, &Material, None).build(layout, &fragments);
    let Some(scene) = built.or_null().filter(|s| s.width > 0.0 && s.height > 0.0) else { return Vec::new() };
    let share = |b: &Rect| {
        Rect::new(b.left / scene.width, b.top / scene.height, b.right / scene.width, b.bottom / scene.height)
    };
    let keys = scene.keys.iter().map(|k| {
        let kind = ["letter", "space", "enter"].into_iter().find(|n| *n == k.kind).unwrap_or("function");
        Cell { bounds: share(&k.bounds), kind }
    });
    keys.chain(scene.slots.iter().map(|s| Cell { bounds: share(&s.bounds), kind: "function" })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> String {
        std::fs::read_to_string(format!("{}/../../../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn an_example_is_read_checked_and_drawn_with_the_apps_fragments() {
        let text = format!("\u{feff}{}", file("web/theme-maker/examples/layouts/k17.layout"));
        assert!(report(&text, None, true).ok());
        let l = read(&text).unwrap();
        assert!(problems(&l).is_empty());
        assert_eq!(base(&l).as_deref(), Some("k18"));
        // the bottom row is grouped-bottom's
        let cells = cells(&l);
        assert_eq!(cells.iter().filter(|c| c.kind == "space").count(), 1);
        assert!(cells.iter().all(|c| c.bounds.left >= 0.0 && c.bounds.right < 1.001 && c.bounds.bottom < 1.001));
        assert!(held(&l).unwrap().1.iter().any(|(src, _)| src == "grouped-bottom"));
    }

    #[test]
    fn what_a_key_does_beyond_its_bases_is_told() {
        let text = file("web/theme-maker/examples/layouts/azerty.layout");
        let told = |t: &str| {
            let acts = new_acts(&read(t).unwrap()).into_iter();
            acts.map(|a| format!("{} {} {}", a.key, a.gesture, a.action)).collect::<Vec<_>>()
        };
        // moved letters are told as typing, the base's own commands are not
        let plain = told(&text);
        assert!(plain.iter().all(|a| !a.contains(':')), "{plain:?}");
        let at = text.rfind("</row>").unwrap();
        let more = r#"<key id="paste" label="粘贴" send="shortcut:paste" swipe-up="ime-picker"><popup from="list"><item text="x" send="lang"/></popup></key>"#;
        let mut own = told(&format!("{}{more}{}", &text[..at], &text[at..]));
        own.retain(|a| !plain.contains(a));
        own.sort();
        assert_eq!(own, ["粘贴 item lang", "粘贴 send shortcut:paste", "粘贴 swipe-up ime-picker"]);
    }

    #[test]
    fn one_refused_says_why_and_an_include_not_the_apps_draws_nothing() {
        let text = file("web/theme-maker/examples/layouts/azerty.layout");
        assert_eq!(base(&read(&text).unwrap()).as_deref(), Some("qwerty"));
        let built_in = text.replace("id=\"azerty\"", "id=\"nine\"");
        assert!(report(&built_in, None, true).errors.iter().any(|f| f.key == "id-built-in"));
        assert!(problems(&read(&built_in).unwrap()).iter().any(|f| f.key == "id-built-in"));
        let text = file("web/theme-maker/examples/layouts/k17.layout").replace("grouped-bottom", "their-bottom");
        let l = read(&text).unwrap();
        assert!(!problems(&l).is_empty() && cells(&l).is_empty() && held(&l).is_none());
        assert!(read("<keyboard").is_none());
    }

    // @Uat("ST-345")
    #[test]
    fn a_layout_newer_than_this_build_is_refused() {
        let text = file("web/theme-maker/examples/layouts/azerty.layout");
        let at = |v: &str| match text.find("min-app=\"") {
            Some(i) => {
                let end = text[i + 9..].find('"').unwrap() + i + 9;
                format!("{}{v}{}", &text[..i + 9], &text[end..])
            }
            None => text.replacen("<meta", &format!("<meta min-app=\"{v}\""), 1),
        };
        let newer = |t: &str| report(t, None, true).errors.iter().any(|f| f.key == "newer");
        assert!(!newer(&at(crate::APP_VERSION)));
        assert!(newer(&at("99.0.0")));
        assert!(problems(&read(&at("99.0.0")).unwrap()).iter().any(|f| f.key == "newer"));
    }

    // a binding this build does not know is told as a later app's, not as a mistake
    #[test]
    fn a_later_builds_binding_asks_for_an_update() {
        let text = file("web/theme-maker/examples/layouts/azerty.layout").replacen("{case:a}", "{later:a}", 1);
        let said = |v: &str| {
            let text = text.replacen("min-app=\"0.6.1\"", v, 1);
            report(&text, None, true).errors.into_iter().map(|f| f.key).collect::<Vec<_>>()
        };
        assert_eq!(said("min-app=\"99.0.0\""), ["newer"]);
        assert_eq!((said("min-app=\"0.6.1\""), said("")), (vec!["read".into()], vec!["read".into()]));
    }
}
