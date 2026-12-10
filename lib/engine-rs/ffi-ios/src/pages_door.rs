//! What the app's settings pages take from the shared rules beyond the table: the rows that write a level into several
//! settings (Android's `ManagedPreferenceUi.Levels`), and the toolbar's order (ToolbarButtonsFragment).

use crate::settings_door::SettingValue;
use std::collections::HashMap;
use youmo_board::keyboard_sizes::{self, nearest};
use youmo_board::toolbar::{Button, Item, ToolbarConfig};
use youmo_settings::schema::{Value, schema};

struct Levels {
    keys: &'static [(&'static str, i64)],
    levels: Vec<Vec<i64>>,
    /// The 跟随主题 switch shown as the list's first, and its default.
    follow: Option<&'static str>,
}

// each the Android row's keys and levels (AppPrefs, ThemePrefs), in its list's order
fn levels(row: &str) -> Option<Levels> {
    let rows = |l: &[&[i64]]| l.iter().map(|l| l.to_vec()).collect();
    Some(match row {
        "keyboard_long_press_delay_level" => Levels {
            keys: &[("keyboard_long_press_delay", 300)],
            levels: rows(&[&[200], &[300], &[450]]),
            follow: None,
        },
        "keyboard_height_level" => Levels {
            keys: &[("keyboard_height_percent", 30), ("keyboard_height_percent_landscape", 49)],
            levels: keyboard_sizes::LEVELS.iter().map(|l| l.iter().map(|&n| i64::from(n)).collect()).collect(),
            follow: Some("keyboard_height_follow_theme"),
        },
        "keyboard_side_padding_level" => Levels {
            keys: &[("keyboard_side_padding", 0), ("keyboard_side_padding_landscape", 0)],
            levels: rows(&[&[0, 0], &[8, 48], &[24, 120]]),
            follow: Some("keyboard_side_padding_follow_theme"),
        },
        // no 贴底: below an iOS keyboard is the system's, no navigation bar's room to give back; picking one clears a
        // backup's
        "keyboard_bottom_padding_level" => Levels {
            keys: &[
                ("keyboard_bottom_padding", 0),
                ("keyboard_bottom_padding_landscape", 0),
                ("keyboard_bottom_flush", 0),
            ],
            levels: rows(&[&[0, 0, 0], &[8, 4, 0], &[20, 12, 0]]),
            follow: Some("keyboard_bottom_padding_follow_theme"),
        },
        "vibration_strength_level" => Levels {
            keys: &[
                ("button_vibration_press_milliseconds", 0),
                ("button_vibration_long_press_milliseconds", 0),
                ("button_vibration_press_amplitude", 0),
                ("button_vibration_long_press_amplitude", 0),
            ],
            levels: rows(&[&[0, 0, 0, 0], &[10, 20, 60, 90], &[20, 30, 128, 160], &[35, 45, 220, 255]]),
            follow: None,
        },
        _ => return None,
    })
}

fn nearest_of(held: &[i64], levels: &[Vec<i64>]) -> usize {
    let n = |v: i64| i32::try_from(v).unwrap_or(if v < 0 { i32::MIN } else { i32::MAX });
    fn of<const N: usize>(held: &[i64], levels: &[Vec<i64>], n: impl Fn(i64) -> i32) -> usize {
        let a = |v: &[i64]| std::array::from_fn::<i32, N, _>(|k| n(v[k]));
        nearest(a(held), &levels.iter().map(|l| a(l)).collect::<Vec<_>>())
    }
    match held.len() {
        1 => of::<1>(held, levels, n),
        2 => of::<2>(held, levels, n),
        3 => of::<3>(held, levels, n),
        4 => of::<4>(held, levels, n),
        _ => unreachable!("rows of one to four settings"),
    }
}

/// A level row as it is now: [index] the one shown (0 is 跟随主题 where the row has it); greyed or hidden as the table says.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LevelShown {
    pub index: u32,
    pub enabled: bool,
    pub shown: bool,
}

/// A setting a pick writes; [value] none: removed, back to its default.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LevelWrite {
    pub key: String,
    pub value: Option<SettingValue>,
}

/// None where [row] is no level row. A level is stored nowhere: the one nearest what is [stored] is shown, so a value
/// set otherwise stays till one is picked.
#[uniffi::export]
pub fn level_shown(row: String, stored: HashMap<String, SettingValue>) -> Option<LevelShown> {
    let l = levels(&row)?;
    let defs = schema();
    let def = defs.iter().find(|d| d.key == row)?;
    let read = |key: &str| -> Option<Value> {
        let d = defs.iter().find(|d| d.key == key)?;
        stored.get(key).and_then(|v| d.kind.accept(&v.value())).or_else(|| d.default.clone())
    };
    let int = |key: &str, default: i64| match read(key) {
        Some(Value::Int(n)) => n,
        _ => default,
    };
    let following = l.follow.is_some_and(|f| read(f) != Some(Value::Bool(false)));
    let index = if following {
        0
    } else {
        let held: Vec<i64> = l.keys.iter().map(|(k, d)| int(k, *d)).collect();
        u32::from(l.follow.is_some()) + nearest_of(&held, &l.levels) as u32
    };
    let holds = |c: &Option<youmo_settings::schema::Cond>| c.as_ref().is_none_or(|c| c.holds(&read, &|_| false));
    Some(LevelShown { index, enabled: holds(&def.enabled_when), shown: holds(&def.shown_when) })
}

/// What picking [index] of [row]'s list writes, in one go; empty for none of it.
#[uniffi::export]
pub fn level_picked(row: String, index: u32) -> Vec<LevelWrite> {
    let Some(l) = levels(&row) else { return vec![] };
    let write = |key: &str, value| LevelWrite { key: key.into(), value };
    if let (Some(f), 0) = (l.follow, index) {
        let mut out = vec![write(f, Some(SettingValue::Bool { on: true }))];
        out.extend(l.keys.iter().map(|(k, _)| write(k, None)));
        return out;
    }
    let Some(level) = l.levels.get((index - u32::from(l.follow.is_some())) as usize) else { return vec![] };
    let mut out: Vec<LevelWrite> =
        l.follow.map(|f| write(f, Some(SettingValue::Bool { on: false }))).into_iter().collect();
    out.extend(l.keys.iter().zip(level).map(|((k, _), n)| write(k, Some(SettingValue::Int { number: *n }))));
    out
}

/// A line of 工具栏按钮: a button by its key, or "" for the divider, after which they stay at the bar's right.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ToolbarRow {
    pub key: String,
    pub shown: bool,
}

/// The buttons of [stored] that this keyboard [works] with, in order, the divider between.
#[uniffi::export]
pub fn toolbar_rows(stored: String, works: Vec<String>) -> Vec<ToolbarRow> {
    let c = ToolbarConfig::parse(&stored);
    let of = |items: &[Item]| -> Vec<ToolbarRow> {
        let mine = items.iter().filter(|i| works.iter().any(|w| w == i.button.key()));
        mine.map(|i| ToolbarRow { key: i.button.key().into(), shown: i.shown }).collect()
    };
    [of(&c.toolbar), vec![ToolbarRow { key: String::new(), shown: true }], of(&c.pinned)].concat()
}

/// [stored] with this keyboard's buttons as [rows] has them; the others keep their places, each after the working
/// buttons it had before it, so another phone's arrangement comes back whole.
#[uniffi::export]
pub fn toolbar_arranged(stored: String, works: Vec<String>, rows: Vec<ToolbarRow>) -> String {
    let c = ToolbarConfig::parse(&stored);
    let button = |key: &str| Button::ALL.into_iter().find(|b| b.key() == key);
    let divider = rows.iter().position(|r| r.key.is_empty()).unwrap_or(rows.len());
    let (before, after) = rows.split_at(divider);
    let side = |items: Vec<Item>, rows: &[ToolbarRow]| -> Vec<Item> {
        let mut mine = rows
            .iter()
            .filter_map(|r| Some(Item { button: button(&r.key)?, shown: r.shown }))
            .collect::<Vec<_>>()
            .into_iter();
        let works = |i: &Item| works.iter().any(|w| w == i.button.key());
        let mut out: Vec<Item> =
            items.into_iter().filter_map(|i| if works(&i) { mine.next() } else { Some(i) }).collect();
        out.extend(mine);
        out
    };
    let toolbar = side(c.toolbar, before);
    let pinned = side(c.pinned, after.get(1..).unwrap_or(&[]));
    ToolbarConfig { toolbar, pinned }.serialize()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(n: i64) -> SettingValue {
        SettingValue::Int { number: n }
    }

    fn shown(row: &str, stored: &[(&str, SettingValue)]) -> u32 {
        let stored = stored.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        level_shown(row.into(), stored).unwrap().index
    }

    #[test]
    fn a_level_row_shows_the_nearest_or_following() {
        assert_eq!(shown("keyboard_height_level", &[]), 0, "following the theme by default");
        let off = ("keyboard_height_follow_theme", SettingValue::Bool { on: false });
        assert_eq!(shown("keyboard_height_level", std::slice::from_ref(&off)), 3, "标准 at the defaults");
        let low = [off, ("keyboard_height_percent", int(23)), ("keyboard_height_percent_landscape", int(38))];
        assert_eq!(shown("keyboard_height_level", &low), 1, "an old 23% / 38% is 紧凑");
        assert_eq!(shown("keyboard_long_press_delay_level", &[("keyboard_long_press_delay", int(420))]), 2);
        assert_eq!(shown("keyboard_long_press_delay_level", &[]), 1);
        assert_eq!(level_shown("PageSize".into(), HashMap::new()), None);
    }

    #[test]
    fn vibration_strength_is_greyed_while_vibration_is_off() {
        let off = HashMap::from([("haptic_on_keypress".to_string(), SettingValue::Text { text: "Disabled".into() })]);
        assert!(!level_shown("vibration_strength_level".into(), off).unwrap().enabled);
        let strong = HashMap::from([("button_vibration_long_press_amplitude".to_string(), int(250))]);
        let s = level_shown("vibration_strength_level".into(), strong).unwrap();
        assert!(s.enabled && s.index == 0, "one number near none of the others: still 系统默认");
    }

    #[test]
    fn a_pick_writes_the_levels_numbers_or_follows_with_them_removed() {
        let w = level_picked("keyboard_side_padding_level".into(), 2);
        assert_eq!(
            w[0],
            LevelWrite {
                key: "keyboard_side_padding_follow_theme".into(),
                value: Some(SettingValue::Bool { on: false })
            }
        );
        assert_eq!(
            w[1..],
            [
                LevelWrite { key: "keyboard_side_padding".into(), value: Some(int(8)) },
                LevelWrite { key: "keyboard_side_padding_landscape".into(), value: Some(int(48)) },
            ]
        );
        let f = level_picked("keyboard_side_padding_level".into(), 0);
        assert_eq!(f.len(), 3);
        assert!(f[1..].iter().all(|w| w.value.is_none()));
        let bottom = level_picked("keyboard_bottom_padding_level".into(), 1);
        assert_eq!(bottom.last(), Some(&LevelWrite { key: "keyboard_bottom_flush".into(), value: Some(int(0)) }));
        assert!(level_picked("vibration_strength_level".into(), 9).is_empty());
        assert_eq!(level_picked("vibration_strength_level".into(), 3).len(), 4);
    }

    #[test]
    fn the_toolbar_page_moves_this_keyboards_buttons_and_keeps_the_others() {
        let works: Vec<String> = ["clipboard", "quick_input", "emoji", "hide"].map(String::from).to_vec();
        let rows = toolbar_rows(String::new(), works.clone());
        let keys: Vec<&str> = rows.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["clipboard", "quick_input", "", "emoji", "hide"]);
        assert!(!rows[1].shown, "快速输入 comes hidden");
        let mut moved = rows.clone();
        moved.swap(0, 1);
        moved[0].shown = true;
        let stored = toolbar_arranged(String::new(), works.clone(), moved.clone());
        assert_eq!(toolbar_rows(stored.clone(), works.clone()), moved);
        let all = ToolbarConfig::parse(&stored);
        let keys: Vec<&str> = all.toolbar.iter().map(|i| i.button.key()).take(5).collect();
        assert_eq!(keys, ["undo", "redo", "cursor_move", "quick_input", "clipboard"], "the others where they were");
        assert_eq!(
            all.pinned.iter().map(|i| i.button.key()).collect::<Vec<_>>(),
            ["emoji", "handwriting", "voice", "hide"]
        );
        let across = toolbar_arranged(
            stored,
            works.clone(),
            vec![ToolbarRow { key: String::new(), shown: true }, ToolbarRow { key: "clipboard".into(), shown: true }],
        );
        let c = ToolbarConfig::parse(&across);
        assert!(c.pinned.iter().any(|i| i.button == Button::Clipboard), "moved past the divider: {across}");
    }
}
