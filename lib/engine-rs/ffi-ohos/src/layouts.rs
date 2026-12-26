//! 布局's page and the keyboard's user layouts for ArkTS: youmo-scene's `layout::user` with N-API's shapes out (`ohos`
//! exports them). Plain Rust, so the host's tests run it.
use crate::boards;
use youmo_board::im_keyboards::{self, CustomChoice};
use youmo_board::{custom_layouts, scene_groups};
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::im;
use youmo_scene::layout::model::OnSplit;
use youmo_scene::layout::{check, table_keys, user};
use youmo_scene::wire::{self, ThemeText};

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutFinding {
    pub line: i32,
    pub key: String,
    pub args: Vec<String>,
}

impl From<check::Finding> for LayoutFinding {
    fn from(f: check::Finding) -> Self {
        LayoutFinding { line: f.line, key: f.key, args: f.args }
    }
}

/// A thumbnail's key: its sides as shares of the board, and letter, space, enter or function.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct LayoutCell {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub kind: String,
}

/// Whether [slot]'s input method (boards::SLOTS) may be typed on a layout, and the keyboard it goes back to
/// without it. [scheme] 双拼's that judge otherwise, '' for the others.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutUse {
    pub scheme: String,
    pub slot: String,
    pub usable: bool,
    pub back: String,
}

/// `problems` empty: drawn; `based_on` the app's board drawn in its place where not. Its metadata as shown.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct UserLayout {
    pub id: String,
    pub name: String,
    pub family: String,
    pub based_on: Option<String>,
    pub problems: Vec<LayoutFinding>,
    pub author: Option<String>,
    pub version: Option<String>,
    pub license: Option<String>,
    pub description: Option<String>,
    pub cells: Vec<LayoutCell>,
    pub uses: Vec<LayoutUse>,
    /// The 码表 with every key of theirs on it.
    pub tables: Vec<String>,
    /// The keyboard it is typed as.
    pub typed_as: String,
    /// What a split does to it: split (in halves), side or none.
    pub on_split: String,
    /// Its letters' groups where they are no keyboard's of the app's, for the engine.
    pub own_keys: Vec<String>,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct LayoutReport {
    pub errors: Vec<LayoutFinding>,
    pub warnings: Vec<LayoutFinding>,
    pub family: Option<String>,
    pub ims: Vec<String>,
    pub commits: Vec<String>,
    pub actions: Vec<LayoutAction>,
}

/// What a key does tapped that its base's does not (`user::KeyAct`): the page says which of them this keyboard has not.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutAction {
    pub key: String,
    pub action: String,
}

/// 微软 types `;`; 乱序17 has its own keys, so a layout waits for another scheme.
const SCHEMES: [&str; 3] = ["", "MS", "Luan17"];

fn uses(choice: &CustomChoice) -> Vec<LayoutUse> {
    let of = |scheme: &str, (name, im): (&str, &str)| {
        let in_app = boards::scheme_in_app(scheme);
        let base = im_keyboards::base_of(Some(choice));
        let waits = im == im::SHUANGPIN && im_keyboards::own_keyboard(in_app);
        LayoutUse {
            scheme: scheme.into(),
            slot: name.into(),
            usable: im_keyboards::usable(im, choice, in_app),
            back: boards::name(if waits { base } else { im_keyboards::effective(im, base, in_app, None) }),
        }
    };
    SCHEMES.iter().flat_map(|scheme| boards::SLOTS.map(|slot| of(scheme, slot))).collect()
}

// a grouped layout's own groups as written, None where they are a built-in keyboard's
fn own_keys(layout: &youmo_scene::layout::model::Layout) -> Vec<String> {
    let Some((held, fragments)) = user::held(layout) else { return Vec::new() };
    let groups = scene_groups::of(&held, &fragments);
    match scene_groups::taken(&groups, NineKeyLetters::g14(), scene_groups::Typist::Pinyin) {
        scene_groups::Taken::Own(_) => groups.into_iter().map(|g| g.written).collect(),
        _ => Vec::new(),
    }
}

fn findings(found: Vec<check::Finding>) -> Vec<LayoutFinding> {
    found.into_iter().map(Into::into).collect()
}

/// None where [text] does not read.
pub fn read(text: &str) -> Option<UserLayout> {
    let l = user::read(text)?;
    let shown = |v: &Option<String>| v.as_deref().map(check::plain).filter(|v| !v.trim().is_empty());
    let meta = l.meta.as_ref();
    let problems = user::problems(&l);
    let choice = CustomChoice {
        drawn: problems.is_empty(),
        ..custom_layouts::read(&l, user::sources(), youmo_themes::APP_VERSION, "").choice
    };
    Some(UserLayout {
        name: user::name(&l),
        based_on: user::base(&l),
        problems: findings(problems),
        uses: uses(&choice),
        tables: table_keys::TABLES
            .iter()
            .map(|(im, _)| *im)
            .filter(|im| im_keyboards::usable(im, &choice, ""))
            .map(String::from)
            .collect(),
        typed_as: boards::name(im_keyboards::typed_as(&choice)),
        on_split: match l.on_split {
            OnSplit::Split => "split",
            OnSplit::Side => "side",
            OnSplit::None => "none",
        }
        .into(),
        own_keys: if choice.drawn && l.family == "grouped" { own_keys(&l) } else { Vec::new() },
        author: meta.and_then(|m| shown(&m.author)),
        version: meta.and_then(|m| shown(&m.version)),
        license: meta.and_then(|m| shown(&m.license)),
        description: meta.and_then(|m| shown(&m.description)),
        cells: user::cells(&l)
            .into_iter()
            .map(|c| LayoutCell {
                left: c.bounds.left,
                top: c.bounds.top,
                right: c.bounds.right,
                bottom: c.bounds.bottom,
                kind: c.kind.into(),
            })
            .collect(),
        id: l.id,
        family: l.family,
    })
}

/// [theme]: told of the keys it leaves blank.
pub fn report(text: &str, theme: Option<&ThemeText>, strict: bool) -> LayoutReport {
    let r = user::report(text, theme.and_then(wire::theme_of).as_ref(), strict);
    LayoutReport {
        errors: findings(r.errors),
        warnings: findings(r.warnings),
        family: r.family,
        ims: r.ims,
        commits: r.commits,
        actions: user::read(text)
            .map(|l| user::new_acts(&l))
            .unwrap_or_default()
            .into_iter()
            .map(|a| LayoutAction { key: a.key, action: a.action })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use youmo_scene::built_in;
    use youmo_scene::wire::LayoutText;

    fn example(id: &str) -> String {
        let path = format!("{}/../../../web/theme-maker/examples/layouts/{id}.layout", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_users_layout_is_read_checked_and_drawn() {
        let text = example("azerty");
        let l = read(&text).unwrap();
        assert_eq!((l.id.as_str(), l.family.as_str(), l.based_on.as_deref()), ("azerty", "letters", Some("qwerty")));
        assert!(l.problems.is_empty() && l.cells.len() > 26);
        let theme =
            crate::scene::theme(built_in::theme("pixel").unwrap().into(), false, HashMap::new(), HashMap::new(), None);
        let r = report(&text, Some(&theme), true);
        assert_eq!((r.errors, r.ims), (vec![], ["pinyin", "shuangpin", "english", "table"].map(String::from).to_vec()));
        let env = r#"{"width":1080.0,"height":720.0,"density":2.625}"#;
        let drawn = |l: &LayoutText| crate::scene::build(&theme, l, env, &Default::default());
        // the texts to be measured, where a refusal is 1
        assert_eq!(drawn(&LayoutText::user(text))[1], 2);
        assert_eq!(drawn(&LayoutText::user("<keyboard".into()))[1], 1);
        assert_eq!((l.typed_as.as_str(), l.own_keys.len()), ("Full", 0));
        assert!(read("<keyboard").is_none());
        assert_eq!(report("<keyboard", None, true).errors[0].key, "read");
    }

    // @Uat("ST-345")
    #[test]
    fn a_layout_for_a_newer_app_is_read_with_its_problem_and_not_drawn() {
        let text = example("azerty");
        let newer = match text.find("min-app=\"") {
            Some(i) => {
                let end = text[i + 9..].find('"').unwrap() + i + 9;
                format!("{}99.0.0{}", &text[..i + 9], &text[end..])
            }
            None => text.replacen("<meta", "<meta min-app=\"99.0.0\"", 1),
        };
        let l = read(&newer).unwrap();
        assert!(l.problems.iter().any(|f| f.key == "newer"), "{:?}", l.problems);
        assert!(l.uses.iter().all(|u| !u.usable));
    }

    // @Uat("SP-110")
    #[test]
    fn a_grouped_layout_is_typed_by_its_own_groups_or_as_the_apps_keys() {
        let k17 = read(&example("k17")).unwrap();
        let of = |l: &UserLayout, scheme: &str, slot: &str| {
            let u = l.uses.iter().find(|u| (u.scheme.as_str(), u.slot.as_str()) == (scheme, slot)).unwrap();
            (u.usable, u.back.clone())
        };
        assert!(k17.problems.is_empty());
        assert_eq!((k17.own_keys.len(), k17.typed_as.as_str()), (17, "Keys14"));
        assert!(of(&k17, "", "pinyin").0 && of(&k17, "", "shuangpin").0 && !of(&k17, "", "english").0);
        assert!([im::WUBI, im::CANGJIE, im::ERBI].iter().all(|t| of(&k17, "", t).0), "{:?}", k17.tables);
        let mut table = boards::board("Table14", "Xiaohe", 0, Some(&example("k17")), "").unwrap();
        let q = youmo_board::letter_board::Face { letters: "q", ..Default::default() };
        let sent = boards::press(&mut table, q, (0.5, 0.5), Default::default()).unwrap().key;
        assert!(youmo_engine::runtime::keyboard::TABLE_PLACES.has(sent.chars().next().unwrap() as i32), "{sent:?}");
        // 微软's ; is on its l; 乱序17 has its own keys
        assert_eq!((of(&k17, "MS", "shuangpin").0, of(&k17, "Luan17", "shuangpin").0), (true, false));
        let mut board = boards::board("Pinyin14", "Xiaohe", 0, Some(&example("k17")), "").unwrap();
        let first = k17.own_keys[0].replace(' ', "");
        let face = youmo_board::letter_board::Face { letters: &first, ..Default::default() };
        let sent = boards::press(&mut board, face, (0.5, 0.5), Default::default()).unwrap().key;
        // a place of the layout's own keyboard
        assert!(youmo_engine::runtime::keyboard::PLACES.has(sent.chars().next().unwrap() as i32), "{sent:?}");
        let mut board = boards::board("Shuangpin14", "Xiaohe", 0, Some(&example("k17")), "").unwrap();
        let sent = boards::press(&mut board, face, (0.5, 0.5), Default::default()).unwrap().key;
        assert!(youmo_engine::runtime::keyboard::SHUANGPIN_PLACES.has(sent.chars().next().unwrap() as i32), "{sent:?}");

        let mine = built_in::layout("k14").unwrap().replace("id=\"k14\"", "id=\"mine\" based-on=\"k14\"");
        let k14 = read(&mine).unwrap();
        assert!(k14.problems.is_empty(), "{:?}", k14.problems);
        assert_eq!((k14.own_keys.len(), k14.typed_as.as_str()), (0, "Keys14"));
        assert_eq!(of(&k14, "", "shuangpin"), (true, "Keys14".into()));
        assert_eq!(of(&k14, "MS", "shuangpin"), (false, "Keys18".into()));
        assert_eq!(of(&k14, "Luan17", "shuangpin"), (false, "Keys14".into()));
        assert_eq!(of(&k14, "", "english"), (false, "Full".into()));
    }
}
