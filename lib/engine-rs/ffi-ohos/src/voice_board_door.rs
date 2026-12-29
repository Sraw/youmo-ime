//! 悬浮语音键盘: board's `voice_board`.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::field::EditorTraits;
use youmo_board::floating::{self, Spot};
use youmo_board::shortcut::{self, KeyCommand};
use youmo_board::voice_board::{self, Board, Situation, State};

use crate::scene::DONE;
use crate::swipe_page::SwipeCommandGroup;

/// The keyboard's thread alone.
#[derive(Default)]
#[cfg_attr(target_env = "ohos", napi)]
pub struct VoiceBoardRules {
    board: Board,
}

#[cfg_attr(target_env = "ohos", napi(object))]
pub struct VoiceBoardUndone {
    /// UTF-16 units before the cursor.
    pub delete: u32,
    pub put: String,
}

#[cfg_attr(target_env = "ohos", napi)]
impl VoiceBoardRules {
    #[cfg_attr(target_env = "ohos", napi(constructor, catch_unwind))]
    pub fn new() -> Self {
        Self::default()
    }

    /// [event]: down, tick, moved ([dy] vp from the press), up, letGo, tapped, quiet, interrupted, key ([key]), ended,
    /// left. What to do, in order: `voice_board::Act`'s numbers, a key's from 100 on.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn told(&mut self, event: String, now: f64, dy: f64, key: i32) -> Vec<i32> {
        const EVENTS: [&str; 11] =
            ["down", "tick", "moved", "up", "letGo", "tapped", "quiet", "interrupted", "key", "ended", "left"];
        let event = EVENTS.iter().position(|e| *e == event).map_or(-1, |i| i as i32);
        self.board.told(event, now as i64, dy as f32, key).into_iter().map(|a| a.code().into()).collect()
    }

    /// idle, pressed, held, cancel, tapped, ending.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn state(&self) -> String {
        match self.board.talk.state() {
            State::Idle => "idle",
            State::Pressed => "pressed",
            State::Held => "held",
            State::Cancel => "cancel",
            State::Tapped => "tapped",
            State::Ending => "ending",
        }
        .into()
    }

    /// A talk begins over what is [selected].
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn began(&mut self, selected: String) {
        self.board.said.began(&selected);
    }

    /// A stretch of the talk went in.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn wrote(&mut self, text: String) {
        self.board.said.told(&text);
    }

    /// Anything else done to the field, or another one.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn forget(&mut self) {
        self.board.said.forget();
    }

    /// The characters said to have been typed, -1 with nothing to take back.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn count(&self) -> i32 {
        self.board.said.count().map_or(-1, |n| n as i32)
    }

    /// The UTF-16 units [undo] and [mark] need before the cursor.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn units(&self) -> u32 {
        self.board.said.units() as u32
    }

    /// Null where the text [before] the cursor is no longer what was said.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn undo(&mut self, before: String) -> Option<VoiceBoardUndone> {
        self.board.said.undo(&before).map(|u| VoiceBoardUndone { delete: u.delete as u32, put: u.put })
    }

    /// Whether [slot] goes in place of the mark the talk ended with.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn mark(&self, slot: String, before: String) -> bool {
        self.board.said.mark(&slot, &before)
    }
}

#[cfg_attr(target_env = "ohos", napi(object))]
pub struct VoiceBoardSituation {
    pub on: bool,
    pub aside: bool,
    pub voice_pack: bool,
    pub text_pack: bool,
    pub on_screen: bool,
    pub password: bool,
    pub number: bool,
}

#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_shown(s: VoiceBoardSituation) -> bool {
    let field = EditorTraits { is_password: s.password, is_number: s.number, ..EditorTraits::default() };
    let on = Situation {
        on: s.on,
        aside: s.aside,
        voice_pack: s.voice_pack,
        text_pack: s.text_pack,
        on_screen: s.on_screen,
    };
    voice_board::shown(on, &field)
}

/// The four slots of `voice_board_slots`, each its kind (`t`, `v`, `c`) and then its text or command.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_slots(raw: String) -> Vec<String> {
    voice_board::slots(&raw).iter().map(voice_board::slot_text).collect()
}

/// [raw] with the slot [at] set to [slot], as [voice_board_slots] gives one.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_with(raw: String, at: u32, slot: String) -> String {
    match voice_board::slot_of(&slot) {
        Some(item) => voice_board::with_slot(&raw, at as usize, item),
        None => raw,
    }
}

/// The commands a slot may have here ([DONE]'s), under the pickers' groups.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_offered() -> Vec<SwipeCommandGroup> {
    let here = KeyCommand::ALL.iter().map(|c| c.0).filter(|c| voice_board::offered(*c) && DONE.contains(c));
    shortcut::grouped(here)
        .into_iter()
        .map(|(g, c)| SwipeCommandGroup { group: g.key().into(), commands: c.iter().map(|c| c.key().into()).collect() })
        .collect()
}

/// The icon the scene names a slot's command by.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_icon(command: String) -> String {
    youmo_scene::keys::slot_defaults::icon(&command)
}

#[cfg_attr(target_env = "ohos", napi(object))]
pub struct VoiceBoardSize {
    pub width: i32,
    pub height: i32,
}

/// vp, for a screen [width] vp wide.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_size(width: i32) -> VoiceBoardSize {
    VoiceBoardSize { width: voice_board::width_dp(width), height: voice_board::HEIGHT_DP }
}

/// Where the board is, x and y shares of the room; px. [kept] below 0: never dragged, [caret] the cursor's top and bottom
/// in the room, empty where not told.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_spot(kept: Vec<f64>, size: Vec<f64>, room: Vec<f64>, density: f64, caret: Vec<f64>) -> Vec<f64> {
    let two = |v: &[f64]| (v[0] as f32, v[1] as f32);
    if kept.len() == 2 && kept.iter().all(|v| *v >= 0.0) {
        return kept;
    }
    let caret = (caret.len() == 2).then(|| two(&caret));
    if size.len() != 2 || room.len() != 2 {
        return vec![floating::DEFAULT.x.into(), floating::DEFAULT.y.into()];
    }
    let s = voice_board::first_spot(two(&size), two(&room), density as f32, caret);
    vec![s.x.into(), s.y.into()]
}

/// A screen reader's move of the spot [x] [y], -1, 0 or 1 each way.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn voice_board_stepped(x: f64, y: f64, dx: i32, dy: i32) -> Vec<f64> {
    let s = voice_board::stepped(Spot { x: x as f32, y: y as f32 }, dx, dy);
    vec![s.x.into(), s.y.into()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_told_by_name_and_answered_by_number() {
        let mut b = VoiceBoardRules::new();
        assert_eq!(b.told("down".into(), 0.0, 0.0, 0), [1]);
        assert_eq!((b.told("up".into(), 100.0, 0.0, 0), b.state()), (vec![2], "tapped".into()));
        assert_eq!(b.told("key".into(), 0.0, 0.0, 5), [6]);
        assert_eq!(b.told("ended".into(), 0.0, 0.0, 0), [105]);
        assert_eq!(b.told("nothing".into(), 0.0, 0.0, 0), Vec::<i32>::new());
    }

    #[test]
    fn a_kept_place_stays_and_a_slot_is_offered_only_what_runs_here() {
        let (size, room) = (vec![600.0, 208.0], vec![720.0, 1408.0]);
        assert_eq!(voice_board_spot(vec![0.2, 0.3], size.clone(), room.clone(), 2.0, vec![]), [0.2, 0.3]);
        let first = voice_board_spot(vec![-1.0, -1.0], size, room, 2.0, vec![]);
        assert!((first[0] - 0.5).abs() < 1e-6 && first[1] < 1.0);
        let offered: Vec<String> = voice_board_offered().into_iter().flat_map(|g| g.commands).collect();
        assert!(
            offered.contains(&"paste".into())
                && !offered.contains(&"undo".into())
                && !offered.contains(&"voice".into())
        );
    }

    #[test]
    fn a_slot_goes_in_and_comes_back() {
        let raw = voice_board_with(String::new(), 0, "t收到".into());
        assert_eq!(voice_board_slots(raw.clone()), ["t收到", "t。", "t？", "cclipboard"]);
        assert_eq!(voice_board_with(raw.clone(), 0, "t".into()), raw, "no empty one");
    }
}
