//! Made-up user layouts and what each input method chose (ime-eval's ChoiceParity at the tag v0.7.3).

use youmo_board::im_keyboards::{Chosen, CustomChoice, ImKeyboard, TABLE};
use youmo_engine::runtime::im;

pub fn list(s: &str, by: char) -> Vec<String> {
    s.split(by).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// `NineKeys` as Kotlin's `NINE_KEYS`.
pub fn constant(name: impl std::fmt::Debug) -> String {
    let mut out = String::new();
    for c in format!("{name:?}").chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

pub fn named<T: Copy + std::fmt::Debug>(all: &[T], name: &str) -> Option<T> {
    all.iter().copied().find(|t| constant(t) == name)
}

/// id|family|base|groups|drawn|every table's keys|stamp|pads.
pub fn choice(s: &str) -> CustomChoice {
    let p: Vec<&str> = s.split('|').collect();
    CustomChoice {
        id: p[0].into(),
        name: String::new(),
        family: p[1].into(),
        based_on: Some(p[2].to_owned()).filter(|b| !b.is_empty()),
        groups: list(p[3], ','),
        drawn: p[4] == "1",
        table_keys: if p[5] == "1" { "abcdefghijklmnopqrstuvwxyz;,.".into() } else { String::new() },
        stamp: p[6].into(),
        pads: list(p[7], ','),
    }
}

pub fn keyboard(name: &str) -> ImKeyboard {
    use ImKeyboard::{Custom, Full, NineKeys, ZhuyinFull, ZhuyinNine};
    match name {
        "KEYS18" => ImKeyboard::Keys18,
        "KEYS14" => ImKeyboard::Keys14,
        _ => named(&[Full, NineKeys, ZhuyinNine, ZhuyinFull, Custom], name).unwrap(),
    }
}

/// What the four chose, and their layouts.
pub fn chosen(kinds: &str, layouts: &str, all: &[CustomChoice]) -> Chosen {
    let kinds: Vec<ImKeyboard> = kinds.split(' ').map(keyboard).collect();
    let slots = [im::PINYIN, im::SHUANGPIN, im::ENGLISH, TABLE];
    let layouts = slots.into_iter().zip(layouts.split(' ')).filter(|l| l.1 != "-");
    Chosen {
        tables: Vec::new(),
        pinyin: kinds[0],
        shuangpin: kinds[1],
        english: kinds[2],
        table: kinds[3],
        layouts: layouts.map(|(slot, id)| (slot.into(), id.into())).collect(),
        customs: all.iter().map(|c| (c.id.clone(), c.clone())).collect(),
    }
}
