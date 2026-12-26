//! What stands over the app for Android: the pet, the floating keyboard and its button, with the motion's times and a key's
//! sound, and where 键盘停靠 is offered (the board crate's `pet_place`, `pet_touch`, `pet_stores`, `floating`,
//! `floating_drag`, `floating_switch`, `floating_button`, `motion`, `key_sound`, `keyboard_style`), through [crate::policy_door] and [crate::notice_door::figure]; what a finger's
//! every move or a key asks crosses once, in numbers. Nothing calls back.

use jni_sys::{JNI_FALSE, JNIEnv, jboolean, jclass, jfloat, jint, jintArray, jlong, jsize};
use std::ffi::c_void;
use youmo_board::board_styles::BoardStyles;
use youmo_board::floating::{self, Resize, Resized, Spot};
use youmo_board::floating_button::{self as button, Area, FloatingButtonPlacement};
use youmo_board::floating_drag::{self as drag, Action, FloatingDrag, GripPress};
use youmo_board::floating_switch::{self as switch, FloatingSwitch, Layout};
use youmo_board::key_sound::{self, Choice};
use youmo_board::keyboard_style::{self, StyleState, default_splits};
use youmo_board::motion::{Motion, Settings};
use youmo_board::pet_place::{self as pet, Dock, Place, Room, Theme};
use youmo_board::pet_stores::{self as stores, Gesture, PetActions, PetSpots};
use youmo_board::pet_touch::{self as touch, Cells, Edge, PetTouchGate, PetTouchOwner};
use youmo_board::shortcut::KeyCommand;
use youmo_scene::rules::split_keyboard::Dock as Side;
use youmo_scene::theme::sound_key::SoundKey;

use crate::jni_door::method;
use crate::notice_door::Figures;
use crate::policy_door::{In, Out};
use crate::popup_door::{floats, ints};
use crate::touch_door::{bind, guarded, thrown};

const GESTURES: [Gesture; 3] = [Gesture::Tap, Gesture::Double, Gesture::Swipe];

/// RustPetStores' and RustPetHit's ops, and the steps of a drag handed on.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        100 => o.actions(&i.maybe().map(|t| PetActions::parse(&t)).unwrap_or_default()),
        101 => {
            let mut actions = PetActions::parse(&i.text());
            let gesture = GESTURES[i.number() as usize];
            actions.set(gesture, i.maybe().and_then(|key| KeyCommand::of_key(&key)));
            o.actions(&actions)
        }
        102 => o.all(stores::offered(), |o, c| o.text(c.key())),
        103 => {
            let spots = i.spots();
            let at = i.pet_at();
            let o = o.flag(spots.newer()).flag(spots.is_empty()).flag(spots.get(at).is_some());
            let spot = spots.get(at).unwrap_or(pet::Spot { x: 0.0, y: 0.0 });
            o.text(&spot.x.to_string()).text(&spot.y.to_string())
        }
        104 => {
            let mut spots = i.spots();
            let at = i.pet_at();
            let spot = i.flag().then(|| pet::Spot { x: i.double(), y: i.double() });
            spots.set(at, spot);
            o.text(&spots.serialize())
        }
        105 => {
            let mut spots = i.spots();
            spots.clear();
            o.text(&spots.serialize())
        }
        106 => {
            let (columns, rows, drawn) = (i.number() as i32, i.number() as i32, i.units().unwrap_or_default());
            let cells = touch::hit_shape(columns, rows, |c, r| drawn[(r * columns + c) as usize] == u16::from(b'1'));
            o.all(cells, |o, c| o.number(c.left).number(c.top).number(c.right).number(c.bottom))
        }
        // KeyboardStyles.splitDockOffered: each shape's stored style and under, the upright and the turned screen, then
        // the boards' own styles and the user's layouts that split
        108 => {
            let (style, under, turned, turned_under) = (i.text(), i.text(), i.text(), i.text());
            let screens = [(i.flag(), i.number() as i32), (i.flag(), i.number() as i32)];
            let boards = BoardStyles::read(&i.text()).only(&i.text()).write();
            o.flag(keyboard_style::split_dock_offered((&style, &under), (&turned, &turned_under), screens, &boards))
        }
        // board_styles over a shape's stored style and under on a screen: whether a board splits
        109 => {
            let (general, landscape) = general_style(i);
            o.flag(BoardStyles::read(&i.text()).splits(general, landscape, &i.text()))
        }
        110 => {
            let (general, landscape) = general_style(i);
            o.text(&BoardStyles::read(&i.text()).made_with(general, landscape))
        }
        111 => match BoardStyles::read(&i.text()).own(i.flag(), &i.text()) {
            None => o.number(0),
            Some(split) => o.number(if split { 2 } else { 1 }),
        },
        112 => {
            let mut boards = BoardStyles::read(&i.text());
            let (landscape, board, own) = (i.flag(), i.text(), i.number());
            boards.set(landscape, &board, (own > 0).then_some(own == 2));
            // the layouts there are
            o.text(&boards.only(&i.text()).write())
        }
        _ => {
            use Action::*;
            let all = [Down, Move, PointerDown, PointerUp, Up, Cancel, Other].into_iter();
            let asked = all.flat_map(|a| [(a, false, false), (a, false, true), (a, true, false), (a, true, true)]);
            o.all(asked, |o, (action, own, tracked)| o.number(drag::handed_off(action, own, tracked) as i32))
        }
    }
}

impl In<'_> {
    pub(crate) fn double(&mut self) -> f64 {
        self.text().parse().expect("a double")
    }

    fn spots(&mut self) -> PetSpots {
        self.maybe().map(|t| PetSpots::parse(&t)).unwrap_or_default()
    }

    fn pet_at(&mut self) -> stores::Where {
        stores::Where { landscape: self.flag(), floating: self.flag() }
    }
}

impl Out {
    fn actions(self, actions: &PetActions) -> Self {
        let o = self.flag(actions.newer()).text(&actions.serialize());
        o.all(GESTURES, |o, g| o.maybe(actions.get(g).map(KeyCommand::key)))
    }
}

impl Figures<'_> {
    fn room(&mut self) -> Room {
        Room { keys: self.frame(), top: self.int(), size: self.int() }
    }

    fn size(&mut self) -> (f32, f32) {
        (self.float(), self.float())
    }

    fn area(&mut self) -> Area {
        Area { width: self.float(), height: self.float(), top: self.float(), bottom: self.float() }
    }

    /// Below 0: the whole width.
    fn side(&mut self) -> Option<Side> {
        usize::try_from(self.int()).ok().map(|s| [Side::Right, Side::Left, Side::Full][s])
    }
}

/// A shape's 键盘样式 (its style and under as stored, landscape, the screen's width in dp) and whether it is 横屏.
fn general_style(i: &mut In) -> (StyleState, bool) {
    let (style, under, landscape, width) = (i.text(), i.text(), i.flag(), i.number() as i32);
    (StyleState::stored(&style, &under, default_splits(landscape, width)), landscape)
}

fn six<const N: usize>(values: [f64; N]) -> [f64; 6] {
    std::array::from_fn(|i| values.get(i).copied().unwrap_or(0.0))
}

fn flag(on: bool) -> [f64; 6] {
    six([f64::from(on)])
}

fn one(v: f32) -> [f64; 6] {
    six([v.into()])
}

fn spot(s: Spot) -> [f64; 6] {
    six([s.x.into(), s.y.into()])
}

/// [crate::notice_door::figure]'s from 20 on.
pub(crate) fn worked(op: jint, f: &mut Figures) -> [f64; 6] {
    match op {
        // a pet at the bar's end is of its own size there: its left, and the room the bar leaves it
        20 => {
            let room = f.room();
            let theme = Theme { start: f.flag(), offset_x: f.int(), sink: f.int() };
            let (own, x, y) = (f.flag(), f.next(), f.next());
            let (sink_max, ltr) = (f.int(), f.flag());
            let dock = Dock { left: f.int(), right: f.int(), slot: f.int(), gap: f.int() };
            let bar_size = f.int();
            let side = |left: Option<bool>| left.map_or(-1.0, f64::from);
            match room.place(theme, own.then_some(pet::Spot { x, y }), sink_max, ltr, &dock) {
                Place::Above { left, top, sink, room_left } => {
                    let given = dock.room(room.size);
                    [0.0, left.into(), top.into(), sink.into(), side(room_left), given.into()]
                }
                Place::BarEnd { left } => {
                    let at = dock.left_of(bar_size, left);
                    [1.0, at.into(), 0.0, 0.0, side(Some(left)), dock.room(bar_size).into()]
                }
            }
        }
        21 => {
            let s = f.room().spot(f.int(), f.int(), f.int(), f.int());
            six([s.x, s.y])
        }
        22 => {
            let (left, top) = f.room().dragged(f.int(), f.int(), f.int());
            six([left.into(), top.into()])
        }
        23 => {
            let (room, from) = (f.room(), pet::Spot { x: f.next(), y: f.next() });
            room.nudged(from, f.int(), f.int()).map_or([0.0; 6], |s| six([1.0, s.x, s.y]))
        }
        24 => flag(pet::covers(&f.frame(), f.float(), f.float(), f.float())),
        25 => flag(touch::takes(WHERES[f.int() as usize], f.flag(), f.flag(), f.flag())),
        26 => one(floating::room(f.float(), f.float(), f.float(), f.float(), f.flag())),
        27 => six([floating::mark_margin(f.int(), f.int(), f.flag()).into()]),
        30 => {
            let s = floating::size(f.float(), f.int(), f.int(), f.bounds());
            six([s.width_dp.into(), s.keys_height_px.into(), s.text_scale.into(), s.resize.into()])
        }
        31 => {
            let b = floating::bounds(f.int(), f.int(), f.int(), f.int(), f.int());
            six([b.min_dp.into(), b.max_dp.into()])
        }
        32 => spot(floating::kept_spot(f.float(), f.float(), Spot { x: f.float(), y: f.float() })),
        33 => flag(floating::grows_down(f.flag(), f.float(), f.float(), f.float(), f.float())),
        34 => {
            let (left, top) = floating::place(Spot { x: f.float(), y: f.float() }, f.size(), f.size());
            six([left.into(), top.into()])
        }
        35 => spot(floating::spot(f.float(), f.float(), f.size(), f.size())),
        36 => spot(floating::under_finger(f.size(), f.size(), f.size(), f.float(), f.float())),
        37 => one(floating::start_scale(f.float(), f.float())),
        38 => one(floating::pivot(f.float(), f.float(), f.float(), f.float())),
        39 => six([floating::corner_dp(f.int(), f.int(), f.int(), f.flag()).into()]),
        40 => {
            use switch::Move;
            six([match switch::board_move(f.flag(), f.flag(), f.side(), f.side()) {
                Move::None => 0.0,
                Move::Slide => 1.0,
                Move::Widen => 2.0,
            }])
        }
        41 => one(switch::drawn_left(f.float(), f.float(), f.float(), f.float())),
        42 => one(switch::drawn_width(f.float(), f.float())),
        // the drag's every move: kept inside the parent, as a translation from its laid out edge
        43 => {
            let ((x, y), size, area, rtl) = (f.size(), f.size(), f.area(), f.flag());
            let at = button::clamp(x, y, size, &area);
            six([button::to_translation(at.x, size.0, area.width, rtl).into(), at.y.into()])
        }
        44 => flag(button::is_drag(f.float(), f.float(), f.float())),
        45 => one(button::to_left(f.float(), f.float(), f.float(), f.flag())),
        46 => one(button::to_translation(f.float(), f.float(), f.float(), f.flag())),
        47 => flag(button::is_scroll(f.int(), f.int(), f.int(), f.int(), f.flag())),
        48 => {
            let motion = [Motion::Short, Motion::Medium, Motion::Long][f.int() as usize];
            let settings = Settings { system_scale: f.float(), disabled: f.flag() };
            let ms = [motion.enter(&settings) as f64, motion.exit(&settings) as f64];
            six([ms[0], ms[1], settings.animates().into()])
        }
        // a number no arm takes: whatever sent it would read figures meant for another
        _ => {
            debug_assert!(false, "figure op {op}");
            [0.0; 6]
        }
    }
}

impl Figures<'_> {
    fn bounds(&mut self) -> floating::Bounds {
        floating::Bounds { min_dp: self.int(), max_dp: self.int() }
    }
}

const WHERES: [touch::Where; 3] = [touch::Where::Above, touch::Where::Unplaced, touch::Where::OverKeys];
const EDGES: [Edge; 6] = [Edge::Down, Edge::PointerDown, Edge::Move, Edge::Up, Edge::PointerUp, Edge::Cancel];

/// What RustPet.kt's and RustFloating.kt's classes keep here.
pub(crate) enum Kept {
    Pet(PetTouchOwner),
    Drag(FloatingDrag),
    Resize(Resize),
    Grip(GripPress),
    /// And the grab last laid out, for [Kept::call].
    Switch(FloatingSwitch, Option<switch::Grab>),
    Button(FloatingButtonPlacement),
}

impl Kept {
    pub(crate) fn new(kind: jint, i: &mut In) -> Self {
        match kind {
            50 => Self::Pet(PetTouchOwner::new(PetTouchGate::new(i.float(), i.number(), i.number()))),
            51 => Self::Drag(FloatingDrag::new(i.float())),
            52 => {
                let start = Resized {
                    width_dp: i.number() as i32,
                    density: i.float(),
                    width_px: i.float(),
                    height_px: i.float(),
                    keys_height_px: i.float(),
                    down: i.flag(),
                    across_px: i.float(),
                    along_px: i.float(),
                };
                let bounds = floating::Bounds { min_dp: i.number() as i32, max_dp: i.number() as i32 };
                Self::Resize(Resize::new(start, bounds))
            }
            53 => Self::Grip(GripPress::new(i.float(), i.float())),
            54 => Self::Switch(FloatingSwitch::default(), None),
            _ => Self::Button(FloatingButtonPlacement::default()),
        }
    }

    /// The grab laid out.
    pub(crate) fn call(&mut self) -> Out {
        let o = Out::default();
        let Self::Switch(_, Some(g)) = self else { return o };
        let places = [g.x, g.y, g.from.left, g.from.top, g.from.width, g.from.height];
        o.flag(g.under_finger).flag(g.ended).all(places, |o, p| o.text(&p.to_string()))
    }

    pub(crate) fn tell(&mut self, op: jint, a: i64, b: i64, c: i64) -> i64 {
        match self {
            Self::Pet(owner) => touched(owner, op, a, b, c),
            Self::Drag(_) | Self::Button(_) => 0,
            Self::Resize(resize) => {
                let dp = match op {
                    0 => {
                        let (dx, dy) = floats(a);
                        resize.width_dp(dx, dy)
                    }
                    1 => resize.step(a as i32, b != 0),
                    _ => a as i32,
                };
                ints(dp, resize.limit(dp) as i32)
            }
            Self::Grip(grip) => {
                let (x, y) = floats(a);
                match op {
                    0 => {
                        grip.down(x, y, floats(b).0);
                    }
                    1 => grip.moved(x, y),
                    2 => grip.end(),
                    _ => return grip.fire().into(),
                }
                grip.armed().into()
            }
            Self::Switch(s, laid) => switched(s, laid, op, a, b, c),
        }
    }
}

impl Kept {
    /// What a finger's every move of the keyboard or its button asks.
    pub(crate) fn work(&mut self, op: jint, f: &mut Figures) -> [f64; 6] {
        match self {
            Self::Drag(drag) if op == 0 => {
                drag.start(f.float());
                [0.0; 6]
            }
            // where it goes as a share of its room and in it, whether in the docking zone, which way a resize would grow
            Self::Drag(drag) => {
                let (left, top, dy) = (f.float(), f.float(), f.float());
                let (size, parent_width, room) = (f.size(), f.float(), f.float());
                let (inset, view_top, handle_bottom) = (f.float(), f.float(), f.flag());
                let top = drag.moved(top, dy, (room - size.1).max(0.0));
                let spot = floating::spot(left, top, size, (parent_width, room));
                let (left, top) = floating::place(spot, size, (parent_width, room));
                // the view's top plus the translation it is drawn at, rounded in two steps as the view does
                let at = view_top + (top + inset - view_top);
                let grows = floating::grows_down(handle_bottom, at, at + size.1, inset, inset + room);
                let [x, y, left, top] = [spot.x, spot.y, left, top].map(f64::from);
                [x, y, left, top, drag.in_zone().into(), grows.into()]
            }
            Self::Button(placed) => match op {
                0 => {
                    placed.new_field();
                    [0.0; 6]
                }
                1 => {
                    let (saved, x, y) = (f.flag(), f.float(), f.float());
                    spot(placed.no_cursor(saved.then_some(Spot { x, y }), f.size(), &f.area(), f.float()))
                }
                2 => spot(placed.beside_cursor(f.float(), f.float(), f.size(), &f.area())),
                _ => {
                    let kept = placed.drop(Spot { x: f.float(), y: f.float() }, &f.area());
                    kept.map_or([0.0; 6], |s| six([1.0, s.x.into(), s.y.into()]))
                }
            },
            _ => [0.0; 6],
        }
    }
}

/// [a]: an arriving touch's edge (bits 16–19, counted from 1) and its fingers (from bit 20), told before the rest (0
/// for none). The answer below bit 4, then what RustPetTouch keeps: lifted, a tap waits, and its finger above bit 8 (0
/// for none).
fn touched(owner: &mut PetTouchOwner, op: jint, a: i64, now: i64, at: i64) -> i64 {
    let arriving = a >> 16;
    // an edge of 0 is no edge: dropped, not read before the table
    if let Some(&edge) = ((arriving & 15) as usize).checked_sub(1).and_then(|i| EDGES.get(i)) {
        owner.arriving(edge, (arriving >> 4) as i32);
    }
    let id = |bits: i64| (bits & 255) as i32 - 1;
    let answer = match op {
        0 => owner.handed_on(EDGES[(a & 15) as usize], id(a >> 4), now).into(),
        1 => owner.key(now).into(),
        2 => owner.down(now, floats(at), id(a), a & 256 != 0, WHERES[(a >> 9 & 3) as usize]) as i64,
        3 => {
            owner.gate.moved(floats(at));
            0
        }
        4 => owner.gate.held(now, a & 1 != 0).into(),
        5 => owner.gate.up(now, floats(at), a & 1 != 0) as i64,
        6 => owner.gate.timeout(now) as i64,
        7 => {
            owner.gate.cancel();
            0
        }
        _ => {
            owner.running = a & 1 != 0;
            0
        }
    };
    let finger = owner.finger().map_or(0, |f| i64::from(f) + 1);
    answer | i64::from(owner.gate.lifted()) << 4 | i64::from(owner.gate.waits()) << 5 | finger << 8
}

/// The answer, then docking (bit 4) and whether it is idle, a drag the keyboard's own (bit 5).
fn switched(s: &mut FloatingSwitch, laid: &mut Option<switch::Grab>, op: jint, a: i64, b: i64, c: i64) -> i64 {
    let from = || {
        let ((left, top), (width, height)) = (floats(b), floats(c));
        switch::Bounds { left, top, width, height }
    };
    let (x, y) = floats(a);
    let answer = match op {
        0 => {
            s.shrink_from(from());
            0
        }
        1 | 2 => {
            s.grab(x, y, from(), op == 2);
            0
        }
        3 => s.drag(x, y).into(),
        4 => s.drop().into(),
        5 => {
            *laid = None;
            match s.laid_out() {
                Layout::Spot => 0,
                Layout::Sliding => 1,
                Layout::Placed(grab) => {
                    *laid = Some(grab);
                    2
                }
            }
        }
        6 => match s.dock(a != 0) {
            switch::Dock::Now => 0,
            switch::Dock::Slide => 1,
            switch::Dock::Sliding => 2,
        },
        7 => s.slide_over().into(),
        _ => {
            s.input_ended();
            0
        }
    };
    let idle = s.drag(0.0, 0.0);
    answer | i64::from(s.docking()) << 4 | i64::from(idle) << 5
}

/// Which sound a key makes and how loud, [own] 0 where the theme gives the key none of its own, 1 one not loaded, 2 one
/// loaded, the sets a bit for each of [SoundKey::ALL]: the key's own (bit 41), the theme's (bit 40) or the system's,
/// which (from bit 32 on), then the volume's bits.
extern "system" fn sound(
    _: *mut JNIEnv,
    _: jclass,
    own: jint,
    key: jint,
    given: jint,
    loaded: jint,
    percent: jint,
    system: jint,
) -> jlong {
    let mut sets = [[SoundKey::Letter; SoundKey::ALL.len()]; 2];
    let [given, loaded] = {
        let [g, l] = &mut sets;
        [of_bits(given, g), of_bits(loaded, l)]
    };
    let one = |k: jint| SoundKey::ALL.get(k as usize).copied().unwrap_or(SoundKey::Letter);
    let own = (own != 0).then_some(own == 2);
    let (theme, key, volume) = match key_sound::choose(own, one(key), given, loaded, percent, one(system)) {
        Choice::Own { volume } => (2, one(key), volume),
        Choice::Theme { key, volume } => (1, key, volume),
        Choice::System { key, volume } => (0, key, volume),
    };
    theme << 40 | (key as i64) << 32 | i64::from(volume.to_bits())
}

fn of_bits(bits: jint, into: &mut [SoundKey; SoundKey::ALL.len()]) -> &[SoundKey] {
    let mut n = 0;
    for (i, key) in SoundKey::ALL.into_iter().enumerate() {
        if bits >> i & 1 != 0 {
            into[n] = key;
            n += 1;
        }
    }
    &into[..n]
}

extern "system" fn system_volume(_: *mut JNIEnv, _: jclass, percent: jint) -> jfloat {
    key_sound::system_volume(percent)
}

/// Whether ([x], [y]) in the pet's box is on one of [cells], four ints each.
///
/// # Safety
/// [env] the calling thread's, [cells] a live int array.
unsafe extern "system" fn drawn(
    env: *mut JNIEnv,
    _: jclass,
    cells: jintArray,
    cell_px: jint,
    x: jfloat,
    y: jfloat,
) -> jboolean {
    // SAFETY: as above; the region is the array's own length
    unsafe {
        let mut read = vec![0; ((**env).v1_6.GetArrayLength)(env, cells) as usize];
        ((**env).v1_6.GetIntArrayRegion)(env, cells, 0, read.len() as jsize, read.as_mut_ptr());
        if thrown(env) {
            return JNI_FALSE;
        }
        guarded(env, JNI_FALSE, || {
            let cells =
                read.as_chunks::<4>().0.iter().map(|c| Cells { left: c[0], top: c[1], right: c[2], bottom: c[3] });
            touch::drawn(&cells.collect::<Vec<_>>(), cell_px, x, y)
        })
    }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let sounds = [
        method(b"sound\0", b"(IIIIII)J\0", sound as *mut c_void),
        method(b"system\0", b"(I)F\0", system_volume as *mut c_void),
    ];
    let hit = [method(b"drawn\0", b"([IIFF)Z\0", drawn as *mut c_void)];
    // SAFETY: as above
    unsafe {
        bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustKeySound", &sounds).is_some()
            && bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustPetHit", &hit).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finger_count_with_no_edge_is_dropped() {
        let owner = || PetTouchOwner::new(PetTouchGate::new(8.0, 400, 300));
        let plain = touched(&mut owner(), 1, 0, 1000, 0);
        // fingers told (1 << 20), edge 0: Kotlin's "nothing arrived" is not read as the table's entry before the first
        assert_eq!(touched(&mut owner(), 1, 1 << 20, 1000, 0), plain);
    }
}
