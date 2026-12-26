//! The theme's pet for Swift, which only decodes its sheets, lays its frames and passes its touches on: what is decoded
//! (the board's `pet_frames`), where it goes (`pet_host`, `pet_place`), what a key or a gesture plays (`pet_triggers`,
//! the scene's `PetMachine`), which touches are its own (`pet_touch`), what its gestures run and where it was dragged
//! (`pet_stores`). In px of the keyboard's view. An iOS keyboard draws nothing over the app: the room above the keys is
//! none, so a pet that would stand there stands at the bar's ends, as Android's where that room is short.
use crate::scene::SceneTheme;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use youmo_board::notice_place::Frame;
use youmo_board::pet_frames::{self, Pixels, Plan};
use youmo_board::pet_host::{self, Setup, look};
use youmo_board::pet_place::{Dock, Place as Stood, Room, Spot};
use youmo_board::pet_stores::{PetActions, PetSpots, Where as SpotsWhere};
use youmo_board::pet_touch::{self, Act, Down, Edge, PetTouchGate, PetTouchOwner, Where};
use youmo_board::pet_triggers::{self, PetKey, sym};
use youmo_scene::pet::machine::{self, PetMachine};
use youmo_scene::pet::{Name, Place};
use youmo_scene::wire::theme_of;

#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PetRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl From<Frame> for PetRect {
    fn from(f: Frame) -> Self {
        PetRect { left: f.left, top: f.top, right: f.right, bottom: f.bottom }
    }
}

impl From<PetRect> for Frame {
    fn from(r: PetRect) -> Self {
        Frame { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

/// What the keyboard knows to set the pet up: 宠物可以站到键盘上面 ([above]), the bar's height and the screen's scale, the
/// settings `pet_actions` and `pet_spots`, the long press and double tap times (ms) and how far a finger goes before it
/// is no tap (px).
#[derive(uniffi::Record)]
pub struct PetAsk {
    pub above: bool,
    pub bar_height_dp: f64,
    pub density: f64,
    pub low_memory: bool,
    pub actions: String,
    pub spots: String,
    pub long_press_ms: i64,
    pub double_ms: i64,
    pub slop: f32,
}

/// The pet set up: its box's side, `place` (`keyboard`, `bar_end`, `above`), whether it can be dragged, whether its
/// frames stand on the box's bottom, the cell its touches are told in, what a bar's end gives it ahead of the bar's
/// layout ([bar_room]: at the end, where it is not to be dragged), how a lifted one looks.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetLooks {
    pub size: i32,
    pub place: String,
    pub drags: bool,
    pub stands: bool,
    pub cell: i32,
    pub bar_room: i32,
    pub lift_scale: f32,
    pub lift_dp: f32,
    pub drop_ms: i64,
    pub shadow: u32,
    pub shadow_inset: f32,
    pub shadow_height: f32,
}

#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetSheet {
    pub state: String,
    pub path: String,
}

/// A sheet's header: its size in px, its file's bytes, whether it is animated (refused).
#[derive(uniffi::Record)]
pub struct PetSheetSize {
    pub state: String,
    pub width: i32,
    pub height: i32,
    pub bytes: i64,
    pub animated: bool,
}

/// A sheet to decode at [sample] (a power of two), then scale to [width] × [height] exactly, frames of [frame_w] ×
/// [frame_h].
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetDecode {
    pub state: String,
    pub path: String,
    pub width: i32,
    pub height: i32,
    pub sample: i32,
    pub frame_w: i32,
    pub frame_h: i32,
}

/// A decoded sheet's alpha, row by row, for [pet_hit].
#[derive(uniffi::Record)]
pub struct PetAlpha {
    pub frame_w: i32,
    pub frame_h: i32,
    pub width: i32,
    pub height: i32,
    pub alpha: Vec<u8>,
}

/// Where the box goes: its top-left and how much smaller than [PetLooks::size] it is drawn; [room]: the width the bar's
/// words leave it at their start or end, none for none.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetPlaced {
    pub left: i32,
    pub top: i32,
    pub scale: f32,
    pub room_start: bool,
    pub room: i32,
}

/// A frame to show: its sheet's state, its rectangle in the decoded sheet, where in the box it is drawn, whether
/// smoothed; the time of the next one ([machine::NONE]: none).
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetDrawn {
    pub state: String,
    pub source: PetRect,
    pub at: PetRect,
    pub smooth: bool,
    pub next_at_ms: i64,
}

/// A touch let go of or timed out: [wait] a double tap may come (ask [KeyboardPet::timeout] at its time); [played] a
/// gesture played the tap; [command] what it runs, as a key's swipe; [spots] `pet_spots` to write, dropped somewhere.
#[derive(uniffi::Record, Debug, PartialEq, Default)]
pub struct PetUp {
    pub wait: bool,
    pub played: bool,
    pub command: Option<String>,
    pub spots: Option<String>,
}

/// Dragged to [left], [top]; [snapped]: it reached a snap line just now (a light tick).
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetMoved {
    pub left: i32,
    pub top: i32,
    pub snapped: bool,
}

/// What a screen reader is offered ([KeyboardPet::reader]): [shown] where it takes touches; the gestures set, by
/// `tap`, `double`, `swipe`, with their commands' keys; [moves] standing above, where it can be moved; [place] where it
/// stands then.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetReader {
    pub shown: bool,
    pub gestures: Vec<PetGesture>,
    pub moves: bool,
    pub place: Option<PetSaid>,
}

#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetGesture {
    pub gesture: String,
    pub command: String,
}

/// Where it stands, said: [across] `left`, `right` or `at` [across_percent] from the left; [height] `sunk`, `standing`
/// or `up` [up_percent].
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetSaid {
    pub across: String,
    pub across_percent: i32,
    pub height: String,
    pub up_percent: i32,
}

/// A screen reader's move done: [spots] `pet_spots` to write; [edge] it went no further.
#[derive(uniffi::Record, Debug, PartialEq, Default)]
pub struct PetStep {
    pub spots: Option<String>,
    pub edge: bool,
}

fn said(spot: Spot) -> PetSaid {
    let (across, across_percent) = match pet_host::said(spot).0 {
        pet_host::Across::Left => ("left", 0),
        pet_host::Across::Right => ("right", 100),
        pet_host::Across::At(p) => ("at", p),
    };
    let (height, up_percent) = match pet_host::said(spot).1 {
        pet_host::Height::Sunk => ("sunk", 0),
        pet_host::Height::Standing => ("standing", 0),
        pet_host::Height::Up(p) => ("up", p),
    };
    PetSaid { across: across.into(), across_percent, height: height.into(), up_percent }
}

fn gesture_of(id: &str) -> Option<youmo_board::pet_stores::Gesture> {
    youmo_board::pet_stores::Gesture::ALL.into_iter().find(|g| g.id() == id)
}

struct Sheet {
    name: Name,
    columns: i32,
    frame_w: i32,
    frame_h: i32,
}

struct State {
    setup: Setup,
    plan: Option<Plan>,
    machine: Option<PetMachine>,
    sheets: Vec<Sheet>,
    cells: Vec<pet_touch::Cells>,
    actions: PetActions,
    spots: PetSpots,
    owner: PetTouchOwner,
    room: Option<Room>,
    // the bar's ends it stands at, and the bar, as last placed
    dock: Option<(Dock, Frame)>,
    landscape: bool,
    placed: (i32, i32, f32),
    from: (f32, f32),
    lifted_at: (i32, i32),
    snapped: bool,
    last_key_ms: Option<i64>,
    double_ms: i64,
    password: bool,
    writes: bool,
}

#[derive(uniffi::Object)]
pub struct KeyboardPet(Mutex<State>);

fn named(n: Name) -> String {
    n.id().into()
}

impl State {
    fn place_now(&self) -> Where {
        if !self.setup.above {
            Where::OverKeys
        } else if self.room.is_some() {
            Where::Above
        } else {
            Where::Unplaced
        }
    }

    fn takes(&self) -> bool {
        self.machine.is_some() && pet_touch::takes(self.place_now(), false, self.writes, !self.actions.is_empty())
    }

    // the box's own px from the view's
    fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (left, top, scale) = self.placed;
        ((x - left as f32) / scale, (y - top as f32) / scale)
    }

    fn on_cells(&self, x: f32, y: f32) -> bool {
        let (lx, ly) = self.local(x, y);
        let cell = self.setup.cell as f32;
        self.cells.iter().any(|c| {
            lx >= c.left as f32 * cell
                && lx < c.right as f32 * cell
                && ly >= c.top as f32 * cell
                && ly < c.bottom as f32 * cell
        })
    }

    fn spots_at(&self) -> SpotsWhere {
        SpotsWhere { landscape: self.landscape, floating: false }
    }

    // standing above, placed: where a screen reader's move starts from
    fn spot_now(&self) -> Option<Spot> {
        let room = self.room.filter(|_| self.place_now() == Where::Above)?;
        Some(self.setup.spot_now(&room, self.spots.get(self.spots_at()), (self.placed.0, self.placed.1)))
    }

    // where it would stand at `spot` (None: the theme's place)
    fn stands_at(&self, spot: Option<Spot>) -> Option<Stood> {
        let (room, (dock, bar)) = (self.room?, self.dock?);
        Some(self.setup.stand(&room, spot, true, &dock, &bar).place)
    }

    // where it stands, said: at a bar's end (no room above it), that end, sunk into the bar
    fn said_now(&self) -> Option<PetSaid> {
        let spot = self.spot_now()?;
        Some(match self.stands_at(self.spots.get(self.spots_at())) {
            Some(Stood::BarEnd { left }) => said(Spot { x: if left { 0.0 } else { 1.0 }, y: -1.0 }),
            _ => said(spot),
        })
    }

    fn performed(&mut self, act: Act, now_ms: i64) -> PetUp {
        let Some(g) = pet_host::gesture(act) else { return PetUp { wait: act == Act::Wait, ..PetUp::default() } };
        let (trigger, command) = pet_host::perform(&self.actions, g, self.password);
        if let Some(m) = self.machine.as_mut() {
            m.on(trigger, now_ms);
        }
        PetUp { played: true, command: command.map(|c| c.key().into()), ..PetUp::default() }
    }
}

impl KeyboardPet {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the pet plays for a key the keyboard names as it types it (a character, `space`, `backspace`, `enter`, the
/// arrows, `keypad:…`, `stroke:…`; `text:…` put in as it is), as Android's for the key's action.
fn key_of(name: &str) -> PetKey {
    match name {
        "backspace" | "backspace-bar" => PetKey::Sym(sym::BACKSPACE),
        "enter" => PetKey::Sym(sym::RETURN),
        "space" => PetKey::Sym(sym::SPACE),
        "left" => PetKey::Sym(sym::LEFT),
        "right" => PetKey::Sym(sym::RIGHT),
        "up" => PetKey::Sym(sym::UP),
        "down" => PetKey::Sym(sym::DOWN),
        "pageUp" => PetKey::Sym(sym::PAGE_UP),
        "pageDown" => PetKey::Sym(sym::PAGE_DOWN),
        _ if name.starts_with("text:") => PetKey::Commit { voice: false },
        _ if name.starts_with("keypad:") || name.starts_with("stroke:") => PetKey::Host,
        _ if name.chars().count() == 1 => PetKey::Host,
        _ => PetKey::Other,
    }
}

#[uniffi::export]
impl KeyboardPet {
    pub fn looks(&self) -> PetLooks {
        let s = self.state();
        let p = &s.setup;
        let place = match p.pet.place {
            Place::Keyboard => "keyboard",
            Place::BarEnd => "bar_end",
            Place::Above => "above",
        };
        PetLooks {
            size: p.size,
            place: place.into(),
            drags: p.above,
            stands: pet_frames::stands(&p.pet),
            cell: p.cell,
            bar_room: if p.pet.place == Place::BarEnd { p.bar_room() } else { 0 },
            lift_scale: look::LIFT_SCALE,
            lift_dp: look::LIFT_DP,
            drop_ms: look::DROP_MS,
            shadow: look::SHADOW,
            shadow_inset: look::SHADOW_INSET,
            shadow_height: look::SHADOW_HEIGHT,
        }
    }

    /// Each state's sheet, to read the size of.
    pub fn sheets(&self) -> Vec<PetSheet> {
        crate::panics::calm(Vec::new, || {
            let s = self.state();
            s.setup.pet.states.iter().map(|(n, st)| PetSheet { state: named(*n), path: st.sheet.clone() }).collect()
        })
    }

    /// What to decode of the sheets of [sizes] (one left out is not read); none where idle cannot be.
    pub fn plan(&self, sizes: Vec<PetSheetSize>) -> Vec<PetDecode> {
        crate::panics::calm(Vec::new, || {
            let mut s = self.state();
            let pet = s.setup.pet.clone();
            let size = |n: Name| {
                let st = pet.state(n)?;
                let z = sizes.iter().find(|z| z.state == n.id())?;
                youmo_scene::pet::check(st, z.width, z.height, z.bytes, z.animated)
                    .is_none()
                    .then_some((z.width, z.height))
            };
            let Some(plan) = pet_frames::plan(&pet, size, s.setup.size, s.setup.budget) else { return Vec::new() };
            let out = plan
                .targets
                .iter()
                .filter_map(|(n, t)| {
                    let z = sizes.iter().find(|z| z.state == n.id())?;
                    let st = pet.state(*n)?;
                    Some(PetDecode {
                        state: named(*n),
                        path: st.sheet.clone(),
                        width: t.width,
                        height: t.height,
                        sample: pet_frames::sample((z.width, z.height), *t),
                        frame_w: t.width / st.columns.max(1),
                        frame_h: t.height / st.rows().max(1),
                    })
                })
                .collect();
            s.plan = Some(plan);
            out
        })
    }

    /// The sheets of [decoded] states are in: the pet plays from now, shown. False: no pet (idle not decoded).
    pub fn start(&self, decoded: Vec<String>, now_ms: i64) -> bool {
        crate::panics::calm(
            || false,
            || {
                let mut s = self.state();
                let Some(plan) = s.plan.clone() else { return false };
                let is = |n: Name| decoded.iter().any(|d| d == n.id());
                let Some(kept) = plan.kept(&s.setup.pet, is) else { return false };
                s.sheets = kept
                    .states
                    .iter()
                    .filter_map(|(n, st)| {
                        let t = plan.target(*n)?;
                        let columns = st.columns.max(1);
                        Some(Sheet {
                            name: *n,
                            columns,
                            frame_w: t.width / columns,
                            frame_h: t.height / st.rows().max(1),
                        })
                    })
                    .collect();
                s.machine = PetMachine::new(&kept);
                if let Some(m) = s.machine.as_mut() {
                    m.shown(now_ms);
                }
                s.machine.is_some()
            },
        )
    }

    /// Its drawn cells ([pet_hit]): where a finger is on it.
    pub fn set_cells(&self, cells: Vec<PetRect>) {
        crate::panics::calm(
            || {},
            || {
                self.state().cells = cells
                    .into_iter()
                    .map(|c| pet_touch::Cells { left: c.left, top: c.top, right: c.right, bottom: c.bottom })
                    .collect();
            },
        )
    }

    /// The field's: a password one runs nothing that reads it; [writes] the keys take handwriting.
    pub fn field(&self, password: bool, writes: bool) {
        crate::panics::calm(
            || {},
            || {
                let mut s = self.state();
                s.password = password;
                s.writes = writes;
            },
        )
    }

    /// Where its box goes: [keys] the keys as drawn, [words] the bar's words once narrowed by [PetLooks::bar_room],
    /// [bar] the bar, [slot] the width of its end button (⌄, on the right).
    pub fn place(&self, keys: PetRect, words: PetRect, bar: PetRect, slot: i32, landscape: bool) -> PetPlaced {
        crate::panics::calm(
            || PetPlaced { left: 0, top: 0, scale: 1.0, room_start: false, room: 0 },
            || {
                let mut s = self.state();
                s.landscape = landscape;
                let setup = s.setup.clone();
                let out = if setup.above {
                    // nothing above the keyboard's own top: the room there is none
                    let top = bar.top;
                    let room = Room { keys: Frame { top, ..Frame::from(keys) }, top, size: setup.size };
                    let spot = s.spots.get(SpotsWhere { landscape, floating: false });
                    // the bar's one fixed end button is ⌄ on the right: at the left end it stands at the bar's edge
                    let dock = Dock { left: bar.left - slot, right: bar.right, slot, gap: setup.gap };
                    let st = setup.stand(&room, spot, true, &dock, &bar.into());
                    s.room = Some(room);
                    s.dock = Some((dock, bar.into()));
                    let (room_start, room) = st.words_room.map_or((false, 0), |w| (w.start, w.width));
                    PetPlaced { left: st.left, top: st.top, scale: st.scale, room_start, room }
                } else {
                    let (left, top) = setup.over_keys(&keys.into(), &words.into(), true);
                    let room = if setup.pet.place == Place::BarEnd { setup.bar_room() } else { 0 };
                    PetPlaced { left, top, scale: 1.0, room_start: false, room }
                };
                s.placed = (out.left, out.top, out.scale);
                out
            },
        )
    }

    pub fn shown(&self, now_ms: i64) {
        crate::panics::calm(
            || {},
            || {
                if let Some(m) = self.state().machine.as_mut() {
                    m.shown(now_ms);
                }
            },
        )
    }

    /// Hidden, or 键盘动效 off: still on idle's first frame.
    pub fn hidden(&self, now_ms: i64) {
        crate::panics::calm(
            || {},
            || {
                let mut s = self.state();
                s.owner.gate.cancel();
                if let Some(m) = s.machine.as_mut() {
                    m.drop(now_ms);
                    m.hidden();
                }
            },
        )
    }

    /// The frame to show at [now_ms]; none before [start].
    pub fn frame(&self, now_ms: i64) -> Option<PetDrawn> {
        crate::panics::calm(
            || None,
            || {
                let mut s = self.state();
                let (size, stands) = (s.setup.size, pet_frames::stands(&s.setup.pet));
                let m = s.machine.as_mut()?;
                let f = m.frame(now_ms);
                let next = m.next_frame_at_ms(now_ms);
                let name = machine::state_of(f)?;
                let sheet = s.sheets.iter().find(|sh| sh.name == name)?;
                let source = pet_frames::source(machine::frame_of(f), sheet.columns, sheet.frame_w, sheet.frame_h);
                let (at, smooth) = pet_frames::fit(sheet.frame_w, sheet.frame_h, size, stands);
                Some(PetDrawn { state: named(name), source: source.into(), at: at.into(), smooth, next_at_ms: next })
            },
        )
    }

    /// A key typed by [name]: true where the pet plays another state now.
    pub fn key(&self, name: String, now_ms: i64) -> bool {
        crate::panics::calm(
            || false,
            || {
                let mut s = self.state();
                if s.owner.key(now_ms) {
                    s.last_key_ms = Some(now_ms);
                }
                let Some(t) = pet_triggers::of(key_of(&name)) else { return false };
                s.machine.as_mut().is_some_and(|m| {
                    m.on(t, now_ms);
                    true
                })
            },
        )
    }

    /// A finger the pet did not take down ([on]) or up on the keys or the bar: a touch on the pet soon after is typing
    /// that brushed it.
    pub fn other_finger(&self, on: bool, now_ms: i64) {
        crate::panics::calm(
            || {},
            || {
                let mut s = self.state();
                // no finger's number of the pet's own
                s.owner.handed_on(if on { Edge::PointerDown } else { Edge::PointerUp }, -1, now_ms);
                s.last_key_ms = Some(now_ms);
            },
        )
    }

    /// A key, or a finger down off the pet: a tap waiting for a second runs now, before what they do.
    pub fn tap_now(&self, now_ms: i64) -> PetUp {
        crate::panics::calm(PetUp::default, || {
            let mut s = self.state();
            if s.owner.running {
                return PetUp::default();
            }
            let after = now_ms + s.double_ms;
            let act = s.owner.gate.timeout(after);
            s.performed(act, now_ms)
        })
    }

    /// Whether a finger going down at [x], [y] is the pet's: on its drawn cells where it takes touches, and, over the
    /// keys or the bar, no typing brushing it ([keys_down]: a finger is on the keys).
    pub fn wants(&self, x: f32, y: f32, now_ms: i64, keys_down: bool) -> bool {
        crate::panics::calm(
            || false,
            || {
                let s = self.state();
                if !s.takes() || !s.on_cells(x, y) {
                    return false;
                }
                let mut g = s.owner.gate.clone();
                g.down(now_ms, (x, y), s.last_key_ms, keys_down) || s.place_now() == Where::Above
            },
        )
    }

    /// A finger down on it ([wants] said so): true where it counts, to be asked [held] at the long press's time.
    pub fn down(&self, x: f32, y: f32, now_ms: i64, keys_down: bool) -> bool {
        crate::panics::calm(
            || false,
            || {
                let mut s = self.state();
                s.owner.arriving(if keys_down { Edge::PointerDown } else { Edge::Down }, if keys_down { 2 } else { 1 });
                let place = s.place_now();
                s.from = (x, y);
                s.lifted_at = (s.placed.0, s.placed.1);
                s.snapped = false;
                s.owner.down(now_ms, (x, y), 0, true, place) == Down::Count
            },
        )
    }

    /// The long press's time: true where it is lifted to be dragged.
    pub fn held(&self, now_ms: i64) -> bool {
        crate::panics::calm(
            || false,
            || {
                let mut s = self.state();
                let lifts = s.setup.above && s.room.is_some();
                let lifted = s.owner.gate.held(now_ms, lifts);
                if lifted && let Some(m) = s.machine.as_mut() {
                    m.lift(now_ms);
                }
                lifted
            },
        )
    }

    /// The finger at [x], [y]: where a lifted one goes.
    pub fn moved(&self, x: f32, y: f32) -> Option<PetMoved> {
        crate::panics::calm(
            || None,
            || {
                let mut s = self.state();
                s.owner.gate.moved((x, y));
                if !s.owner.gate.lifted() {
                    return None;
                }
                let room = s.room?;
                let (left, top) = s.setup.drag(&room, s.lifted_at, s.from, (x, y));
                let at = s.setup.at_snap(&room, left, top);
                let snapped = at && !s.snapped;
                s.snapped = at;
                s.placed = (left, top, 1.0);
                Some(PetMoved { left, top, snapped })
            },
        )
    }

    pub fn up(&self, x: f32, y: f32, now_ms: i64) -> PetUp {
        crate::panics::calm(
            || PetUp { wait: false, played: false, command: None, spots: None },
            || {
                let mut s = self.state();
                let double = s.actions.get(youmo_board::pet_stores::Gesture::Double).is_some();
                let act = s.owner.gate.up(now_ms, (x, y), double);
                s.owner.handed_on(Edge::Up, 0, now_ms);
                if act != Act::Drop {
                    return s.performed(act, now_ms);
                }
                if let Some(m) = s.machine.as_mut() {
                    m.drop(now_ms);
                }
                let Some(room) = s.room else { return PetUp::default() };
                let spot = s.setup.dropped(&room, s.placed.0, s.placed.1);
                let at = SpotsWhere { landscape: s.landscape, floating: false };
                s.spots.set(at, Some(spot));
                PetUp { spots: Some(s.spots.serialize()), ..PetUp::default() }
            },
        )
    }

    /// The double tap's time after [PetUp::wait]: the tap, where no second came.
    pub fn timeout(&self, now_ms: i64) -> PetUp {
        crate::panics::calm(PetUp::default, || {
            let mut s = self.state();
            let act = s.owner.gate.timeout(now_ms);
            s.performed(act, now_ms)
        })
    }

    /// The touch taken away: put down where it is, one [hidden] in the middle of its drag too.
    pub fn cancel(&self, now_ms: i64) {
        crate::panics::calm(
            || {},
            || {
                let mut s = self.state();
                s.owner.gate.cancel();
                s.owner.arriving(Edge::Cancel, 0);
                if let Some(m) = s.machine.as_mut() {
                    m.drop(now_ms);
                }
            },
        )
    }

    /// Its own command runs: the keys it types are not typing that brushed it.
    pub fn running(&self, on: bool) {
        crate::panics::calm(
            || {},
            || {
                self.state().owner.running = on;
            },
        )
    }

    /// What a screen reader is offered now: told again whenever its place, the gestures or the keys' writing changed.
    pub fn reader(&self) -> PetReader {
        crate::panics::calm(
            || PetReader { shown: false, gestures: Vec::new(), moves: false, place: None },
            || {
                let s = self.state();
                let shown = s.takes();
                let gestures = if shown {
                    youmo_board::pet_stores::Gesture::ALL
                        .into_iter()
                        .filter_map(|g| {
                            s.actions.get(g).map(|c| PetGesture { gesture: g.id().into(), command: c.key().into() })
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let place = s.said_now().filter(|_| shown);
                PetReader { shown, gestures, moves: place.is_some(), place }
            },
        )
    }

    /// A screen reader's gesture [gesture] (`tap` for its double tap on it): what it runs, as a key's swipe, none in a
    /// password field for what reads it; [plays] the tap played as a finger's (the reader's own tap on it).
    pub fn perform(&self, gesture: String, plays: bool, now_ms: i64) -> Option<String> {
        crate::panics::calm(
            || None,
            || {
                let mut s = self.state();
                let g = gesture_of(&gesture)?;
                let (trigger, command) = pet_host::perform(&s.actions, g, s.password);
                if plays && let Some(m) = s.machine.as_mut() {
                    m.on(trigger, now_ms);
                }
                command.map(|c| c.key().into())
            },
        )
    }

    /// A screen reader's move, standing above: `left`, `right`, `up`, `down` a tenth of the way, `back` where the theme
    /// puts it.
    pub fn step(&self, way: String) -> PetStep {
        crate::panics::calm(PetStep::default, || {
            let mut s = self.state();
            let Some(from) = s.spot_now() else { return PetStep::default() };
            let Some(m) = pet_host::Move::ALL.into_iter().find(|m| format!("{m:?}").eq_ignore_ascii_case(&way)) else {
                return PetStep::default();
            };
            let at = s.spots_at();
            let to = if m == pet_host::Move::Back {
                None
            } else {
                // a tenth at a time till it stands elsewhere: at a bar's end (no room above it) only a side is told apart
                let (dx, dy) = m.step();
                let (Some(room), was) = (s.room, s.stands_at(Some(from))) else { return PetStep::default() };
                let mut to = from;
                loop {
                    match room.nudged(to, dx, dy) {
                        None => return PetStep { spots: None, edge: true },
                        Some(next) if s.stands_at(Some(next)) != was => break Some(next),
                        Some(next) => to = next,
                    }
                }
            };
            s.spots.set(at, to);
            PetStep { spots: Some(s.spots.serialize()), edge: false }
        })
    }
}

/// The theme's pet; none for a theme without one, or one that does not read.
#[uniffi::export]
pub fn keyboard_pet(theme: Arc<SceneTheme>, ask: PetAsk) -> Option<Arc<KeyboardPet>> {
    crate::panics::calm(
        || None,
        || {
            let pet = theme_of(&theme.0)?.pet.clone()?;
            let setup = Setup::new(&pet, ask.above, ask.bar_height_dp, ask.density, ask.low_memory);
            let gate = PetTouchGate::new(ask.slop, ask.long_press_ms, ask.double_ms);
            Some(Arc::new(KeyboardPet(Mutex::new(State {
                setup,
                plan: None,
                machine: None,
                sheets: Vec::new(),
                cells: Vec::new(),
                actions: PetActions::parse(&ask.actions),
                spots: PetSpots::parse(&ask.spots),
                owner: PetTouchOwner::new(gate),
                room: None,
                dock: None,
                landscape: false,
                placed: (0, 0, 1.0),
                from: (0.0, 0.0),
                lifted_at: (0, 0),
                snapped: false,
                last_key_ms: None,
                double_ms: ask.double_ms,
                password: false,
                writes: false,
            }))))
        },
    )
}

/// Whether the theme in [text] has a pet: 宠物's rows on 按键字符和快捷键 only take where one is in use.
#[uniffi::export]
pub fn theme_has_pet(text: String) -> bool {
    let theme = SceneTheme::new(text, false, Default::default(), Default::default(), None);
    theme_of(&theme.0).is_some_and(|t| t.pet.is_some())
}

/// 宠物位置恢复默认: `pet_spots` with every place dragged to forgotten; none where it is a later version's, or nothing
/// was dragged.
#[uniffi::export]
pub fn pet_spots_cleared(spots: String) -> Option<String> {
    let mut s = PetSpots::parse(&spots);
    if s.newer() || s.is_empty() {
        return None;
    }
    s.clear();
    Some(s.serialize())
}

/// The cells of [cell] px of a box of [box_px] that the [sheets]' frames draw on (alpha over half), as rectangles of
/// cells: off the main thread, as the sheets come in.
#[uniffi::export]
pub fn pet_hit(sheets: Vec<PetAlpha>, box_px: i32, cell: i32, stands: bool) -> Vec<PetRect> {
    crate::panics::calm(Vec::new, || {
        let alphas: Vec<Box<dyn Fn(i32, i32) -> u8 + '_>> = sheets
            .iter()
            .map(|a| -> Box<dyn Fn(i32, i32) -> u8 + '_> {
                Box::new(move |x, y| {
                    let at = i64::from(y) * i64::from(a.width) + i64::from(x);
                    usize::try_from(at).ok().and_then(|at| a.alpha.get(at)).copied().unwrap_or(0)
                })
            })
            .collect();
        let pixels: Vec<Pixels> = sheets
            .iter()
            .zip(&alphas)
            .filter(|(a, _)| {
                a.frame_w > 0 && a.frame_h > 0 && a.alpha.len() as i64 >= i64::from(a.width) * i64::from(a.height)
            })
            .map(|(a, f)| Pixels {
                frame_w: a.frame_w,
                frame_h: a.frame_h,
                width: a.width,
                height: a.height,
                alpha: f.as_ref(),
            })
            .collect();
        pet_frames::hit(&pixels, box_px, cell.max(1), stands)
            .into_iter()
            .map(|c| PetRect { left: c.left, top: c.top, right: c.right, bottom: c.bottom })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PET: &str = r#"<pet place="PLACE" align="top-end" size="40dp">
  <state name="idle" sheet="idle.png" frames="4" columns="4" fps="4"/>
  <state name="typing" sheet="peck.png" frames="2" columns="2" fps="12"/>
  <state name="drag" sheet="drag.png" frames="1" columns="1" fps="1"/>
</pet>"#;

    fn pet(place: &str, above: bool, actions: &str, spots: &str) -> Arc<KeyboardPet> {
        let text = youmo_scene::built_in::theme("pixel")
            .unwrap()
            .replace("</theme>", &format!("{}\n</theme>", PET.replace("PLACE", place)));
        let theme = SceneTheme::new(text, false, Default::default(), Default::default(), Some("/t".into()));
        let ask = PetAsk {
            above,
            bar_height_dp: 44.0,
            density: 3.0,
            low_memory: false,
            actions: actions.into(),
            spots: spots.into(),
            long_press_ms: 300,
            double_ms: 300,
            slop: 24.0,
        };
        keyboard_pet(theme, ask).expect("a pet")
    }

    fn started(p: &KeyboardPet) -> Vec<PetDecode> {
        let size =
            |state: &str, w, h| PetSheetSize { state: state.into(), width: w, height: h, bytes: 1000, animated: false };
        let plan = p.plan(vec![size("idle", 128, 32), size("typing", 64, 32), size("drag", 32, 32)]);
        assert!(p.start(plan.iter().map(|d| d.state.clone()).collect(), 0));
        plan
    }

    const KEYS: PetRect = PetRect { left: 0, top: 132, right: 1170, bottom: 900 };
    const BAR: PetRect = PetRect { left: 0, top: 0, right: 1170, bottom: 132 };

    #[test]
    fn a_theme_without_a_pet_has_none() {
        let theme = SceneTheme::new(
            youmo_scene::built_in::theme("pixel").unwrap().into(),
            false,
            Default::default(),
            Default::default(),
            None,
        );
        let ask = PetAsk {
            above: true,
            bar_height_dp: 44.0,
            density: 3.0,
            low_memory: false,
            actions: String::new(),
            spots: String::new(),
            long_press_ms: 300,
            double_ms: 300,
            slop: 24.0,
        };
        assert!(keyboard_pet(theme, ask).is_none());
    }

    #[test]
    fn sheets_are_decoded_as_the_plan_says_and_frames_cut_from_them() {
        let p = pet("keyboard", true, "", "");
        assert_eq!(p.sheets()[0], PetSheet { state: "idle".into(), path: "/t/idle.png".into() });
        let plan = started(&p);
        // over the keys it is never dragged: no drag state decoded
        assert_eq!(plan.iter().map(|d| d.state.as_str()).collect::<Vec<_>>(), ["idle", "typing"]);
        assert_eq!((plan[0].width, plan[0].height, plan[0].sample, plan[0].frame_w), (128, 32, 1, 32));
        let f = p.frame(0).unwrap();
        assert_eq!(f.state, "idle");
        assert_eq!(f.source, PetRect { left: 0, top: 0, right: 32, bottom: 32 });
        // 32 px drawn 3 times in a box of 120
        assert_eq!(f.at, PetRect { left: 12, top: 12, right: 108, bottom: 108 });
        assert!(!f.smooth);
        assert!(f.next_at_ms > 0);
        assert!(p.key("a".into(), 10));
        assert_eq!(p.frame(10).unwrap().state, "typing");
        assert!(!p.key("left".into(), 20));
    }

    // @Uat("MN-65")
    #[test]
    fn a_corner_pet_sits_on_the_keys_and_takes_no_touch_till_a_gesture_is_set() {
        let p = pet("keyboard", true, "", "");
        started(&p);
        let placed = p.place(KEYS, BAR, BAR, 132, false);
        assert_eq!((placed.left, placed.top, placed.room), (1170 - 120, 132, 0));
        p.set_cells(vec![PetRect { left: 0, top: 0, right: 30, bottom: 30 }]);
        assert!(!p.wants(1100.0, 180.0, 1000, false));
        let p = pet("keyboard", true, "@1\ntap\temoji", "");
        started(&p);
        p.place(KEYS, BAR, BAR, 132, false);
        p.set_cells(vec![PetRect { left: 0, top: 0, right: 30, bottom: 30 }]);
        assert!(p.wants(1100.0, 180.0, 1000, false));
        // typing that brushed it is the keys'
        assert!(!p.wants(1100.0, 180.0, 1000, true));
        assert!(p.down(1100.0, 180.0, 1000, false));
        let up = p.up(1100.0, 180.0, 1050);
        assert_eq!(up, PetUp { played: true, command: Some("emoji".into()), ..PetUp::default() });
    }

    // @Uat("MN-66")
    #[test]
    fn standing_above_it_goes_to_a_bar_end_and_is_dragged_to_the_other() {
        let p = pet("above", true, "", "");
        let looks = p.looks();
        assert!(looks.drags && looks.stands);
        let plan = started(&p);
        assert!(plan.iter().any(|d| d.state == "drag"));
        let placed = p.place(KEYS, BAR, BAR, 132, false);
        // the theme's end, at the bar's height less 4 dp
        assert_eq!(placed.scale, 1.0);
        assert!(!placed.room_start && placed.room > 0);
        assert!(placed.left > 1170 / 2);
        p.set_cells(vec![PetRect { left: 0, top: 0, right: 30, bottom: 30 }]);
        let (x, y) = (placed.left as f32 + 10.0, placed.top as f32 + 10.0);
        assert!(p.wants(x, y, 1000, false));
        assert!(p.down(x, y, 1000, false));
        assert!(p.held(1400));
        assert_eq!(p.frame(1400).unwrap().state, "drag");
        let m = p.moved(20.0, y).unwrap();
        assert_eq!(m.top, 0);
        let up = p.up(20.0, y, 1500);
        let spots = up.spots.expect("kept");
        let p = pet("above", true, "", &spots);
        started(&p);
        let placed = p.place(KEYS, BAR, BAR, 132, false);
        assert!(placed.room_start);
        // no fixed button at the bar's left end: at its edge, the gap's half in
        assert_eq!(placed.left, 6);
    }

    // @Uat("MN-105")
    #[test]
    fn typing_keeps_it_quiet_and_runs_the_tap_that_waits() {
        let p = pet("keyboard", true, "@1\ntap\tselect_all\ndouble\temoji", "");
        started(&p);
        p.place(KEYS, BAR, BAR, 132, false);
        p.set_cells(vec![PetRect { left: 0, top: 0, right: 30, bottom: 30 }]);
        let (x, y) = (1100.0, 180.0);
        // a stroke or a tap on the bar, no key's: 300 ms after it lifts the pet is the user's again
        p.other_finger(true, 1000);
        p.other_finger(false, 1100);
        assert!(!p.wants(x, y, 1399, false));
        assert!(p.wants(x, y, 1400, false));
        assert!(p.down(x, y, 1400, false));
        assert!(p.up(x, y, 1450).wait);
        assert_eq!(Some("select_all"), p.tap_now(1500).command.as_deref());
        assert_eq!(PetUp::default(), p.tap_now(1510));
        assert_eq!(PetUp::default(), p.timeout(1800));
    }

    // @Uat("MN-66")
    #[test]
    fn a_drag_cut_short_leaves_it_playing_what_is_typed() {
        let p = pet("above", true, "", "");
        started(&p);
        let placed = p.place(KEYS, BAR, BAR, 132, false);
        let lift = |now| {
            assert!(p.down(placed.left as f32 + 10.0, placed.top as f32 + 10.0, now, false));
            assert!(p.held(now + 400));
            assert_eq!(p.frame(now + 400).unwrap().state, "drag");
        };
        let types = |now| {
            p.key("a".into(), now);
            assert_eq!(p.frame(now).unwrap().state, "typing");
        };
        lift(1000);
        p.cancel(1500);
        types(1600);
        lift(10_000);
        p.hidden(10_500);
        p.cancel(10_500);
        p.shown(11_000);
        types(11_100);
    }

    // @Uat("MN-66")
    #[test]
    fn not_let_above_it_stays_at_the_bar_end_undragged() {
        let p = pet("above", false, "", "");
        let looks = p.looks();
        assert_eq!((looks.place.as_str(), looks.drags, looks.stands), ("bar_end", false, false));
        assert_eq!(looks.bar_room, 120 + 12);
        started(&p);
        let words = PetRect { left: 12, top: 0, right: 1000, bottom: 132 };
        let placed = p.place(KEYS, words, BAR, 132, false);
        assert_eq!((placed.left, placed.room), (1006, 132));
    }

    #[test]
    fn keys_play_as_androids() {
        assert_eq!(pet_triggers::of(key_of("backspace")), Some(youmo_scene::pet::Trigger::Delete));
        assert_eq!(pet_triggers::of(key_of("enter")), Some(youmo_scene::pet::Trigger::Enter));
        assert_eq!(pet_triggers::of(key_of("space")), Some(youmo_scene::pet::Trigger::Space));
        assert_eq!(pet_triggers::of(key_of("你")), Some(youmo_scene::pet::Trigger::Typing));
        assert_eq!(pet_triggers::of(key_of("keypad:1")), Some(youmo_scene::pet::Trigger::Typing));
        assert_eq!(pet_triggers::of(key_of("pageDown")), None);
        assert_eq!(pet_triggers::of(key_of("lang")), None);
        assert_eq!(pet_triggers::of(key_of("text:……")), Some(youmo_scene::pet::Trigger::Typing));
    }

    // @Uat("MN-74")
    #[test]
    fn a_screen_reader_moves_one_standing_above_from_end_to_end() {
        let p = pet("above", true, "@1\ndouble\tpaste", "");
        started(&p);
        let placed = p.place(KEYS, BAR, BAR, 132, false);
        assert!(placed.left > 1170 / 2);
        let r = p.reader();
        assert!(r.shown && r.moves);
        assert_eq!(r.gestures, [PetGesture { gesture: "double".into(), command: "paste".into() }]);
        let right = PetSaid { across: "right".into(), across_percent: 100, height: "sunk".into(), up_percent: 0 };
        assert_eq!(r.place, Some(right));
        // no room above: a step goes on till it stands at the other end
        let step = p.step("left".into());
        assert!(!step.edge);
        let spots = step.spots.expect("kept");
        p.place(KEYS, BAR, BAR, 132, false);
        assert_eq!(p.reader().place.unwrap().across, "left");
        assert!(p.place(KEYS, BAR, BAR, 132, false).room_start);
        for _ in 0..4 {
            p.step("left".into());
        }
        assert_eq!(p.step("left".into()), PetStep { spots: None, edge: true });
        assert_eq!(p.step("up".into()), PetStep { spots: None, edge: true });
        let back = p.step("back".into()).spots.expect("kept");
        assert_ne!(back, spots);
        p.place(KEYS, BAR, BAR, 132, false);
        assert_eq!(p.reader().place.unwrap().across, "right");
    }

    // @Uat("MN-74", "MN-75")
    #[test]
    fn a_screen_reader_runs_the_gestures_and_its_own_command_is_no_typing() {
        let p = pet("keyboard", true, "@1\ntap\tcopy\nswipe\temoji", "");
        started(&p);
        p.place(KEYS, BAR, BAR, 132, false);
        let r = p.reader();
        assert!(r.shown && !r.moves && r.place.is_none());
        assert_eq!(r.gestures.len(), 2);
        assert_eq!(p.perform("tap".into(), true, 10), Some("copy".into()));
        p.field(true, false);
        assert_eq!(p.perform("tap".into(), false, 20), None, "reads the field");
        assert_eq!(p.perform("swipe".into(), false, 20), Some("emoji".into()));
        assert_eq!(p.perform("double".into(), false, 20), None);
        assert!(p.step("left".into()) == PetStep::default(), "over the keys it is not moved");
        // its own command's keys: the next touch on it is not typing that brushed it
        p.field(false, false);
        p.set_cells(vec![PetRect { left: 0, top: 0, right: 30, bottom: 30 }]);
        p.running(true);
        p.key("a".into(), 1000);
        p.running(false);
        assert!(p.wants(1100.0, 180.0, 1010, false));
        p.key("a".into(), 1000);
        assert!(!p.wants(1100.0, 180.0, 1010, false));
        let quiet = PetReader { shown: false, gestures: vec![], moves: false, place: None };
        assert_eq!(pet("keyboard", true, "", "").reader(), quiet);
    }

    // @Uat("MN-76")
    #[test]
    fn dragged_places_are_forgotten_but_a_newer_versions_kept() {
        let p = pet("above", true, "", "");
        started(&p);
        p.place(KEYS, BAR, BAR, 132, false);
        let spots = p.step("left".into()).spots.unwrap();
        let cleared = pet_spots_cleared(spots).expect("one dragged");
        assert!(PetSpots::parse(&cleared).is_empty());
        assert_eq!(pet_spots_cleared(cleared), None);
        assert_eq!(pet_spots_cleared("@2\nx".into()), None);
        let plain = youmo_scene::built_in::theme("pixel").unwrap();
        assert!(!theme_has_pet(plain.into()));
        assert!(theme_has_pet(plain.replace("</theme>", &format!("{}\n</theme>", PET.replace("PLACE", "keyboard")))));
    }

    #[test]
    fn its_cells_are_where_its_frames_draw() {
        let mut alpha = vec![0u8; 8 * 8];
        alpha[0] = 255;
        let cells = pet_hit(vec![PetAlpha { frame_w: 8, frame_h: 8, width: 8, height: 8, alpha }], 32, 4, false);
        assert_eq!(cells, [PetRect { left: 0, top: 0, right: 1, bottom: 1 }]);
        assert!(
            pet_hit(vec![PetAlpha { frame_w: 8, frame_h: 8, width: 8, height: 8, alpha: vec![] }], 32, 4, false)
                .is_empty()
        );
        // what Swift says is not trusted: a width past its alpha, or no cell, answers and does not panic
        let wide = PetAlpha { frame_w: 8, frame_h: 8, width: i32::MAX, height: 2, alpha: vec![255; 64] };
        assert!(pet_hit(vec![wide], 32, 4, false).is_empty());
        let one = PetAlpha { frame_w: 8, frame_h: 8, width: 8, height: 8, alpha: vec![255; 64] };
        assert!(!pet_hit(vec![one], 32, 0, false).is_empty());
    }
}
