//! The floating keyboard and its button, how long an animation takes and which sound a key plays, as Kotlin's ime-core has
//! them (parity/panels/). A float answered is its bits.

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use choices::{constant, named};
use keys::{or_null, said, same};
use youmo_board::floating::{self, Resize, Resized, Spot};
use youmo_board::floating_button::{self, Area, FloatingButtonPlacement};
use youmo_board::floating_drag::{Action, FloatingDrag, GripPress, handed_off};
use youmo_board::floating_switch::{self, FloatingSwitch, Layout};
use youmo_board::key_sound::{self, Choice};
use youmo_board::motion::{Motion, Settings};
use youmo_scene::rules::split_keyboard::Dock;
use youmo_scene::theme::sound_key::SoundKey;

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().ok().unwrap()
}

fn nums(f: &[&str]) -> Vec<f32> {
    f.iter().map(|s| num(s)).collect()
}

// x86 makes a NaN with the sign bit set where arm64 does not; the golden files hold the canonical one.
fn bits(v: f32) -> String {
    let v = if v.is_nan() { f32::NAN } else { v };
    format!("{:x}", v.to_bits())
}

#[test]
fn size_as_kotlin() {
    same("panels/floating-size", |f| {
        let [screen, docked, keys, bars, room] = [0, 1, 2, 3, 4].map(|i| num(f[i]));
        let b = floating::bounds(screen, docked, keys, bars, room);
        let s = floating::size(num(f[5]), screen, keys, b);
        said![
            floating::width_dp(screen),
            floating::height(keys, docked, screen),
            bits(floating::text_scale(docked, screen)),
            b.min_dp,
            b.max_dp,
            s.width_dp,
            s.keys_height_px,
            bits(s.text_scale),
            bits(s.resize),
        ]
    });
    same("panels/floating-resize", |f| {
        let start = Resized {
            width_dp: num(f[0]),
            density: num(f[1]),
            width_px: num(f[2]),
            height_px: num(f[3]),
            keys_height_px: num(f[4]),
            down: f[5] == "1",
            across_px: num(f[8]),
            along_px: num(f[9]),
        };
        let r = Resize::new(start, floating::Bounds { min_dp: num(f[6]), max_dp: num(f[7]) });
        let now = num(f[12]);
        let widths = [r.width_dp(num(f[10]), num(f[11])), r.step(now, true), r.step(now, false)];
        let mut out: Vec<String> = widths.iter().map(i32::to_string).collect();
        out.push(r.step(9999, true).to_string());
        out.extend(widths.into_iter().chain([now]).map(|w| format!("{:?}", r.limit(w))));
        out
    });
    same("panels/floating-corner", |f| said![floating::corner_dp(num(f[0]), num(f[1]), num(f[2]), f[3] == "1")]);
}

#[test]
fn spot_as_kotlin() {
    same("panels/floating-spot", |f| {
        let n = nums(f);
        let (size, parent) = ((n[2], n[3]), (n[4], n[5]));
        let kept = floating::kept_spot(n[0], n[1], floating::DEFAULT);
        let (x, y) = floating::place(kept, size, parent);
        let dropped = floating::spot(n[6], n[7], size, parent);
        let handed = floating::under_finger((n[6], n[7]), (n[8], n[2]), (n[3], n[2]), n[4], n[5]);
        let mut out: Vec<String> = [kept, dropped, handed].iter().flat_map(|s| [bits(s.x), bits(s.y)]).collect();
        out.extend([x, y, floating::start_scale(n[9], n[10]), floating::pivot(n[6], n[9], n[7], n[10])].map(bits));
        let (room_top, room_bottom) = ((n[6] + n[8] / 50.0 - 2.0) as i32 as f32, (n[7] + n[8] / 50.0) as i32 as f32);
        out.push(floating::grows_down(f[11] == "1", n[6], n[7], room_top, room_bottom).to_string());
        out
    });
}

#[test]
fn button_as_kotlin() {
    let mut button = FloatingButtonPlacement::default();
    same("panels/floating-button", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        if op[0].starts_with("new") || op[0].starts_with("field") {
            button.new_field();
            return said![""];
        }
        let n = nums(&op[1..]);
        let (at, size) = (Spot { x: n[0], y: n[1] }, (n[2], n[3]));
        let area = Area { width: n[4], height: n[5], top: n[6], bottom: n[7] };
        let spot = match op[0] {
            "saved" => Some(button.no_cursor(Some(at), size, &area, 3.0)),
            "corner" => Some(button.no_cursor(None, size, &area, n[0])),
            "beside" => Some(button.beside_cursor(n[0], n[1], size, &area)),
            _ => button.drop(at, &area),
        };
        said![or_null(spot.map(|s| format!("{} {}", bits(s.x), bits(s.y))))]
    });
    same("panels/floating-button-edge", |f| {
        let n = nums(f);
        let (parent, rtl) = (90.0 + n[3], f[7] == "1");
        said![
            floating_button::is_drag(n[0], n[1], n[2]),
            bits(floating_button::to_left(n[0] / 8.0, n[1], parent, rtl)),
            bits(floating_button::to_translation(n[0] / 8.0, n[1], parent, rtl)),
            floating_button::is_scroll(num(f[3]), num(f[4]), num(f[5]), num(f[6]), n[0] > 0.0),
        ]
    });
}

#[test]
fn drag_as_kotlin() {
    let (mut drag, mut top) = (FloatingDrag::new(8.0), 0.0);
    same("panels/floating-drag", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        match op[0] {
            "new" => (drag, top) = (FloatingDrag::new(8.0), 200.0),
            "start" => {
                drag.start(num(op[1]));
                top = num(op[2]);
            }
            _ => top = drag.moved(top, num(op[1]), num(op[2])),
        }
        said![bits(top), drag.in_zone()]
    });
    let mut grip = GripPress::new(8.0, 40.0);
    same("panels/grip-press", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let mut did = String::new();
        match op[0] {
            "new" => grip = GripPress::new(8.0, 40.0),
            "down" => did = grip.down(num(op[1]), num(op[2]), 200.0).to_string(),
            "move" => grip.moved(num(op[1]), num(op[2])),
            "end" => grip.end(),
            _ => did = grip.fire().to_string(),
        }
        said![did, grip.armed()]
    });
    same("panels/handoff-touch", |f| {
        use Action::*;
        let all = [Down, Move, PointerDown, PointerUp, Up, Cancel, Other];
        let action = all.into_iter().find(|a| format!("{a:?}") == f[0]).unwrap();
        vec![format!("{:?}", handed_off(action, f[1] == "1", f[2] == "1"))]
    });
}

fn bounds(n: &str) -> floating_switch::Bounds {
    let n: f32 = num(n);
    floating_switch::Bounds { left: n, top: n + 1.0, width: n + 2.0, height: n + 3.0 }
}

#[test]
fn switch_as_kotlin() {
    let mut switch = FloatingSwitch::default();
    same("panels/floating-switch", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let mut did = String::new();
        match op[0] {
            "new" => switch = FloatingSwitch::default(),
            "shrink" => switch.shrink_from(bounds(op[1])),
            "grab" => switch.grab(5.0, 6.0, bounds(op[1]), op[2] == "1"),
            "drag" => did = switch.drag(num(op[1]), num(op[2])).to_string(),
            "drop" => did = switch.drop().to_string(),
            "laid" => {
                did = match switch.laid_out() {
                    Layout::Placed(g) => {
                        let b = g.from;
                        let at = [g.x, g.y, b.left, b.top, b.width, b.height].map(bits).join(", ");
                        format!("[{at}] {} {}", g.under_finger, g.ended)
                    }
                    other => format!("{other:?}"),
                }
            }
            "dock" => did = format!("{:?}", switch.dock(op[1] == "1")),
            "over" => did = switch.slide_over().to_string(),
            _ => switch.input_ended(),
        }
        said![did, switch.docking()]
    });
    same("panels/board-move", |f| {
        let side = |name| named(&[Dock::Right, Dock::Left, Dock::Full], name);
        let n = nums(&f[4..]);
        said![
            format!("{:?}", floating_switch::board_move(f[0] != "0", f[1] != "0", side(f[2]), side(f[3]))),
            bits(floating_switch::drawn_left(n[0], n[1], n[2], n[3])),
            bits(floating_switch::drawn_width(n[0], n[3])),
        ]
    });
}

#[test]
fn motion_and_sound_as_kotlin() {
    same("panels/motion", |f| {
        let all = [Motion::Short, Motion::Medium, Motion::Long];
        let motion = all.into_iter().find(|m| format!("{m:?}") == f[0]).unwrap();
        let settings = Settings { system_scale: num(f[1]), disabled: f[2] == "1" };
        said![motion.enter(&settings), motion.exit(&settings), settings.animates(), Settings::default().animates()]
    });
    same("panels/key-sound", |f| {
        let sound = |name: &str| named(&SoundKey::ALL, name).unwrap();
        let [given, loaded] = [1, 2].map(|i| choices::list(f[i], ' ').iter().map(|s| sound(s)).collect::<Vec<_>>());
        let given = if f[3] == "1" { &given[..] } else { &[] };
        match key_sound::choose(None, sound(f[0]), given, &loaded, num(f[4]), sound(f[5])) {
            Choice::Own { .. } => unreachable!(),
            Choice::Theme { key, volume } => said!["theme", constant(key), bits(volume)],
            Choice::System { key, volume } => said!["system", constant(key), bits(volume)],
        }
    });
}

// Kotlin's coerceIn lets a NaN bound through where f32::clamp panics: a door's NaN size places the button, as Android's
#[test]
fn a_nan_size_places_the_button() {
    let nan = f32::NAN;
    let area = Area { width: nan, height: 800.0, top: 0.0, bottom: nan };
    let s = floating_button::clamp(10.0, 20.0, (50.0, 50.0), &area);
    assert_eq!((s.x, s.y), (10.0, 20.0));
    let s =
        floating_button::clamp(-5.0, 20.0, (nan, nan), &Area { width: 400.0, height: 800.0, top: 30.0, bottom: 700.0 });
    assert_eq!(s.x, 0.0);
    assert!(s.y == 30.0, "{s:?}");
    assert_eq!(youmo_board::bar_layout::hint_size(nan, 10.0, 2.0, 4.0), 5.0);
}
