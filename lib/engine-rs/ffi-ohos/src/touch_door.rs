//! [key_touches](youmo_board::key_touches) through N-API.

use crate::scene::DONE;
use napi_derive_ohos::napi;
use youmo_board::a11y_words;
use youmo_board::board_touch::{Ink, Pointer};
use youmo_board::key_touches::{Act, KeySpec, Kind, Live, Touches};
use youmo_board::posted::NEVER;
use youmo_board::stroke_lift::StrokeLift;
use youmo_board::swipe_slots::Way;
use youmo_board::two_finger::Gestures;

#[napi(object)]
pub struct TouchKey {
    pub def: String,
    pub hit: Vec<f64>,
    pub cell: Vec<f64>,
    pub kind: String,
    pub shortcut: Option<String>,
    pub first: bool,
    pub long: bool,
    pub picks: bool,
    pub double_tap: bool,
    pub bubble: bool,
    pub letters: String,
    pub writes: bool,
    pub stroked: Option<bool>,
    pub disabled: bool,
}

#[napi(object)]
pub struct TouchPoint {
    pub id: i32,
    pub x: f64,
    pub y: f64,
}

#[napi(object)]
pub struct TouchLive {
    pub now: f64,
    pub clock: Option<f64>,
    pub long_press_ms: f64,
    pub up: bool,
    pub down: bool,
    pub space_moves: bool,
    pub glide: bool,
    /// 左滑, 右滑; none: off.
    pub left: Option<bool>,
    pub right: Option<bool>,
    /// 按键绘制 is 滑行输入, whatever this keyboard reads: no left nor right swipe; none: not.
    pub glide_setting: Option<bool>,
    /// 筛选灵敏度 as stored (High, Medium, Low); none: no strokes in this field and input method, typed or not
    /// ([KeyTouches::typed] tells when).
    pub stroke_lift: Option<String>,
    /// 筛选方式 is tones and the input method has them; none: strokes.
    pub tones: Option<bool>,
    /// 两指手势 as stored (`two_finger_gestures`); none: none, as with the screen reader on, which takes two fingers itself.
    pub gestures: Option<String>,
    /// 只从没有下滑命令的键起笔.
    pub plain_keys: Option<bool>,
    /// 打字时不触发编辑类滑动; none: on.
    pub guard: Option<bool>,
    pub nine: bool,
    pub writes: bool,
    pub written: bool,
    pub composing: bool,
    pub in_field: bool,
    pub multi_line: bool,
    pub password: bool,
}

impl From<TouchLive> for Live {
    fn from(l: TouchLive) -> Self {
        Live {
            now: l.now as i64,
            clock: l.clock.unwrap_or_default() as i64,
            long_press_ms: l.long_press_ms as i64,
            up: l.up,
            down: l.down,
            space_moves: l.space_moves,
            glide: l.glide,
            left: l.left.unwrap_or(false),
            right: l.right.unwrap_or(false),
            glide_setting: l.glide_setting.unwrap_or(false),
            strokes: l.stroke_lift.is_some(),
            stroke_lift: StrokeLift::of(l.stroke_lift.as_deref().unwrap_or_default()),
            tones: l.tones.unwrap_or(false),
            two_fingers: l.gestures.map_or([None; 4], |g| Gestures::parse(&g).commands()),
            plain_keys: l.plain_keys.unwrap_or(false),
            guard: l.guard.unwrap_or(true),
            nine: l.nine,
            writes: l.writes,
            written: l.written,
            composing: l.composing,
            in_field: l.in_field,
            multi_line: l.multi_line,
            password: l.password,
        }
    }
}

#[napi(object)]
#[derive(Default)]
pub struct TouchAct {
    pub key: u32,
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub n: i32,
    pub text: String,
    pub path: Option<Vec<f64>>,
    pub centres: Option<Vec<f64>>,
    pub disabled: Option<Vec<i32>>,
    /// A "bubble-text"'s of variables.
    pub template: Option<String>,
}

/// A screen reader's action on a key: its swipe `way` (0 up, 1 down, 2 left, 3 right) and the words it is offered by.
#[napi(object)]
pub struct SwipeAction {
    pub way: u32,
    pub words: String,
}

#[napi(object)]
pub struct TouchActs {
    pub acts: Vec<TouchAct>,
    pub wake_at: f64,
}

fn wide(line: Vec<f32>) -> Vec<f64> {
    line.into_iter().map(Into::into).collect()
}

fn told((key, act): (u32, Act)) -> TouchAct {
    let at = |kind: &str, x: f32, y: f32| TouchAct { kind: kind.into(), x: x.into(), y: y.into(), ..<_>::default() };
    let n = |kind: &str, n: i32| TouchAct { kind: kind.into(), n, ..<_>::default() };
    let text = |kind: &str, text: String| TouchAct { kind: kind.into(), text, ..<_>::default() };
    let act = match act {
        Act::Pressed(on) => n("pressed", on.into()),
        Act::Feel { long_press } => n("feel", long_press.into()),
        Act::Reached => n("reached", 0),
        Act::Click(x, y) => at("click", x, y),
        Act::DoubleTap => n("double-tap", 0),
        Act::Repeat => n("repeat", 0),
        Act::Bubble => n("bubble", 0),
        Act::BubbleFirst => n("bubble-first", 0),
        Act::BubbleCommand(command) => text("bubble-command", command.into()),
        Act::BubbleText(t) => text("bubble-text", t),
        Act::BubbleVariables { text: t, template } => TouchAct { template: Some(template), ..text("bubble-text", t) },
        Act::BubbleGone => n("bubble-gone", 0),
        Act::Long => n("long", 0),
        Act::PopupMove(x, y) => at("popup-move", x, y),
        Act::PopupUp { cancelled } => n("popup-up", cancelled.into()),
        Act::First => n("first", 0),
        Act::Command(command) => text("command", command.into()),
        Act::Press(c) => text("press", c.into()),
        Act::Text(t) => text("text", t),
        Act::Cursor(steps) => n("cursor", steps),
        Act::Lines(lines) => n("lines", lines),
        Act::Menu { command, disabled, down } => {
            TouchAct { disabled: Some(disabled), n: down.into(), ..text("menu", command.into()) }
        }
        Act::SelectBegin => n("select-begin", 0),
        Act::Select(steps) => n("select", steps),
        Act::SelectLines(lines) => n("select-lines", lines),
        Act::SelectEnd => n("select-end", 0),
        Act::DeleteBegin => n("delete-begin", 0),
        Act::DeleteMove(steps) => n("delete-move", steps),
        Act::DeleteLines(lines) => n("delete-lines", lines),
        Act::DeleteEnd => n("delete-end", 0),
        Act::Reset => n("reset", 0),
        Act::Stroke(stroke) => TouchAct { path: Some(Vec::new()), ..text("stroke", stroke.into()) },
        Act::Tone(tone) => TouchAct { path: Some(Vec::new()), ..n("tone", tone) },
        Act::TwoFinger(command) => TouchAct { path: Some(Vec::new()), ..text("two-finger", command.into()) },
        Act::Trail(line) => TouchAct { path: Some(wide(line)), ..n("trail", 0) },
        Act::Ink(Ink::Down(x, y)) => at("ink-down", x, y),
        Act::Ink(Ink::Move(x, y)) => at("ink-move", x, y),
        Act::Ink(Ink::Up(_)) => n("ink-up", 0),
        Act::Ink(Ink::Cancel) => n("ink-cancel", 0),
        Act::Glided { path, centres } => TouchAct {
            path: Some(wide(path)),
            centres: Some(centres.into_iter().flat_map(|(c, (x, y))| [c.into(), x.into(), y.into()]).collect()),
            ..n("glided", 0)
        },
    };
    TouchAct { key, ..act }
}

/// The keyboard's thread alone.
#[napi]
pub struct KeyTouches(Touches);

impl KeyTouches {
    fn told(&self, acts: Vec<(u32, Act)>) -> TouchActs {
        let at = self.0.wake_at();
        TouchActs { acts: acts.into_iter().map(told).collect(), wake_at: if at == NEVER { -1.0 } else { at as f64 } }
    }
}

#[napi]
impl KeyTouches {
    #[napi(constructor, catch_unwind)]
    pub fn new(density: f64) -> Self {
        KeyTouches(Touches::new(density as f32, &DONE))
    }

    #[napi(catch_unwind)]
    pub fn set_swipes(&mut self, text: String) {
        self.0.set_swipes(&text);
    }

    #[napi(catch_unwind)]
    pub fn keys(&mut self, keys: Vec<TouchKey>) -> Vec<u32> {
        let sides = |v: Vec<f64>| std::array::from_fn(|i| v.get(i).map_or(0.0, |&n| n as f32));
        let spec = |k: TouchKey| KeySpec {
            def: k.def,
            hit: sides(k.hit),
            cell: sides(k.cell),
            kind: match k.kind.as_str() {
                "space" => Kind::Space,
                "backspace" => Kind::Backspace,
                _ => Kind::Plain,
            },
            shortcut: k.shortcut,
            first: k.first,
            long: k.long,
            picks: k.picks,
            double_tap: k.double_tap,
            bubble: k.bubble,
            letters: k.letters,
            writes: k.writes,
            stroked: k.stroked.unwrap_or_default(),
            disabled: k.disabled,
        };
        self.0.keys(keys.into_iter().map(spec).collect())
    }

    #[napi(catch_unwind)]
    pub fn down(&mut self, id: i32, x: f64, y: f64, time: f64, fingers: Vec<i32>, live: TouchLive) -> TouchActs {
        let acts = self.0.down(id, x as f32, y as f32, time as i64, &fingers, &live.into());
        self.told(acts)
    }

    #[napi(catch_unwind)]
    pub fn moved(&mut self, fingers: Vec<TouchPoint>, past: Vec<TouchPoint>, time: f64, live: TouchLive) -> TouchActs {
        let at = |points: Vec<TouchPoint>| -> Vec<Pointer> {
            points.into_iter().map(|p| Pointer { id: p.id, x: p.x as f32, y: p.y as f32 }).collect()
        };
        let acts = self.0.moved(&at(fingers), &at(past), time as i64, &live.into());
        self.told(acts)
    }

    #[napi(catch_unwind)]
    pub fn up(&mut self, id: i32, x: f64, y: f64, time: f64, live: TouchLive) -> TouchActs {
        let acts = self.0.up(id, x as f32, y as f32, time as i64, &live.into());
        self.told(acts)
    }

    #[napi(catch_unwind)]
    pub fn cancel(&mut self, live: TouchLive) -> TouchActs {
        let acts = self.0.cancel(&live.into());
        self.told(acts)
    }

    /// The window folded, unfolded or turned under the fingers: every touch ends, the code stays (board's `resized`).
    #[napi(catch_unwind)]
    pub fn resized(&mut self, live: TouchLive) -> TouchActs {
        let acts = self.0.resized(&live.into());
        self.told(acts)
    }

    /// The engine's report: something in the code area or not.
    #[napi(catch_unwind)]
    pub fn typed(&mut self, composing: bool) {
        self.0.typed(composing);
    }

    /// Another field: nothing typed.
    #[napi(catch_unwind)]
    pub fn reset_typing(&mut self) {
        self.0.reset_typing();
    }

    #[napi(catch_unwind)]
    pub fn wake(&mut self, live: TouchLive) -> TouchActs {
        let acts = self.0.wake(&live.into());
        self.told(acts)
    }

    /// A screen reader's actions on `key` (a number [KeyTouches::keys] gave): each way whose swipe runs something now.
    #[napi(catch_unwind)]
    pub fn actions(&self, key: u32, live: TouchLive) -> Vec<SwipeAction> {
        let action =
            |(way, slot)| SwipeAction { way: Way::index(way) as u32, words: a11y_words::swipe_action(way, &slot) };
        self.0.actions(key, &live.into()).into_iter().map(action).collect()
    }

    /// One of [KeyTouches::actions] picked: done as the swipe's lift would.
    #[napi(catch_unwind)]
    pub fn run_action(&mut self, key: u32, way: u32, live: TouchLive) -> TouchActs {
        let acts = match Way::of_index(way as i32) {
            Some(way) => self.0.run_action(key, way, &live.into()),
            None => Vec::new(),
        };
        self.told(acts)
    }
}
