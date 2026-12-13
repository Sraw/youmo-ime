//! The app's PetFramesTest, PetTriggersTest and PetViewTest's placing and drawing, with their answers: what of a pet is
//! decoded, how a frame sits in its box, which key plays what, where the box goes; and the rest of PetHost's rules.

use youmo_board::key_output::SceneAction;
use youmo_board::notice_place::Frame;
use youmo_board::pet_frames::{self, BUDGET_BYTES, LOW_MEMORY_BUDGET_BYTES, Pixels, Plan, Target, fit};
use youmo_board::pet_host::{self, Across, Cursor, Height, Move, Setup, WordsRoom, look};
use youmo_board::pet_place::{Dock, Place, Room, Spot};
use youmo_board::pet_stores::{Gesture, PetActions};
use youmo_board::pet_touch::{Act, Cells};
use youmo_board::pet_triggers::{self, PetKey, sym};
use youmo_board::shortcut::KeyCommand;
use youmo_scene::pet::{Align, Name, Pet, PetState, Place as PetPlace, Trigger};

fn pet_of(place: PetPlace, align: Align, states: &[(Name, PetState)]) -> Pet {
    Pet { place, align, size_dp: 40.0, offset_x_dp: 0.0, offset_y_dp: 0.0, states: states.to_vec() }
}

fn pet(states: &[(Name, PetState)]) -> Pet {
    pet_of(PetPlace::Keyboard, Align::TopEnd, states)
}

fn s(frames: i32, columns: i32) -> PetState {
    PetState { sheet: "x.png".into(), frames, columns, fps: 8, looped: false }
}

fn s1(frames: i32) -> PetState {
    s(frames, frames)
}

const FRAME: i64 = 256 * 256 * 4;

fn plan(p: &Pet, sizes: &[(Name, (i32, i32))], box_px: i32, budget: i64) -> Option<Plan> {
    pet_frames::plan(p, |n| sizes.iter().find(|(k, _)| *k == n).map(|(_, v)| *v), box_px, budget)
}

fn names(plan: &Plan) -> Vec<Name> {
    let mut n: Vec<Name> = plan.targets.iter().map(|(n, _)| *n).collect();
    n.sort();
    n
}

#[test]
fn frames_shrink_to_the_box_and_never_grow() {
    let p = pet(&[(Name::Idle, s1(4))]);
    let t = |box_px| plan(&p, &[(Name::Idle, (160, 40))], box_px, BUDGET_BYTES).unwrap().target(Name::Idle);
    assert_eq!(t(20), Some(Target { width: 80, height: 20 }));
    assert_eq!(t(100), Some(Target { width: 160, height: 40 }));
    let tall = pet(&[(Name::Idle, s(4, 2))]);
    let plan = plan(&tall, &[(Name::Idle, (100, 200))], 60, BUDGET_BYTES).unwrap();
    assert_eq!(plan.target(Name::Idle), Some(Target { width: 60, height: 120 }));
}

#[test]
fn over_the_budget_states_go_in_their_order() {
    let all = [Name::Idle, Name::Typing, Name::Delete, Name::Enter, Name::Space, Name::Sleep, Name::Wake];
    let p = pet(&all.map(|n| (n, s1(1))));
    let sizes = all.map(|n| (n, (256, 256)));
    let got = plan(&p, &sizes, 256, 3 * FRAME).unwrap();
    assert_eq!(got.dropped, [Name::Wake, Name::Sleep, Name::Space, Name::Enter]);
    assert_eq!(names(&got), [Name::Idle, Name::Typing, Name::Delete]);
    assert_eq!(names(&plan(&p, &sizes, 256, 7 * FRAME).unwrap()), all);
    // the phone short of memory has half
    assert_eq!(LOW_MEMORY_BUDGET_BYTES, BUDGET_BYTES / 2);
}

#[test]
fn idle_alone_over_it_shrinks() {
    let p = pet(&[(Name::Idle, s1(4)), (Name::Typing, s1(1))]);
    let got = plan(&p, &[(Name::Idle, (1024, 256)), (Name::Typing, (256, 256))], 256, FRAME).unwrap();
    assert_eq!(got.dropped, [Name::Typing]);
    let t = got.target(Name::Idle).unwrap();
    assert_eq!(t, Target { width: 512, height: 128 });
    assert!(t.bytes() <= FRAME);
    assert!(!got.still);
}

#[test]
fn too_small_to_see_move_idle_stands_still() {
    let p = pet(&[(Name::Idle, s1(4)), (Name::Typing, s1(2))]);
    let got = plan(&p, &[(Name::Idle, (256, 64)), (Name::Typing, (128, 64))], 20, BUDGET_BYTES).unwrap();
    assert!(got.still);
    assert_eq!(names(&got), [Name::Idle]);
    assert_eq!(got.dropped, [Name::Typing]);
    // the app's tooSmallItHasOneFrame: the machine gets idle alone, a single frame
    let kept = got.kept(&p, |_| true).unwrap();
    assert_eq!(kept.states.len(), 1);
    assert_eq!(kept.idle().frames, 1);
}

#[test]
fn small_frames_in_a_big_box_still_move() {
    // pixel art: 16 px frames drawn at the box's size, as the web's preview plays them
    let p = pet(&[(Name::Idle, s1(4)), (Name::Typing, s1(2))]);
    let got = plan(&p, &[(Name::Idle, (64, 16)), (Name::Typing, (32, 16))], 100, BUDGET_BYTES).unwrap();
    assert!(!got.still);
    assert_eq!(names(&got), [Name::Idle, Name::Typing]);
    assert_eq!(got.target(Name::Idle), Some(Target { width: 64, height: 16 }));
    // shrunk for memory below what moves: still
    let starved = plan(&p, &[(Name::Idle, (1024, 256)), (Name::Typing, (512, 256))], 256, 4 * 20 * 20 * 4).unwrap();
    assert!(starved.still);
}

#[test]
fn no_idle_no_pet() {
    let p = pet(&[(Name::Idle, s1(1)), (Name::Typing, s1(1))]);
    assert_eq!(plan(&p, &[(Name::Typing, (8, 8))], 40, BUDGET_BYTES), None);
    // idle planned but not decoded
    let got = plan(&p, &[(Name::Idle, (8, 8)), (Name::Typing, (8, 8))], 40, BUDGET_BYTES).unwrap();
    assert_eq!(got.kept(&p, |n| n != Name::Idle), None);
}

#[test]
fn a_sheet_left_out_or_not_decoded_is_as_if_the_theme_had_none() {
    let p = pet(&[(Name::Typing, s1(2)), (Name::Idle, s1(4)), (Name::Sleep, s1(2))]);
    let got =
        plan(&p, &[(Name::Idle, (256, 64)), (Name::Typing, (128, 64)), (Name::Sleep, (128, 64))], 64, BUDGET_BYTES)
            .unwrap();
    let kept = got.kept(&p, |n| n != Name::Sleep).unwrap();
    assert_eq!(kept.states.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [Name::Typing, Name::Idle]);
    assert_eq!(kept.idle().frames, 4);
}

#[test]
fn decoded_at_the_largest_power_of_two_sample_still_at_least_the_target() {
    // the app's loadedOnceAtTheirSizeWithinTheBudget: 200 px frames for a 100 px box, four across
    assert_eq!(pet_frames::sample((800, 200), Target { width: 400, height: 100 }), 2);
    assert_eq!(pet_frames::sample((800, 200), Target { width: 401, height: 100 }), 1);
    assert_eq!(pet_frames::sample((1600, 400), Target { width: 100, height: 25 }), 16);
}

fn frame(left: i32, top: i32, right: i32, bottom: i32) -> Frame {
    Frame { left, top, right, bottom }
}

#[test]
fn pixel_art_made_big_is_sharp_and_a_whole_number_of_times() {
    // 25 times: whole pixels, not smoothed into one another; the frame's left half black ends at 50
    assert_eq!(fit(4, 2, 100, false), (frame(0, 25, 100, 75), false));
    // 2.5 times fits: twice, 80 px at the middle, sharp
    assert_eq!(fit(40, 2, 100, false), (frame(10, 48, 90, 52), false));
    // twice exactly is whole too
    assert_eq!(fit(50, 10, 100, false), (frame(0, 40, 100, 60), false));
    // under twice it is smoothed as before
    assert!(fit(6, 2, 9, false).1);
}

#[test]
fn standing_above_its_lowest_drawn_row_is_the_box_bottom() {
    // the user's report: 28 px frames five times in a 154 px box left the feet 7 px over the keyboard's top
    let rows = [
        ("standing: on the bottom, across at the middle", (28, 28, 154, true), frame(7, 14, 147, 154)),
        ("at a corner: at the middle as before", (28, 28, 154, false), frame(7, 7, 147, 147)),
        ("not square, a whole number of times", (20, 10, 100, true), frame(0, 50, 100, 100)),
        ("not square at the bar's end, at the middle", (20, 10, 100, false), frame(0, 25, 100, 75)),
    ];
    for (why, (w, h, size, stands), expected) in rows {
        assert_eq!(fit(w, h, size, stands).0, expected, "{why}");
    }
    assert_eq!(fit(200, 100, 154, true).0.bottom, 154, "shrunk by its long side");
    assert_eq!(fit(10, 20, 100, true).0.bottom, 100, "taller than wide");
    // what stands is the pet Setup made: standing above, not at the bar's end
    assert!(pet_frames::stands(&pet_of(PetPlace::Above, Align::TopEnd, &[])));
    assert!(!pet_frames::stands(&pet_of(PetPlace::BarEnd, Align::TopEnd, &[])));
}

#[test]
fn a_frames_place_in_its_sheet() {
    assert_eq!(pet_frames::source(5, 4, 30, 20), frame(30, 20, 60, 40));
    assert_eq!(pet_frames::source(0, 4, 30, 20), frame(0, 0, 30, 20));
}

fn opaque_hit(w: i32, h: i32, size: i32, stands: bool, cell: i32) -> Vec<Cells> {
    let alpha = |_: i32, _: i32| 255u8;
    pet_frames::hit(&[Pixels { frame_w: w, frame_h: h, width: w, height: h, alpha: &alpha }], size, cell, stands)
}

#[test]
fn the_cells_it_takes_follow_its_feet() {
    // drawn rows 14–153 standing, 7–146 at a corner: in 10 px cells, 1–15 and 0–14
    let span = |c: &[Cells]| (c.iter().map(|c| c.top).min().unwrap(), c.iter().map(|c| c.bottom).max().unwrap());
    assert_eq!(span(&opaque_hit(28, 28, 154, true, 10)), (1, 16));
    assert_eq!(span(&opaque_hit(28, 28, 154, false, 10)), (0, 15));
}

#[test]
fn a_cell_is_the_pets_where_a_pixel_more_than_half_opaque_is_drawn() {
    // two frames side by side, 2 × 2 each, drawn 5 times in a 10 px box of 5 px cells: only frame 1's top-left pixel
    let alpha = |x: i32, y: i32| {
        if (x, y) == (2, 0) {
            128
        } else if x < 2 {
            127
        } else {
            0
        }
    };
    let cells = pet_frames::hit(&[Pixels { frame_w: 2, frame_h: 2, width: 4, height: 2, alpha: &alpha }], 10, 5, false);
    assert_eq!(cells, [Cells { left: 0, top: 0, right: 1, bottom: 1 }]);
}

#[test]
fn each_kind_of_key() {
    use pet_triggers::of;
    assert_eq!(of(PetKey::Host), Some(Trigger::Typing));
    assert_eq!(of(PetKey::Commit { voice: false }), Some(Trigger::Typing));
    assert_eq!(of(PetKey::Sym(0xff09)), Some(Trigger::Typing), "Tab");
    assert_eq!(of(PetKey::Sym(sym::BACKSPACE)), Some(Trigger::Delete));
    // the press only begins the hold: the tap's own backspace follows, and two would play the state twice
    assert_eq!(of(PetKey::Other), None);
    assert_eq!(of(PetKey::Sym(sym::RETURN)), Some(Trigger::Enter));
    assert_eq!(of(PetKey::Sym(sym::KP_ENTER)), Some(Trigger::Enter));
    assert_eq!(of(PetKey::Sym(sym::SPACE)), Some(Trigger::Space));
}

#[test]
fn what_is_no_key() {
    use pet_triggers::of;
    assert_eq!(of(PetKey::Commit { voice: true }), None);
    // a swipe on space moves the cursor by these, a step at a time
    for s in [sym::LEFT, sym::RIGHT, sym::UP, sym::DOWN, sym::HOME, sym::END, sym::PAGE_UP, sym::PAGE_DOWN] {
        assert_eq!(of(PetKey::Sym(s)), None, "{s:x}");
    }
}

#[test]
fn a_layouts_actions_as_the_app_makes_their_keys() {
    let of = |raw: &str| pet_triggers::of_action(&SceneAction::of(raw).unwrap());
    assert_eq!(of("a"), Some(Some(Trigger::Typing)));
    assert_eq!(of("commit:，"), Some(Some(Trigger::Typing)));
    assert_eq!(of("sym:BackSpace"), Some(Some(Trigger::Delete)));
    assert_eq!(of("sym:Return"), Some(Some(Trigger::Enter)));
    assert_eq!(of("sym:space"), Some(Some(Trigger::Space)));
    assert_eq!(of("sym:KP_Add"), Some(Some(Trigger::Typing)));
    assert_eq!(of("sym:7"), Some(Some(Trigger::Typing)));
    assert_eq!(of("sym:Escape"), Some(Some(Trigger::Typing)));
    // 九键's 重输
    assert_eq!(of("sym:Clear"), Some(Some(Trigger::Typing)));
    // the app has no key for these
    assert_eq!(of("sym:KP_Enter"), Some(None));
    assert_eq!(of("sym:e"), Some(None));
    assert_eq!(of("keypad:3"), Some(Some(Trigger::Typing)));
    assert_eq!(of("lookup"), Some(Some(Trigger::Typing)));
    for none in
        ["lang", "layout:number", "caps", "caps:lock", "panel-back", "shortcut:copy", "emoji-search:on", "picker:"]
    {
        assert_eq!(of(none), Some(None), "{none}");
    }
    // the keyboard's own table makes these
    assert_eq!(of("action:stroke-h"), None);
}

fn setup(place: PetPlace, align: Align, above: bool) -> Setup {
    let mut p = pet_of(place, align, &[(Name::Idle, s1(4)), (Name::Drag, s1(2))]);
    p.offset_x_dp = 2.0;
    p.offset_y_dp = 2.0;
    Setup::new(&p, above, 40.0, 2.75, false)
}

#[test]
fn a_pet_standing_above_where_the_user_would_not_have_it_is_at_the_bars_end_and_never_dragged() {
    let up = setup(PetPlace::Above, Align::TopEnd, true);
    assert!(up.above);
    assert_eq!(up.pet.place, PetPlace::Above);
    assert!(up.pet.state(Name::Drag).is_some());
    // the theme's 40 dp: the bar's end leaves 36
    assert_eq!(up.size, 110);
    assert_eq!(up.bar_size, 99);
    let bar = setup(PetPlace::Above, Align::TopEnd, false);
    assert!(!bar.above);
    assert_eq!(bar.pet.place, PetPlace::BarEnd);
    assert_eq!(bar.pet.state(Name::Drag), None);
    assert_eq!(bar.size, 99);
    let corner = setup(PetPlace::Keyboard, Align::TopEnd, true);
    assert!(!corner.above);
    assert_eq!(corner.pet.state(Name::Drag), None);
    assert_eq!((corner.cell, corner.gap, corner.snap, corner.sink_max, corner.budget), (11, 11, 33, 88, BUDGET_BYTES));
    assert_eq!(Setup::new(&corner.pet, false, 40.0, 0.1, true).cell, 1);
    assert_eq!(Setup::new(&corner.pet, false, 40.0, 1.0, true).budget, LOW_MEMORY_BUDGET_BYTES);
}

#[test]
fn a_keyboard_pet_is_on_the_boards_corner_one_handed_too() {
    let words = frame(0, 0, 0, 0);
    let top_end = |p: &mut Setup| {
        p.offset_x = 0;
        p.offset_y = 0;
    };
    let mut s = setup(PetPlace::Keyboard, Align::TopEnd, false);
    top_end(&mut s);
    for keys in [frame(0, 120, 1000, 720), frame(0, 120, 500, 720), frame(500, 120, 1000, 720)] {
        let (left, top) = s.over_keys(&keys, &words, true);
        assert_eq!((left + s.size, top), (keys.right, keys.top));
        // right to left: the end is the left
        assert_eq!(s.over_keys(&keys, &words, false), (keys.left, keys.top));
    }
    let start = setup(PetPlace::Keyboard, Align::BottomStart, false);
    let keys = frame(500, 120, 1000, 720);
    let (left, top) = start.over_keys(&keys, &words, true);
    assert_eq!((left, top + start.size), (keys.left + 6, keys.bottom - 6));
}

#[test]
fn a_bar_pet_sits_after_the_candidates_not_into_the_screens_edge() {
    let s = setup(PetPlace::BarEnd, Align::TopEnd, false);
    let room = s.bar_room();
    assert_eq!(room, s.size + s.gap);
    // the bar 0–120 high, padding 30 each side, narrowed at its end
    let words = frame(30, 0, 1000 - room - 30, 120);
    let (left, top) = s.over_keys(&frame(0, 120, 1000, 720), &words, true);
    assert!(words.right <= left, "the candidates end before it");
    assert!(left + s.size <= 1000 - 30, "not into the screen's edge");
    assert_eq!(top + s.size / 2, 60);
    // right to left: at the left
    let words = frame(room + 30, 0, 970, 120);
    let (left, _) = s.over_keys(&frame(0, 120, 1000, 720), &words, false);
    assert!(left + s.size <= words.left);
    assert!(left >= 30);
}

fn room() -> Room {
    Room { keys: frame(0, 1500, 1000, 2400), top: 100, size: 110 }
}

const DOCK: Dock = Dock { left: 0, right: 1000, slot: 120, gap: 11 };

#[test]
fn standing_above_its_box_and_what_the_bar_leaves_it() {
    let s = setup(PetPlace::Above, Align::TopEnd, true);
    let bar = frame(0, 1500, 1000, 1610);
    let room = room();
    // the theme's: at the right, 6 px in, sunk 6 px at the end, the words' end making room
    let stand = s.stand(&room, None, true, &DOCK, &bar);
    let Place::Above { left, top, sink, room_left } = stand.place else { panic!("{stand:?}") };
    assert_eq!((sink, room_left), (6, Some(false)));
    assert_eq!((stand.left, stand.top, stand.scale), (left, top, 1.0));
    assert_eq!((left, top), (DOCK.left_of(110, false), 1500 + 6 - 110));
    assert_eq!(stand.words_room, Some(WordsRoom { start: false, width: 121 }));
    assert_eq!(stand.box_above(110), Some(frame(left, top, left + 110, top + 110)));
    // right to left the theme's end is the left, the words' end too
    assert_eq!(s.stand(&room, None, false, &DOCK, &bar).words_room, Some(WordsRoom { start: false, width: 121 }));
    // dragged up off the bar: no room taken
    let up = s.stand(&room, Some(Spot { x: 0.5, y: 0.5 }), true, &DOCK, &bar);
    assert_eq!(up.words_room, None);
    // no room above: at the bar's end, smaller, the words leaving it the bar's size
    let low = Room { top: 1400, ..room };
    let end = s.stand(&low, None, true, &DOCK, &bar);
    assert_eq!(end.place, Place::BarEnd { left: false });
    assert_eq!((end.left, end.top), (DOCK.left_of(99, false), 1555 - 49));
    assert_eq!(end.scale, 99.0 / 110.0);
    assert_eq!(end.words_room, Some(WordsRoom { start: false, width: 110 }));
    assert_eq!(end.box_above(110), None);
    let end_rtl = s.stand(&low, None, false, &DOCK, &bar);
    assert_eq!((end_rtl.place, end_rtl.words_room.unwrap().start), (Place::BarEnd { left: true }, false));
}

#[test]
fn dragged_it_follows_the_finger_and_snaps() {
    let s = setup(PetPlace::Above, Align::TopEnd, true);
    let room = room();
    assert_eq!(s.drag(&room, (400, 1000), (10.0, 10.0), (60.4, -20.5)), (450, 970));
    // held to the keys' column and the room
    assert_eq!(s.drag(&room, (400, 1000), (0.0, 0.0), (900.0, -5000.0)), (890, 100));
    assert!(s.at_snap(&room, 30, 1000), "within 33 of the left");
    assert!(!s.at_snap(&room, 34, 1000));
    assert!(s.at_snap(&room, 500, 1500 - 110 - 33), "within 33 over the keyboard's top");
    assert!(!s.at_snap(&room, 500, 1500 - 110 - 34));
    assert!(!s.at_snap(&room, 500, 1500 - 109), "sunk is no snap line");
    // let go just over the top: standing on it
    assert_eq!(s.dropped(&room, 500, 1500 - 110 - 20), Spot { x: 500.0 / 890.0, y: 0.0 });
    let saved = Spot { x: 0.25, y: 0.5 };
    assert_eq!(s.spot_now(&room, Some(saved), (0, 0)), saved);
    assert_eq!(s.spot_now(&room, None, (890, 1390)), Spot { x: 1.0, y: 0.0 });
}

#[test]
fn faded_over_the_text_cursor_standing_above_only() {
    let b = frame(100, 100, 200, 200);
    let at = Cursor::of(150.0, 180.0, 220.0);
    assert!(pet_host::faded(Some(&b), at));
    assert!(!pet_host::faded(None, at), "at the bar's end or hidden");
    assert!(!pet_host::faded(Some(&b), Cursor::of(250.0, 180.0, 220.0)));
    assert!(!pet_host::faded(Some(&b), Cursor::of(f32::NAN, 180.0, 220.0)), "not known");
    assert_eq!(look::FADED, 0.35);
}

#[test]
fn it_takes_touches_on_its_cells_within_its_box() {
    let cells = [Cells { left: 0, top: 1, right: 2, bottom: 3 }, Cells { left: 9, top: 9, right: 12, bottom: 12 }];
    let b = frame(100, 200, 140, 240);
    assert_eq!(pet_host::region(&cells, 4, &b), [frame(100, 204, 108, 212), frame(136, 236, 140, 240)]);
    assert_eq!(pet_host::region(&[Cells { left: 10, top: 0, right: 11, bottom: 1 }], 4, &b), []);
}

#[test]
fn a_gesture_plays_tap_and_runs_what_the_user_set() {
    let mut actions = PetActions::parse("@1");
    assert_eq!(pet_host::perform(&actions, Gesture::Tap, false), (Trigger::Tap, None));
    actions.set(Gesture::Tap, Some(KeyCommand::Copy));
    actions.set(Gesture::Swipe, Some(KeyCommand::Paste));
    assert_eq!(pet_host::perform(&actions, Gesture::Tap, false), (Trigger::Tap, Some(KeyCommand::Copy)));
    // as a key's swipe: what reads the field, not in a password one
    assert_eq!(pet_host::perform(&actions, Gesture::Tap, true), (Trigger::Tap, None));
    assert_eq!(pet_host::perform(&actions, Gesture::Swipe, true), (Trigger::Tap, Some(KeyCommand::Paste)));
    let acts = [Act::None, Act::Tap, Act::Double, Act::Swipe, Act::Wait, Act::Drop];
    let gestures = [None, Some(Gesture::Tap), Some(Gesture::Double), Some(Gesture::Swipe), None, None];
    assert_eq!(acts.map(pet_host::gesture), gestures);
}

#[test]
fn a_screen_reader_hears_where_it_stands_and_moves_it() {
    assert_eq!(pet_host::said(Spot { x: 0.0, y: 0.0 }), (Across::Left, Height::Standing));
    assert_eq!(pet_host::said(Spot { x: 1.0, y: -0.2 }), (Across::Right, Height::Sunk));
    assert_eq!(pet_host::said(Spot { x: 0.125, y: 0.505 }), (Across::At(13), Height::Up(51)));
    assert_eq!(Move::ALL.map(Move::step), [(-1, 0), (1, 0), (0, 1), (0, -1), (0, 0)]);
}
