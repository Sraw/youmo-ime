//! Kotlin PetMachineTest: the pet's states by kind of key and time, each played once and back to idle, asleep after
//! 30 s, nothing scheduled where nothing moves.
use youmo_scene::pet::machine::{NONE, PetMachine, frame_of, state_of};
use youmo_scene::pet::{Align, Name, Pet, PetState, Place, Trigger};

fn st(sheet: &str, frames: i32, columns: i32, fps: i32, looped: bool) -> PetState {
    PetState { sheet: sheet.into(), frames, columns, fps, looped }
}

fn pet(states: &[(Name, PetState)]) -> Pet {
    Pet {
        place: Place::Keyboard,
        align: Align::TopEnd,
        size_dp: 40.0,
        offset_x_dp: 0.0,
        offset_y_dp: 0.0,
        states: states.to_vec(),
    }
}

// 4 frames at 4 fps: a frame each 250 ms
fn idle() -> (Name, PetState) {
    (Name::Idle, st("i.png", 4, 4, 4, true))
}

// 6 frames at 12 fps: 500 ms
fn typing() -> (Name, PetState) {
    (Name::Typing, st("t.png", 6, 6, 12, false))
}

fn delete() -> (Name, PetState) {
    (Name::Delete, st("d.png", 2, 2, 10, false))
}

// 4 frames at 2 fps: 2 s a round
fn sleep() -> (Name, PetState) {
    (Name::Sleep, st("s.png", 4, 2, 2, true))
}

fn wake() -> (Name, PetState) {
    (Name::Wake, st("w.png", 2, 2, 4, false))
}

fn at(m: &mut PetMachine, now_ms: i64) -> (Name, i32) {
    let f = m.frame(now_ms);
    (state_of(f).expect("a frame"), frame_of(f))
}

fn shown(states: &[(Name, PetState)]) -> PetMachine {
    let mut m = PetMachine::new(&pet(states)).expect("a pet with idle");
    m.shown(0);
    m
}

#[test]
fn idle_loops_from_its_first_frame() {
    let mut m = shown(&[idle()]);
    assert_eq!((Name::Idle, 0), at(&mut m, 0));
    assert_eq!((Name::Idle, 1), at(&mut m, 250));
    assert_eq!((Name::Idle, 3), at(&mut m, 999));
    assert_eq!((Name::Idle, 0), at(&mut m, 1000));
    assert_eq!(250, m.next_frame_at_ms(0));
    assert_eq!(1250, m.next_frame_at_ms(1000));
    assert_eq!(1250, m.next_frame_at_ms(1249));
}

#[test]
fn a_key_plays_its_state_once_then_idle() {
    let mut m = shown(&[idle(), typing()]);
    m.on(Trigger::Typing, 1000);
    assert_eq!((Name::Typing, 0), at(&mut m, 1000));
    assert_eq!((Name::Typing, 5), at(&mut m, 1499));
    assert_eq!(1500, m.next_frame_at_ms(1490));
    assert_eq!((Name::Idle, 0), at(&mut m, 1500));
    assert_eq!((Name::Idle, 1), at(&mut m, 1750));
}

#[test]
fn the_same_key_again_goes_on_and_plays_once_more() {
    let mut m = shown(&[idle(), typing()]);
    m.on(Trigger::Typing, 1000);
    m.on(Trigger::Typing, 1250);
    assert_eq!((Name::Typing, 3), at(&mut m, 1250));
    assert_eq!((Name::Typing, 0), at(&mut m, 1500));
    assert_eq!((Name::Typing, 5), at(&mut m, 1999));
    assert_eq!((Name::Idle, 0), at(&mut m, 2000));
}

#[test]
fn another_key_starts_its_own_from_frame_zero() {
    let mut m = shown(&[idle(), typing(), delete()]);
    m.on(Trigger::Typing, 1000);
    m.on(Trigger::Delete, 1250);
    assert_eq!((Name::Delete, 0), at(&mut m, 1250));
    assert_eq!((Name::Delete, 1), at(&mut m, 1350));
    assert_eq!((Name::Idle, 0), at(&mut m, 1450));
}

#[test]
fn a_state_the_pet_lacks_changes_nothing() {
    let mut m = shown(&[idle(), typing()]);
    m.on(Trigger::Typing, 1000);
    m.on(Trigger::Enter, 1100);
    assert_eq!((Name::Typing, 1), at(&mut m, 1100));
    m.on(Trigger::Space, 2000);
    assert_eq!((Name::Idle, 2), at(&mut m, 2000));
}

#[test]
fn it_falls_asleep_after_thirty_seconds_loops_thrice_and_holds() {
    let mut m = shown(&[idle(), sleep()]);
    assert_eq!(30_000, m.next_frame_at_ms(29_950));
    assert_eq!((Name::Sleep, 0), at(&mut m, 30_000));
    assert_eq!((Name::Sleep, 1), at(&mut m, 30_500));
    assert_eq!((Name::Sleep, 3), at(&mut m, 35_999));
    assert_eq!((Name::Sleep, 3), at(&mut m, 36_000));
    assert_eq!((Name::Sleep, 3), at(&mut m, 90_000));
    assert_eq!(NONE, m.next_frame_at_ms(36_000));
}

#[test]
fn a_key_puts_off_sleep() {
    let mut m = shown(&[idle(), typing(), sleep()]);
    m.on(Trigger::Typing, 20_000);
    assert_eq!(Name::Idle, at(&mut m, 49_999).0);
    assert_eq!((Name::Sleep, 0), at(&mut m, 50_000));
    // a key it has no state for still counts as a key
    let mut n = shown(&[idle(), sleep()]);
    n.on(Trigger::Enter, 20_000);
    assert_eq!(Name::Idle, at(&mut n, 49_999).0);
}

#[test]
fn a_sleep_that_does_not_loop_plays_once_and_holds() {
    let mut m = shown(&[idle(), (Name::Sleep, st("s.png", 4, 4, 2, false))]);
    assert_eq!((Name::Sleep, 3), at(&mut m, 31_999));
    assert_eq!((Name::Sleep, 3), at(&mut m, 32_000));
    assert_eq!(NONE, m.next_frame_at_ms(32_000));
}

#[test]
fn asleep_a_key_wakes_it_first() {
    let mut m = shown(&[idle(), typing(), sleep(), wake()]);
    m.on(Trigger::Typing, 40_000);
    assert_eq!((Name::Wake, 0), at(&mut m, 40_000));
    assert_eq!((Name::Wake, 1), at(&mut m, 40_250));
    // keys during the wake choose what follows it
    m.on(Trigger::Enter, 40_300);
    assert_eq!((Name::Typing, 0), at(&mut m, 40_500));
    assert_eq!((Name::Idle, 0), at(&mut m, 41_000));
}

#[test]
fn asleep_without_wake_the_keys_state_at_once() {
    let mut m = shown(&[idle(), typing(), sleep()]);
    m.on(Trigger::Typing, 40_000);
    assert_eq!((Name::Typing, 0), at(&mut m, 40_000));
    let mut n = shown(&[idle(), sleep()]);
    n.on(Trigger::Delete, 40_000);
    assert_eq!((Name::Idle, 0), at(&mut n, 40_000));
    let mut w = shown(&[idle(), sleep(), wake()]);
    w.on(Trigger::Space, 40_000);
    assert_eq!((Name::Wake, 0), at(&mut w, 40_000));
    assert_eq!((Name::Idle, 0), at(&mut w, 40_500));
}

#[test]
fn hidden_it_stops_and_shown_it_starts_over_at_idle() {
    let mut m = shown(&[idle(), typing(), sleep()]);
    m.on(Trigger::Typing, 1000);
    assert_eq!((Name::Typing, 2), at(&mut m, 1200));
    m.hidden();
    assert_eq!(NONE, m.next_frame_at_ms(1300));
    assert_eq!((Name::Typing, 2), at(&mut m, 100_000));
    m.on(Trigger::Typing, 100_000);
    m.shown(200_000);
    assert_eq!((Name::Idle, 0), at(&mut m, 200_000));
    assert_eq!(Name::Idle, at(&mut m, 229_999).0);
    assert_eq!(Name::Sleep, at(&mut m, 230_000).0);
}

#[test]
fn a_still_idle_schedules_only_its_sleep() {
    let still = || (Name::Idle, st("i.png", 1, 1, 8, true));
    assert_eq!(NONE, shown(&[still()]).next_frame_at_ms(0));
    assert_eq!(NONE, shown(&[still(), typing()]).next_frame_at_ms(10));
    let mut m = shown(&[still(), typing(), sleep()]);
    assert_eq!(30_000, m.next_frame_at_ms(0));
    m.on(Trigger::Typing, 5000);
    assert_eq!(5084, m.next_frame_at_ms(5000));
    assert_eq!(35_000, m.next_frame_at_ms(5500));
}

#[test]
fn idle_and_sleep_play_at_most_eight_frames_a_second() {
    let mut m = shown(&[(Name::Idle, st("i.png", 24, 24, 30, true))]);
    assert_eq!(125, m.next_frame_at_ms(0));
    assert_eq!((Name::Idle, 1), at(&mut m, 125));
    let mut t = shown(&[idle(), (Name::Typing, st("t.png", 24, 24, 30, false))]);
    t.on(Trigger::Typing, 0);
    assert_eq!(34, t.next_frame_at_ms(0));
}

#[test]
fn a_pet_without_idle_is_a_mistake() {
    assert!(PetMachine::new(&pet(&[typing()])).is_none());
}

#[test]
fn a_tap_plays_its_state_and_wakes_as_a_key_does() {
    let tap = || (Name::Tap, st("p.png", 2, 2, 4, false));
    let mut m = shown(&[idle(), tap(), sleep(), wake()]);
    m.on(Trigger::Tap, 1000);
    assert_eq!((Name::Tap, 1), at(&mut m, 1250));
    assert_eq!((Name::Idle, 0), at(&mut m, 1500));
    m.on(Trigger::Tap, 40_000);
    assert_eq!((Name::Wake, 0), at(&mut m, 40_000));
    assert_eq!((Name::Tap, 0), at(&mut m, 40_500));
}

#[test]
fn lifted_without_drag_it_holds_its_frame_ignoring_keys_and_sleep() {
    let mut m = shown(&[idle(), typing(), sleep()]);
    assert_eq!((Name::Idle, 1), at(&mut m, 250));
    m.lift(250);
    m.on(Trigger::Typing, 300);
    assert_eq!((Name::Idle, 1), at(&mut m, 60_000));
    assert_eq!(NONE, m.next_frame_at_ms(60_000));
    m.drop(60_000);
    assert_eq!((Name::Idle, 0), at(&mut m, 60_000));
    assert_eq!((Name::Sleep, 0), at(&mut m, 90_000));
}

#[test]
fn lifted_with_drag_it_plays_drag_till_put_down() {
    let drag = || (Name::Drag, st("d.png", 3, 3, 10, false));
    let mut m = shown(&[idle(), drag(), sleep()]);
    m.lift(1000);
    assert_eq!((Name::Drag, 0), at(&mut m, 1000));
    assert_eq!(1100, m.next_frame_at_ms(1000));
    // not looping: its last frame held, nothing scheduled
    assert_eq!((Name::Drag, 2), at(&mut m, 5000));
    assert_eq!(NONE, m.next_frame_at_ms(5000));
    assert_eq!((Name::Drag, 2), at(&mut m, 40_000));
    m.drop(40_000);
    assert_eq!((Name::Idle, 0), at(&mut m, 40_000));
    let mut looping = shown(&[idle(), (Name::Drag, st("d.png", 3, 3, 10, true))]);
    looping.lift(0);
    assert_eq!((Name::Drag, 2), at(&mut looping, 1100));
}

#[test]
fn played_a_state_goes_on_as_after_its_key_a_drag_no_finger_holds_too() {
    let drag = |looped| (Name::Drag, st("d.png", 3, 3, 10, looped));
    let mut m = shown(&[idle(), drag(false), sleep()]);
    m.play(Name::Drag, 0);
    assert_eq!((Name::Drag, 2), at(&mut m, 200));
    assert_eq!(300, m.next_frame_at_ms(200));
    assert_eq!((Name::Idle, 0), at(&mut m, 300));
    assert_eq!((Name::Sleep, 0), at(&mut m, 30_000));
    m.play(Name::Sleep, 60_000);
    assert_eq!((Name::Sleep, 1), at(&mut m, 60_500));
    m.play(Name::Typing, 70_000);
    assert_eq!((Name::Idle, 0), at(&mut m, 70_000));
    let mut looping = shown(&[idle(), drag(true)]);
    looping.play(Name::Drag, 0);
    assert_eq!((Name::Drag, 0), at(&mut looping, 60_000));
}

#[test]
fn no_frame_is_no_state() {
    assert_eq!(None, state_of(-1));
    assert_eq!(None, state_of(i32::MAX));
}
