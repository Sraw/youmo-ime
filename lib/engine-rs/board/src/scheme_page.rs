// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 我的双拼方案, the settings page's model and what a keyboard asks before it types: over `own_schemes`' files, in
//! plain values the platforms draw. A scheme goes by the setting's value (`Xiaohe`, `own-3f9a1c07`).

use std::path::Path;
use youmo_engine::pinyin::ShuangpinScheme;
use youmo_engine::pinyin::own_schemes::{KeepError, OwnSchemes, Place, SUFFIX};
use youmo_engine::pinyin::scheme_file::{self, built_in_name, legend, ready_made, zero_ways};
use youmo_engine::runtime::settings::{SCHEMES, XIAOHE};

/// The scheme typed with now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InUse {
    /// The setting's value of what is typed: 小鹤's where the one chosen does not read.
    pub stored: String,
    /// Its name to the boards (`XIAOHE`, a user's id).
    pub scheme: String,
    /// It types the `;` key.
    pub semicolon: bool,
    /// The name of the one chosen, where it does not read.
    pub missing: Option<String>,
    /// Said above the keyboard then.
    pub notice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub stored: String,
    pub name: String,
    /// The user's: it can be renamed, edited, shared, deleted.
    pub own: bool,
    pub in_use: bool,
    /// False: its file is broken, to be deleted.
    pub reads: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapKey {
    /// `Q`, `;`; 乱序17's as its keyboard writes them (`HP`), with no initials after them.
    pub key: String,
    pub initials: String,
    pub finals: String,
}

/// 键位图.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyMap {
    /// The letter rows as on the scheme's keyboard, `;` after L where the scheme types it.
    pub rows: Vec<Vec<MapKey>>,
    /// How a syllable with no initial is typed.
    pub zero: String,
}

/// A file before it is imported.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Why it cannot be: the rest is empty.
    pub error: Option<String>,
    pub name: String,
    pub map: KeyMap,
    pub notes: Vec<String>,
    /// The app's own scheme with the same keys: its setting's value and what to say.
    pub same_as: Option<(String, String)>,
    /// The user's scheme it would replace: its id and the question.
    pub twin: Option<(String, String)>,
    /// [twin] has its keys too; for an app with the question in other languages.
    pub twin_same_keys: bool,
}

/// A scheme kept: its id, and what of its text went unused that its old text had not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub id: String,
    pub notes: Vec<String>,
}

/// What a change came to, or why not.
pub type Kept = Result<Done, String>;

fn own(dir: &str) -> OwnSchemes {
    OwnSchemes::at(Path::new(dir))
}

fn told(e: KeepError) -> String {
    e.to_string()
}

fn done(id: &str) -> Done {
    Done { id: id.into(), notes: Vec::new() }
}

fn engine_name(stored: &str) -> Option<&'static str> {
    SCHEMES.iter().find(|(n, _)| *n == stored).map(|(_, s)| *s)
}

/// [stored]'s name to the boards; a user's is known to them once [in_use] read it. None for no scheme's.
pub fn board_name(stored: &str) -> Option<&str> {
    engine_name(stored).or_else(|| scheme_file::is_id(stored).then_some(stored))
}

/// The scheme [stored] in the settings (empty: the default), read for this process: [ShuangpinScheme::named] and the
/// boards know a user's one only after this.
pub fn in_use(dir: &str, stored: &str) -> InUse {
    let of = |stored: &str, missing: Option<String>| {
        let name = engine_name(stored).unwrap_or(stored);
        InUse {
            stored: stored.into(),
            scheme: name.into(),
            semicolon: ShuangpinScheme::named(name).is_some_and(|s| s.types(b';'.into())),
            notice: missing.as_ref().map(|n| format!("双拼方案「{n}」读不出，暂用小鹤")),
            missing,
        }
    };
    if stored.is_empty() || !scheme_file::is_id(stored) {
        return of(if engine_name(stored).is_some() { stored } else { XIAOHE }, None);
    }
    let own = own(dir);
    if own.load(stored).is_some() {
        return of(stored, None);
    }
    of(XIAOHE, Some(own.name_of(stored).map_or_else(|| "我的方案".to_string(), |(n, _)| n)))
}

/// 双拼方案's choices: the app's own five, then the user's.
pub fn rows(dir: &str, stored: &str) -> Vec<Row> {
    let own = own(dir);
    // 0.4's setting may name one with no file yet: it becomes one of the user's
    if ready_made().any(|(id, _)| id == stored) {
        let _ = own.add_ready(stored);
    }
    let in_use = in_use(dir, stored).stored;
    let row = |id: &str, name: String, own, reads| Row { in_use: id == in_use, stored: id.into(), name, own, reads };
    let mut out: Vec<Row> = SCHEMES.map(|(id, name)| row(id, built_in_name(name).into(), false, true)).into();
    out.extend(own.list().into_iter().map(|s| row(&s.id, s.name, true, s.keys.is_some())));
    out
}

/// The name [stored] is shown by; a user's deleted one says so. Empty for one never here.
pub fn name_of(dir: &str, stored: &str) -> String {
    if let Some(name) = engine_name(stored) {
        return built_in_name(name).into();
    }
    match own(dir).name_of(stored) {
        Some((name, true)) => name,
        Some((name, false)) => format!("{name}（已删除）"),
        // 0.4's, learned under and not added since
        None => ready_made().find(|(id, _)| *id == stored).map_or_else(String::new, |(_, n)| n.into()),
    }
}

/// 现成的方案: ids and names, those already added left out.
pub fn ready(dir: &str) -> Vec<(String, String)> {
    let here = own(dir).list();
    ready_made().filter(|(id, _)| here.iter().all(|s| s.id != *id)).map(|(i, n)| (i.into(), n.into())).collect()
}

pub fn add_ready(dir: &str, id: &str) -> Kept {
    own(dir).add_ready(id).map(|()| done(id)).map_err(told)
}

// 乱序17 has a keyboard of its own: `luan17.xml`'s rows and faces, by the letter each key types
const LUAN17: [&str; 3] = ["h:HP s:Sh z:Zh b:B x:X m:MS", "l:L d:D y:Y w:WZ j:JK n:NR", "c:Ch q:Q g:G f:CF t:T"];

// the finals of a key, a word each
fn finals_on(scheme: &ShuangpinScheme, c: char) -> String {
    let (_, finals) = legend(scheme, c);
    // ü as people read it; jqxy's own is written u
    finals.iter().map(|f| f.replace("ve", "üe").replace('v', "ü")).collect::<Vec<_>>().join(" ")
}

fn luan17_map(scheme: &ShuangpinScheme) -> KeyMap {
    let key = |k: &str| {
        let (sent, face) = k.split_once(':').expect("a letter and a face");
        let c = sent.chars().next().expect("a letter");
        MapKey { key: face.into(), initials: String::new(), finals: finals_on(scheme, c) }
    };
    KeyMap { rows: LUAN17.map(|r| r.split(' ').map(key).collect()).into(), zero: zero_line(scheme) }
}

fn zero_line(scheme: &ShuangpinScheme) -> String {
    let ways: Vec<String> = zero_ways(scheme).iter().map(|(s, code)| format!("{s} {}", code.to_uppercase())).collect();
    ways.join("  ")
}

fn key_map(scheme: &ShuangpinScheme) -> KeyMap {
    let key = |c: char| {
        let (initials, _) = legend(scheme, c);
        MapKey { key: c.to_ascii_uppercase().into(), initials: initials.join(" "), finals: finals_on(scheme, c) }
    };
    let semicolon = scheme.types(u16::from(b';'));
    let row = |r: &str| r.chars().filter(|c| *c != ';' || semicolon).map(key).collect();
    KeyMap { rows: ["qwertyuiop", "asdfghjkl;", "zxcvbnm"].map(row).into(), zero: zero_line(scheme) }
}

/// [stored]'s, whether typed with or not; None where it does not read.
pub fn map(dir: &str, stored: &str) -> Option<KeyMap> {
    if let Some(name) = engine_name(stored) {
        return ShuangpinScheme::named(name).map(if name == "LUAN17" { luan17_map } else { key_map });
    }
    let text = own(dir).text(stored)?;
    let read = scheme_file::read(text.as_bytes()).ok()?;
    Some(key_map(&read.keys.scheme()))
}

/// [bytes], a file's or a pasted text's; [file]: its name, for a scheme that says none.
pub fn look(dir: &str, bytes: &[u8], file: &str) -> Look {
    let read = match scheme_file::read(bytes) {
        Ok(read) => read,
        Err(e) => return Look { error: Some(e.to_string()), ..Look::default() },
    };
    let own = own(dir);
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    let twin = own.twin(&read);
    let same_as = read.keys.same_as_built_in().map(|name| {
        let stored = SCHEMES.iter().find(|(_, s)| *s == name).map_or("", |(n, _)| *n);
        (stored.to_string(), format!("这和自带的{}一样", built_in_name(name)))
    });
    let name = read.name.as_deref().or(Some(stem));
    Look {
        error: None,
        name: own.free_name(name, twin.as_ref().map(|t| t.id.as_str())),
        map: key_map(&read.keys.scheme()),
        notes: read.notes(),
        same_as,
        twin_same_keys: twin.as_ref().is_some_and(|t| t.same_keys),
        twin: twin.map(|t| {
            let said = if t.same_keys { "已经有键位一样的" } else { "已经有这个方案，键位不同：" };
            (t.id, format!("{said}「{}」。替换后它学到的顺序都在", t.name))
        }),
    }
}

/// [bytes] as [look] read them, kept as [name]: over [over], a user's scheme, or as a new one where empty.
pub fn keep(dir: &str, bytes: &[u8], name: &str, over: &str) -> Kept {
    let read = scheme_file::read(bytes).map_err(|e| e.to_string())?;
    let own = own(dir);
    let place = if over.is_empty() { Place::New } else { Place::Over(over) };
    let before = own.text(over).and_then(|t| scheme_file::read(t.as_bytes()).ok()).map_or_else(Vec::new, |r| r.notes());
    let id = own.keep(&read, name, place).map_err(told)?;
    Ok(Done { id, notes: read.notes().into_iter().filter(|n| !before.contains(n)).collect() })
}

pub fn rename(dir: &str, id: &str, name: &str) -> Kept {
    own(dir).rename(id, name).map(|()| done(id)).map_err(told)
}

/// Whether it is gone. Typed with, the setting goes to 小鹤 first, by the page: [rows] adds a ready-made one again while
/// it is the setting's.
pub fn delete(dir: &str, id: &str) -> Kept {
    own(dir).delete(id).map(|()| done(id)).map_err(told)
}

/// The text shared, saved and edited.
pub fn text(dir: &str, id: &str) -> Option<String> {
    own(dir).text(id)
}

/// The name of the file shared: none of what a file system refuses.
pub fn file_name(dir: &str, id: &str) -> String {
    let name = own(dir).name_of(id).map_or_else(|| "双拼方案".to_string(), |(n, _)| n);
    let safe: String = name.chars().map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    format!("{}{SUFFIX}", safe.trim_start_matches('.'))
}

/// A layout's `{sp-hint:q}` and `{sp-keys:qw}`: by the binding's name, what [scheme] types on each key, its initials (zh,
/// ch, sh) then its finals; a key with neither left out.
pub fn key_hints(scheme: &str) -> Vec<(String, String)> {
    let Some(scheme) = ShuangpinScheme::named(scheme) else { return Vec::new() };
    let said = |key: char| {
        let (initials, finals) = legend(scheme, key);
        let finals = finals.into_iter().map(|f| f.replace('v', "ü"));
        initials.into_iter().map(String::from).chain(finals).collect::<Vec<_>>().join(" ")
    };
    ('a'..='z').chain([';']).map(|c| (format!("sp-hint:{c}"), said(c))).filter(|(_, s)| !s.is_empty()).collect()
}
