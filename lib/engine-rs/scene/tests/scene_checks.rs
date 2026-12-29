//! What every scene the snapshots hold must be, checked rather than looked at: on each key, the
//! label and the marks kept apart and inside its face; the keys' touch areas apart, and together the whole board but
//! its gaps and a split's middle.
mod common;
use common::shots;
use common::{forms, ok};
use std::collections::BTreeSet;
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Input};
use youmo_scene::engine::expand::{self, Item};
use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};
use youmo_scene::engine::place;
use youmo_scene::icons;
use youmo_scene::kt::oget;
use youmo_scene::parsed::Problems;
use youmo_scene::scene::{KeyNode, Op, Scene};
use youmo_scene::scene_text;
use youmo_scene::shape::Rect;
use youmo_scene::theme::Theme;

// a hundredth of a pixel each way, what the snapshots round to
const AREA: f64 = 1e-4;
const EDGE: f64 = 0.01;
const HALF_PX: f64 = 0.5;
const ICON_DP: f64 = 24.0;
const SHORTCUT_ICON_DP: f64 = 11.0;
const SHORTCUT_ICON_COMPACT_DP: f64 = 8.0;
const FLAT_SPACE: &str = "flat space: marks by the key, not its inset pill";
const ICON_ON_COMPACT: &str = "an icon alone at its own 24 dp on a key smaller than it";

struct Drawn {
    name: String,
    board: String,
    env: Env,
    theme: Rc<Theme>,
    scene: Scene,
}

fn drawn() -> Vec<Drawn> {
    shots::drawn()
        .into_iter()
        .map(|(name, board, env, theme)| {
            let theme = theme.read();
            let scene = forms::scene_in(board, &env, &theme);
            Drawn { name, board: board.into(), env, theme, scene }
        })
        .collect()
}

thread_local! {
    static DRAWN: Rc<Vec<Drawn>> = Rc::new(drawn());
}

fn shots_drawn() -> Rc<Vec<Drawn>> {
    DRAWN.with(Rc::clone)
}

#[derive(PartialEq, Clone, Copy)]
enum Part {
    Label,
    Mark,
    Icon,
}

// [square]: an icon's whole box, [bx] its ink
struct Content {
    what: String,
    bx: Rect,
    part: Part,
    text: bool,
    square: Rect,
}

// what a key's drawing puts on it, each text's ink as the measurer has it and each icon's box: the
// label (its part's, each run of it), a mark (any other text; an icon at a shortcut's 11 dp, 8 compact) or an icon (glyph, badge)
fn contents(shot: &Drawn, k: &KeyNode) -> Vec<Content> {
    k.ops(false)
        .iter()
        .filter_map(|op| match op {
            Op::Text(t) => {
                let ink = FixedMeasurer.measure_spaced(&t.text, &t.font, t.weight, t.size, t.letter_spacing).ink;
                let bx = Rect::new(
                    t.x + ink.left * t.scale_x,
                    t.baseline + ink.top,
                    t.x + ink.right * t.scale_x,
                    t.baseline + ink.bottom,
                );
                let part = if t.part.as_deref() == Some("label") { Part::Label } else { Part::Mark };
                Some(Content { what: format!("\"{}\"", t.text), bx, part, text: true, square: bx })
            }
            Op::Icon { name, bx, .. } => {
                let dp = if shot.env.compact { SHORTCUT_ICON_COMPACT_DP } else { SHORTCUT_ICON_DP };
                // its dp in whole pixels, as its ImageView was
                let mark = (bx.height() - dp * shot.env.density).abs() <= HALF_PX + EDGE;
                // an app icon's ink is its paths, as the engine keeps it apart; a theme's own, its whole square
                let ink = icons::ink(name)
                    .filter(|_| oget(&shot.theme.icons, name.as_str()).is_none())
                    .map_or(*bx, |i| i.of(bx));
                Some(Content {
                    what: format!("icon {name}"),
                    bx: ink,
                    part: if mark { Part::Mark } else { Part::Icon },
                    text: false,
                    square: *bx,
                })
            }
            _ => None,
        })
        .collect()
}

fn overlap(a: &Rect, b: &Rect) -> f64 {
    let i = a.intersect(b);
    if i.has_size() { i.width() * i.height() } else { 0.0 }
}

fn inside(b: &Rect, within: &Rect) -> bool {
    b.intersect(&within.inset(-EDGE, -EDGE, -EDGE, -EDGE)) == *b
}

// Why [c] may leave [k]'s face, kept to its cell instead, or None:
// - FLAT_SPACE: flat, the space's face is a pill inset in the key, its marks placed in the whole key;
// - ICON_ON_COMPACT: a key's icon, on a key with no text, at its own 24 dp, taller or wider than the key's face.
fn leeway(shot: &Drawn, k: &KeyNode, c: &Content, all: &[Content]) -> Option<&'static str> {
    let face = k.shape.bounds();
    if shot.env.flat && k.kind == "space" && c.part == Part::Mark {
        Some(FLAT_SPACE)
    } else if c.part == Part::Icon
        && !all.iter().any(|x| x.text)
        && (c.square.height() - ICON_DP * shot.env.density).abs() < EDGE
        && (c.square.height() > face.height() + EDGE || c.square.width() > face.width() + EDGE)
    {
        Some(ICON_ON_COMPACT)
    } else {
        None
    }
}

fn expect_none(check: impl Fn(&Drawn, &KeyNode) -> Vec<String>) {
    let found: Vec<String> = shots_drawn()
        .iter()
        .flat_map(|shot| shot.scene.keys.iter().flat_map(|k| check(shot, k)).collect::<Vec<_>>())
        .collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_texts_of_a_key_keep_apart() {
    expect_none(|shot, k| {
        let b = contents(shot, k);
        let mut out = Vec::new();
        for i in 0..b.len() {
            for j in i + 1..b.len() {
                if overlap(&b[i].bx, &b[j].bx) > AREA {
                    out.push(format!("{} {}: {} and {} meet", shot.name, k.id, b[i].what, b[j].what));
                }
            }
        }
        out
    });
}

// TalkBack has something to read on every key
#[test]
fn every_key_has_something_to_say() {
    expect_none(
        |shot, k| {
            if k.a11y.trim().is_empty() { vec![format!("{} {}: no a11y", shot.name, k.id)] } else { Vec::new() }
        },
    );
}

// within the face, or for the known exceptions (leeway) within the key's cell
#[test]
fn the_texts_of_a_key_keep_to_its_face() {
    expect_none(|shot, k| {
        let all = contents(shot, k);
        all.iter()
            .filter_map(|c| {
                let within = if leeway(shot, k, c, &all).is_some() { k.bounds } else { k.shape.bounds() };
                (!inside(&c.bx, &within)).then(|| {
                    format!(
                        "{} {}: {} {} out of {}",
                        shot.name,
                        k.id,
                        c.what,
                        scene_text::bx(&c.bx),
                        scene_text::bx(&within)
                    )
                })
            })
            .collect()
    });
}

// the exceptions are what theme 3.0 does too, and each still happens somewhere (or it is stale)
#[test]
fn the_face_exceptions_are_still_met() {
    let mut met = BTreeSet::new();
    for shot in shots_drawn().iter() {
        for k in &shot.scene.keys {
            let all = contents(shot, k);
            for c in all.iter().filter(|c| !inside(&c.bx, &k.shape.bounds())) {
                if let Some(l) = leeway(shot, k, c, &all) {
                    met.insert(l);
                }
            }
        }
    }
    assert_eq!(BTreeSet::from([FLAT_SPACE, ICON_ON_COMPACT]), met);
}

#[test]
fn the_keys_touch_areas_keep_apart() {
    let mut met = Vec::new();
    for shot in shots_drawn().iter() {
        let keys = &shot.scene.keys;
        for i in 0..keys.len() {
            for j in i + 1..keys.len() {
                let (a, b) = (&keys[i], &keys[j]);
                if overlap(&a.hit.bounds(), &b.hit.bounds()) > AREA {
                    met.push(format!("{}: {}#{} and {}#{} meet", shot.name, a.id, a.copy, b.id, b.copy));
                }
            }
        }
    }
    assert!(met.is_empty(), "{}", met.join("\n"));
}

// where the board takes no touch: its gaps' cells and a split row's middle (from Place, which the scene does not keep)
fn blanks(shot: &Drawn) -> Vec<Rect> {
    let layout = forms::layout(&shot.board);
    let env = if layout.family == "number" && shot.env.input.pad.is_none() {
        Env { input: Input { pad: Some("full".into()), ..shot.env.input.clone() }, ..shot.env.clone() }
    } else {
        shot.env.clone()
    };
    let rows = ok(expand::rows(&layout, &forms::fragments(), &env, split_side(shot)));
    let placed = ok(place::rows(
        &rows,
        layout.columns,
        layout.on_split,
        &env,
        Some(shot.scene.board),
        &mut Problems::new(),
        true,
    ));
    placed.into_iter().filter(|p| matches!(p.item, Item::Gap(_) | Item::SplitRoom)).map(|p| p.cell).collect()
}

fn split_side(shot: &Drawn) -> Option<&'static str> {
    if shot.env.split && shot.scene.board != Rect::new(0.0, 0.0, shot.env.width, shot.env.height) {
        Some(if shot.scene.board.left > 0.0 { "right" } else { "left" })
    } else {
        None
    }
}

// the keys' hits, the slots, the gaps and a split's middle: the board, all of it, once
#[test]
fn the_touch_areas_cover_the_board() {
    let mut wrong = Vec::new();
    for shot in shots_drawn().iter() {
        let scene = &shot.scene;
        let board = scene.board;
        let parts: Vec<Rect> = scene
            .keys
            .iter()
            .map(|k| k.hit.bounds())
            .chain(scene.slots.iter().map(|s| s.bounds).filter(|b| overlap(b, &board) > 0.0))
            .chain(blanks(shot))
            .collect();
        let sum: f64 = parts.iter().map(|p| overlap(p, &board)).sum();
        let whole = board.width() * board.height();
        if (sum - whole).abs() > whole * 1e-9 + AREA {
            wrong.push(format!("{}: {} of {} px²", shot.name, scene_text::n(sum), scene_text::n(whole)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn no_board_warns_in_any_form() {
    let warned: Vec<String> = shots_drawn()
        .iter()
        .filter(|s| !s.scene.warnings.is_empty())
        .map(|s| format!("{}: {:?}", s.name, s.scene.warnings))
        .collect();
    assert!(warned.is_empty(), "{}", warned.join("\n"));
}
