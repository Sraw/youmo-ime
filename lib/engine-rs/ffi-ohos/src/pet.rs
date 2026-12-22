//! A theme's pet for ArkTS, which only decodes its sheets, draws a frame where it is told and passes on the touches: the
//! board's `pet_host` (which pet, how large, where), `pet_frames` (what to decode, how a frame is drawn), `pet_place`,
//! `pet_touch`, `pet_triggers`, `pet_stores` and the scene's `PetMachine`, held together as Android's `PetHost` holds them.
use youmo_board::key_output::SceneAction;
use youmo_board::notice_place::Frame;
use youmo_board::pet_frames::{self, Pixels, Plan};
use youmo_board::pet_host::{self, Across, Cursor, Height, Move, Setup, Stand};
use youmo_board::pet_place::{Dock, Place, Room, Spot};
use youmo_board::pet_stores::{Gesture, PetActions, PetSpots, Where as SpotsWhere};
use youmo_board::pet_touch::{self, Act, Cells, Down, Edge, PetTouchGate, PetTouchOwner, Where};
use youmo_board::pet_triggers;
use youmo_scene::pet::machine::{self, PetMachine};
use youmo_scene::pet::{Name, Pet, Trigger};
use youmo_scene::wire::{ThemeText, theme_of};

object! {
    /// A state's sheet to be measured: its name and file.
    pub struct PetSheet {
        pub name: String,
        pub path: String,
    }
}

object! {
    /// A sheet as measured: its size, its file's bytes, whether it is animated. Width 0: it did not read.
    pub struct PetSize {
        pub name: String,
        pub width: i32,
        pub height: i32,
        pub bytes: f64,
        pub animated: bool,
    }
}

object! {
    /// A sheet to decode at this size, all its frames.
    pub struct PetDecode {
        pub name: String,
        pub path: String,
        pub width: i32,
        pub height: i32,
    }
}

object! {
    /// The frame to draw: of sheet `name`, its rectangle `sx`… there, into `dx`… of the box; `smooth` with filtering.
    pub struct PetDraw {
        pub name: String,
        pub sx: i32,
        pub sy: i32,
        pub sw: i32,
        pub sh: i32,
        pub dx: i32,
        pub dy: i32,
        pub dw: i32,
        pub dh: i32,
        pub smooth: bool,
    }
}

object! {
    /// Px in the panel.
    pub struct PetBox {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
}

object! {
    /// Placed standing above: its box's top-left, drawn at `scale`; `above` over the app, else at the bar's end; the
    /// bar's words leave it `room` px at their start (`room_start`) or end, 0 none.
    pub struct PetStand {
        pub left: i32,
        pub top: i32,
        pub scale: f64,
        pub above: bool,
        pub room_start: bool,
        pub room: i32,
    }
}

object! {
    /// The user's spot (`pet_spots`): across 0–1 from the left; up 0–1, below 0 sunk into the bar's end.
    pub struct PetSpot {
        pub x: f64,
        pub y: f64,
    }
}

object! {
    /// A finger lifted: `act` none, tap, double, swipe, wait (the double tap's time) or drop; dropped, the spot to keep.
    pub struct PetUp {
        pub act: String,
        pub spot: Option<PetSpot>,
    }
}

object! {
    /// Dragged: where its box goes; `tick` as it reaches a snap line.
    pub struct PetMoved {
        pub left: i32,
        pub top: i32,
        pub tick: bool,
    }
}

object! {
    /// Where it stands, for a screen reader: across left, right or at `x_percent`; height sunk, standing or up `y_percent`.
    pub struct PetSaid {
        pub across: String,
        pub x_percent: i32,
        pub height: String,
        pub y_percent: i32,
    }
}

fn frame(b: &PetBox) -> Frame {
    Frame { left: b.left, top: b.top, right: b.right, bottom: b.bottom }
}

fn spot(s: &PetSpot) -> Spot {
    Spot { x: s.x, y: s.y }
}

fn told(s: Spot) -> PetSpot {
    PetSpot { x: s.x, y: s.y }
}

fn act_word(a: Act) -> &'static str {
    match a {
        Act::None => "none",
        Act::Tap => "tap",
        Act::Double => "double",
        Act::Swipe => "swipe",
        Act::Wait => "wait",
        Act::Drop => "drop",
    }
}

/// What a key's `send` plays: the board's `pet_triggers::of_action`; a group or placeholder (a stroke, a tone) is typing.
pub fn trigger_of(send: &str) -> Option<Trigger> {
    match SceneAction::of(send).map(|a| pet_triggers::of_action(&a)) {
        Some(Some(t)) => t,
        Some(None) => Some(Trigger::Typing),
        None => None,
    }
}

/// The user's spot for this place in `spots` (`pet_spots`).
pub fn spot_in(spots: &str, landscape: bool, floating: bool) -> Option<PetSpot> {
    PetSpots::parse(spots).get(SpotsWhere { landscape, floating }).map(told)
}

/// `spots` with this place's spot set, None: the theme's place again.
pub fn spot_set(spots: &str, landscape: bool, floating: bool, to: Option<PetSpot>) -> String {
    let mut all = PetSpots::parse(spots);
    all.set(SpotsWhere { landscape, floating }, to.as_ref().map(spot));
    all.serialize()
}

/// Where `s` is, said.
pub fn said(s: &PetSpot) -> PetSaid {
    let (across, height) = pet_host::said(spot(s));
    let (a, x) = match across {
        Across::Left => ("left", 0),
        Across::Right => ("right", 100),
        Across::At(p) => ("at", p),
    };
    let (h, y) = match height {
        Height::Sunk => ("sunk", 0),
        Height::Standing => ("standing", 0),
        Height::Up(p) => ("up", p),
    };
    PetSaid { across: a.into(), x_percent: x, height: h.into(), y_percent: y }
}

/// The pet on the keyboard: its setup, frames, machine, touches and place standing above.
pub struct Petted {
    setup: Setup,
    plan: Option<Plan>,
    machine: Option<PetMachine>,
    // each kept state's decoded frame size
    frames: Vec<(Name, i32, i32, i32)>,
    cells: Vec<Cells>,
    owner: PetTouchOwner,
    keys_held: i32,
    room: Option<Room>,
    stand: Option<Stand>,
    down_box: (i32, i32),
    down_at: (f32, f32),
    snapped: bool,
}

impl Petted {
    /// The theme's pet, None where it has none. `slop` px, the long press's and the double tap's ms as the system's.
    #[allow(clippy::too_many_arguments)]
    pub fn of(
        theme: &ThemeText,
        pet_above: bool,
        bar_dp: f64,
        density: f64,
        low_memory: bool,
        slop: f64,
        long_ms: i64,
        double_ms: i64,
    ) -> Option<Petted> {
        let pet: Pet = theme_of(theme)?.pet.clone()?;
        Some(Petted {
            setup: Setup::new(&pet, pet_above, bar_dp, density, low_memory),
            plan: None,
            machine: None,
            frames: Vec::new(),
            cells: Vec::new(),
            owner: PetTouchOwner::new(PetTouchGate::new(slop as f32, long_ms, double_ms)),
            keys_held: 0,
            room: None,
            stand: None,
            down_box: (0, 0),
            down_at: (0.0, 0.0),
            snapped: false,
        })
    }

    pub fn size(&self) -> i32 {
        self.setup.size
    }

    pub fn above(&self) -> bool {
        self.setup.above
    }

    /// At the bar's end over the keys: the bar narrowed by this at its end; 0 elsewhere.
    pub fn bar_room(&self) -> i32 {
        if !self.setup.above && self.setup.pet.place == youmo_scene::pet::Place::BarEnd {
            self.setup.bar_room()
        } else {
            0
        }
    }

    /// Standing above, the room over the keyboard it needs to stand there, px; 0 elsewhere.
    pub fn room_needed(&self) -> i32 {
        if self.setup.above { self.setup.size * youmo_scene::pet::ROOM_TIMES } else { 0 }
    }

    /// Whether it draws at `bx`, `by` of its box.
    pub fn drawn(&self, bx: f64, by: f64) -> bool {
        pet_touch::drawn(&self.cells, self.setup.cell, bx as f32, by as f32)
    }

    pub fn sheets(&self) -> Vec<PetSheet> {
        self.setup.pet.states.iter().map(|(n, s)| PetSheet { name: n.id().into(), path: s.sheet.clone() }).collect()
    }

    /// What to decode of the sheets as measured: none where idle does not read (no pet).
    pub fn plan(&mut self, sizes: &[PetSize]) -> Vec<PetDecode> {
        let pet = &self.setup.pet;
        let size = |name: Name| {
            let s = sizes.iter().find(|s| s.name == name.id())?;
            let state = pet.state(name)?;
            let bad = youmo_scene::pet::check(state, s.width, s.height, s.bytes as i64, s.animated);
            (s.width > 0 && bad.is_none()).then_some((s.width, s.height))
        };
        self.plan = pet_frames::plan(pet, size, self.setup.size, self.setup.budget);
        let Some(plan) = &self.plan else { return Vec::new() };
        plan.targets
            .iter()
            .filter_map(|(n, t)| {
                let path = pet.state(*n)?.sheet.clone();
                Some(PetDecode { name: n.id().into(), path, width: t.width, height: t.height })
            })
            .collect()
    }

    /// The sheets that decoded: true where there is a pet to show.
    pub fn loaded(&mut self, decoded: &[String]) -> bool {
        let Some(plan) = &self.plan else { return false };
        let kept = plan.kept(&self.setup.pet, |n| decoded.iter().any(|d| d == n.id()));
        self.frames = kept
            .iter()
            .flat_map(|p| p.states.iter())
            .filter_map(|(n, s)| {
                let t = plan.target(*n)?;
                Some((*n, t.width / s.columns, t.height / s.rows(), s.columns))
            })
            .collect();
        self.machine = kept.as_ref().and_then(PetMachine::new);
        self.machine.is_some()
    }

    /// The cells it draws on, from each decoded sheet's pixels (RGBA or BGRA, `row` bytes a row).
    pub fn hit(&mut self, sheets: &[(String, i32, i32, i32, &[u8])]) {
        let alphas: Vec<Box<dyn Fn(i32, i32) -> u8 + '_>> = sheets
            .iter()
            .map(|(_, _, _, row, px)| {
                let (row, px) = (*row, *px);
                Box::new(move |x: i32, y: i32| px.get((y * row + x * 4 + 3) as usize).copied().unwrap_or(0))
                    as Box<dyn Fn(i32, i32) -> u8>
            })
            .collect();
        let pixels: Vec<Pixels> = sheets
            .iter()
            .zip(&alphas)
            .filter_map(|((name, w, h, _, _), alpha)| {
                let (_, fw, fh, _) = self.frames.iter().find(|f| f.0.id() == name)?;
                Some(Pixels { frame_w: *fw, frame_h: *fh, width: *w, height: *h, alpha: alpha.as_ref() })
            })
            .collect();
        self.cells = pet_frames::hit(&pixels, self.setup.size, self.setup.cell, pet_frames::stands(&self.setup.pet));
    }

    /// Shown and playing, or still on idle's first frame (its motion off, or the keyboard down: shown again from there).
    pub fn show(&mut self, on: bool, now: i64) {
        if !on {
            // a finger on the keys as the keyboard went down may never be told up, and would pass every touch after
            self.keys_held = 0;
        }
        if let Some(m) = &mut self.machine {
            m.shown(now);
            if !on {
                m.frame(now);
                m.hidden();
            }
        }
    }

    /// A key sent `send`: true where a tap waiting for a second one runs now.
    pub fn key(&mut self, send: &str, now: i64) -> bool {
        let tap_now = self.owner.key(now);
        if let (Some(m), Some(t)) = (&mut self.machine, trigger_of(send)) {
            m.on(t, now);
        }
        tap_now
    }

    /// A finger went `down` or `up` on the keys or the bar (`cancel`: all of them): true where a tap waiting for a second
    /// runs now.
    pub fn keys_touched(&mut self, edge: &str, now: i64) -> bool {
        keys_edge(&mut self.owner, &mut self.keys_held, edge, now)
    }

    pub fn frame(&mut self, now: i64) -> Option<PetDraw> {
        let f = self.machine.as_mut()?.frame(now);
        let name = machine::state_of(f)?;
        let &(_, fw, fh, columns) = self.frames.iter().find(|s| s.0 == name)?;
        let src = pet_frames::source(machine::frame_of(f), columns, fw, fh);
        let (dst, smooth) = pet_frames::fit(fw, fh, self.setup.size, pet_frames::stands(&self.setup.pet));
        Some(PetDraw {
            name: name.id().into(),
            sx: src.left,
            sy: src.top,
            sw: fw,
            sh: fh,
            dx: dst.left,
            dy: dst.top,
            dw: dst.width(),
            dh: dst.height(),
            smooth,
        })
    }

    /// When the next frame is due, -1 none.
    pub fn next_at(&mut self, now: i64) -> i64 {
        self.machine.as_mut().map_or(machine::NONE, |m| m.next_frame_at_ms(now))
    }

    /// Not standing above: its box's top-left over the keys or at the bar's end.
    pub fn over_keys(&self, keys: &PetBox, words: &PetBox, ltr: bool) -> (i32, i32) {
        self.setup.over_keys(&frame(keys), &frame(words), ltr)
    }

    /// Standing above, placed anew from the keyboard's box (`keys`, its top the bar's), the room's `top`, the user's
    /// spot, the bar's box inside its padding and its end slot (⌄). Lifted, it stays where it was.
    #[allow(clippy::too_many_arguments)]
    pub fn stand(
        &mut self,
        keys: &PetBox,
        top: i32,
        ltr: bool,
        saved: Option<&PetSpot>,
        bar: &PetBox,
        slot: i32,
    ) -> PetStand {
        let room = Room { keys: frame(keys), top, size: self.setup.size };
        let dock = Dock { left: bar.left, right: bar.right, slot, gap: self.setup.gap };
        let s = match (self.lifted(), self.stand) {
            (true, Some(s)) => s,
            _ => self.setup.stand(&room, saved.map(spot), ltr, &dock, &frame(bar)),
        };
        self.room = Some(room);
        self.stand = Some(s);
        PetStand {
            left: s.left,
            top: s.top,
            scale: f64::from(s.scale),
            above: matches!(s.place, Place::Above { .. }),
            room_start: s.words_room.is_some_and(|r| r.start),
            room: s.words_room.map_or(0, |r| r.width),
        }
    }

    /// Its box over the app, standing there.
    pub fn box_above(&self) -> Option<PetBox> {
        let b = self.stand?.box_above(self.setup.size)?;
        Some(PetBox { left: b.left, top: b.top, right: b.right, bottom: b.bottom })
    }

    /// Faded over the text's cursor (NaN: not known): never while lifted.
    pub fn faded(&self, x: f64, top: f64, bottom: f64) -> bool {
        let b = self.box_above().map(|b| frame(&b));
        !self.lifted() && pet_host::faded(b.as_ref(), Cursor::of(x as f32, top as f32, bottom as f32))
    }

    fn place(&self) -> Where {
        where_now(self.setup.above, self.stand.as_ref())
    }

    /// Whether it takes touches where it is now.
    pub fn takes(&self, faded: bool, writes: bool, actions: &str) -> bool {
        pet_touch::takes(self.place(), faded, writes, !PetActions::parse(actions).is_empty())
    }

    pub fn lifted(&self) -> bool {
        self.owner.gate.lifted()
    }

    /// A finger down at `x`, `y` in the panel, `bx`, `by` in its box: pass (not its), keep or count (a long press may lift).
    pub fn down(&mut self, now: i64, x: f64, y: f64, bx: f64, by: f64, takes: bool) -> &'static str {
        let drawn = self.drawn(bx, by);
        let at = (x as f32, y as f32);
        let place = self.place();
        let said = match pet_down(&mut self.owner, self.keys_held, now, at, drawn && takes, place) {
            Down::Pass => return "pass",
            Down::Keep => "keep",
            Down::Count => "count",
        };
        self.down_box = self.stand.map_or((0, 0), |s| (s.left, s.top));
        self.down_at = at;
        said
    }

    /// Held still the long press's time: true where it lifts (standing above) to be dragged.
    pub fn held(&mut self, now: i64) -> bool {
        let lifts = self.place() == Where::Above;
        let lifted = self.owner.gate.held(now, lifts);
        if lifted {
            self.snapped = false;
            if let Some(m) = &mut self.machine {
                m.lift(now);
            }
        }
        lifted
    }

    fn dragged(&self, x: f64, y: f64) -> Option<(Room, (i32, i32))> {
        let room = self.room?;
        Some((room, self.setup.drag(&room, self.down_box, self.down_at, (x as f32, y as f32))))
    }

    /// The finger moved; lifted, where the box goes.
    pub fn moved(&mut self, x: f64, y: f64) -> Option<PetMoved> {
        if !self.lifted() {
            self.owner.gate.moved((x as f32, y as f32));
            return None;
        }
        let (room, (left, top)) = self.dragged(x, y)?;
        let edge = self.setup.at_snap(&room, left, top);
        let tick = edge && !self.snapped;
        self.snapped = edge;
        Some(PetMoved { left, top, tick })
    }

    /// The finger lifted; `double`: a double tap is set, so a tap waits for it.
    pub fn up(&mut self, now: i64, x: f64, y: f64, double: bool) -> PetUp {
        let act = self.owner.gate.up(now, (x as f32, y as f32), double);
        let spot = if act == Act::Drop {
            let dropped = self.dragged(x, y).map(|(room, (l, t))| told(self.setup.dropped(&room, l, t)));
            if let Some(m) = &mut self.machine {
                m.drop(now);
            }
            self.stand = None;
            dropped
        } else {
            None
        };
        PetUp { act: act_word(act).into(), spot }
    }

    /// The double tap's time over (`now` past it to run a waiting tap at once).
    pub fn timeout(&mut self, now: i64) -> &'static str {
        act_word(self.owner.gate.timeout(now))
    }

    /// Nothing pending; true where it was lifted (to be placed again).
    pub fn cancel(&mut self, now: i64) -> bool {
        let was = self.lifted();
        self.owner.gate.cancel();
        if was {
            if let Some(m) = &mut self.machine {
                m.drop(now);
            }
            self.stand = None;
        }
        was
    }

    /// A gesture (tap, double, swipe), a finger's or a screen reader's: it plays its tap; the command to run, if any.
    pub fn perform(&mut self, gesture: &str, actions: &str, password: bool, now: i64) -> Option<String> {
        let g = Gesture::ALL.into_iter().find(|g| g.id() == gesture)?;
        let (trigger, command) = pet_host::perform(&PetActions::parse(actions), g, password);
        if let Some(m) = &mut self.machine {
            m.on(trigger, now);
        }
        command.map(|c| c.key().into())
    }

    /// Whether a double tap is set: a tap then waits for it.
    pub fn double_set(actions: &str) -> bool {
        PetActions::parse(actions).get(Gesture::Double).is_some()
    }

    /// Its own command running: no key typed for the next touch's sake.
    pub fn running(&mut self, on: bool) {
        self.owner.running = on;
    }

    /// Standing above, where it stands as a spot: the user's, else the theme's place made one.
    pub fn spot_now(&self, saved: Option<&PetSpot>) -> Option<PetSpot> {
        let (room, s) = (self.room?, self.stand?);
        matches!(s.place, Place::Above { .. })
            .then(|| told(self.setup.spot_now(&room, saved.map(spot), (s.left, s.top))))
    }

    /// A screen reader's move (left, right, up, down) from `from`; None at that edge.
    pub fn nudged(&self, from: &PetSpot, step: &str) -> Option<PetSpot> {
        let m = [("left", Move::Left), ("right", Move::Right), ("up", Move::Up), ("down", Move::Down)]
            .into_iter()
            .find(|(w, _)| *w == step)?
            .1;
        let (dx, dy) = m.step();
        self.room?.nudged(spot(from), dx, dy).map(told)
    }
}

// The pet's view sees only its own fingers; Android's input view counts the keys' too, so they are counted here.
const KEYS_FINGER: i32 = -1;

fn keys_edge(owner: &mut PetTouchOwner, held: &mut i32, edge: &str, now: i64) -> bool {
    let edge = match edge {
        "down" => Edge::PointerDown,
        "up" => Edge::PointerUp,
        _ => {
            *held = 0;
            return false;
        }
    };
    *held = if edge == Edge::PointerDown { *held + 1 } else { (*held - 1).max(0) };
    owner.handed_on(edge, KEYS_FINGER, now)
}

// One to stand above sent to the bar's end (no room over the keyboard: a phone turned) is still held to be lifted and
// dragged, its spot kept, as iOS's: Android's at the bar's end is not.
fn where_now(above: bool, stand: Option<&Stand>) -> Where {
    match stand {
        Some(Stand { place: Place::Above { .. }, .. }) => Where::Above,
        Some(_) if above => Where::Above,
        None if above => Where::Unplaced,
        _ => Where::OverKeys,
    }
}

fn pet_down(owner: &mut PetTouchOwner, keys_held: i32, now: i64, at: (f32, f32), on_it: bool, place: Where) -> Down {
    owner.arriving(if keys_held > 0 { Edge::PointerDown } else { Edge::Down }, keys_held + 1);
    owner.down(now, at, 0, on_it, place)
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("MN-67")
    #[test]
    fn keys_play_as_android_says() {
        assert_eq!(trigger_of("a"), Some(Trigger::Typing));
        assert_eq!(trigger_of("sym:BackSpace"), Some(Trigger::Delete));
        assert_eq!(trigger_of("sym:Return"), Some(Trigger::Enter));
        assert_eq!(trigger_of("sym:space"), Some(Trigger::Space));
        assert_eq!(trigger_of("sym:Left"), None);
        assert_eq!(trigger_of("layout:Symbol"), None);
        assert_eq!(trigger_of("caps"), None);
        assert_eq!(trigger_of("action:tone-"), Some(Trigger::Typing));
    }

    #[test]
    fn spots_are_kept_per_place() {
        let s = spot_set("@1", false, false, Some(PetSpot { x: 0.25, y: 0.5 }));
        let got = spot_in(&s, false, false).unwrap();
        assert_eq!((got.x, got.y), (0.25, 0.5));
        assert!(spot_in(&s, true, false).is_none());
        assert!(spot_in(&spot_set(&s, false, false, None), false, false).is_none());
    }

    #[test]
    fn fingers_on_the_keys_keep_its_touches_the_keys_as_on_android() {
        let mut owner = PetTouchOwner::new(PetTouchGate::new(8.0, 400, 300));
        let mut held = 0;
        // a finger landing on the keys runs a tap waiting for a second
        assert!(keys_edge(&mut owner, &mut held, "down", 1000));
        assert_eq!(pet_down(&mut owner, held, 2000, (0.0, 0.0), true, Where::OverKeys), Down::Pass);
        assert_eq!(pet_down(&mut owner, held, 2000, (0.0, 0.0), true, Where::Above), Down::Keep);
        assert!(!keys_edge(&mut owner, &mut held, "up", 3000));
        assert_eq!(held, 0);
        // the finger just lifted off the keys is typing that brushed it, a while after not
        assert_eq!(
            pet_down(&mut owner, held, 3000 + pet_touch::QUIET_MS - 1, (0.0, 0.0), true, Where::OverKeys),
            Down::Pass
        );
        assert_eq!(
            pet_down(&mut owner, held, 3000 + pet_touch::QUIET_MS, (0.0, 0.0), true, Where::OverKeys),
            Down::Count
        );
        keys_edge(&mut owner, &mut held, "down", 5000);
        keys_edge(&mut owner, &mut held, "down", 5000);
        keys_edge(&mut owner, &mut held, "cancel", 5000);
        assert_eq!(held, 0);
        assert_eq!(pet_down(&mut owner, held, 9000, (0.0, 0.0), true, Where::OverKeys), Down::Count);
    }

    fn petted(above: bool) -> Petted {
        let pet = r#"<pet place="bar-end" size="40dp"><state name="idle" sheet="idle.png" frames="1" columns="1" fps="1"/></pet>"#;
        let text = youmo_scene::built_in::theme("pixel").unwrap().replace("</theme>", &format!("{pet}\n</theme>"));
        let theme = ThemeText::new(text, false, Default::default(), None);
        Petted::of(&theme, above, 40.0, 1.0, false, 8.0, 400, 300).unwrap()
    }

    // @Uat("MN-79")
    #[test]
    fn a_finger_never_told_up_as_the_keyboard_went_down_holds_no_touch_after() {
        let mut p = petted(false);
        p.keys_touched("down", 1000);
        p.show(false, 2000);
        p.show(true, 3000);
        assert_eq!(p.keys_held, 0);
        assert_eq!(pet_down(&mut p.owner, p.keys_held, 9000, (0.0, 0.0), true, Where::OverKeys), Down::Count);
    }

    #[test]
    fn one_to_stand_above_at_the_bars_end_is_lifted_and_dragged() {
        let at = |place| Stand { place, left: 0, top: 0, scale: 1.0, words_room: None };
        assert_eq!(where_now(true, Some(&at(Place::BarEnd { left: false }))), Where::Above);
        assert_eq!(
            where_now(true, Some(&at(Place::Above { left: 0, top: 0, sink: 0, room_left: None }))),
            Where::Above
        );
        assert_eq!(where_now(true, None), Where::Unplaced);
        // the theme's own place at the bar's end or on a corner of the keys: never lifted, as on Android
        assert_eq!(where_now(false, None), Where::OverKeys);
        let mut gate = PetTouchGate::new(8.0, 400, 300);
        gate.down(0, (0.0, 0.0), None, false);
        assert!(gate.held(400, where_now(true, Some(&at(Place::BarEnd { left: false }))) == Where::Above));

        // over the text's cursor it fades, but not while lifted: the finger moving it has to see it
        let mut p = petted(true);
        p.stand = Some(at(Place::Above { left: 0, top: 0, sink: 0, room_left: None }));
        let size = f64::from(p.size());
        assert!(p.faded(1.0, 1.0, size - 1.0));
        p.owner.gate = gate;
        assert!(p.lifted() && !p.faded(1.0, 1.0, size - 1.0));
    }

    #[test]
    fn a_spot_is_said() {
        let s = said(&PetSpot { x: 0.0, y: -0.5 });
        assert_eq!((s.across.as_str(), s.height.as_str()), ("left", "sunk"));
        let s = said(&PetSpot { x: 0.42, y: 0.3 });
        assert_eq!((s.across.as_str(), s.x_percent, s.height.as_str(), s.y_percent), ("at", 42, "up", 30));
    }
}
