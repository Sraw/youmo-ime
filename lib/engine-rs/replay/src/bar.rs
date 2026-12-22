//! The bar layer: where Android's views put the candidates ([frames]), and what the bar shows as Kotlin's ime-core has it: its states, the idle bar, the toolbar, ⌄'s swipes and the calculator
//! (parity/panels/).

use std::path::Path;

use youmo_board::bar_icons::{self, Icon};
use youmo_board::bar_state::{BarState, Expand, ExpandButton};
use youmo_board::calculation::{self, CalculationOffer, Worked};
use youmo_board::decimal::Decimal;
use youmo_board::hide_swipe;
use youmo_board::idle_bar::{self, Display, IdleBar, Inputs};
use youmo_board::key_gesture::{Event, GestureType};
use youmo_board::posted::NEVER;
use youmo_board::toolbar::{self, Button, Situation, ToolbarConfig};

use crate::bar_frames::frames;
use crate::golden::{Case, fields, or_null, said};
use crate::{PARITY, read_text};

pub(crate) const FRAMES: &str = "bar/candidate-frames";

/// The frames' one file holds both: a question (`=row`) has its answer after it.
pub(crate) fn frames_case(root: &Path) -> (String, String) {
    let expected = read_text(&root.join(PARITY).join(format!("{FRAMES}.txt")));
    let asked = |l: &str| if l.starts_with('=') { l.split('\t').next().unwrap_or(l) } else { l }.to_string() + "\n";
    (expected.lines().map(asked).collect(), expected)
}

pub(crate) const CASES: &[Case] = &[
    (FRAMES, |lines| frames(lines, |bar, list, widths| bar.row(list, widths))),
    ("panels/bar-state", bar_state),
    ("panels/idle-policy", idle_policy),
    ("panels/idle-bar", idle_bar),
    ("panels/hide-swipe", hide_swipe),
    ("panels/clipboard-hint", clipboard_hint),
    ("panels/toolbar", toolbar),
    ("panels/bar-icons", bar_icons),
    ("panels/word-hint", word_hint),
    ("panels/calculation", calculation),
    ("panels/calculation-offer", calculation_offer),
    ("panels/decimal", decimal),
];

fn debug<T: std::fmt::Debug>(v: Option<T>) -> String {
    or_null(v.map(|v| format!("{v:?}")))
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn three() -> Worked {
    Worked { result: "3".into(), sum: utf16("1+2=") }
}

fn bar_state(lines: &[&str]) -> Vec<String> {
    let kotlins = |e: Expand| match e {
        Expand::Opens => "ClickToAttachWindow",
        Expand::Closes => "ClickToDetachWindow",
        Expand::Hidden => "Hidden",
    };
    let (mut bar, mut expand) = (BarState::default(), ExpandButton::default());
    fields(lines, |f| {
        let (op, empty) = f[0].split_once(' ').unwrap_or((f[0], ""));
        let empty = empty == "1";
        let told = match op {
            "new" => {
                (bar, expand) = Default::default();
                or_null(None::<&str>)
            }
            "preedit" => debug(bar.preedit(empty)),
            "candidates" => debug(bar.candidates(empty)),
            "opened" => debug(bar.panel_opened()),
            "closed" => debug(bar.window_closed()),
            "updated" => or_null(expand.updated(empty).map(kotlins)),
            "attached" => or_null(expand.attached().map(kotlins)),
            _ => or_null(expand.detached(empty).map(kotlins)),
        };
        said![told, format!("{:?}", bar.face()), kotlins(expand.state())]
    })
}

fn idle_policy(lines: &[&str]) -> Vec<String> {
    fields(lines, |f| {
        let b: Vec<bool> = f[0].bytes().map(|b| b == b'1').collect();
        let inputs = Inputs {
            number_row_asked: b[0],
            clipboard_fresh: b[1],
            inline_suggestion: b[2],
            password_field: b[3],
            number_layout: b[4],
            toolbar_toggled: b[5],
            calculation: b[6],
            toolbar_shut: b[7],
            addresses: false,
        };
        said![format!("{:?}", idle_bar::decide(&inputs))]
    })
}

fn idle_bar(lines: &[&str]) -> Vec<String> {
    let mut idle = IdleBar::default();
    let shown = |d: Option<Display>| debug(d);
    fields(lines, |f| {
        let line = f[0].strip_suffix(" !");
        let op: Vec<&str> = line.unwrap_or(f[0]).split(' ').collect();
        let n = |i: usize| op[i].parse::<i32>().unwrap();
        let on = op.get(1) == Some(&"1");
        let mut answer = String::new();
        match op[0] {
            "new" => idle = IdleBar::default(),
            "menu" => answer = shown(idle.menu_tapped(op[1].parse().unwrap())),
            "copied" => idle.copied(op[2] == "1", op[1].parse().unwrap()),
            "clip" => idle.drop_clip(),
            "field" => idle.field_started(on, false),
            "layout" => idle.layout_switched(on),
            "remade" => idle.keyboards_remade(),
            "row" => idle.ask_number_row(on),
            "inline" => idle.inline_suggestions(on),
            "offer" => idle.offer(three(), n(1), false),
            "dropped" => answer = idle.drop_calculation().to_string(),
            _ => answer = idle.cursor_moved(n(1), n(2)).to_string(),
        }
        let undecided = op[0] == "menu" || line.is_some();
        let decided = if undecided { String::new() } else { shown(idle.decide(f[0].len() % 7 == 0)) };
        let wake_at = or_null(Some(idle.wake_at()).filter(|w| *w != NEVER));
        let offered = idle.calculation().is_some();
        said![answer, decided, format!("{:?}", idle.shown()), wake_at, offered, idle.offers_number_row()]
    })
}

fn hide_swipe(lines: &[&str]) -> Vec<String> {
    fields(lines, |f| {
        let pair = |s: &str| s.split(' ').map(|n| n.parse::<f32>().unwrap()).collect::<Vec<_>>();
        let (at, total, button) = (pair(f[2]), pair(f[3]), pair(f[4]));
        let flag = |i: usize| f[1].as_bytes()[i] == b'1';
        let e = Event {
            kind: match f[0] {
                "Down" => GestureType::Down,
                "Move" => GestureType::Move,
                _ => GestureType::Up,
            },
            consumed: false,
            x: at[0],
            y: at[1],
            count_x: 0,
            count_y: 0,
            total_x: total[0] as i32,
            total_y: total[1] as i32,
            cancelled: flag(0),
            swiped_y: false,
            swiped_x: false,
            count_cross_y: 0,
            tap_gone: false,
            last_finger: true,
        };
        let button = hide_swipe::Button {
            width: button[0] as i32,
            height: button[1] as i32,
            threshold_x: button[2],
            threshold_y: button[3],
        };
        let a = hide_swipe::of(&e, button, flag(1), flag(2));
        said![debug(a.does), or_null(a.turn.map(|t| (t + 0.0).to_bits() as i32)), hide_swipe::hides(&e)]
    })
}

fn clipboard_hint(lines: &[&str]) -> Vec<String> {
    fields(lines, |f| {
        let preview = |masked| idle_bar::clip_preview(f[0], masked);
        said![preview(false), preview(true), idle_bar::clip_recent(1000, 1000 + f[1].parse::<i64>().unwrap())]
    })
}

fn toolbar(lines: &[&str]) -> Vec<String> {
    let told = |all: &[Button]| all.iter().map(|b| b.key()).collect::<Vec<_>>().join(" ");
    fields(lines, |f| {
        let config = ToolbarConfig::parse(f[0]);
        let b: Vec<bool> = f[1].bytes().map(|b| b == b'1').collect();
        let layout = config.layout(&Situation {
            voice: b[0],
            trad_simp: b[1],
            one_handed: b[2],
            keyboards: b[3],
            handwriting: b[4],
            word_hint: b[5],
            full_width: b[6],
            punctuation: b[7],
            number_row: b[8],
            menu_hidden: b.get(9).copied().unwrap_or(false),
        });
        let px: Vec<i32> = f[2].split(' ').map(|n| n.parse().unwrap()).collect();
        let slots = layout.slots(px[0], px[1], px[2]);
        said![
            config.serialize(),
            told(&layout.toolbar),
            told(&layout.pinned),
            told(&layout.left),
            told(&layout.unavailable),
            slots.more_only,
            slots.menu,
            slots.addresses,
            slots.count,
            slots.cell_px,
            told(&slots.toolbar),
            told(&slots.overflow),
            config.clone().with_handwriting_pinned().serialize(),
            config.with_handwriting_offered().serialize(),
            toolbar::handwriting_never_offered(f[0], false),
            toolbar::handwriting_never_offered(f[0], true),
        ]
    })
}

fn bar_icons(lines: &[&str]) -> Vec<String> {
    let told = |i: &Icon| format!("{}:{:?}", i.name, i.fallback);
    fields(lines, |f| {
        let button = Button::ALL.into_iter().find(|b| b.key() == f[0]);
        let icons = match (button, f[0]) {
            (Some(b), _) => vec![bar_icons::of(b), bar_icons::toggled(b, true), bar_icons::toggled(b, false)],
            (_, "BAR") => bar_icons::bar(),
            (_, "PANELS") => bar_icons::panels(),
            (_, "MENU") => vec![bar_icons::menu(false), bar_icons::menu(true)],
            (_, name) => bar_icons::engine(name).into_iter().collect(),
        };
        said![icons.iter().map(told).collect::<Vec<_>>().join(" ")]
    })
}

fn word_hint(lines: &[&str]) -> Vec<String> {
    fields(lines, |f| {
        let stored = Some(f[2]).filter(|s| *s != "null");
        let offered = toolbar::word_hint_offered(f[0], f[1].parse().unwrap());
        said![offered, toolbar::word_hint_on(stored), toolbar::word_hint_flipped(stored)]
    })
}

fn calculation(lines: &[&str]) -> Vec<String> {
    fields(lines, |f| {
        let worked = calculation::of(&utf16(f[0]), f[1] == "1", None);
        let sum = worked.as_ref().map(|w| String::from_utf16(&w.sum).unwrap());
        said![or_null(worked.map(|w| w.result)), or_null(sum)]
    })
}

fn calculation_offer(lines: &[&str]) -> Vec<String> {
    fields(lines, |f| {
        let before = |n: usize| {
            let text = utf16(f[2]);
            Some(text[text.len().saturating_sub(n)..].to_vec())
        };
        let read =
            calculation::read(f[0].starts_with('1'), f[0].ends_with('1'), f[1].parse().unwrap(), before, || None);
        let mut offer = CalculationOffer::new(read.clone().unwrap_or_else(three), 5, false);
        let keeps = f[3].split(',').map(|at| {
            let (start, end) = at.split_once(' ').unwrap();
            offer.keeps(start.parse().unwrap(), end.parse().unwrap()).to_string()
        });
        let keeps = keeps.collect::<Vec<_>>().join(" ");
        let there = Some(f[4]).filter(|s| *s != "null").map(utf16);
        said![or_null(read.map(|r| r.result)), keeps, offer.still_there(there.as_deref())]
    })
}

fn decimal(lines: &[&str]) -> Vec<String> {
    let mut value = Decimal::one();
    fields(lines, |f| {
        let (op, by) = f[0].split_once(' ').unwrap_or((f[0], "0"));
        let n = Decimal::parse(by).unwrap();
        value = match op {
            "new" => n,
            "add" => value.add(&n, 34),
            "subtract" => value.add(&n.negated(), 34),
            "multiply" => value.multiply(&n, 34),
            "divide" if n.is_zero() => value.clone(),
            "divide" => value.divide(&n, 34),
            "power" => value.power(by.parse().unwrap(), 34),
            "percent" => value.clone().percent(),
            "negate" => value.clone().negated(),
            _ => value.add(&value.clone().negated(), 34),
        };
        if !(-6001..=5999).contains(&value.magnitude()) {
            value = Decimal::one();
        }
        vec![format!("{value:?}")]
    })
}
