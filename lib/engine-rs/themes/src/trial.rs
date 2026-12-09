//! A theme drawn by the app before it is taken, as its keyboard would draw it: where the system's text or image code
//! dies on a crafted font, it dies there and then, before the theme is one of the user's. Each way a keyboard lays a
//! board out or shapes a text of its own is here once; the long-press lists are each board's own.

/// The boards a keyboard draws, by the built-in layouts' names.
pub const BOARDS: [&str; 4] = ["qwerty", "nine", "symbols", "number"];

/// The texts of a pressed key's bubble.
pub const BUBBLES: [&str; 4] = ["q", "Q", "，", "1"];

/// Return's faces, icon and label, as the platforms' keyboards show them for a field's action (iOS's 换行, HarmonyOS's
/// 回车 and 上一项 among them).
pub const RETURNS: [(&str, &str); 8] = [
    ("enter", "换行"),
    ("enter", "回车"),
    ("go", "前往"),
    ("search", "搜索"),
    ("send", "发送"),
    ("next", "下一项"),
    ("previous", "上一项"),
    ("done", "完成"),
];

/// One drawing: `board`'s keys in `env` (the scene engine's), each `pressed` or not; with `lists`, the board's
/// long-press lists too.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub board: &'static str,
    pub env: String,
    pub pressed: bool,
    pub lists: bool,
}

/// A screen's size in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy)]
struct Way {
    landscape: bool,
    shift: &'static str,
    locked: bool,
    composing: bool,
    returns: (&'static str, &'static str),
}

const PLAIN: Way = Way { landscape: false, shift: "none", locked: false, composing: false, returns: RETURNS[0] };

fn env(room: Room, density: f64, dark: bool, w: Way) -> String {
    let (icon, label) = w.returns;
    let states = if w.locked { r#"{"lock":["locked"]}"# } else { "{}" };
    format!(
        r#"{{"width":{},"height":{},"density":{density},"dark":{dark},"landscape":{},"shift":"{}","input":{{"langKey":true,"ime":"pinyin","composing":{}}},"states":{states},"texts":{{"imeName":"拼音","back":"返回","confirm":"确定","returnLabel":"{label}","returnIcon":"{icon}","comma":"，","period":"。"}}}}"#,
        room.width * density,
        room.height * density,
        w.landscape,
        w.shift,
        w.composing,
    )
}

/// All a keyboard draws of a theme's version (`dark`), upright and turned: every board as it is and held down, Shift
/// locked, the symbols locked, the nine keys while typing (分词), every Return's face; the long-press lists once a
/// board.
pub fn trials(upright: Room, turned: Room, density: f64, dark: bool) -> Vec<Trial> {
    let mut out = Vec::new();
    let mut add = |board, w: Way, pressed, lists| {
        let room = if w.landscape { turned } else { upright };
        out.push(Trial { board, env: env(room, density, dark, w), pressed, lists });
    };
    for landscape in [false, true] {
        let way = Way { landscape, ..PLAIN };
        for board in BOARDS {
            for pressed in [false, true] {
                add(board, way, pressed, pressed && !landscape);
            }
        }
        add("qwerty", Way { shift: "lock", ..way }, false, true);
        add("symbols", Way { locked: true, ..way }, false, false);
        add("nine", Way { composing: true, ..way }, false, false);
    }
    for returns in &RETURNS[1..] {
        add("qwerty", Way { returns: *returns, ..PLAIN }, false, false);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::built_in;
    use youmo_scene::engine::env::Shift;

    const PHONE: Room = Room { width: 390.0, height: 230.0 };
    const TURNED: Room = Room { width: 844.0, height: 180.0 };

    fn parsed(t: &Trial) -> youmo_scene::engine::env::Env {
        match youmo_scene::json::env_json::read(&t.env) {
            youmo_scene::parsed::Parsed::Ok { value, warnings } if warnings.is_empty() => value,
            p => panic!("{}: {:?}", t.env, p.or_null().is_some()),
        }
    }

    #[test]
    fn every_way_a_keyboard_draws_is_tried() {
        let all = trials(PHONE, TURNED, 3.0, true);
        let envs: Vec<_> = all.iter().map(parsed).collect();
        for landscape in [false, true] {
            let at = |e: &&youmo_scene::engine::env::Env| e.landscape == landscape;
            assert!(envs.iter().filter(at).all(|e| e.dark));
            let wide = if landscape { TURNED.width } else { PHONE.width };
            assert!(envs.iter().filter(at).all(|e| e.width == wide * 3.0), "{landscape}");
            assert!(envs.iter().filter(at).any(|e| e.shift == Shift::Lock));
            assert!(envs.iter().filter(at).any(|e| e.input.composing));
            assert!(envs.iter().filter(at).any(|e| !e.states_of("lock").is_empty()));
        }
        for (_, label) in RETURNS {
            assert!(envs.iter().any(|e| e.texts.return_label == label), "{label}");
        }
        for board in BOARDS {
            assert!(built_in::layout(board).is_some(), "{board}");
            assert_eq!(all.iter().filter(|t| t.board == board && t.pressed).count(), 2, "{board}: upright, turned");
            assert!(all.iter().any(|t| t.board == board && t.lists), "{board}");
        }
    }
}
