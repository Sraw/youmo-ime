//! Which keyboard shows and what its keys mean in a field as Kotlin's ime-core has it (parity/keys/): half-typed input, switches, the number keyboard that stays, 连按 and Shift, each input
//! method's keyboards, and a hardware keyboard's shortcuts, whose jobs run late.

#[path = "keys/choices.rs"]
mod choices;
mod keys;

use std::collections::VecDeque;

use choices::{choice, chosen, constant, keyboard, list, named};
use keys::{or_null, said, same};
use youmo_board::auto_caps::{AutoCaps, Caps, NineKeyShift};
use youmo_board::field::{EditorTraits, NumberKind};
use youmo_board::field_track::{Field, FieldTrack};
use youmo_board::hardware_keys::{HardwareKeys, Switching, TakenKey};
use youmo_board::hardware_shortcuts::{Action, Key, Press};
use youmo_board::im_keyboards::{self, CustomChoice, ImKeyboard, SLOTS};
use youmo_board::keyboard_names;
use youmo_board::layout_switch::{LayoutSwitch, LettersLayout, Target};
use youmo_board::letter_keys::{self, AddressKeys, semicolon_key, shift_separates};
use youmo_board::multi_tap::MultiTap;
use youmo_board::number_pad::{FieldPad, NumberPad};
use youmo_board::panel_layouts::{self, Panel};
use youmo_board::pending_input::{resolve, types_as_is};
use youmo_board::sticky_numbers::StickyNumbers;
use youmo_engine::runtime::im;

#[test]
fn key_policies_as_kotlin() {
    same("key-policies", |f| {
        let b = |i: usize| f[i] == "1";
        match f[0] {
            "resolve" => vec![format!("{:?}", resolve(f[1], b(2), b(3)))],
            "as-is" => said![types_as_is(f[1], b(2), |_| b(3))],
            "separator" => said![shift_separates(f[1], f[2], b(3), ""), letter_keys::SEPARATOR],
            "semicolon" => said![semicolon_key(f[1], f[2])],
            "address" => {
                vec![constant(AddressKeys::of(&EditorTraits { is_uri: b(1), is_email: b(2), ..Default::default() }))]
            }
            "spells" => said![im_keyboards::spells_words(b(1), b(2), b(3) || b(4))],
            "name" => said![
                keyboard_names::base(f[1]),
                or_null(keyboard_names::custom(f[1])),
                keyboard_names::same_layout(f[1], f[2]),
                keyboard_names::stale(f[1], f[2]),
                or_null(NumberPad::shown_by(f[1]).map(constant)),
            ],
            _ => {
                let kind = match f[1] {
                    "DATETIME" => Some(NumberKind::DateTime),
                    name => named(&[NumberKind::Number, NumberKind::Phone], name),
                };
                let pad = NumberPad::of(kind).map(|p| format!("{} {} {}", p.id(), p.list(), p.layout()));
                said![or_null(pad), format!("[{}]", NumberPad::ALL.map(NumberPad::layout).join(", "))]
            }
        }
    });
}

fn choice_or_none(s: &str) -> Option<CustomChoice> {
    (!s.is_empty()).then(|| choice(s))
}

fn target(t: &Target) -> String {
    match t {
        Target::Keyboard(name) => name.clone(),
        other => format!("-{other:?}"),
    }
}

#[test]
fn layout_switch_as_kotlin() {
    let afresh = || {
        LettersLayout::new(LayoutSwitch {
            keyboards: ["Text", "Number", "Editing"].map(String::from).to_vec(),
            text_keyboard: "Text".into(),
            symbol_picker: "Symbol".into(),
        })
    };
    let (mut pad, mut letters) = (FieldPad::default(), afresh());
    same("layout-switch", |f| {
        match f[0] {
            "afresh" => (pad, letters) = (FieldPad::default(), afresh()),
            "field" => pad.field = (f[1] == "1").then_some(NumberPad::Full),
            "numbers" => pad.numbers = choice_or_none(f[1]),
            "im" => return said![or_null(letters.input_method_changed(f[1], f[2])), letters.letters()],
            "shown" => {
                return said![
                    target(&pad.shown(Target::Keyboard(f[1].into()), f[2])),
                    target(&pad.shown(Target::Unchanged, f[2])),
                    pad.known(f[2]),
                ];
            }
            _ => {
                let outcome = letters.switch_to(f[1], f[2], pad.known(f[3]), f[4] == "1");
                let switched = target(&outcome.target);
                return said![switched, or_null(outcome.remember), target(&pad.shown(outcome.target, f[3]))];
            }
        }
        said![""]
    });
}

// @Uat("PAN-43")
#[test]
fn sticky_numbers_as_kotlin() {
    let (mut sticky, mut track) = (StickyNumbers::default(), FieldTrack::default());
    same("sticky-numbers", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let b = |i: usize| op[i] == "1";
        let s = |i: usize| Some(op[i].to_owned()).filter(|s| s != "null");
        let mut kept = None;
        match op[0] {
            "afresh" => {
                (sticky, track) = Default::default();
                return said![""];
            }
            "start" => {
                let (id, input_type) = (op[4].parse().unwrap(), op[5].parse().unwrap());
                let field = Field { package: s(3), id, input_type, name: s(6), hint: s(7) };
                let stays = sticky.field_started(b(1), b(2), field.clone(), b(8), b(9));
                kept = Some(format!("{stays} {}", track.started(field, b(8), b(9))));
            }
            "shown" => sticky.shown(b(1), b(2)),
            "hidden" => sticky.hidden(),
            _ => sticky.toggle_lock(),
        }
        said![or_null(kept), format!("{:?}", sticky.mode()), sticky.locked()]
    });
}

#[test]
fn nine_typing_as_kotlin() {
    let (mut taps, mut clock) = (MultiTap::new(0), 0);
    let (mut shift, mut auto_caps) = (NineKeyShift::default(), AutoCaps::default());
    same("nine-typing", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let letters = || op[2].encode_utf16().collect::<Vec<_>>();
        let key = || u16::from(op[1].as_bytes()[0]);
        let letter = |l: Option<u16>| l.map(|l| String::from_utf16(&[l]).unwrap());
        let mut answer = String::new();
        match op[0] {
            "afresh" => {
                (taps, clock) = (MultiTap::new(0), 0);
                (shift, auto_caps) = Default::default();
                return said![""];
            }
            "new" => taps = MultiTap::new(op[1].parse().unwrap()),
            "reset" => taps.reset(),
            "press" => {
                clock += op[3].parse::<i64>().unwrap();
                let l = letter(taps.press(key(), &letters(), clock));
                if taps.marks.is_empty() {
                    taps.marks = vec![op[2].into()];
                }
                taps.typed += l.as_deref().unwrap_or(op[1]);
                answer = or_null(l);
            }
            "peek" => answer = or_null(letter(taps.peek(key(), &letters(), clock + op[3].parse::<i64>().unwrap()))),
            "shift" => shift.pressed(op[1] == "1"),
            "auto" => answer = shift.auto(op[1] == "1").to_string(),
            "caps" => {
                let caps = named(&[Caps::None, Caps::Once, Caps::Lock], op[1]).unwrap();
                answer = constant(auto_caps.next(caps, op[2] == "1"));
            }
            "changed" => auto_caps.changed(),
            "typed" => answer = shift.typed().to_string(),
            _ => shift.reset(),
        }
        let marks: Vec<&str> = taps.marks.iter().map(String::as_str).collect();
        said![answer, taps.typed, marks.join(", "), constant(shift.caps()), shift.upper()]
    });
}

#[test]
fn panel_layouts_as_kotlin() {
    same("panel-layouts", |f| {
        let mut chosen = vec![(Panel::Number, f[2].to_owned()), (Panel::Symbols, f[3].to_owned())];
        if f[4] == "1" {
            chosen.reverse();
        } else if f[3].len() % 2 == 1 {
            chosen.remove(0);
        }
        let custom = choice_or_none(f[5]);
        let custom = custom.as_ref();
        let mut listed: Vec<(String, Option<Panel>)> = Vec::new();
        for (id, panel) in list(f[6], ',').iter().map(|l| l.split_once(' ').unwrap()) {
            youmo_scene::kt::oput(&mut listed, id.into(), named(&Panel::ALL, panel));
        }
        let family = Some(f[0]).filter(|f| *f != "null");
        let mut out = said![
            or_null(Panel::of(family).map(constant)),
            panel_layouts::used_by(&chosen, f[1]).into_iter().map(constant).collect::<Vec<_>>().join(", "),
            or_null(panel_layouts::listed_under(family, f[1], &chosen).map(constant)),
            panel_layouts::draws(custom, NumberPad::Full),
        ];
        for panel in Panel::ALL {
            out.extend(said![
                or_null(panel_layouts::drawn(panel, custom).map(|c| &c.id)),
                panel_layouts::unread(panel, f[2], custom),
                panel_layouts::missing(panel, &chosen, &listed),
            ]);
        }
        out
    });
}

#[test]
fn im_keyboards_as_kotlin() {
    same("im-keyboards", |f| {
        let (im, scheme, password) = (f[0], f[1], f[2] == "1");
        let kinds: Vec<ImKeyboard> = f[3].split(' ').map(keyboard).collect();
        let look = choice(f[5]);
        let all: Vec<CustomChoice> = f[6..].iter().map(|s| choice(s)).collect();
        let chosen = chosen(f[3], f[4], &all);
        let ids = |c: Vec<&CustomChoice>| c.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", ");
        let kept = |k: Option<ImKeyboard>| or_null(k.map(constant));
        let slots = |back: Vec<(&str, ImKeyboard)>| {
            back.into_iter().map(|(slot, k)| format!("{slot}={}", constant(k))).collect::<Vec<_>>().join(", ")
        };
        let shown = im_keyboards::shown(im, &chosen, scheme, password);
        let typed = im_keyboards::typed_with(im, &chosen, scheme);
        said![
            if im::is_table(im) { im_keyboards::TABLE } else { im },
            constant(chosen.of(im)),
            or_null(chosen.layout_of(im)),
            im_keyboards::choices(im, scheme).iter().map(constant).collect::<Vec<_>>().join(", "),
            ids(all.iter().filter(|c| im_keyboards::usable(im, c, scheme)).collect()),
            im_keyboards::offers(im, scheme, &all),
            kept(im_keyboards::grouped_as(&look)),
            constant(im_keyboards::base_of(Some(&look))),
            constant(im_keyboards::effective(im, kinds[0], scheme, Some(&look))),
            constant(im_keyboards::effective(im, kinds[1], scheme, None)),
            kept(im_keyboards::fallback(im, kinds[0], scheme, Some(&look))),
            kept(im_keyboards::fallback(im, kinds[1], scheme, None)),
            slots(im_keyboards::after_delete(&chosen, &look.id, Some(&look), scheme)),
            slots(im_keyboards::after_replace(&chosen, &look.id, &look, scheme)),
            im_keyboards::used_by(&chosen, &look.id).join(", "),
            ids(im_keyboards::in_use(&chosen, scheme)),
            im_keyboards::usable_by(&look, scheme).join(", "),
            SLOTS.map(|s| kept(im_keyboards::ticked(&chosen, s, &look, password, scheme))).join(", "),
            format!("{} {}", constant(shown.layout), or_null(shown.custom.map(|c| &c.id))),
            constant(shown.layout),
            format!(
                "{} {} {}",
                constant(typed.layout),
                typed.scheme.is_some_and(|s| s == scheme),
                or_null(typed.groups.map(|g| g.join("/")))
            ),
        ]
    });
}

enum Job {
    Switch(Action),
    Changed(String),
    See,
}

/// The platform's side: what applies, the host and the jobs on their way to it.
struct Platform {
    keys: HardwareKeys,
    switching: Switching,
    taken: TakenKey,
    posted: VecDeque<Job>,
    applies: bool,
    current: String,
    enabled: Vec<String>,
    clock: i64,
}

impl Platform {
    fn new() -> Self {
        let keys = HardwareKeys::default();
        Self {
            switching: keys.switching(),
            keys,
            taken: TakenKey::default(),
            posted: VecDeque::new(),
            applies: true,
            current: im::PINYIN.into(),
            enabled: Vec::new(),
            clock: 0,
        }
    }

    fn run(&mut self) -> Option<String> {
        match self.posted.pop_front()? {
            Job::Switch(action) => {
                let to = self.switching.switch(action, &self.current, &self.enabled)?.to_owned();
                let from = std::mem::replace(&mut self.current, to);
                return Some(format!("{} {from} {}", constant(action), self.current));
            }
            Job::Changed(im) => self.switching.input_method_changed(&im, &self.current, &self.enabled),
            Job::See => self.switching.see(&self.current, &self.enabled),
        }
        None
    }
}

#[test]
fn hardware_keys_as_kotlin() {
    let mut p = Platform::new();
    same("hardware-keys", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let b = |i: usize| op[i] == "1";
        let n = |i: usize| op[i].parse::<i32>().unwrap();
        let key = || named(&[Key::Shift, Key::Ctrl, Key::Space, Key::Other], op[1]).unwrap();
        let (mut answer, mut activated) = (String::new(), None);
        match op[0] {
            "afresh" => {
                p = Platform::new();
                return said![""];
            }
            "down" | "up" => {
                p.clock += i64::from(n(op.len() - 1));
                let decision = if op[0] == "down" {
                    let press =
                        Press { key: key(), ctrl: b(2), shift: b(3), others: b(4), repeat: b(5), time_ms: p.clock };
                    p.keys.down(press, p.applies)
                } else {
                    p.keys.up(key(), p.clock, p.applies)
                };
                p.posted.extend(decision.action.map(Job::Switch));
                answer = decision.consumed.to_string();
            }
            "take" => answer = p.taken.down(n(1), b(2), || b(3)).to_string(),
            "release" => answer = p.taken.up(n(1)).to_string(),
            "applies" => p.applies = b(1) && b(2),
            "enabled" => p.enabled = op[1..].iter().map(|s| s.to_string()).collect(),
            "current" => p.current = op[1].into(),
            "im" => {
                p.current = op[1].into();
                p.posted.push_back(Job::Changed(op[1].into()));
            }
            "field" => p.posted.push_back(Job::See),
            _ => activated = p.run(),
        }
        said![answer, p.posted.len(), or_null(activated)]
    });
}
