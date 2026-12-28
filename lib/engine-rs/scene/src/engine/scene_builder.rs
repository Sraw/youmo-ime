//! A layout, a theme and an environment made one `Scene` (the board's; popups are Popups').
use super::bar_look;
use super::content::{self, Content, DRAWN_TEXT, GlyphClass, KeyContent, Looks, MarkDrawn, measure};
use super::drawn::{Drawn, Part, PlacedIcon, to_box};
use super::env::{Env, Shift};
use super::expand::{self, ExpandedKey, ExpandedRow, Item};
use super::faces::{self, FaceGeometry};
use super::measure::{IconSizes, TextMeasurer};
use super::pads;
use super::paint::Paint;
use super::place::{self, Placed};
use super::popups::{self, FitWords};
use crate::keys::scroll_defaults::{self, ScrollItem};
use crate::keys::{scroll_lists, slot_defaults};
use crate::kt::{OMap, oget};
use crate::layout::model::{DEFAULT_SHOW, Direction, Face, Fragment, Layout, OnSplit, Slot};
use crate::layout::reader::SCROLL;
use crate::parsed::{Parsed, Problems, safely};
use crate::rules::key_mark_yield::{self as yield_, Board, Member, NO_GLYPH};
use crate::rules::key_names::PANEL_LOCK;
use crate::rules::split_keyboard::{self, Dock, Placement};
use crate::scene::{KeyEffect, KeyNode, KeyState, MAX_PRESS_MS, MarkFate, Motion, Op, Scene, SlotNode, States};
use crate::shape::{Point, Rect, Shape, coerce_in, kmin};
use crate::theme::Theme;
use crate::theme::cascade::{Cascade, Cascades, KeyLook, TextLook, Values};
use crate::theme::colors::{Argb, ColorExpr};
use crate::theme::selector::{Set, Target};
use crate::theme::values::{Effect, Value};
use std::rc::Rc;

pub const GAP_DP: f64 = 1.0;
pub const SCROLL_TEXT_DP: f64 = 16.0;
/// The longest [MarkContent::ladder](crate::engine::mark_content::MarkContent::ladder): a text's two characters and
/// 「…」, one and 「…」, then its icon.
pub const LADDER_STEPS: i32 = 3;
pub const SIDE_BUTTONS: &str = "side-buttons";
const FIT_LEAST: f64 = 0.5;
const ROUNDING: f64 = 1e-6;
const SNAP: f64 = 0.5;
const FIT_STEPS: i32 = 16;
const FULL_PAD: &str = "full";
const PARTS: [Part; 6] = [Part::Label, Part::Icon, Part::Badge, Part::Mark, Part::Shortcut, Part::Hint];

/// A key's looks in one set of states: its face's (the user's key style laid over) and each part's text.
struct StateLooks {
    states: States,
    key: Values,
    parts: Vec<Values>,
}

struct Styled {
    states: States,
    sets: Vec<StateLooks>,
    own_sound: Option<String>,
}

impl Styled {
    fn set(&self, s: &States) -> &StateLooks {
        self.sets.iter().find(|x| x.states == *s).expect("a state set of the key")
    }
}

struct Prepared {
    placed: Placed,
    geometry: Vec<(States, FaceGeometry)>,
    content: KeyContent,
}

impl Prepared {
    fn geometry(&self, s: &States) -> &FaceGeometry {
        &self.geometry.iter().find(|(x, _)| x == s).expect("a state set of the key").1
    }
}

struct Settled {
    glyph: Option<Drawn>,
    marks: Vec<Option<Drawn>>,
}

pub struct SceneBuilder<'a> {
    theme: Rc<Theme>,
    env: &'a Env,
    measurer: &'a dyn TextMeasurer,
    cascade: Rc<Cascade>,
    unflat: Rc<Cascade>,
    content: Content<'a>,
    /// What is behind the keys whose faces the user's key style took away.
    bare: Option<Argb>,
}

impl<'a> SceneBuilder<'a> {
    pub fn new(
        theme: Rc<Theme>,
        env: &'a Env,
        measurer: &'a dyn TextMeasurer,
        icons: &'a dyn IconSizes,
        cascades: Option<&Cascades>,
    ) -> SceneBuilder<'a> {
        let own;
        let cascades = match cascades {
            Some(c) => {
                assert!(Rc::ptr_eq(&c.theme, &theme), "the cascades of another theme");
                c
            }
            None => {
                own = Cascades::new(theme.clone());
                &own
            }
        };
        let scenes = env.scene_set();
        let mut unflat_scenes = scenes.clone();
        unflat_scenes.remove("flat");
        let themed = theme.icons.iter().map(|(k, _)| k.clone()).collect();
        let cascade = cascades.of(&scenes);
        SceneBuilder {
            bare: env.key_style.as_ref().filter(|k| k.flat).and_then(|_| bar_look::bare_ground(&cascade, &theme)),
            cascade,
            unflat: cascades.of(&unflat_scenes),
            content: Content::new(env, measurer, icons, themed),
            theme,
            env,
            measurer,
        }
    }

    fn cascade_for(&self, face: Option<Face>) -> &Cascade {
        if face == Some(Face::Keep) { &self.unflat } else { &self.cascade }
    }

    fn over(&self, v: Values) -> Values {
        match self.env.key_style.as_ref().filter(|k| !k.none()) {
            Some(o) => Rc::new(o.on(&v, self.env.landscape, self.env.compact)),
            None => v,
        }
    }

    fn on_bare(&self, v: Values) -> Values {
        let Some(ground) = self.bare else { return v };
        let look = TextLook::new(&v, &self.theme);
        let outlined = look.stroke().and_then(|s| s.color).map(|c| self.theme.color(&c));
        if outlined.is_some_and(|c| bar_look::on_bare(c, ground, &self.theme) == c && !c.transparent()) {
            return v;
        }
        let mut out: Option<OMap<String, Value>> = None;
        for (name, was) in [("color", look.color()), ("icon-color", look.icon_color())] {
            let now = bar_look::on_bare(was, ground, &self.theme);
            if now != was {
                let values = out.get_or_insert_with(|| (*v).clone());
                crate::kt::oput(values, name.into(), Value::OfColor(ColorExpr::Literal(now)));
            }
        }
        out.map_or(v.clone(), Rc::new)
    }

    fn paint(&self) -> Paint<'_> {
        Paint { theme: &self.theme, density: self.env.density }
    }

    fn looks<'l>(&'l self, s: &'l StateLooks) -> Looks<'l> {
        let theme: &'l Theme = &self.theme;
        Looks {
            of: Box::new(move |p: Part| {
                TextLook::new(&s.parts[PARTS.iter().position(|x| *x == p).expect("a part")], theme)
            }),
        }
    }

    fn key_look<'l>(&'l self, s: &'l StateLooks) -> KeyLook<'l> {
        KeyLook { v: &s.key, theme: &self.theme }
    }

    /// The popups' builder unguarded; the platforms call the `Parsed` methods below, which catch a panic as `build` does.
    pub fn popups(&self) -> popups::PopupBuilder<'_> {
        popups::PopupBuilder {
            theme: &self.theme,
            env: self.env,
            measurer: self.measurer,
            icons: self.content.icons,
            cascade: &self.cascade,
        }
    }

    /// Never panics: an engine fault is a problem too, so a bad imported file cannot take the keyboard down.
    pub fn build(&self, layout: &Layout, fragments: &OMap<String, Fragment>) -> Parsed<Scene> {
        safely("the scene could not be built", 0, || self.scene(layout, &self.expand(layout, fragments)))
    }

    /// [build] where [rows], the layout's as `expand::rows` has them for this env and no split side, are at hand.
    pub fn build_of(
        &self,
        layout: &Layout,
        fragments: &OMap<String, Fragment>,
        rows: &Parsed<Vec<ExpandedRow>>,
    ) -> Parsed<Scene> {
        if self.env.split || padless(layout, self.env) || !self.env.marks.nine_one.is_empty() {
            return self.build(layout, fragments);
        }
        safely("the scene could not be built", 0, || self.scene(layout, rows))
    }

    pub fn preview(&self, text: &str, key_width: f64, size: Option<f64>) -> Parsed<Scene> {
        self.safely("preview", |p| p.preview(text, key_width, size))
    }

    /// [preview] of words, made to fit by [fit]; [asked]: how many texts the measurer lacked so far.
    pub fn preview_words(&self, text: &str, key_width: f64, fit: FitWords, asked: &dyn Fn() -> usize) -> Parsed<Scene> {
        self.safely("preview", |p| p.preview_words(text, key_width, fit, asked))
    }

    pub fn popup_motion(&self, widget: &str) -> Parsed<Option<popups::PopupMotion>> {
        self.safely("popup motion", |p| p.motion(widget))
    }

    pub fn preview_words_size(&self) -> Parsed<(f64, f64)> {
        self.safely("preview words size", |p| p.words_size())
    }

    pub fn preview_padding(&self) -> Parsed<f64> {
        self.safely("preview padding", |p| p.padding())
    }

    pub fn preview_width(&self, text: &str, size: f64) -> Parsed<f64> {
        self.safely("preview width", |p| p.preview_width(text, size))
    }

    pub fn popup_keys(
        &self,
        labels: &[String],
        columns: i32,
        room: Option<f64>,
        min_width: f64,
        height: f64,
    ) -> Parsed<popups::PopupKeys> {
        self.safely("popup keys", |p| p.popup_keys(labels, columns, room, min_width, height))
    }

    pub fn popup(&self, labels: &[String], rows: &[Vec<i32>], keys: popups::PopupKeys, selected: i32) -> Parsed<Scene> {
        self.safely("popup", |p| p.popup(labels, rows, keys, selected))
    }

    pub fn menu_keys(&self, cells: &[popups::MenuCell]) -> Parsed<popups::PopupKeys> {
        self.safely("menu keys", |p| p.menu_keys(cells))
    }

    pub fn menu(&self, cells: &[popups::MenuCell], order: &[i32], selected: i32, disabled: &[i32]) -> Parsed<Scene> {
        self.safely("menu", |p| p.menu(cells, order, selected, disabled))
    }

    fn safely<T>(&self, what: &str, make: impl FnOnce(&popups::PopupBuilder<'_>) -> T) -> Parsed<T> {
        safely(&format!("the {what} could not be built"), 0, || Parsed::ok(make(&self.popups())))
    }

    fn scene(&self, layout: &Layout, rows: &Parsed<Vec<ExpandedRow>>) -> Parsed<Scene> {
        let env = self.env;
        let mut warnings = Problems::new();
        if padless(layout, env) {
            warnings.add(0, "a number pad with no pad= given: the full pad");
        }
        let placement = self.placement(layout);
        let rows = match rows {
            Parsed::Ok { value, .. } => value,
            Parsed::Failed(p) => return Parsed::Failed(p.clone()),
        };
        let board = self.board(placement);
        let placed = match place::rows(rows, layout.columns, layout.on_split, env, Some(board), &mut warnings, true) {
            Parsed::Ok { value, .. } => value,
            Parsed::Failed(p) => return Parsed::Failed(p),
        };
        let keyed: Vec<(&Placed, &ExpandedKey)> =
            placed.iter().filter_map(|p| if let Item::Key(k) = &p.item { Some((p, &**k)) } else { None }).collect();
        let styled: Vec<Styled> = keyed.iter().map(|(_, k)| self.styled(&layout.id, k)).collect();
        let labels = keyed.iter().zip(&styled);
        let labels = labels.map(|((_, k), s)| self.content.label_length(k, &self.looks(s.set(&s.states))));
        self.content.most.set(content::share(&labels.collect::<Vec<_>>()));
        let shaped: Vec<Vec<(States, FaceGeometry)>> =
            keyed.iter().enumerate().map(|(i, (p, k))| self.shaped(p, k, &styled[i])).collect();
        let mut keys: Vec<Prepared> = keyed
            .iter()
            .enumerate()
            .map(|(i, (p, k))| self.prepare(p, k, &styled[i], &shaped[i], Some(&mut warnings), &Vec::new()))
            .collect();
        let cells: Vec<Placed> =
            match place::rows(rows, layout.columns, layout.on_split, env, Some(board), &mut Problems::new(), false) {
                Parsed::Ok { value, .. } => value.into_iter().filter(|p| matches!(p.item, Item::Key(_))).collect(),
                Parsed::Failed(p) => return Parsed::Failed(p),
            };
        let loose_of = |keys: &[Prepared], i: usize, short: &OMap<i32, i32>| -> KeyContent {
            if keys[i].content.marks.is_empty() {
                return keys[i].content.clone();
            }
            let k = keyed[i].1;
            let cell = cells[i].cell;
            let st = styled[i].set(&styled[i].states);
            let face = k.attrs.face.unwrap_or(Face::Default);
            let g = faces::of(
                &cell,
                &self.key_look(st),
                face,
                k.attrs.margin.unwrap_or(true),
                env.flat && k.attrs.face != Some(Face::Keep),
                env.density,
            );
            let every: Vec<Looks<'_>> = styled[i].sets.iter().map(|s| self.looks(s)).collect();
            let every_refs: Vec<&Looks<'_>> = every.iter().collect();
            self.fitted(
                self.content.of(k, &cell, &g.content, &self.looks(st), Some(&g), false, short, &every_refs),
                None,
            )
        };
        let mut loose: Vec<KeyContent> = (0..keyed.len()).map(|i| loose_of(&keys, i, &Vec::new())).collect();
        let mut short: OMap<usize, OMap<i32, i32>> = Vec::new();
        for _ in 1..=LADDER_STEPS {
            let empty = Vec::new();
            let more: Vec<(usize, Vec<i32>)> = (0..keyed.len())
                .map(|i| (i, self.roomless(i, &loose[i], oget(&short, &i).unwrap_or(&empty))))
                .filter(|(_, js)| !js.is_empty())
                .collect();
            if more.is_empty() {
                break;
            }
            for (i, js) in &more {
                let mut now = oget(&short, i).cloned().unwrap_or_default();
                for j in js {
                    let n = oget(&now, j).copied().unwrap_or(0) + 1;
                    crate::kt::oput(&mut now, *j, n);
                }
                crate::kt::oput(&mut short, *i, now);
            }
            for (i, _) in &more {
                let s = oget(&short, i).expect("just put");
                keys[*i] = self.prepare(keyed[*i].0, keyed[*i].1, &styled[*i], &shaped[*i], None, s);
            }
            for (i, _) in &more {
                loose[*i] = loose_of(&keys, *i, oget(&short, i).expect("just put"));
            }
        }
        let shortened: Vec<usize> = short.iter().filter(|(_, s)| !s.is_empty()).map(|(i, _)| *i).collect();
        let settled = self.settle(&keys, &loose, &shortened);
        let nodes: Vec<KeyNode> =
            keys.iter().enumerate().map(|(i, k)| self.node(keyed[i].1, k, &styled[i], &settled[i])).collect();
        let mut slots: Vec<SlotNode> = placed
            .iter()
            .filter_map(|p| {
                let Item::Slot(s) = &p.item else { return None };
                let face = self.surface(&layout.id, s.id.as_deref(), s.look.as_deref(), &s.classes, s.face, &p.cell);
                Some(if s.kind == pads::KIND {
                    self.pad(&layout.id, s, &p.cell, face)
                } else {
                    let mut ops = face;
                    ops.extend(self.scroll_items(&layout.id, s, &p.cell));
                    SlotNode {
                        ops,
                        list: s.list.clone(),
                        direction: s.direction,
                        show: s.show,
                        ..SlotNode::new(s.kind.clone(), s.id.clone(), p.cell)
                    }
                })
            })
            .collect();
        let whole = Rect::new(0.0, 0.0, env.width, env.height);
        if let Some(r) = side_room(&board, &whole) {
            slots.push(SlotNode::new(SIDE_BUTTONS.into(), None, r));
        }
        let mut base = self.base(&whole);
        base.extend(self.gaps(&placed));
        let mut scene = Scene::new(env.width, env.height, base, nodes, slots);
        scene.board = board;
        scene.preview = layout.preview;
        scene.popups = layout.popups;
        scene.warnings = warnings.all().to_vec();
        Parsed::Ok { value: scene, warnings: Vec::new() }
    }

    fn gaps(&self, placed: &[Placed]) -> Vec<Op> {
        let rooms: Vec<&Placed> = placed.iter().filter(|p| matches!(p.item, Item::SplitRoom)).collect();
        if rooms.is_empty() {
            return Vec::new();
        }
        let v = self.cascade.of(&Target::widget("split-gap"));
        let look = KeyLook { v: &v, theme: &self.theme };
        if look.fill().is_none() {
            return Vec::new();
        }
        rooms
            .iter()
            .filter_map(|p| {
                self.paint()
                    .fill(&Shape::Rect(p.cell, faces::radii(&look.radius(), &p.cell, self.env.density)), look.fill())
            })
            .collect()
    }

    fn placement(&self, layout: &Layout) -> Option<Placement> {
        let env = self.env;
        if env.floating.is_some() {
            return None;
        }
        split_keyboard::placement(env.one_handed, env.dock, env.split, layout.on_split != OnSplit::Side, env.width_dp())
    }

    fn board(&self, placement: Option<Placement>) -> Rect {
        let env = self.env;
        let Some(p) = placement else { return Rect::new(0.0, 0.0, env.width, env.height) };
        let w = p.width_dp as f64 * env.density;
        if p.side == Dock::Left {
            Rect::new(0.0, 0.0, w, env.height)
        } else {
            Rect::new(env.width - w, 0.0, env.width, env.height)
        }
    }

    fn base(&self, b: &Rect) -> Vec<Op> {
        let v = self.cascade.of(&Target::widget("keyboard"));
        let look = KeyLook { v: &v, theme: &self.theme };
        self.paint()
            .fill(&Shape::Rect(*b, faces::radii(&look.radius(), b, self.env.density)), look.fill())
            .into_iter()
            .collect()
    }

    fn slot_target(&self, board: &str, id: Option<&str>, look: Option<&str>, classes: &[String]) -> Target {
        let mut cs: Set = look.into_iter().map(str::to_string).collect();
        cs.extend(classes.iter().cloned());
        Target {
            board: Some(board.into()),
            key: id.map(str::to_string),
            classes: cs,
            slot: true,
            base: self.env.base.clone(),
            ..Target::widget("key")
        }
    }

    fn surface(
        &self,
        board: &str,
        id: Option<&str>,
        look: Option<&str>,
        classes: &[String],
        face: Face,
        cell: &Rect,
    ) -> Vec<Op> {
        if look.is_none() || face == Face::None {
            return Vec::new();
        }
        let v = self.cascade_for(Some(face)).of(&self.slot_target(board, id, look, classes));
        let l = KeyLook { v: &v, theme: &self.theme };
        self.paint().face(
            &faces::of(cell, &l, face, true, self.env.flat && face != Face::Keep, self.env.density),
            &l,
            false,
        )
    }

    fn scroll_items(&self, board: &str, s: &Slot, cell: &Rect) -> Vec<Op> {
        let env = self.env;
        if env.scroll_items.is_none() {
            return Vec::new();
        }
        let Some(id) = scroll_category(env, &s.kind, s.list.as_deref()) else { return Vec::new() };
        let items = scroll_list(env, &id);
        let nine_side = s.kind == scroll_lists::NINE_SIDE;
        let show = if nine_side { DEFAULT_SHOW } else { s.show };
        let vertical = nine_side || s.direction == Direction::Vertical;
        let t = Target {
            board: Some(board.into()),
            classes: ["letter", "alt-text"].iter().map(|s| s.to_string()).collect(),
            part: Some(Part::Label.xml().into()),
            base: env.base.clone(),
            ..Target::widget("key")
        };
        let v = self.cascade.of(&t);
        let look = TextLook::new(&v, &self.theme);
        let mut size = SCROLL_TEXT_DP * env.density;
        // a preview's low row leaves a face lower than the text
        if !vertical {
            let on = self.cascade_for(Some(s.face)).of(&self.slot_target(
                board,
                s.id.as_deref(),
                s.look.as_deref(),
                &s.classes,
            ));
            let l = KeyLook { v: &on, theme: &self.theme };
            let flat = env.flat && s.face != Face::Keep;
            size = kmin(size, faces::of(cell, &l, s.face, s.look.is_some(), flat, env.density).content.height());
        }
        let mut out = Vec::new();
        for (n, item) in items.iter().take(show.max(0) as usize).enumerate() {
            let n = n as f64;
            let b = if vertical {
                let h = cell.height() / show as f64;
                Rect::new(cell.left, cell.top + n * h, cell.right, cell.top + (n + 1.0) * h)
            } else {
                let w = cell.width() / show as f64;
                Rect::new(cell.left + n * w, cell.top, cell.left + (n + 1.0) * w, cell.bottom)
            };
            let d = self.scroll_item(&id, item, &b, &look, size);
            out.extend(self.paint().content(&d, &|_| TextLook::new(&v, &self.theme)));
        }
        out
    }

    fn scroll_item(&self, id: &str, item: &ScrollItem, b: &Rect, look: &TextLook<'_>, size: f64) -> Drawn {
        let env = self.env;
        match item {
            ScrollItem::Command(key) => {
                let name = slot_defaults::icon(key);
                let (w, h) = self.content.icons.dp(&name);
                let k = kmin(kmin(1.0, b.width() / (w * env.density)), b.height() / (h * env.density));
                let (w, h) = (w * env.density * k, h * env.density * k);
                Drawn::of_icon(PlacedIcon {
                    name,
                    bx: Rect::new(
                        b.center_x() - w / 2.0,
                        b.center_y() - h / 2.0,
                        b.center_x() + w / 2.0,
                        b.center_y() + h / 2.0,
                    ),
                    part: Part::Icon,
                })
            }
            ScrollItem::Text { .. } | ScrollItem::Variables(_) => {
                let label =
                    scroll_lists::label(id, item, env.input.ime.as_deref(), &env.texts.punctuation).unwrap_or_default();
                measure(self.measurer, content::readable(&label, DRAWN_TEXT), look, look.weight(), size)
                    .squeezed(b.width())
                    .at(b.center_x(), b.center_y(), Part::Label)
            }
        }
    }

    fn pad(&self, board: &str, s: &Slot, cell: &Rect, face: Vec<Op>) -> SlotNode {
        let target = self.slot_target(board, s.id.as_deref(), s.look.as_deref(), &s.classes);
        let v = self.cascade.of(&target);
        let b = match s.look.as_ref().filter(|_| s.face != Face::None) {
            Some(_) => {
                let cv = self.cascade_for(Some(s.face)).of(&target);
                faces::of(
                    cell,
                    &KeyLook { v: &cv, theme: &self.theme },
                    s.face,
                    true,
                    self.env.flat && s.face != Face::Keep,
                    self.env.density,
                )
                .face
                .map_or(*cell, |f| f.bounds())
            }
            None => *cell,
        };
        let mut ops = face;
        ops.extend(pads::grid(&v, &self.theme, &b, self.env.density));
        SlotNode {
            ops,
            ink: Some(pads::ink(&v, &self.theme, self.env.density)),
            ..SlotNode::new(s.kind.clone(), s.id.clone(), *cell)
        }
    }

    fn styled(&self, board: &str, key: &ExpandedKey) -> Styled {
        let c = self.cascade_for(key.attrs.face);
        let states = self.states_of(key);
        let mut classes: Set = Set::new();
        classes.insert(key.kind().to_string());
        classes.extend(key.attrs.classes.iter().flatten().cloned());
        let mut pressed = states.clone();
        pressed.insert(KeyState::Pressed);
        let mut sets = Vec::new();
        for s in [states.clone(), pressed] {
            if sets.iter().any(|x: &StateLooks| x.states == s) {
                continue;
            }
            let mut target = Target {
                board: Some(board.into()),
                key: Some(key.key.id.clone()),
                role: key.attrs.role.clone(),
                classes: classes.clone(),
                states: s.iter().map(|x| x.xml().to_string()).collect(),
                base: self.env.base.clone(),
                ..Target::widget("key")
            };
            let key_v = self.over(c.of(&target));
            let parts = PARTS
                .iter()
                .map(|p| {
                    target.part = Some(p.xml().into());
                    self.on_bare(c.of(&target))
                })
                .collect();
            sets.push(StateLooks { states: s, key: key_v, parts });
        }
        let own_sound = if self.theme.key_sounds.is_empty() {
            None
        } else {
            self.theme.key_sound(&self.key_target(board, key, Set::new(), None)).map(str::to_string)
        };
        Styled { states, sets, own_sound }
    }

    fn padless_env(&self, layout: &Layout) -> Env {
        let mut e = self.env.clone();
        if padless(layout, self.env) {
            e.input.pad = Some(FULL_PAD.into());
        }
        e
    }

    fn expanded_keys(&self, layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<ExpandedKey> {
        match self.expand(layout, fragments) {
            Parsed::Ok { value, .. } => value
                .into_iter()
                .flat_map(|r| r.items)
                .filter_map(|i| match i {
                    expand::Item::Key(k) => Some(Rc::unwrap_or_clone(k)),
                    _ => None,
                })
                .collect(),
            Parsed::Failed(_) => Vec::new(),
        }
    }

    fn key_target(&self, board: &str, key: &ExpandedKey, states: Set, part: Option<String>) -> Target {
        let mut classes: Set = Set::new();
        classes.insert(key.kind().to_string());
        classes.extend(key.attrs.classes.iter().flatten().cloned());
        Target {
            board: Some(board.into()),
            key: Some(key.key.id.clone()),
            role: key.attrs.role.clone(),
            classes,
            states,
            part,
            base: self.env.base.clone(),
            ..Target::widget("key")
        }
    }

    /// The keys of [roles] that some state set leaves with nothing on them, no label or icon shown and
    /// no picture; [expanded] keeps each form's keys across calls, as the scene sets tried share them. Its key is the
    /// form alone: shared only between envs of one `input` and `shift` (the blank check's), which the expansion reads.
    pub fn blanks(
        &self,
        layout: &Layout,
        fragments: &OMap<String, Fragment>,
        roles: &[&str],
        state_sets: &[States],
        expanded: &mut std::collections::HashMap<String, Vec<ExpandedKey>>,
    ) -> Vec<(String, States)> {
        let form = format!(
            "{}|{}|{}|{}|{}|{}",
            layout.id,
            self.env.landscape,
            self.env.compact,
            self.env.floating.is_some(),
            self.env.split,
            self.env.is_one_handed()
        );
        let keys = expanded.entry(form).or_insert_with(|| self.expanded_keys(layout, fragments));
        let mut out = Vec::new();
        for key in keys.iter() {
            if !key.attrs.role.as_deref().is_some_and(|r| roles.contains(&r)) {
                continue;
            }
            let c = self.cascade_for(key.attrs.face);
            let own = self.states_of(key);
            let mut tried: Vec<States> = Vec::new();
            for s in state_sets {
                let u: States = own.union(s).cloned().collect();
                if !tried.contains(&u) {
                    tried.push(u);
                }
            }
            for states in tried.into_iter().flat_map(|s| {
                let mut p = s.clone();
                p.insert(KeyState::Pressed);
                [s, p]
            }) {
                let xml: Set = states.iter().map(|x| x.xml().to_string()).collect();
                let hides = |part: Part| {
                    TextLook::new(
                        &c.of(&self.key_target(&layout.id, key, xml.clone(), Some(part.xml().into()))),
                        &self.theme,
                    )
                    .hidden()
                };
                let shown = (key.label.is_some() && !hides(Part::Label)) || (key.icon.is_some() && !hides(Part::Icon));
                let hidden = !shown && (key.label.is_some() || key.icon.is_some());
                let v = c.of(&self.key_target(&layout.id, key, xml, None));
                let look = KeyLook { v: &v, theme: &self.theme };
                if hidden
                    && !matches!(look.fill(), Some(crate::theme::values::Fill::Image { .. }))
                    && look.sticker().is_none()
                {
                    out.push((key.key.id.clone(), states));
                }
            }
        }
        out
    }

    /// Each key's own classes, for the theme editor.
    pub fn key_classes(&self, layout: &Layout, fragments: &OMap<String, Fragment>) -> OMap<String, Vec<String>> {
        self.expanded_keys(layout, fragments)
            .into_iter()
            .filter(|k| k.attrs.classes.as_ref().is_some_and(|c| !c.is_empty()))
            .map(|k| (k.key.id.clone(), k.attrs.classes.clone().unwrap_or_default()))
            .collect()
    }

    /// Which style set each value of a key's part, for the theme editor.
    pub fn sources(
        &self,
        layout: &Layout,
        fragments: &OMap<String, Fragment>,
        id: &str,
        part: Option<&str>,
        states: &Set,
    ) -> OMap<String, usize> {
        let keys = self.expanded_keys(layout, fragments);
        let Some(key) = keys.iter().find(|k| k.key.id == id) else { return Vec::new() };
        let mut all: Set = self.states_of(key).iter().map(|x| x.xml().to_string()).collect();
        all.extend(states.iter().cloned());
        self.cascade_for(key.attrs.face).sources(&self.key_target(&layout.id, key, all, part.map(str::to_string)))
    }

    fn expand(&self, layout: &Layout, fragments: &OMap<String, Fragment>) -> Parsed<Vec<ExpandedRow>> {
        let expanding = self.padless_env(layout);
        let side = self.placement(layout).filter(|_| self.env.split).map(|p| match p.side {
            Dock::Right => "right",
            Dock::Left => "left",
            Dock::Full => "full",
        });
        let rows = expand::rows(layout, fragments, &expanding, side);
        if self.env.marks.nine_one.is_empty() || !self.pictures_nine_ones_marks(layout, &rows) {
            return rows;
        }
        let mut expanding = expanding;
        expanding.marks.nine_one.clear();
        expand::rows(layout, fragments, &expanding, side)
    }

    // a theme that hides the label drew ，。？！ in its place, so that is what the key is to type
    fn pictures_nine_ones_marks(&self, layout: &Layout, rows: &Parsed<Vec<ExpandedRow>>) -> bool {
        let Parsed::Ok { value, .. } = rows else { return false };
        value.iter().flat_map(|r| &r.items).any(|i| match i {
            expand::Item::Key(k) if expand::shows_nine_ones_marks(&k.attrs) => {
                self.styled(&layout.id, k).sets.first().is_some_and(|rest| self.looks(rest).label().hidden())
            }
            _ => false,
        })
    }

    fn shaped(&self, placed: &Placed, key: &ExpandedKey, styled: &Styled) -> Vec<(States, FaceGeometry)> {
        let face = key.attrs.face.unwrap_or(Face::Default);
        let flat = self.env.flat && face != Face::Keep;
        let margin = key.attrs.margin.unwrap_or(true);
        styled
            .sets
            .iter()
            .map(|s| {
                (s.states.clone(), faces::of(&placed.cell, &self.key_look(s), face, margin, flat, self.env.density))
            })
            .collect()
    }

    fn prepare(
        &self,
        placed: &Placed,
        key: &ExpandedKey,
        styled: &Styled,
        geometry: &[(States, FaceGeometry)],
        warnings: Option<&mut Problems>,
        short: &OMap<i32, i32>,
    ) -> Prepared {
        let now = styled.set(&styled.states);
        let g = &geometry.iter().find(|(s, _)| *s == styled.states).expect("its states").1;
        let every: Vec<Looks<'_>> = styled.sets.iter().map(|s| self.looks(s)).collect();
        let every_refs: Vec<&Looks<'_>> = every.iter().collect();
        let c = self.content.of(key, &placed.cell, &g.content, &self.looks(now), Some(g), true, short, &every_refs);
        let drawn = self.fitted(c, warnings);
        Prepared {
            placed: placed.clone(),
            geometry: geometry.iter().map(|(s, g)| (s.clone(), clone_geometry(g))).collect(),
            content: drawn,
        }
    }

    fn states_of(&self, key: &ExpandedKey) -> States {
        let env = self.env;
        let mut s = States::new();
        if let Some(x) = oget(&env.states, key.key.id.as_str()) {
            s.extend(x.iter().copied());
        }
        if let Some(x) = key.attrs.role.as_ref().and_then(|r| oget(&env.states, r.as_str())) {
            s.extend(x.iter().copied());
        }
        if oget(&key.attrs.actions, "long-press").map(String::as_str) == Some(PANEL_LOCK)
            && let Some(x) = oget(&env.states, "lock")
        {
            s.extend(x.iter().copied());
        }
        if key.attrs.role.as_deref() == Some("shift") {
            if env.shift == Shift::Once {
                s.insert(KeyState::Shifted);
            }
            if env.shift == Shift::Lock {
                s.insert(KeyState::Locked);
            }
        }
        s
    }

    fn roomless(&self, i: usize, c: &KeyContent, at: &OMap<i32, i32>) -> Vec<i32> {
        let texts: Vec<usize> = (0..c.marks.len())
            .filter(|&j| c.marks[j].text && oget(at, &(j as i32)).copied().unwrap_or(0) < LADDER_STEPS)
            .collect();
        if texts.is_empty() {
            return Vec::new();
        }
        let gap = GAP_DP * self.env.density;
        let m = self.member(c, i, !at.is_empty());
        if yield_::fits_whole(&m, gap) {
            return Vec::new();
        }
        let b = yield_::board(vec![m.clone()], gap, yield_::MIN_MARK_SCALE);
        let dropped: Vec<i32> = texts.iter().filter(|&&j| b.keys[0].marks[j].is_none()).map(|&j| j as i32).collect();
        if !dropped.is_empty() {
            return dropped;
        }
        let crowded = yield_::crowded(&m, gap);
        texts.iter().filter(|&&j| crowded.contains(&j) && b.mark_scale(&m.marks[j]) < 1.0).map(|&j| j as i32).collect()
    }

    fn settle(&self, keys: &[Prepared], loose: &[KeyContent], shortened: &[usize]) -> Vec<Settled> {
        let gap = GAP_DP * self.env.density;
        let members: Vec<usize> = (0..keys.len())
            .filter(|&i| {
                let c = &keys[i].content;
                (c.yields && c.glyph_class.is_some()) || !c.marks.is_empty()
            })
            .collect();
        let board: Board = yield_::board(
            members.iter().map(|&i| self.member(&loose[i], i, shortened.contains(&i))).collect(),
            gap,
            yield_::MIN_MARK_SCALE,
        );
        let mut out: Vec<Option<Settled>> = (0..keys.len()).map(|_| None).collect();
        for (n, &i) in members.iter().enumerate() {
            let c = &keys[i].content;
            let onto = yield_::onto(
                &self.member(c, i, false),
                &self.member(&loose[i], i, shortened.contains(&i)),
                &board,
                &board.keys[n],
            );
            let drawn = c.glyph_class.filter(|_| c.yields).and_then(|cls| {
                c.glyph.as_ref().map(|g| {
                    let grows = g.grows(self.measurer);
                    g.drawn_at(
                        to_box(&onto.glyph),
                        board.scale(class_of(c, cls, i)),
                        grows.as_ref().map(|x| x as &dyn yield_::Grows),
                    )
                })
            });
            let (glyph, moved) = match &drawn {
                Some(d) => {
                    let (w, changed) = within(d, &c.room, c.anchor.map(|a| a.0));
                    (Some(w), changed)
                }
                None => (c.glyph.clone(), false),
            };
            let s = if drawn.is_some() && moved {
                let gi = glyph.as_ref().expect("a glyph").ink;
                yield_::again(
                    &self.member(c, i, false),
                    yield_::Ink::new(gi.left, gi.top, gi.right, gi.bottom),
                    &board,
                    &onto,
                    gap,
                )
            } else {
                onto
            };
            let marks = c
                .marks
                .iter()
                .enumerate()
                .map(|(j, m)| {
                    s.marks[j].map(|at| {
                        let grows = m.drawn.grows(self.measurer);
                        let mark = self.mark(m);
                        m.drawn.mark_at(
                            to_box(&at),
                            yield_::drawn_scale(&mark, &at, board.mark_scale(&mark)),
                            grows.as_ref().map(|x| x as &dyn yield_::Grows),
                        )
                    })
                })
                .collect();
            out[i] = Some(Settled { glyph, marks });
        }
        out.into_iter()
            .enumerate()
            .map(|(i, s)| {
                s.unwrap_or_else(|| Settled {
                    glyph: keys[i].content.glyph.clone(),
                    marks: keys[i].content.marks.iter().map(|m| Some(m.drawn.clone())).collect(),
                })
            })
            .collect()
    }

    fn fitted(&self, c: KeyContent, warnings: Option<&mut Problems>) -> KeyContent {
        let Some(g) = c.glyph.as_ref().filter(|g| !g.texts.is_empty() && g.ink.width() > 0.0) else { return c };
        let classed = c.yields && c.glyph_class.is_some();
        let least = if classed { 1.0 - yield_::MAX_CLASS_SHRINK } else { 1.0 };
        let py = c.anchor.map(|a| a.1).unwrap_or(if classed && c.glyph_class == Some(GlyphClass::Main) {
            c.baseline
        } else {
            g.ink.center_y()
        });
        let ax = c.anchor.map(|a| a.0);
        let alone = self.alone(g, &c.room, least, py, ax, warnings);
        let (placed, _) = within(&alone, &c.room, ax);
        KeyContent { glyph: Some(placed), ..c }
    }

    fn alone(
        &self,
        g: &Drawn,
        room: &Rect,
        least: f64,
        py: f64,
        ax: Option<f64>,
        warnings: Option<&mut Problems>,
    ) -> Drawn {
        let grows = g.grows(self.measurer);
        let shrunk = |s: f64| -> Drawn {
            let d = grows.as_ref().map(|x| yield_::Grows::at(x, s));
            let w = g.ink.width() * s + d.map_or(0.0, |d| d.left + d.right);
            let top = py + (g.ink.top - py) * s - d.map_or(0.0, |d| d.top);
            let bottom = py + (g.ink.bottom - py) * s + d.map_or(0.0, |d| d.bottom);
            let b = match ax {
                None => Rect::new(room.center_x() - w / 2.0, top, room.center_x() + w / 2.0, bottom),
                Some(ax) => {
                    let l = across(room, Some(ax), w);
                    Rect::new(l, top, l + w, bottom)
                }
            };
            g.drawn_at(b, s, grows.as_ref().map(|x| x as &dyn yield_::Grows))
        };
        let fits = |f: &Drawn| {
            f.ink.width() * least
                + f.grows(self.measurer).map_or(0.0, |x| {
                    let d = yield_::Grows::at(&x, least);
                    d.left + d.right
                })
                <= room.width()
        };
        if room.width() <= 0.0 || g.ink.width() <= room.width() || fits(g) {
            return g.clone();
        }
        let s = kmin(1.0, room.width() / (g.ink.width() * least));
        let fit = shrunk(s);
        if fits(&fit) {
            return fit;
        }
        let (mut lo, mut hi) = (s * FIT_LEAST, s);
        for _ in 0..FIT_STEPS {
            let m = (lo + hi) / 2.0;
            if fits(&shrunk(m)) { lo = m } else { hi = m }
        }
        let out = shrunk(lo);
        if !fits(&out)
            && let Some(w) = warnings
        {
            let t: String = g.texts.iter().map(|t| t.text.as_str()).collect();
            w.add(0, format!("label {t} not within its room at its least size (rules B §8a)"));
        }
        out
    }

    fn member<'m>(&'m self, c: &'m KeyContent, index: usize, shortened: bool) -> Member<'m> {
        let marks: Vec<yield_::Mark<'m>> = c.marks.iter().map(|m| self.mark(m)).collect();
        let room = yield_::Ink::new(c.room.left, c.room.top, c.room.right, c.room.bottom);
        let Some(cls) = c.glyph_class.filter(|_| c.yields) else {
            return Member {
                edge: c.edge.clone(),
                glyph_class: -1,
                shortened,
                ..Member::new(NO_GLYPH, 0.0, 0.0, marks, room)
            };
        };
        let g = c.glyph.as_ref().expect("a glyph of a class");
        let ink = yield_::Ink::new(g.ink.left, g.ink.top, g.ink.right, g.ink.bottom);
        let main = cls == GlyphClass::Main;
        let (x, y) = c
            .anchor
            .unwrap_or(((ink.left + ink.right) / 2.0, if main { c.baseline } else { (ink.top + ink.bottom) / 2.0 }));
        Member {
            edge: c.edge.clone(),
            moves: !main && c.anchor.is_none(),
            glyph_class: class_of(c, cls, index),
            grows: g.grows(self.measurer).map(|x| Rc::new(x) as Rc<dyn yield_::Grows + 'm>),
            across: !g.texts.is_empty(),
            shortened,
            ..Member::new(ink, x, y, marks, room)
        }
    }

    fn mark<'m>(&'m self, m: &'m MarkDrawn) -> yield_::Mark<'m> {
        let i = m.drawn.ink;
        yield_::Mark {
            drop: m.drop,
            grows: m.drawn.grows(self.measurer).map(|x| Rc::new(x) as Rc<dyn yield_::Grows + 'm>),
            user: m.user(),
            least: if m.last && m.slot.side() {
                yield_::SIDE_LAST_SCALE
            } else {
                yield_::MIN_MARK_SCALE - yield_::HOPELESS_BAND
            },
            ..yield_::Mark::new(yield_::Ink::new(i.left, i.top, i.right, i.bottom), m.slot)
        }
    }

    fn icons_for(&self, key: &ExpandedKey, glyph: &Drawn, looks: &Looks<'_>) -> Drawn {
        if !glyph.icons.iter().any(|i| i.part == Part::Icon) {
            return glyph.clone();
        }
        Drawn {
            icons: glyph
                .icons
                .iter()
                .map(|i| {
                    if i.part == Part::Icon {
                        PlacedIcon { name: self.content.icon(key, looks, &i.name), ..i.clone() }
                    } else {
                        i.clone()
                    }
                })
                .collect(),
            ..glyph.clone()
        }
    }

    fn sticker(&self, key: &ExpandedKey, k: &Prepared, styled: &Styled, set: &StateLooks, file: &str) -> Op {
        let g = k.geometry(&set.states);
        let looks = self.looks(set);
        let stand_in = if !looks.label().hidden() {
            Vec::new()
        } else {
            let theme: &Theme = &self.theme;
            let shown = Looks {
                of: Box::new(move |p: Part| {
                    let t = TextLook::new(&set.parts[PARTS.iter().position(|x| *x == p).expect("a part")], theme);
                    if p == Part::Label { t.shown() } else { t }
                }),
            };
            let every: Vec<Looks<'_>> = styled.sets.iter().map(|s| self.looks(s)).collect();
            let every_refs: Vec<&Looks<'_>> = every.iter().collect();
            match self
                .content
                .of(key, &k.placed.cell, &g.content, &shown, Some(g), true, &Vec::new(), &every_refs)
                .glyph
            {
                Some(gl) => self.paint().content(&self.icons_for(key, &gl, &shown), &|p| (shown.of)(p)),
                None => Vec::new(),
            }
        };
        Op::Sticker { file: file.into(), bx: g.content, alpha: 1.0, stand_in }
    }

    fn node(&self, key: &ExpandedKey, k: &Prepared, styled: &Styled, s: &Settled) -> KeyNode {
        let cell = k.placed.cell;
        let normal = k.geometry(&styled.states);
        let mut faces = std::collections::BTreeMap::new();
        for set in &styled.sets {
            let looks = self.looks(set);
            let look = self.key_look(set);
            let mut ops = self.paint().face(k.geometry(&set.states), &look, set.states.contains(&KeyState::Pressed));
            if let Some(f) = look.sticker() {
                ops.push(self.sticker(key, k, styled, set, f));
            }
            if let Some(g) = &s.glyph {
                ops.extend(self.paint().content(&self.icons_for(key, g, &looks), &|p| (looks.of)(p)));
            }
            for m in s.marks.iter().flatten() {
                ops.extend(self.paint().content(m, &|p| (looks.of)(p)));
            }
            if set.states.contains(&KeyState::Disabled) {
                ops = ops.iter().map(|o| popups::faded(o, popups::DISABLED_ALPHA)).collect();
            }
            faces.insert(set.states.clone(), ops);
        }
        let shape = normal.face.clone().unwrap_or_else(|| normal.pressed.clone());
        let mut pressed = styled.states.clone();
        pressed.insert(KeyState::Pressed);
        let motion = self.motion(
            &self.key_look(styled.set(&styled.states)),
            &self.key_look(styled.set(&pressed)),
            &shape.bounds(),
        );
        let mut fates: Vec<(bool, MarkFate)> = Vec::new();
        for (m, d) in k.content.marks.iter().zip(&s.marks) {
            // fates are told by up or down only: a sideways mark's is not
            if let Some(w) = m.way.as_ref().filter(|w| !w.side) {
                let f = if d.is_none() { MarkFate::Dropped } else { w.fate.clone() };
                match fates.iter_mut().find(|(u, _)| *u == w.up) {
                    Some(e) => e.1 = f,
                    None => fates.push((w.up, f)),
                }
            }
        }
        let a = &key.attrs;
        KeyNode {
            id: key.key.id.clone(),
            copy: k.placed.copy,
            kind: key.kind().into(),
            role: a.role.clone(),
            shape,
            bounds: cell,
            hit: Shape::rect(k.placed.hit.unwrap_or(cell)),
            anchor: Point { x: cell.center_x(), y: cell.center_y() },
            up: Point { x: 0.0, y: -1.0 },
            states: styled.states.clone(),
            faces,
            a11y: key.a11y.clone(),
            actions: a.actions.clone(),
            label: key.label.clone(),
            alt: key.alt.clone(),
            alt_raw: key.alt_raw.clone(),
            popup: key.key.popup.clone(),
            menu: key.key.menu.clone(),
            sound: a.sound.clone().unwrap_or_else(|| "standard".into()),
            own_sound: styled.own_sound.clone(),
            shortcut: a.shortcut.clone(),
            letters: key.key.letters.clone(),
            lean: key.key.leans(),
            face: a.face.unwrap_or(Face::Default),
            margin: a.margin.unwrap_or(true),
            motion,
            fates,
            head: k.placed.head,
            content: normal.content,
        }
    }

    fn motion(&self, normal: &KeyLook<'_>, pressed: &KeyLook<'_>, face: &Rect) -> Option<Motion> {
        let transition = normal.transition().filter(|t| t.ms > 0);
        let scale = pressed.press_scale();
        let sink = pressed.press_sink() * self.env.density;
        let press = pressed.transition().filter(|t| t.ms > 0 && (scale != 1.0 || sink != 0.0)).map(|mut t| {
            t.ms = t.ms.min(MAX_PRESS_MS);
            t
        });
        let effect = match pressed.effect() {
            None => None,
            Some(Effect::Ripple { file, radius, ms }) => {
                Some(KeyEffect::Ripple { file, radius: radius / 100.0 * face.width().hypot(face.height()) / 2.0, ms })
            }
            Some(Effect::Particles { file, count, spread, ms }) => {
                Some(KeyEffect::Particles { file, count, spread: spread * self.env.density, ms })
            }
        };
        let still = transition.is_none()
            && press.is_none()
            && crate::kt::same(scale, 1.0)
            && crate::kt::same(sink, 0.0)
            && effect.is_none();
        (!still).then_some(Motion { transition, press, press_scale: scale, press_sink: sink, effect })
    }
}

fn clone_geometry(g: &FaceGeometry) -> FaceGeometry {
    FaceGeometry {
        face: g.face.clone(),
        shadow: g.shadow.clone(),
        border: g.border,
        pressed: g.pressed.clone(),
        content: g.content,
        line: g.line.clone(),
        depth: g.depth.clone(),
    }
}

fn padless(layout: &Layout, env: &Env) -> bool {
    layout.family == "number" && env.input.pad.is_none()
}

fn side_room(board: &Rect, whole: &Rect) -> Option<Rect> {
    if super::content::same_rect(board, whole) {
        None
    } else if board.left > 0.0 {
        Some(Rect::new(0.0, 0.0, board.left, whole.bottom))
    } else {
        Some(Rect::new(board.right, 0.0, whole.right, whole.bottom))
    }
}

/// Returns the glyph kept within its room, and whether it moved (Kotlin: `!==`).
fn within(g: &Drawn, room: &Rect, ax: Option<f64>) -> (Drawn, bool) {
    if g.texts.is_empty() || (g.ink.left >= room.left - SNAP && g.ink.right <= room.right + SNAP) {
        return (g.clone(), false);
    }
    let w = g.ink.width();
    let left = if w > room.width() + ROUNDING {
        across(room, ax, w)
    } else {
        crate::kt::at_least(kmin(g.ink.left, room.right - w), room.left)
    };
    (g.map_to(Rect::new(left, g.ink.top, left + w, g.ink.bottom), Some(1.0)), true)
}

fn across(room: &Rect, ax: Option<f64>, w: f64) -> f64 {
    match ax {
        Some(ax) if room.width() > 0.0 => ax - coerce_in((ax - room.left) / room.width(), 0.0, 1.0) * w,
        _ => room.center_x() - w / 2.0,
    }
}

fn class_of(c: &KeyContent, cls: GlyphClass, index: usize) -> i32 {
    if c.own {
        3 + index as i32
    } else {
        match cls {
            GlyphClass::Main => 0,
            GlyphClass::Icon => 1,
            GlyphClass::Label => 2,
        }
    }
}

pub fn scroll_category(env: &Env, kind: &str, list: Option<&str>) -> Option<String> {
    if kind != SCROLL && kind != scroll_lists::NINE_SIDE {
        return None;
    }
    let i = &env.input;
    match scroll_lists::shown(kind, list, i.field.as_deref(), i.ime.as_deref(), i.composing) {
        scroll_lists::Shown::Category(id) => Some(id),
        scroll_lists::Shown::Syllables => None,
    }
}

pub fn scroll_list(env: &Env, id: &str) -> Vec<ScrollItem> {
    env.scroll_items.as_ref().and_then(|m| oget(m, id).cloned()).or_else(|| scroll_defaults::of(id)).unwrap_or_default()
}
