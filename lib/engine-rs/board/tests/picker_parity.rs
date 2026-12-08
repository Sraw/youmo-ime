//! The emoji and symbol panels, and an emoji's skin tones, as Kotlin's ime-core has them (parity/panels/, written by
//! ime-eval's PickerParityTest).

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use choices::constant;
use keys::{or_null, said, same};
use youmo_board::emoji_tones;
use youmo_board::picker::{self, EmojiSearchQuery, PickerSections, RecentItems, SymbolPanel};

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().ok().unwrap()
}

#[test]
fn search_as_kotlin() {
    let mut query = EmojiSearchQuery::default();
    same("panels/emoji-search", |f| {
        let said = match f[0] {
            "clearAll" => Some(query.clear_all()),
            "restore" => Some(query.restore()),
            "new" | "clear" => {
                query.clear();
                None
            }
            op => Some(match op.split_once(' ').unwrap() {
                ("type", letters) => query.type_letters(letters),
                (_, repeat) => query.backspace(repeat == "1"),
            }),
        };
        said![said.map(constant).unwrap_or_default(), query.text()]
    });
}

#[test]
fn panels_as_kotlin() {
    same("panels/picker-sections", |f| {
        let counts = f[0].split(' ').filter(|n| !n.is_empty()).enumerate();
        let lists: Vec<Vec<String>> =
            counts.map(|(i, n)| (0..num(n)).map(|k: i32| format!("{i}.{k}")).collect()).collect();
        let s = PickerSections::new(&lists, f[1].parse().ok());
        let row = |r: &picker::PickerRow| match &r.text {
            None => format!("#{}", r.category),
            Some(text) => format!("{text}:{}", r.category),
        };
        let rows: Vec<String> = s.rows.iter().map(row).collect();
        let starts: Vec<String> = s.starts.iter().map(usize::to_string).collect();
        said![rows.join(" "), starts.join(" "), s.category_at(num(f[2]))]
    });
    let empty = || RecentItems::new(3, vec![], &[]);
    let mut recent = empty();
    same("panels/picker-recent", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let said = match op[0] {
            "load" => {
                let at: Vec<i64> = op[3].split(',').filter(|t| !t.is_empty()).map(num).collect();
                recent = RecentItems::new(num(op[1]), op[2].chars().map(String::from).collect(), &at);
                None
            }
            "clear" => Some(recent.clear_since(num(op[1]))),
            "use" => Some(recent.use_item(op[1], num(op[2]), op[3] == "1")),
            _ => {
                recent = empty();
                None
            }
        };
        let stored: Vec<String> = recent.stored().iter().map(|(text, at)| format!("{text}{at}")).collect();
        let said = said.map(|s| s.to_string()).unwrap_or_default();
        said![said, stored.join(" "), recent.shown(true).concat(), recent.shown(false).len()]
    });
    let mut panel = SymbolPanel::new(5, 1, None);
    same("panels/symbol-panel", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        match op[0] {
            "open" => panel.open(op[1] == "1"),
            "select" => panel.select(num(op[1])),
            "made" => panel = SymbolPanel::new(5, num(op[1]), op[2].parse().ok()),
            _ => panel = SymbolPanel::new(5, 1, None),
        }
        said![panel.selected()]
    });
    same("panels/picker-long-press", |f| said![or_null(picker::long_press(f[0]).map(|l| l.join(" ")))]);
}

#[test]
fn tones_as_kotlin() {
    same("panels/emoji-tones", |f| {
        let (tone, of) = (num(f[1]), num::<u32>(f[2]));
        let valid = |e: &str| e.chars().map(u32::from).sum::<u32>() % of != 1;
        let others = emoji_tones::others(f[0], tone, valid).map(|o| o.join(" "));
        said![emoji_tones::preferred(f[0], tone, valid), or_null(others)]
    });
}
