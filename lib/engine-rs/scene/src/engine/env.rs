//! Kotlin `Env`, `Input`, `Texts`, `MarkSettings`, `Shift`, `LetterCase` and `KeyStyleOver`: what the scene is built for.
use super::mark_content::MarkContent;
use crate::keys::scroll_defaults::ScrollItem;
use crate::kt::{OMap, oget};
use crate::layout::model::Facts;
use crate::rules::key_marks::At;
use crate::rules::split_keyboard::{self, Dock};
use crate::scene::States;
use crate::theme::colors::{Argb, ColorExpr};
use crate::theme::selector;
use crate::theme::values::{Border, Fill, Inset, Radius, Shadow, Value};
use std::collections::BTreeSet;

const DP_EPSILON: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq)]
pub struct Env {
    pub width: f64,
    pub height: f64,
    pub density: f64,
    pub landscape: bool,
    pub compact: bool,
    pub floating: Option<f64>,
    pub split: bool,
    pub one_handed: Dock,
    pub dock: Dock,
    pub dark: bool,
    pub flat: bool,
    pub input: Input,
    pub shift: Shift,
    pub texts: Texts,
    pub marks: MarkSettings,
    pub states: OMap<String, States>,
    pub board: Option<String>,
    pub typed: Option<Vec<String>>,
    pub key_style: Option<KeyStyleOver>,
    pub base: Option<String>,
    pub scroll_items: Option<OMap<String, Vec<ScrollItem>>>,
}

impl Env {
    pub fn new(width: f64, height: f64, density: f64) -> Env {
        Env {
            width,
            height,
            density,
            landscape: false,
            compact: false,
            floating: None,
            split: false,
            one_handed: Dock::Full,
            dock: Dock::Right,
            dark: false,
            flat: false,
            input: Input::default(),
            shift: Shift::None,
            texts: Texts::default(),
            marks: MarkSettings::default(),
            states: Vec::new(),
            board: None,
            typed: None,
            key_style: None,
            base: None,
            scroll_items: None,
        }
    }

    pub fn width_dp(&self) -> i32 {
        (self.width / self.density + DP_EPSILON) as i32
    }

    pub fn is_one_handed(&self) -> bool {
        self.floating.is_none()
            && !self.split
            && split_keyboard::placement(self.one_handed, self.dock, false, true, self.width_dp()).is_some()
    }

    pub fn states_of(&self, id: &str) -> States {
        oget(&self.states, id).cloned().unwrap_or_default()
    }

    /// Kotlin `scenes`: a LinkedHashSet, order as added.
    pub fn scenes(&self) -> Vec<String> {
        let mut s: Vec<String> = Vec::new();
        let mut add = |x: String| {
            if !s.contains(&x) {
                s.push(x)
            }
        };
        for (on, name) in [
            (self.compact, "compact"),
            (self.landscape, "landscape"),
            (self.floating.is_some(), "floating"),
            (self.split, "split"),
            (self.is_one_handed(), "one-handed"),
            (self.dark, "dark"),
            (self.flat, "flat"),
        ] {
            if on {
                add(name.into());
            }
        }
        match &self.typed {
            Some(t) => t.iter().for_each(|x| add(x.clone())),
            None => {
                if let Some(i) = &self.input.ime {
                    add(format!("im={i}"));
                }
                if let Some(t) = &self.input.table {
                    add("im=table".into());
                    add(format!("im={t}"));
                }
                if let Some(f) = self.input.field.as_ref().filter(|f| selector::FIELDS.contains(&f.as_str())) {
                    add(format!("field={f}"));
                }
            }
        }
        if let Some(b) = &self.board {
            add(format!("keyboard={b}"));
        }
        if let Some(b) = &self.base {
            add(format!("keyboard={b}"));
        }
        s
    }

    pub fn scene_set(&self) -> BTreeSet<String> {
        self.scenes().into_iter().collect()
    }

    fn flag(&self, name: &str) -> bool {
        let i = &self.input;
        match name {
            "roots" => i.roots && self.shift == Shift::None,
            "compact" => self.compact,
            "landscape" => self.landscape,
            "split" => self.split,
            "floating" => self.floating.is_some(),
            "one-handed" => self.is_one_handed(),
            "voice" => i.voice,
            "hold-voice" => i.hold_voice,
            "lang-key" => i.lang_key,
            "composing" => i.composing,
            "looking-up" => i.looking_up,
            "table-lookup" => i.table_look_up,
            "shifted" => self.shift != Shift::None,
            "caps-lock" => self.shift == Shift::Lock,
            "backspace-top" => i.under_backspace_on_top,
            "filter-tones" => i.filter_tones,
            "filter-kinds" => i.filter_kinds,
            "filter-singles" => i.filter_singles,
            "filter-strokes" => i.filter_strokes,
            _ => false,
        }
    }
}

fn is_in(v: &Option<String>, values: Option<&[String]>) -> bool {
    v.as_ref().is_some_and(|v| values.is_none_or(|vs| vs.contains(v)))
}

impl Facts for Env {
    fn has(&self, name: &str, values: Option<&[String]>) -> bool {
        let i = &self.input;
        match name {
            "ime" => is_in(&i.ime, values),
            "scheme" => is_in(&i.scheme, values),
            "scheme-types" => match values {
                None => !i.scheme_types.is_empty(),
                Some(vs) => i.scheme_types.iter().any(|t| vs.contains(t)),
            },
            "table" => is_in(&i.table, values),
            "table-extra" => is_in(&i.table_extra, values),
            "field" => is_in(&i.field, values),
            "action" => is_in(&i.action, values),
            "split-side" => false,
            "pad" => is_in(&i.pad, values),
            _ => self.flag(name),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shift {
    None,
    Once,
    Lock,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub ime: Option<String>,
    pub scheme: Option<String>,
    pub scheme_types: Vec<String>,
    pub table: Option<String>,
    pub table_extra: Option<String>,
    pub table_look_up: bool,
    pub roots: bool,
    pub field: Option<String>,
    pub action: Option<String>,
    pub voice: bool,
    pub hold_voice: bool,
    pub lang_key: bool,
    pub composing: bool,
    pub looking_up: bool,
    pub pad: Option<String>,
    pub under_backspace_on_top: bool,
    /// 展开候选's bar: its tones shown, not its strokes.
    pub filter_tones: bool,
    /// 展开候选's bar: tones and strokes both, so the key between them.
    pub filter_kinds: bool,
    /// 展开候选's bar: lone characters only.
    pub filter_singles: bool,
    /// 展开候选's bar has strokes: not 笔画's, whose strokes are what is typed.
    pub filter_strokes: bool,
}

impl Default for Input {
    fn default() -> Input {
        Input {
            ime: Some("pinyin".into()),
            scheme: None,
            scheme_types: Vec::new(),
            table: None,
            table_extra: None,
            table_look_up: false,
            roots: false,
            field: Some("text".into()),
            action: None,
            voice: false,
            hold_voice: false,
            lang_key: true,
            composing: false,
            looking_up: false,
            pad: None,
            under_backspace_on_top: false,
            filter_tones: false,
            filter_kinds: false,
            filter_singles: false,
            filter_strokes: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LetterCase {
    Lower,
    Shift,
    Upper,
}

/// Kotlin `LetterCaseRule`.
pub mod letter_case {
    use super::{LetterCase, Shift};

    pub fn for_ime(setting: LetterCase, english: bool) -> LetterCase {
        if english { LetterCase::Shift } else { setting }
    }

    pub fn upper(case: LetterCase, shift: Shift, shiftless: bool, keep_uppercase: bool) -> bool {
        match case {
            LetterCase::Lower => false,
            LetterCase::Upper => true,
            LetterCase::Shift => shiftless || keep_uppercase || shift != Shift::None,
        }
    }

    pub fn shown(letters: &str, upper: bool) -> String {
        if upper { letters.to_uppercase() } else { letters.to_lowercase() }
    }
}

pub const NINE_LETTERS: [(&str, &str); 8] =
    [("2", "abc"), ("3", "def"), ("4", "ghi"), ("5", "jkl"), ("6", "mno"), ("7", "pqrs"), ("8", "tuv"), ("9", "wxyz")];

#[derive(Clone, Debug, PartialEq)]
pub struct Texts {
    pub ime_name: String,
    pub comma: String,
    pub period: String,
    pub return_label: String,
    pub return_icon: String,
    pub confirm: String,
    pub back: String,
    pub keep_uppercase: bool,
    pub letter_case: LetterCase,
    pub alts: Option<OMap<String, String>>,
    pub punctuation: OMap<String, String>,
    pub nine_letters: OMap<String, String>,
    pub other: OMap<String, String>,
    pub a11y_grouped: String,
    pub a11y_space: String,
}

impl Default for Texts {
    fn default() -> Texts {
        Texts {
            ime_name: String::new(),
            comma: ",".into(),
            period: ".".into(),
            return_label: String::new(),
            return_icon: "enter".into(),
            confirm: "确定".into(),
            back: "返回".into(),
            keep_uppercase: false,
            letter_case: LetterCase::Shift,
            alts: None,
            punctuation: Vec::new(),
            nine_letters: NINE_LETTERS.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            other: Vec::new(),
            a11y_grouped: "%1$s, %2$s".into(),
            a11y_space: "Space, %1$s".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MarkSettings {
    pub up_at: At,
    pub down_at: At,
    pub symbols: bool,
    pub char_shortcuts: bool,
    pub up_on: bool,
    pub down_on: bool,
    pub first_up: bool,
    pub shortcuts: OMap<String, MarkContent>,
    pub user: Vec<String>,
    /// A character key's left and right swipes: off unless the user turned them on.
    pub left_at: At,
    pub right_at: At,
    pub left_on: bool,
    pub right_on: bool,
    /// What the nine keys' 1 shows and types beside a column that has ，。？！ (`keys::nine_one`); empty: those.
    pub nine_one: Vec<String>,
}

impl Default for MarkSettings {
    fn default() -> MarkSettings {
        MarkSettings {
            up_at: At::SYMBOL_DEFAULT,
            down_at: At::SHORTCUT_DEFAULT,
            symbols: true,
            char_shortcuts: true,
            up_on: true,
            down_on: true,
            first_up: true,
            shortcuts: Vec::new(),
            user: Vec::new(),
            left_at: At::Left,
            right_at: At::Right,
            left_on: false,
            right_on: false,
            nine_one: Vec::new(),
        }
    }
}

fn way_of(up: bool) -> &'static str {
    if up { "up" } else { "down" }
}

impl MarkSettings {
    pub fn is_user(&self, name: Option<&str>, up: bool) -> bool {
        self.is_user_way(name, way_of(up))
    }

    pub fn of(&self, name: Option<&str>, up: bool) -> MarkContent {
        self.of_way(name, way_of(up))
    }

    /// By the way's name in the marks' keys: up, down, left or right.
    pub fn is_user_way(&self, name: Option<&str>, way: &str) -> bool {
        name.is_some_and(|n| self.user.contains(&format!("{n}:{way}")))
    }

    pub fn of_way(&self, name: Option<&str>, way: &str) -> MarkContent {
        name.and_then(|n| oget(&self.shortcuts, format!("{n}:{way}").as_str()).cloned()).unwrap_or(MarkContent::Empty)
    }
}

/// Kotlin `Gap.compact` (look/ThemeLook): a 3.0 theme's top and bottom shrunk on a compact board.
pub fn gap_compact(dp: i32) -> i32 {
    if dp <= 0 { 0 } else { 1.max((dp * 40 + 50) / 100) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub portrait: i32,
    pub landscape: i32,
}

/// Kotlin `KeyStyleOver`: the user's key style laid over a theme's.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct KeyStyleOver {
    pub across: Option<Level>,
    pub up_down: Option<Level>,
    pub radius_dp: Option<f64>,
    pub flat: bool,
}

impl KeyStyleOver {
    pub fn none(&self) -> bool {
        self.across.is_none() && self.up_down.is_none() && self.radius_dp.is_none() && !self.flat
    }

    pub fn on(&self, values: &OMap<String, Value>, landscape: bool, compact: bool) -> OMap<String, Value> {
        let mut out = values.clone();
        if self.none() {
            return out;
        }
        if self.across.is_some() || self.up_down.is_some() {
            let own = match oget(values, "inset") {
                Some(Value::OfInset(i)) => *i,
                _ => Inset { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
            };
            crate::kt::oput(&mut out, "inset".into(), Value::OfInset(self.inset(&own, landscape, compact)));
        }
        if let Some(r) = self.radius_dp {
            crate::kt::oput(&mut out, "radius".into(), Value::OfRadius(Radius { corners: [r; 4], half: false }));
        }
        if self.flat {
            for (k, v) in [
                ("fill", Value::OfFill(Fill::Solid(ColorExpr::Literal(Argb::TRANSPARENT)))),
                ("border", Value::OfBorder(Border::NONE)),
                ("shadow", Value::OfShadow(Shadow::NONE)),
                ("inner-shadow", Value::OfShadow(Shadow::NONE)),
                ("depth", Value::Number(0.0)),
                ("press-sink", Value::Number(0.0)),
            ] {
                crate::kt::oput(&mut out, k.into(), v);
            }
        }
        out
    }

    fn inset(&self, own: &Inset, landscape: bool, compact: bool) -> Inset {
        let pick = |l: &Level| if landscape { l.landscape } else { l.portrait };
        let h = self.across.as_ref().map(|l| pick(l) as f64);
        let Some(v) = self.up_down.as_ref().map(|l| {
            let dp = pick(l);
            (if compact { gap_compact(dp) } else { dp }) as f64
        }) else {
            return Inset {
                top: own.top,
                right: h.unwrap_or(own.right),
                bottom: own.bottom,
                left: h.unwrap_or(own.left),
            };
        };
        let half = (own.bottom - own.top) / 2.0;
        let top = crate::shape::kmax(v - half, 0.0);
        Inset {
            top,
            right: h.unwrap_or(own.right),
            bottom: crate::shape::kmax(top + 2.0 * half, 0.0),
            left: h.unwrap_or(own.left),
        }
    }
}
