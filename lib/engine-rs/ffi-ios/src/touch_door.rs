//! The keys' fingers, their popups and a glide for Swift: youmo-board's [key_touches](youmo_board::key_touches) and
//! [popup_open](youmo_board::popup_open), converted.

use crate::panics::calm;
use crate::{KeyReply, Keyboard, TypingError, failed};
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::a11y_words;
use youmo_board::board_touch::Pointer;
use youmo_board::finger_menu;
use youmo_board::hold::SpaceHold;
use youmo_board::key_touches::{Act, KeySpec, Kind, Live, Touches, edit_cells};
use youmo_board::notice_place::Frame;
use youmo_board::popup_layout::PopupKeysSize;
use youmo_board::popup_open::{KeysLayout, Listed, Popup, fixed};
use youmo_board::posted::NEVER;
use youmo_board::scroll_column::rest_item;
use youmo_board::shortcut::KeyCommand;
use youmo_board::stroke_lift::StrokeLift;
use youmo_board::swipe_slots::Way;
use youmo_board::two_finger::{self, Gestures};

/// 手势's page: on or off, then each way (up, down, left, right) as shown: a command's key, `none`, or a later version's.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TwoFingerShown {
    pub on: bool,
    pub ways: Vec<String>,
}

#[uniffi::export]
pub fn two_finger_shown(stored: String) -> TwoFingerShown {
    let g = Gestures::parse(&stored);
    TwoFingerShown { on: g.on, ways: Way::ALL.iter().map(|w| g.shown(*w).to_string()).collect() }
}

/// [stored] with [way] (`up` and the others) set to the command of [key] (`none`: none); [way] empty: turned on or off
/// by [key] `on`/`off`.
#[uniffi::export]
pub fn two_finger_with(stored: String, way: String, key: String) -> String {
    two_finger::with(&stored, &way, &key)
}

/// The commands a way may run here ([DONE]'s), under the key swipes' groups, in the picker's order after 无.
#[uniffi::export]
pub fn two_finger_offered() -> Vec<crate::swipe_door::CommandGroup> {
    let here = two_finger::offered().into_iter().filter(|c| DONE.contains(c));
    crate::swipe_door::groups_of(here.map(|c| c.key().to_string()).collect())
}

#[cfg(test)]
mod tests;

/// What a swipe does here: a document proxy selects nothing and reaches no undo; handwriting and a floating keyboard are
/// not here.
pub const DONE: [KeyCommand; 59] = [
    KeyCommand::Copy,
    KeyCommand::Cut,
    KeyCommand::Paste,
    KeyCommand::Clear,
    KeyCommand::Restore,
    KeyCommand::RepeatCommit,
    KeyCommand::CursorLeft,
    KeyCommand::CursorRight,
    KeyCommand::CursorUp,
    KeyCommand::CursorDown,
    KeyCommand::FieldStart,
    KeyCommand::FieldEnd,
    KeyCommand::EditMenu,
    KeyCommand::Panel,
    KeyCommand::Clipboard,
    KeyCommand::QuickInput,
    KeyCommand::Emoji,
    KeyCommand::Symbols,
    KeyCommand::NumberPad,
    KeyCommand::Chaizi,
    KeyCommand::TradSimp,
    KeyCommand::FullWidth,
    KeyCommand::Punctuation,
    KeyCommand::CandidateReading,
    KeyCommand::ChooseKeyboard,
    KeyCommand::SwitchInputMethod,
    KeyCommand::ChooseInputMethod,
    KeyCommand::HideKeyboard,
    KeyCommand::StrokeHeng,
    KeyCommand::StrokeShu,
    KeyCommand::StrokePie,
    KeyCommand::StrokeDian,
    KeyCommand::StrokeZhe,
    KeyCommand::FilterKind,
    KeyCommand::Singles,
    KeyCommand::Tone1,
    KeyCommand::Tone2,
    KeyCommand::Tone3,
    KeyCommand::Tone4,
    KeyCommand::Toolbar,
    KeyCommand::Candidate2,
    KeyCommand::Candidate3,
    KeyCommand::NewLine,
    KeyCommand::DeleteWord,
    KeyCommand::Kaomoji,
    KeyCommand::ClipboardFavorites,
    KeyCommand::SwitchLanguage,
    KeyCommand::ImPinyin,
    KeyCommand::ImShuangpin,
    KeyCommand::ImWubi,
    KeyCommand::ImCangjie,
    KeyCommand::ImZiranma,
    KeyCommand::ImErbi,
    KeyCommand::ImWubiPinyin,
    KeyCommand::ImStroke,
    KeyCommand::ImEnglish,
    KeyCommand::OneHanded,
    KeyCommand::KeySound,
    KeyCommand::KeyVibration,
];

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// In px of the keys' view.
#[derive(uniffi::Record, Clone, Copy)]
pub struct TouchBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl From<TouchBox> for [f32; 4] {
    fn from(b: TouchBox) -> Self {
        [b.left, b.top, b.right, b.bottom]
    }
}

impl From<TouchBox> for Frame {
    fn from(b: TouchBox) -> Self {
        let px = |v: f32| v.round() as i32;
        Frame { left: px(b.left), top: px(b.top), right: px(b.right), bottom: px(b.bottom) }
    }
}

#[derive(uniffi::Enum)]
pub enum TouchKind {
    Plain,
    Space,
    Backspace,
}

/// [KeySpec].
#[derive(uniffi::Record)]
pub struct TouchKey {
    pub def: String,
    pub hit: TouchBox,
    pub cell: TouchBox,
    pub kind: TouchKind,
    pub shortcut: Option<String>,
    pub first: bool,
    pub long: bool,
    pub picks: bool,
    pub double_tap: bool,
    pub bubble: bool,
    pub letters: String,
    pub stroked: bool,
    pub disabled: bool,
}

impl From<TouchKey> for KeySpec {
    fn from(k: TouchKey) -> Self {
        KeySpec {
            def: k.def,
            hit: k.hit.into(),
            cell: k.cell.into(),
            kind: match k.kind {
                TouchKind::Plain => Kind::Plain,
                TouchKind::Space => Kind::Space,
                TouchKind::Backspace => Kind::Backspace,
            },
            shortcut: k.shortcut,
            first: k.first,
            long: k.long,
            picks: k.picks,
            double_tap: k.double_tap,
            bubble: k.bubble,
            letters: k.letters,
            writes: false,
            stroked: k.stroked,
            disabled: k.disabled,
        }
    }
}

/// [Live] but for the time. A proxy moves the cursor along the text alone: no slide over lines.
#[derive(uniffi::Record)]
pub struct TouchLive {
    /// yyyyMMddHHmmss, a text's variables' time.
    pub clock: i64,
    pub long_press_ms: i64,
    pub up: bool,
    pub down: bool,
    pub space_moves: bool,
    pub glide: bool,
    /// 筛选灵敏度 as stored (High, Medium, Low); nil: no strokes in this field and input method, typed or not
    /// ([KeyTouches::typed] tells when).
    pub stroke_lift: Option<String>,
    /// 只从没有下滑命令的键起笔.
    pub plain_keys: bool,
    /// 筛选方式 is tones and the input method has them: a line drawn is read as a tone.
    #[uniffi(default = false)]
    pub tones: bool,
    /// 左滑, 右滑: a character key's.
    #[uniffi(default = false)]
    pub left: bool,
    #[uniffi(default = false)]
    pub right: bool,
    /// 按键绘制 is 滑行输入 (the setting, whatever this keyboard reads): no left nor right swipe.
    #[uniffi(default = false)]
    pub glide_setting: bool,
    /// 打字时不触发编辑类滑动.
    pub guard: bool,
    pub nine: bool,
    pub composing: bool,
    pub password: bool,
    /// A line break may go in: slides up and down go by lines.
    #[uniffi(default = false)]
    pub multi_line: bool,
    /// What is typed is in the field, English's word: no code for the lines to leave alone.
    #[uniffi(default = false)]
    pub in_field: bool,
    /// 两指手势 as stored (`two_finger_gestures`); nil: none, as with VoiceOver on, which takes two fingers itself.
    #[uniffi(default = None)]
    pub gestures: Option<String>,
}

#[derive(uniffi::Record)]
pub struct TouchPoint {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

/// [letter]: a UTF-16 unit.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct GlideKey {
    pub letter: u16,
    pub x: f32,
    pub y: f32,
}

/// [Act].
#[derive(uniffi::Enum, Clone, Debug, PartialEq)]
pub enum TouchAct {
    Pressed {
        on: bool,
    },
    Feel {
        long_press: bool,
    },
    Reached,
    Click {
        x: f32,
        y: f32,
    },
    DoubleTap,
    Repeat,
    Bubble,
    BubbleFirst,
    BubbleCommand {
        command: String,
    },
    /// [template]: of variables, what [text] is filled in from.
    BubbleText {
        text: String,
        template: Option<String>,
    },
    BubbleGone,
    Long,
    PopupMove {
        x: f32,
        y: f32,
    },
    PopupUp {
        cancelled: bool,
    },
    First,
    Command {
        command: String,
    },
    /// 按键: the key of this character tapped.
    Press {
        key: String,
    },
    Text {
        text: String,
    },
    Cursor {
        steps: i32,
    },
    /// Down, up negative.
    Lines {
        lines: i32,
    },
    Menu {
        command: String,
        disabled: Vec<i32>,
        down: bool,
    },
    DeleteBegin,
    DeleteMove {
        steps: i32,
    },
    DeleteLines {
        lines: i32,
    },
    DeleteEnd,
    Reset,
    /// 笔画筛选's, one of `hspnz`.
    Stroke {
        stroke: String,
    },
    /// A two-finger swipe's command, by its name.
    TwoFinger {
        command: String,
    },
    /// 声调筛选's, 1–4.
    Tone {
        tone: i32,
    },
    /// A glide's line goes on by [points] (x and y in turn) after its first [from] numbers.
    Trail {
        from: u32,
        points: Vec<f32>,
    },
    TrailGone,
    Glided {
        path: Vec<f32>,
        centres: Vec<GlideKey>,
    },
}

/// What the key numbered [key] (0: none, a glide's) does.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Touched {
    pub key: u32,
    pub act: TouchAct,
}

/// A screen reader's action on a key: its swipe [way] (0 up, 1 down, 2 left, 3 right) and the words it is offered by.
#[derive(uniffi::Record)]
pub struct KeyAction {
    pub way: u8,
    pub words: String,
}

/// [wake_at]: uptime ms to call [KeyTouches::wake] at, -1 for none.
#[derive(uniffi::Record)]
pub struct TouchActs {
    pub acts: Vec<Touched>,
    pub wake_at: i64,
}

/// A call's answer where there is something to do, for [KeyTouches::acts] to give; else it is [TouchActs::wake_at].
const ACTS: i64 = -2;

struct Inner {
    touches: Touches,
    live: Live,
    acts: Vec<(u32, Act)>,
    // how much of the glide's line was told
    trail: usize,
}

impl Inner {
    fn told(&mut self, now: i64, f: impl FnOnce(&mut Touches, &Live) -> Vec<(u32, Act)>) -> i64 {
        self.live.now = now;
        self.acts.extend(f(&mut self.touches, &self.live));
        if self.acts.is_empty() { self.wake_at() } else { ACTS }
    }

    fn wake_at(&self) -> i64 {
        Some(self.touches.wake_at()).filter(|&at| at != NEVER).unwrap_or(-1)
    }

    fn act(&mut self, act: Act) -> Option<TouchAct> {
        Some(match act {
            Act::Pressed(on) => TouchAct::Pressed { on },
            Act::Feel { long_press } => TouchAct::Feel { long_press },
            Act::Reached => TouchAct::Reached,
            Act::Click(x, y) => TouchAct::Click { x, y },
            Act::DoubleTap => TouchAct::DoubleTap,
            Act::Repeat => TouchAct::Repeat,
            Act::Bubble => TouchAct::Bubble,
            Act::BubbleFirst => TouchAct::BubbleFirst,
            Act::BubbleCommand(command) => TouchAct::BubbleCommand { command: command.into() },
            Act::BubbleText(text) => TouchAct::BubbleText { text, template: None },
            Act::BubbleVariables { text, template } => TouchAct::BubbleText { text, template: Some(template) },
            Act::BubbleGone => TouchAct::BubbleGone,
            Act::Long => TouchAct::Long,
            Act::PopupMove(x, y) => TouchAct::PopupMove { x, y },
            Act::PopupUp { cancelled } => TouchAct::PopupUp { cancelled },
            Act::First => TouchAct::First,
            Act::Command(command) => TouchAct::Command { command: command.into() },
            Act::Press(c) => TouchAct::Press { key: c.into() },
            Act::Text(text) => TouchAct::Text { text },
            Act::Cursor(steps) => TouchAct::Cursor { steps },
            Act::Lines(lines) => TouchAct::Lines { lines },
            // no handwriting on iOS's keys: Live.writes is never on
            Act::Ink(_) => return None,
            Act::SelectBegin | Act::Select(_) | Act::SelectLines(_) | Act::SelectEnd => return None,
            Act::DeleteLines(lines) => TouchAct::DeleteLines { lines },
            Act::Menu { command, disabled, down } => TouchAct::Menu { command: command.into(), disabled, down },
            Act::DeleteBegin => TouchAct::DeleteBegin,
            Act::DeleteMove(steps) => TouchAct::DeleteMove { steps },
            Act::DeleteEnd => TouchAct::DeleteEnd,
            Act::Reset => TouchAct::Reset,
            Act::Stroke(stroke) => TouchAct::Stroke { stroke: stroke.into() },
            Act::Tone(tone) => TouchAct::Tone { tone },
            Act::TwoFinger(command) => TouchAct::TwoFinger { command: command.into() },
            Act::Trail(line) if line.is_empty() => {
                self.trail = 0;
                TouchAct::TrailGone
            }
            Act::Trail(line) => {
                let from = if self.trail <= line.len() { self.trail } else { 0 };
                self.trail = line.len();
                TouchAct::Trail { from: from as u32, points: line[from..].to_vec() }
            }
            Act::Glided { path, centres } => {
                let key = |(letter, (x, y))| GlideKey { letter, x, y };
                TouchAct::Glided { path, centres: centres.into_iter().map(key).collect() }
            }
        })
    }
}

/// The keys under the fingers. Each call answers when to wake it, or that there is something to do: a move that does
/// nothing, as most do, is one call of plain numbers.
#[derive(uniffi::Object)]
pub struct KeyTouches(Mutex<Inner>);

#[uniffi::export]
impl KeyTouches {
    /// [density]: px a point.
    #[uniffi::constructor]
    pub fn new(density: f32) -> Arc<Self> {
        let touches = Touches::new(density, &DONE);
        Arc::new(KeyTouches(Mutex::new(Inner { touches, live: Live::default(), acts: Vec::new(), trail: 0 })))
    }

    /// The user's `key_swipes`.
    pub fn set_swipes(&self, text: String) {
        calm(|| (), || lock(&self.0).touches.set_swipes(&text));
    }

    pub fn keys(&self, keys: Vec<TouchKey>) -> Vec<u32> {
        calm(Vec::new, || lock(&self.0).touches.keys(keys.into_iter().map(Into::into).collect()))
    }

    /// The settings and the field from now on.
    pub fn set_live(&self, live: TouchLive) {
        let live = || Live {
            now: 0,
            clock: live.clock,
            long_press_ms: live.long_press_ms,
            up: live.up,
            down: live.down,
            left: live.left,
            right: live.right,
            space_moves: live.space_moves,
            glide: live.glide,
            glide_setting: live.glide_setting,
            strokes: live.stroke_lift.is_some(),
            stroke_lift: StrokeLift::of(live.stroke_lift.as_deref().unwrap_or_default()),
            tones: live.tones,
            two_fingers: live.gestures.map_or([None; 4], |g| Gestures::parse(&g).commands()),
            plain_keys: live.plain_keys,
            guard: live.guard,
            nine: live.nine,
            composing: live.composing,
            in_field: live.in_field,
            multi_line: live.multi_line,
            password: live.password,
            writes: false,
            written: false,
        };
        calm(|| (), || lock(&self.0).live = live());
    }

    /// The engine's report: something in the code area or not.
    pub fn typed(&self, composing: bool) {
        calm(|| (), || lock(&self.0).touches.typed(composing));
    }

    /// Another field: nothing typed.
    pub fn reset_typing(&self) {
        calm(|| (), || lock(&self.0).touches.reset_typing());
    }

    /// [fingers]: every one down now, this too.
    pub fn down(&self, id: i32, x: f32, y: f32, fingers: Vec<i32>, time: i64, now: i64) -> i64 {
        calm(|| -1, || lock(&self.0).told(now, |t, live| t.down(id, x, y, time, &fingers, live)))
    }

    /// An event of one finger with no places between.
    pub fn moved(&self, id: i32, x: f32, y: f32, time: i64, now: i64) -> i64 {
        calm(|| -1, || lock(&self.0).told(now, |t, live| t.moved(&[Pointer { id, x, y }], &[], time, live)))
    }

    /// An event: [fingers] where it has them, [past] the places since the last event, the older first.
    pub fn moved_all(&self, fingers: Vec<TouchPoint>, past: Vec<TouchPoint>, time: i64, now: i64) -> i64 {
        let at = |points: Vec<TouchPoint>| -> Vec<Pointer> {
            points.into_iter().map(|p| Pointer { id: p.id, x: p.x, y: p.y }).collect()
        };
        calm(|| -1, || lock(&self.0).told(now, |t, live| t.moved(&at(fingers), &at(past), time, live)))
    }

    pub fn up(&self, id: i32, x: f32, y: f32, time: i64, now: i64) -> i64 {
        calm(|| -1, || lock(&self.0).told(now, |t, live| t.up(id, x, y, time, live)))
    }

    /// The system took the finger: nothing typed by it.
    pub fn lost(&self, id: i32, now: i64) -> i64 {
        calm(|| -1, || lock(&self.0).told(now, |t, live| t.lost(id, live)))
    }

    /// Every finger let go, nothing typed.
    pub fn cancel(&self, now: i64) -> i64 {
        calm(|| -1, || lock(&self.0).told(now, Touches::cancel))
    }

    pub fn wake(&self, now: i64) -> i64 {
        calm(|| -1, || lock(&self.0).told(now, Touches::wake))
    }

    /// A screen reader's actions on [key] (a number [KeyTouches::keys] gave): each way whose swipe runs something now.
    pub fn actions(&self, key: u32) -> Vec<KeyAction> {
        let action =
            |(way, slot)| KeyAction { way: Way::index(way) as u8, words: a11y_words::swipe_action(way, &slot) };
        calm(Vec::new, || {
            let inner = lock(&self.0);
            inner.touches.actions(key, &inner.live).into_iter().map(action).collect()
        })
    }

    /// One of [KeyTouches::actions] picked.
    pub fn run_action(&self, key: u32, way: u8, now: i64) -> i64 {
        let Some(way) = Way::of_index(way.into()) else { return -1 };
        calm(|| -1, || lock(&self.0).told(now, |t, live| t.run_action(key, way, live)))
    }

    /// What the calls since the last of these left to do, in order.
    pub fn acts(&self) -> TouchActs {
        let none = || TouchActs { acts: Vec::new(), wake_at: -1 };
        calm(none, || {
            let inner = &mut *lock(&self.0);
            let acts = std::mem::take(&mut inner.acts);
            let acts = acts.into_iter().filter_map(|(key, act)| Some(Touched { key, act: inner.act(act)? })).collect();
            TouchActs { acts, wake_at: inner.wake_at() }
        })
    }
}

/// 编辑菜单's commands and the one over the finger's key.
#[derive(uniffi::Record)]
pub struct EditMenu {
    pub commands: Vec<String>,
    pub start: u32,
}

#[uniffi::export]
pub fn edit_menu() -> EditMenu {
    let start = edit_cells(&DONE).position(|c| c == finger_menu::CELLS[finger_menu::START]);
    EditMenu {
        commands: edit_cells(&DONE).map(|c| c.key().to_string()).collect(),
        start: start.unwrap_or_default() as u32,
    }
}

/// The item a scroll column comes to rest on, its first in view: the nearest whole one ([rest_item]).
#[uniffi::export]
pub fn scroll_rest_item(scrolled: f32, item_size: f32, count: u32, show: u32) -> u32 {
    calm(|| 0, || rest_item(scrolled, item_size, count as usize, show as usize) as u32)
}

/// 选输入法's cells, 更多… to come after them; [current] is not to be picked.
#[derive(uniffi::Record)]
pub struct MethodMenu {
    pub methods: Vec<String>,
    pub start: u32,
    pub current: Option<i32>,
}

/// What holding the space does now, of `space_long_press_behavior` as stored; nil where the hold is not taken. 语音输入
/// never is: a keyboard extension has no microphone.
#[uniffi::export]
pub fn space_held(stored: String) -> Option<String> {
    calm(|| None, || SpaceHold::of(&stored).taken(false).map(|h| h.key().into()))
}

/// Of the [enabled] input methods, at most [fit] cells with 更多…, the finger on [toward] (where 🌐 goes now).
#[uniffi::export]
pub fn method_menu(enabled: Vec<String>, current: String, fit: u32, toward: Option<String>) -> MethodMenu {
    let none = || MethodMenu { methods: Vec::new(), start: 0, current: None };
    calm(none, || {
        let menu = finger_menu::InputMethodMenu::of(&enabled, &current, fit as usize).toward(toward.as_deref());
        MethodMenu { methods: menu.methods, start: menu.start as u32, current: menu.current.map(|c| c as i32) }
    })
}

/// A long press's keys before their width is known ([scene_popup_keys](crate::scene::scene_popup_keys) asks the columns).
#[derive(uniffi::Object)]
pub struct PopupKeys {
    inner: KeysLayout,
    trigger: Frame,
}

#[uniffi::export]
impl PopupKeys {
    /// Of a [KeyList](crate::scene::KeyList) over the key [trigger], within [outer]; [centred]: the same keys left to
    /// right on every screen.
    #[uniffi::constructor]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        count: u32,
        row: i32,
        first: i32,
        focus: i32,
        key_height: i32,
        lift: i32,
        outer: TouchBox,
        trigger: TouchBox,
        centred: bool,
    ) -> Arc<Self> {
        let at = |n: i32| usize::try_from(n).unwrap_or_default();
        let list = Listed { count: count as usize, row: at(row), first, focus: at(focus) };
        let trigger = trigger.into();
        let inner = KeysLayout::new(list, PopupKeysSize { key_height, lift }, outer.into(), trigger).centred(centred);
        Arc::new(PopupKeys { inner, trigger })
    }

    pub fn columns(&self) -> i32 {
        calm(|| 1, || self.inner.columns() as i32)
    }

    /// What its keys share, for [scene_popup_keys](crate::scene::scene_popup_keys); none where [outer] is empty.
    pub fn room(&self) -> Option<f64> {
        calm(|| None, || self.inner.room().map(f64::from))
    }

    pub fn open(&self, key_width: f64) -> Arc<PopupOpen> {
        Arc::new(PopupOpen(Mutex::new(self.inner.open(key_width.round() as i32, self.trigger))))
    }
}

/// A popup under the finger that opened it.
#[derive(uniffi::Object)]
pub struct PopupOpen(Mutex<Popup>);

#[uniffi::export]
impl PopupOpen {
    /// A row of [count] cells, the [start]th over the key [trigger]; those [disabled] are not picked. [down]: a swipe down
    /// opened it.
    #[uniffi::constructor]
    #[allow(clippy::too_many_arguments)]
    pub fn menu(
        count: u32,
        cell_width: f64,
        cell_height: f64,
        lift: i32,
        start: u32,
        down: bool,
        outer: TouchBox,
        trigger: TouchBox,
        disabled: Vec<i32>,
    ) -> Arc<Self> {
        let cell = (cell_width.round() as i32, cell_height.round() as i32);
        let menu = fixed(count as usize, cell, lift, start as usize, down);
        Arc::new(PopupOpen(Mutex::new(Popup::menu(menu, outer.into(), trigger.into(), disabled))))
    }

    pub fn left(&self) -> i32 {
        calm(|| 0, || lock(&self.0).left)
    }

    pub fn top(&self) -> i32 {
        calm(|| 0, || lock(&self.0).top)
    }

    /// Each row's items by column, -1 for none; the bottom one first.
    pub fn rows(&self) -> Vec<Vec<i32>> {
        calm(Vec::new, || lock(&self.0).rows().to_vec())
    }

    /// The finger; true where another item is in focus now.
    pub fn moved(&self, x: f32, y: f32) -> bool {
        calm(|| false, || lock(&self.0).moved(x, y))
    }

    /// The item in focus, -1 for none.
    pub fn selected(&self) -> i32 {
        calm(|| -1, || lock(&self.0).selected.unwrap_or(-1))
    }

    /// What a lift here picks, -1 for nothing.
    pub fn picked(&self) -> i32 {
        calm(|| -1, || lock(&self.0).picked().unwrap_or(-1))
    }

    /// What to announce of it, [labels] its items'.
    pub fn said(&self, labels: Vec<String>) -> String {
        calm(String::new, || lock(&self.0).said(&labels))
    }
}

#[uniffi::export]
impl Keyboard {
    /// A glide as [TouchAct::Glided] has it; nil where it reads as nothing.
    pub fn glide(
        &self,
        path: Vec<f32>,
        centres: Vec<GlideKey>,
        shift: bool,
        caps_lock: bool,
        learning: bool,
    ) -> Result<Option<KeyReply>, TypingError> {
        let centres: Vec<_> = centres.into_iter().map(|k| (k.letter, (k.x, k.y))).collect();
        let read = self.typist().glide(path, &centres, (shift, caps_lock), learning);
        read.map(|r| r.map(Into::into)).map_err(failed)
    }
}
