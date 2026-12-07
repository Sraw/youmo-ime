//! What the app's `input/keyboard/canvas` decides, for every platform: which theme and layout a board draws in,
//! how a layout's fragments are found, a lone key cell's layout and its label faded. The views, the caches of made
//! scenes and the logging stay each platform's.
use crate::engine::drawn::Part as DrawnPart;
use crate::engine::env::{Env, MarkSettings, Texts};
use crate::engine::popups;
use crate::kt::OMap;
use crate::layout::model::{Cell, Fragment, Key, KeyAttrs, Layout, OnSplit, Part, Row, RowSplit};
use crate::layout::reader;
use crate::parsed::Parsed;
use crate::scene::Op;

/// Kotlin `SceneKeyCell.KEY`: a cell's lone key, its row and layout.
pub const KEY: &str = "key";
/// One per environment, so more than a theme's looks: the last used kept, so states in use are never dropped and redone.
pub const KEPT_REFUSED: usize = 64;
pub const KEPT_FELL_BACK: usize = 16;

/// The built-in theme of the same lightness a theme falls back to.
pub fn built_in_for(dark: bool) -> &'static str {
    if dark { "pixel#dark" } else { "pixel#light" }
}

/// Kotlin `SceneBoard.RefusedIn`: a layout refused where it is placed; what the keys show (texts, marks, states)
/// left out, so a refusal holds as they change. Kotlin keys it by the layout object itself, so a layout read anew (its
/// pack updated, the user's layout saved) is tried again: here `layout` is the caller's key for it (its source's and
/// its id) and `read` which reading of it, a number the platform changes every time it reads the file again.
#[derive(Clone, Debug, PartialEq)]
pub struct RefusedIn {
    pub layout: String,
    pub read: u64,
    pub placing: Env,
}

impl RefusedIn {
    pub fn new(layout: &str, read: u64, env: &Env) -> RefusedIn {
        let placing =
            Env { texts: Texts::default(), marks: MarkSettings::default(), states: Vec::new(), ..env.clone() };
        RefusedIn { layout: layout.into(), read, placing }
    }
}

/// What a board drew; `warn` the first time a theme and look fell back to the built-in.
pub struct Drawn<S> {
    pub scene: Option<S>,
    pub warn: bool,
}

/// Kotlin `SceneBoard`'s companion memory: layouts refused where they were placed, and the themes whose keys fell
/// back, so popups and cells draw in the theme the shown keyboard's keys do. `L` is the platform's look.
pub struct Fallbacks<L> {
    refused: Vec<RefusedIn>,
    keys_refused: Vec<(String, L, String)>,
    fell_back: Vec<(String, L)>,
    shown_board: Option<String>,
}

impl<L: Clone + PartialEq> Default for Fallbacks<L> {
    fn default() -> Self {
        Fallbacks { refused: Vec::new(), keys_refused: Vec::new(), fell_back: Vec::new(), shown_board: None }
    }
}

impl<L: Clone + PartialEq> Fallbacks<L> {
    pub fn refusals(&self) -> &[RefusedIn] {
        &self.refused
    }

    pub fn shown_board(&self) -> Option<&str> {
        self.shown_board.as_deref()
    }

    pub fn shown(&mut self, board: Option<&str>) {
        self.shown_board = board.map(Into::into);
    }

    /// Kotlin `SceneBoard.forgetScenes`: the layouts were read anew, so each refused one is tried again.
    pub fn forget_scenes(&mut self) {
        self.refused.clear();
    }

    /// Kotlin `SceneBoard.forgetLooks`: a theme rewritten may draw its keys again; the warnings given stay given.
    pub fn forget_looks(&mut self) {
        self.forget_scenes();
        self.keys_refused.clear();
    }

    /// Kept as the last used where it was.
    pub fn refused_before(&mut self, at: &RefusedIn) -> bool {
        let Some(i) = self.refused.iter().position(|r| r == at) else { return false };
        let r = self.refused.remove(i);
        self.refused.push(r);
        true
    }

    /// True where it is new (the platform logs it once).
    pub fn refused_here(&mut self, at: RefusedIn) -> bool {
        if self.refused.contains(&at) {
            return false;
        }
        self.refused.push(at);
        if self.refused.len() > KEPT_REFUSED {
            self.refused.remove(0);
        }
        true
    }

    pub fn keys_fell_back(&mut self, name: &str, look: &L, board: &str, fell: bool) {
        let of = (name.to_string(), look.clone(), board.to_string());
        let at = self.keys_refused.iter().position(|k| *k == of);
        match (fell, at) {
            (false, Some(i)) => {
                self.keys_refused.remove(i);
            }
            (true, None) => {
                self.keys_refused.push(of);
                if self.keys_refused.len() > KEPT_FELL_BACK {
                    self.keys_refused.remove(0);
                }
            }
            _ => {}
        }
    }

    pub fn first_fall_back(&mut self, name: &str, look: &L) -> bool {
        let of = (name.to_string(), look.clone());
        if self.fell_back.contains(&of) {
            return false;
        }
        self.fell_back.push(of);
        if self.fell_back.len() > KEPT_FELL_BACK {
            self.fell_back.remove(0);
        }
        true
    }

    /// One theme's scene: `layout`'s unless refused here before, else `own` (the app's of its id, where the layout is
    /// not the app's already), the refusal then kept. `refused` is made only when asked (an `Env` copied per draw).
    pub fn scene_of<S>(
        &mut self,
        refused: impl FnOnce() -> RefusedIn,
        layout: impl FnOnce() -> Option<S>,
        own: Option<impl FnOnce() -> Option<S>>,
    ) -> (Option<S>, bool) {
        let mut make = Some(refused);
        let at = if self.refused.is_empty() { None } else { make.take().map(|f| f()) };
        let before = at.as_ref().is_some_and(|a| self.refused_before(a));
        if let Some(s) = if before { None } else { layout() } {
            return (Some(s), false);
        }
        let Some(s) = own.and_then(|own| own()) else { return (None, false) };
        let new = at.or_else(|| make.take().map(|f| f())).is_some_and(|a| self.refused_here(a));
        (Some(s), new)
    }

    /// Kotlin `SceneBoard.drawn`: the theme's scene (`of(false)`), else the built-in's of the same lightness
    /// (`of(true)`), unless the theme is that one. A board in a settings page (`in_activity`) is not the input
    /// method's: what its keys fell back to is not remembered.
    pub fn drawn<S>(
        &mut self,
        theme: &str,
        look: &L,
        board: &str,
        built_in: &str,
        in_activity: bool,
        mut of: impl FnMut(&mut Self, bool) -> Option<S>,
    ) -> Drawn<S> {
        if !in_activity {
            self.shown_board = Some(board.into());
        }
        if let Some(s) = of(self, false) {
            if !in_activity {
                self.keys_fell_back(theme, look, board, false);
            }
            return Drawn { scene: Some(s), warn: false };
        }
        if built_in == theme {
            return Drawn { scene: None, warn: false };
        }
        if !in_activity {
            self.keys_fell_back(theme, look, board, true);
        }
        let warn = self.first_fall_back(theme, look);
        Drawn { scene: of(self, true), warn }
    }

    /// Kotlin `SceneBoard.drawnTheme`: true where popups and cells draw in the built-in (`built_in`, of the same
    /// lightness) since the engine makes no theme of it (`converts` false) or `board`'s keys fell back; `warn` as
    /// [Fallbacks::drawn]'s.
    pub fn drawn_theme(
        &mut self,
        theme: &str,
        look: &L,
        board: Option<&str>,
        converts: bool,
        built_in: &str,
    ) -> (bool, bool) {
        let board = board.map(String::from).or_else(|| self.shown_board.clone());
        let refused =
            board.is_some_and(|b| self.keys_refused.iter().any(|(n, l, k)| n == theme && l == look && *k == b));
        if !refused && converts || built_in == theme {
            return (false, false);
        }
        (true, self.first_fall_back(theme, look))
    }
}

/// A layout source's file of an id, if it has one.
pub type Source<'a> = dyn Fn(&str) -> Option<String> + 'a;

/// Kotlin `SceneLayouts.load` without the app's key data and refusals: layout `id` of `text` with its fragments, a
/// fragment the source lacks `back`'s (a pack's k18 including the app's grouped-bottom).
pub fn read(id: &str, text: &Source, back: Option<&Source>) -> Result<(Layout, OMap<String, Fragment>), String> {
    let source = text(id).ok_or_else(|| format!("{id} unread"))?;
    let layout = match reader::layout(&source) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return Err(problems(id, &p)),
    };
    let mut fragments: OMap<String, Fragment> = Vec::new();
    for part in &layout.parts {
        let Part::Include(inc) = part else { continue };
        if fragments.iter().any(|(s, _)| *s == inc.src) {
            continue;
        }
        let t = text(&inc.src)
            .or_else(|| back.and_then(|b| b(&inc.src)))
            .ok_or_else(|| format!("{id}: no fragment {}", inc.src))?;
        match reader::fragment(&t) {
            Parsed::Ok { value, .. } => fragments.push((inc.src.clone(), value)),
            Parsed::Failed(p) => return Err(problems(&format!("{id}: fragment {}", inc.src), &p)),
        }
    }
    Ok((layout, fragments))
}

fn problems(of: &str, p: &[crate::parsed::Problem]) -> String {
    format!("{of}: {}", p.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
}

/// Kotlin `SceneKeyCell.build`'s layout: the one key, of the cell's attributes.
pub fn cell_layout(attrs: KeyAttrs) -> Layout {
    let key = Key {
        id: KEY.into(),
        condition: None,
        attrs,
        popup: None,
        menu: Vec::new(),
        line: 0,
        variants: Vec::new(),
        letters: None,
        lean: None,
        place: None,
    };
    let row = Row {
        id: None,
        indent: 0.0,
        end_indent: 0.0,
        height: 1.0,
        condition: None,
        split: RowSplit::Halves,
        defaults: KeyAttrs::default(),
        cells: vec![Cell::Key(key)],
        line: 0,
    };
    Layout {
        id: KEY.into(),
        name: KEY.into(),
        family: KEY.into(),
        columns: 1.0,
        on_split: OnSplit::None,
        defaults: KeyAttrs::default(),
        parts: vec![Part::Row(row)],
        preview: false,
        popups: false,
        based_on: None,
        meta: None,
        pads: None,
    }
}

/// Kotlin `SceneKeyCell.faded`: a cell's label at `alpha` of its own, its stroke and shadow too. A mixed-font label is
/// several texts; never a mark that happens to read as the label. A sticker stands for the label, and so does the
/// label drawn while it is not decoded.
pub fn label_faded(op: &Op, alpha: f64) -> Op {
    match op {
        Op::Text(t) if t.part.as_deref() == Some(DrawnPart::Label.xml()) => popups::faded(op, alpha),
        Op::Sticker { file, bx, alpha: a, stand_in } => Op::Sticker {
            file: file.clone(),
            bx: *bx,
            alpha: a * alpha,
            stand_in: stand_in.iter().map(|o| label_faded(o, alpha)).collect(),
        },
        _ => op.clone(),
    }
}
