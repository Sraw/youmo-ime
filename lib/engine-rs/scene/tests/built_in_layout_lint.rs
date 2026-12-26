//! Kotlin keys/BuiltInLayoutLintTest: the built-in layouts leave every key's long press, swipe and corner to its name.
mod common;
use common::{ok, src, test_data};
use youmo_scene::keys::{FUNCTION, KeyId};
use youmo_scene::layout::model::{Cell, Key, KeyAttrs, Part};
use youmo_scene::layout::reader;

const ADDRESS: [&str; 4] = ["slash", "at", "dot", "domain"];
// full, 乱序17, 九键, 14 and 18 键, 注音九键 and 大千, the number pad's digits, 笔画's 3×3, the function keys
const FORMS: [&str; 10] = ["full", "luan17", "t9", "g14", "g18", "zy9", "zyfull", "num", "stroke", FUNCTION];

// a key as a layout has it: its attributes over its row's and its file's defaults, its variants' each over those
struct Written {
    file: String,
    key: Key,
    attrs: KeyAttrs,
}

impl Written {
    fn all(&self) -> Vec<KeyAttrs> {
        std::iter::once(self.attrs.clone()).chain(self.key.variants.iter().map(|v| v.attrs.over(&self.attrs))).collect()
    }
    fn name(&self) -> Option<String> {
        self.all().into_iter().find_map(|a| a.shortcut)
    }
    fn place(&self) -> String {
        format!("{} {} (line {})", self.file, self.key.id, self.key.line)
    }
    fn role_in(&self, set: &[&str]) -> bool {
        self.attrs.role.as_deref().is_some_and(|r| set.contains(&r))
    }
    // a function key by its name (fn/comma types, yet is one); a key of none by its kind
    fn function(&self) -> bool {
        match self.name() {
            Some(n) => KeyId::of(&n).is_function(),
            None => self.attrs.kind.as_deref().is_some_and(|k| k != "letter"),
        }
    }
    fn address(&self) -> bool {
        self.name().is_none() && self.role_in(&ADDRESS)
    }
}

fn files() -> Vec<String> {
    let mut f: Vec<String> = std::fs::read_dir(src().join("commonMain/layouts"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".xml"))
        .collect();
    f.sort();
    f
}

fn keys() -> Vec<Written> {
    files()
        .into_iter()
        .flat_map(|file| {
            let text = test_data(&file);
            let (defaults, rows) = if text.contains("<fragment") {
                let f = ok(reader::fragment(&text));
                (f.defaults, f.rows)
            } else {
                let l = ok(reader::layout(&text));
                let rows = l
                    .parts
                    .into_iter()
                    .filter_map(|p| match p {
                        Part::Row(r) => Some(r),
                        Part::Include(_) => None,
                    })
                    .collect();
                (l.defaults, rows)
            };
            let mut out = Vec::new();
            for row in rows {
                for c in &row.cells {
                    if let Cell::Key(k) = c {
                        let attrs = k.attrs.over(&row.defaults.over(&defaults));
                        out.push(Written { file: file.clone(), key: k.clone(), attrs });
                    }
                }
            }
            out
        })
        .collect()
}

#[test]
fn every_built_in_layout_is_read() {
    // the boards and the fragment their bottom rows share: none missed by a reader that found nothing
    let read: Vec<String> = keys().into_iter().map(|k| k.file).collect();
    for f in ["qwerty.xml", "nine.xml", "k14.xml", "k18.xml", "grouped-bottom.xml", "zhuyin.xml"] {
        assert!(read.iter().any(|r| r == f), "{f}");
    }
    // and the engine ships every one of them
    let shipped: Vec<String> = youmo_scene::built_in::LAYOUTS.iter().map(|(n, _)| format!("{n}.xml")).collect();
    assert_eq!(files(), shipped);
}

#[test]
fn no_key_writes_a_swipe_nor_a_corner() {
    // a key's first is its long press's: the swipe types it, the corner draws it; a function key's marks are its
    // slots' commands, which a corner written would sit on
    let mut wrong = Vec::new();
    for k in keys() {
        for a in k.all() {
            if a.actions.iter().any(|(n, _)| n == "swipe-up") {
                wrong.push(format!("{}: swipe-up", k.place()));
            }
            if a.alt.is_some() {
                wrong.push(format!("{}: alt", k.place()));
            }
        }
    }
    assert_eq!(Vec::<String>::new(), wrong);
}

#[test]
fn a_function_key_writes_no_long_press_nor_swipe() {
    // its list, slots and action long press by its name alone, the same on every keyboard; an address key's own; the
    // number pad's 返回 held locks
    let mut wrong = Vec::new();
    for k in keys().into_iter().filter(|k| k.function()) {
        if k.key.popup.is_some() && !k.address() {
            wrong.push(format!("{}: <popup>", k.place()));
        }
        let action = |a: &KeyAttrs, n: &str| a.actions.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
        let locks = k.attrs.role.as_deref() == Some("back")
            && k.all().iter().all(|a| action(a, "long-press").is_none_or(|v| v == "panel-lock"));
        for a in k.all() {
            for n in ["long-press", "swipe-up"] {
                if action(&a, n).is_some() && !(locks && n == "long-press") {
                    wrong.push(format!("{}: {n}", k.place()));
                }
            }
        }
    }
    assert_eq!(Vec::<String>::new(), wrong);
}

// a table's ; and *, and 注音's keys: a zhuyin face has no room for a corner
fn mark_off_kept(k: &Written) -> bool {
    k.role_in(&["semicolon", "star"]) || nine_code(k) || ["zhuyin.xml", "zhuyin-nine.xml"].contains(&k.file.as_str())
}

// the keys out of the keys' model: a panel's own way about, 手写's 注, a table's 拼 lookup, the bar's number row, the
// number pad's operators and marks (the wide screen's pad's too), its side columns' marks, 表情搜索's letters, 展开候选's filters;
// a table's ; and *
fn unnamed_kept(k: &Written) -> bool {
    k.address()
        || k.file == "number-row.xml"
        || k.file == "emoji-search.xml"
        || k.file == "wide-columns.xml"
        || k.file == "expanded-bottom.xml"
        || k.role_in(&["back", "lock", "reading", "lookup", "lookup-on"])
        || ["search", "emoji", "emoticon", "page-up", "page-down"].contains(&k.key.id.as_str())
        || ((k.file == "number.xml" || k.file == "wide-pad.xml") && !k.key.id.chars().any(char::is_alphanumeric))
        || k.role_in(&["semicolon", "star"])
        || nine_code(k)
}

// 二笔's on the nine keys: codes, no punctuation keys
fn nine_code(k: &Written) -> bool {
    k.file == "nine.xml" && k.role_in(&["comma", "period"])
}

#[test]
fn only_an_address_key_draws_no_mark() {
    let wrong: Vec<String> = keys()
        .iter()
        .filter(|k| k.all().iter().any(|a| a.mark == Some(false)) && !k.address() && !mark_off_kept(k))
        .map(Written::place)
        .collect();
    assert_eq!(Vec::<String>::new(), wrong);
}

#[test]
fn every_key_of_the_model_has_a_name() {
    let wrong: Vec<String> =
        keys().iter().filter(|k| k.name().is_none() && !unnamed_kept(k)).map(Written::place).collect();
    assert_eq!(Vec::<String>::new(), wrong);
}

#[test]
fn every_name_is_one_key_id_knows() {
    let mut wrong = Vec::new();
    for k in keys() {
        for a in k.all() {
            if let Some(s) = a.shortcut {
                let id = KeyId::of(&s);
                if !FORMS.contains(&id.form()) || id.key().is_empty() {
                    wrong.push(format!("{}: {}", k.place(), id.name()));
                }
            }
        }
    }
    assert_eq!(Vec::<String>::new(), wrong);
}

// a user's layout of a new built-in's id is drawn no more and its backup not restored: a user's id has no `_`
#[test]
fn a_new_built_in_layout_is_named_as_no_users_may_be() {
    const SHIPPED: [&str; 19] = [
        "emoji",
        "emoji-search",
        "emoticon",
        "expanded-bottom",
        "expanded-side",
        "grouped-bottom",
        "k14",
        "k18",
        "luan17",
        "nine",
        "number",
        "number-row",
        "qwerty",
        "stroke",
        "symbols",
        "wide-columns",
        "wide-pad",
        "zhuyin",
        "zhuyin-nine",
    ];
    let taken: Vec<_> = files()
        .into_iter()
        .map(|f| f.trim_end_matches(".xml").to_string())
        .filter(|id| !id.contains('_') && !SHIPPED.contains(&id.as_str()))
        .collect();
    assert_eq!(taken, Vec::<String>::new(), "write its id with a `_`");
}
