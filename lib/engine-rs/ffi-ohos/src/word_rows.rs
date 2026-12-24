// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The word page's rows: the lists the keyboard wrote with the app's requests it has not done yet laid over them, so
//! a word deleted is gone at once, as on Android, though its record is the keyboard's to change.

use serde_json::Value;
use std::collections::HashSet;
use youmo_engine::text::lossy;
use youmo_engine::user::word_lists;
use youmo_typist::typist::{WordKind, WordRow};

pub struct Waiting {
    /// When the keyboard listed them, 0 for never.
    pub at: f64,
    pub rows: Vec<WordRow>,
    /// The words 码表里按码屏蔽的 has: no table commits those first.
    pub table_blocks: HashSet<String>,
}

fn name(kind: WordKind) -> &'static str {
    match kind {
        WordKind::Added => "added",
        WordKind::Learned => "learned",
        WordKind::Blocked => "blocked",
    }
}

fn string(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn row(v: &Value) -> WordRow {
    let day = |v: &Value| v.as_i64().and_then(|n| i32::try_from(n).ok()).unwrap_or(i32::MIN);
    WordRow {
        text: string(&v["text"]),
        pinyin: string(&v["pinyin"]),
        count: v["count"].as_f64().unwrap_or(0.0) as f32,
        last_used: day(&v["lastUsed"]),
        idle: day(&v["idle"]),
        order: v["order"].as_f64().unwrap_or(0.0) as i64,
        table: string(&v["table"]),
    }
}

fn rows(v: &Value) -> Vec<WordRow> {
    v.as_array().into_iter().flatten().map(row).collect()
}

/// The words of [kind] in [lists] (`WordLists`), the [ops] (`WordOp`s) past [done] as if done.
pub fn waiting(lists: &str, ops: &str, done: f64, kind: WordKind) -> Waiting {
    let lists: Value = serde_json::from_str(lists).unwrap_or_default();
    let ops: Value = serde_json::from_str(ops).unwrap_or_default();
    let id = |o: &Value| o["id"].as_f64().unwrap_or(f64::MIN);
    let mut todo: Vec<&Value> = ops.as_array().into_iter().flatten().filter(|o| id(o) > done).collect();
    todo.sort_by(|a, b| id(a).total_cmp(&id(b)));
    // a removal taken back before it was done
    let undone: Vec<f64> = todo.iter().filter(|o| o["op"] == "undo").filter_map(|o| o["of"].as_f64()).collect();
    let mut out = rows(&lists[name(kind)]);
    for o in todo.iter().filter(|o| !undone.contains(&id(o))) {
        match o["op"].as_str() {
            Some("remove") => leave(&mut out, kind, string(&o["kind"]).as_str(), &rows(&o["rows"])),
            Some("edit") => {
                let gone = rows(&o["rows"]);
                let at = out.iter().position(|w| gone.iter().any(|g| g.id() == w.id()));
                leave(&mut out, kind, string(&o["kind"]).as_str(), &gone);
                if kind == WordKind::Added {
                    put(&mut out, at, new(o, false));
                }
            }
            // of a removal done already: back at the end till the keyboard lists them
            Some("undo") if string(&o["kind"]) == name(kind) && !todo.iter().any(|r| id(r) == o["of"]) => {
                rows(&o["rows"]).into_iter().for_each(|w| put(&mut out, None, Some(w)));
            }
            Some("add") if kind == WordKind::Added => put(&mut out, None, new(o, false)),
            Some("block") if kind == WordKind::Blocked => put(&mut out, None, new(o, true)),
            _ => {}
        }
    }
    let blocks = lists["tableBlocks"].as_array().into_iter().flatten().map(|i| string(&i["text"])).collect();
    Waiting { at: lists["at"].as_f64().unwrap_or(0.0), rows: out, table_blocks: blocks }
}

// as the engine removes them: a learned word goes as a text, off the added ones too, and a blocked one under every
// reading
fn leave(out: &mut Vec<WordRow>, kind: WordKind, of: &str, gone: &[WordRow]) {
    if of == name(kind) && kind == WordKind::Added {
        let ids: HashSet<_> = gone.iter().map(WordRow::id).collect();
        out.retain(|w| !ids.contains(&w.id()));
    } else if of == name(kind) || of == "learned" && kind == WordKind::Added {
        let texts: HashSet<&str> = gone.iter().map(|w| w.text.as_str()).collect();
        out.retain(|w| !texts.contains(w.text.as_str()));
    }
}

// the word asked for, spelled as the keyboard will list it
fn new(op: &Value, block: bool) -> Option<WordRow> {
    let (text, pinyin) = (string(&op["text"]), string(&op["pinyin"]));
    let entry = if block { word_lists::blocked_entry(&text, &pinyin) } else { word_lists::entry(&text, &pinyin) }?;
    Some(WordRow {
        text: lossy(&entry.text),
        pinyin: lossy(&entry.spelled()),
        last_used: i32::MIN,
        idle: i32::MIN,
        ..WordRow::default()
    })
}

fn put(out: &mut Vec<WordRow>, at: Option<usize>, word: Option<WordRow>) {
    if let Some(word) = word.filter(|w| !out.iter().any(|o| o.id() == w.id())) {
        out.insert(at.unwrap_or(out.len()), word);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTS: &str = r#"{"at":7,"added":[
        {"text":"你好","pinyin":"ni hao","count":0,"lastUsed":20750,"idle":3,"order":2,"table":""},
        {"text":"好","pinyin":"hao","count":0,"lastUsed":-2147483648,"idle":-2147483648,"order":0,"table":""}],
        "learned":[{"text":"好","pinyin":"hao","count":2.5,"lastUsed":1,"idle":1,"order":1,"table":""}],
        "blocked":[{"text":"行","pinyin":"xing"},{"text":"行","pinyin":"hang"},{"text":"the","pinyin":""}],
        "tableBlocks":[{"text":"寸"}]}"#;

    fn said(ops: &str, done: f64, kind: WordKind) -> Vec<String> {
        waiting(LISTS, ops, done, kind).rows.iter().map(|w| format!("{} {}", w.text, w.pinyin)).collect()
    }

    #[test]
    fn the_lists_are_read_as_the_keyboard_wrote_them() {
        let w = waiting(LISTS, "", 0.0, WordKind::Added);
        assert_eq!((w.at, w.table_blocks), (7.0, HashSet::from(["寸".to_string()])));
        let first = &w.rows[0];
        assert_eq!((first.last_used, first.idle, first.order), (20_750, 3, 2));
        assert_eq!((w.rows[1].last_used, w.rows[1].idle), (i32::MIN, i32::MIN));
        assert_eq!(waiting(LISTS, "", 0.0, WordKind::Learned).rows[0].count, 2.5);
        let none = waiting("", "{", 0.0, WordKind::Learned);
        assert_eq!((none.at, none.rows.len()), (0.0, 0));
    }

    // @Uat("WD-30")
    #[test]
    fn a_word_deleted_is_gone_before_the_keyboard_does_it_and_back_once_undone() {
        let gone = r#"{"id":5,"op":"remove","kind":"added","rows":[{"text":"你好","pinyin":"ni hao","table":""}]}"#;
        assert_eq!(said(&format!("[{gone}]"), 4.0, WordKind::Added), ["好 hao"]);
        assert_eq!(said(&format!("[{gone}]"), 5.0, WordKind::Added).len(), 2, "done: the lists have it");
        let undo = r#"{"id":6,"op":"undo","of":5}"#;
        assert_eq!(said(&format!("[{gone},{undo}]"), 4.0, WordKind::Added).len(), 2);
        // taken back once done: listed from the request till the keyboard has them back
        let late = r#"[{"id":6,"op":"undo","kind":"added","of":5,"rows":[{"text":"亭乩","pinyin":"wo men"}]}]"#;
        assert_eq!(said(late, 5.0, WordKind::Added)[2..], ["亭乩 wo men"]);
        assert_eq!(said(late, 5.0, WordKind::Blocked).len(), said("[]", 5.0, WordKind::Blocked).len());
        let learned = gone.replace("added", "learned").replace("你好", "好").replace("ni hao", "hao");
        assert_eq!(said(&format!("[{learned}]"), 0.0, WordKind::Added), ["你好 ni hao"]);
        let blocked = r#"[{"id":5,"op":"remove","kind":"blocked","rows":[{"text":"行","pinyin":"hang"}]}]"#;
        assert_eq!(said(blocked, 0.0, WordKind::Blocked), ["the "]);
    }

    // @Uat("WD-127")
    #[test]
    fn words_added_and_edited_are_listed_as_the_keyboard_will_spell_them() {
        let ops = r#"[{"id":2,"op":"edit","kind":"added","text":"你们","pinyin":"ni'men",
            "rows":[{"text":"你好","pinyin":"ni hao","table":""}]},
            {"id":3,"op":"add","kind":"added","text":" 你们 ","pinyin":"ni men"},
            {"id":1,"op":"add","kind":"added","text":"我们","pinyin":"Wo men"},
            {"id":4,"op":"block","kind":"blocked","text":"我","pinyin":"wo"}]"#;
        assert_eq!(said(ops, 0.0, WordKind::Added), ["你们 ni men", "好 hao", "我们 wo men"]);
        assert_eq!(said(ops, 0.0, WordKind::Blocked).last().unwrap(), "我 wo");
        assert_eq!(said(ops, 0.0, WordKind::Learned), ["好 hao"]);
    }
}
