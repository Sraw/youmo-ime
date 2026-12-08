//! 布局's page and the keyboard's user layouts for ArkTS: youmo-scene's `layout::user` with N-API's shapes out (`ohos`
//! exports them). Plain Rust, so the host's tests run it.
use youmo_scene::layout::{check, user};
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

/// What a key does that its base's does not (`user::KeyAct`): the page says which of them this keyboard has not.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutAction {
    pub key: String,
    pub gesture: String,
    pub action: String,
}

fn findings(found: Vec<check::Finding>) -> Vec<LayoutFinding> {
    found.into_iter().map(Into::into).collect()
}

/// None where [text] does not read.
pub fn read(text: &str) -> Option<UserLayout> {
    let l = user::read(text)?;
    let shown = |v: &Option<String>| v.as_deref().map(check::plain).filter(|v| !v.trim().is_empty());
    let meta = l.meta.as_ref();
    Some(UserLayout {
        name: user::name(&l),
        based_on: user::base(&l),
        problems: findings(user::problems(&l)),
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
            .map(|a| LayoutAction { key: a.key, gesture: a.gesture, action: a.action })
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
        assert!(read("<keyboard").is_none());
        assert_eq!(report("<keyboard", None, true).errors[0].key, "read");
    }
}
