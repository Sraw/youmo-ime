//! platforms.tsv against the code: whatever Android has and another platform has not is a line there, and a line is gone
//! once the platform has it. What a new setting, command, button or keyboard owes: specs/conventions.md.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use youmo_board::custom_layouts;
use youmo_board::im_keyboards::{self, CustomChoice, ImKeyboard};
use youmo_board::shortcut::KeyCommand;
use youmo_board::toolbar::Button;
use youmo_engine::runtime::im;
use youmo_scene::built_in;
use youmo_scene::layout::user;
use youmo_settings::schema::{COMPUTERS, Kind, SettingDef, Store, schema};

const TABLE: &str = "lib/engine-rs/platforms/platforms.tsv";
const UAT: &str = "uat/platforms.tsv";
const GAP: &str = "缺口";
const SETTING: &str = "设置";
const COMMAND: &str = "命令";
const BUTTON: &str = "按钮";
const PAIR: &str = "组合";

struct Platform {
    /// As the schema and platforms.tsv name it.
    name: &'static str,
    /// As uat/platforms.tsv does.
    uat: &'static str,
    /// Its own code. Shared Rust is no proof that a platform asks: 码表's layout was read there and nowhere in HarmonyOS.
    code: &'static [&'static str],
    /// The app's alone: what a page here reads the keyboard may still ignore.
    pages: &'static [&'static str],
    /// The functions a setting is read by, its key first or second in the call.
    readers: &'static [&'static str],
    done: &'static [KeyCommand],
    done_in: &'static str,
    /// The file and the start of the list of the bar's buttons, each entry opening with its key.
    buttons: (&'static str, &'static str),
}

const PLATFORMS: [Platform; 2] = [
    Platform {
        name: "ohos",
        uat: "harmony",
        code: &["harmony/entry/src/main/ets/ime", "harmony/entry/src/main/ets/common", "lib/engine-rs/ffi-ohos/src"],
        pages: &["harmony/entry/src/main/ets/pages", "harmony/entry/src/main/ets/entryability"],
        readers: &["app", "ime", "keys", "get", "getSync", "text", "int", "number", "choice", "keyboard", "mode"],
        done: &youmo_ohos::scene::DONE,
        done_in: "lib/engine-rs/ffi-ohos/src/scene.rs",
        buttons: ("harmony/entry/src/main/ets/common/BarButtons.ets", "BAR_NAMES: Map<string, string> = new Map(["),
    },
    Platform {
        name: "ios",
        uat: "ios",
        code: &["ios/Keyboard", "ios/Shared", "lib/engine-rs/ffi-ios/src"],
        pages: &["ios/App"],
        readers: &["object", "string", "bool", "on", "number", "feedback", "flag", "pair", "choice"],
        done: &youmo_ios::DONE,
        done_in: "lib/engine-rs/ffi-ios/src/touch_door.rs",
        buttons: ("ios/Shared/ToolbarWorks.swift", "names: [(key: String, name: String)] = ["),
    },
];

enum Answer {
    /// 缺 P7: to be done.
    Lacks(String),
    /// 做不到 why: the system does not let it, or the user decided so.
    Cannot,
    /// 只带着: does nothing there, kept for a backup's way back to Android.
    Carried,
    /// 只在应用 why: the app obeys it, and the keyboard has nothing to.
    AppOnly,
    /// 部分 A,B P7, or 部分 A,B 做不到 why: read, but these of its values do nothing.
    Partly(Vec<String>, Option<String>),
    /// 经由 file text: the name is put together, or read through a shared rule, by `text` in the platform's own file.
    Via(String, String),
    /// A 缺口 line's: what the user meets.
    Gap,
}

struct Row {
    line: usize,
    platform: String,
    kind: String,
    name: String,
    answer: Answer,
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn text(path: &str) -> String {
    fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn is_gap(p: &str) -> bool {
    p.strip_prefix('P').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn answer(kind: &str, said: &str) -> Option<Answer> {
    if kind == GAP {
        return (!said.is_empty()).then_some(Answer::Gap);
    }
    let words: Vec<&str> = said.split(' ').collect();
    match words[..] {
        ["缺", p] if is_gap(p) => Some(Answer::Lacks(p.into())),
        ["做不到", _, ..] => Some(Answer::Cannot),
        ["只带着"] => Some(Answer::Carried),
        ["只在应用", _, ..] => Some(Answer::AppOnly),
        ["部分", values, ref why @ ..] => {
            let gap = match why {
                [p] if is_gap(p) => Some(p.to_string()),
                ["做不到", _, ..] => None,
                _ => return None,
            };
            Some(Answer::Partly(values.split(',').map(Into::into).collect(), gap))
        }
        ["经由", file, _, ..] => Some(Answer::Via(file.into(), words[2..].join(" "))),
        _ => None,
    }
}

fn read_table() -> (Vec<Row>, Vec<String>) {
    let (mut rows, mut problems, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
    for (i, l) in text(TABLE).lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let line = i + 1;
        let cells: Vec<&str> = l.split('\t').collect();
        let [platform, kind, name, said] = cells[..] else {
            problems.push(format!("{TABLE}:{line}: not platform, kind, name and answer, a tab between"));
            continue;
        };
        if PLATFORMS.iter().all(|p| p.name != platform) || ![GAP, SETTING, COMMAND, BUTTON, PAIR].contains(&kind) {
            problems.push(format!("{TABLE}:{line}: no platform {platform} or no kind {kind}"));
        }
        if kind == GAP && !is_gap(name) {
            problems.push(format!("{TABLE}:{line}: a gap is named P and its number, not {name}"));
        }
        if !seen.insert([platform, kind, name]) {
            problems.push(format!("{TABLE}:{line}: {platform} {kind} {name} is there twice"));
        }
        match answer(kind, said) {
            Some(answer) => {
                rows.push(Row { line, platform: platform.into(), kind: kind.into(), name: name.into(), answer })
            }
            None => problems.push(format!(
                "{TABLE}:{line}: {said:?} is none of the answers: 缺 P<n>, 做不到 <why>, 只带着, 只在应用 <why>, 部分 <values> P<n> (or 做不到 <why>), \
                 经由 <file> <text in it>"
            )),
        }
    }
    (rows, problems)
}

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| read_table().0);

fn row(p: &Platform, kind: &str, name: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.platform == p.name && r.kind == kind && r.name == name)
}

/// What to do about something new that `p` has not.
fn owed(p: &Platform, kind: &str, name: &str, make: &str) -> String {
    format!(
        "\n    Make it: {make}\n    Or, if it cannot be done there or is left for later, add a line to {TABLE} (tabs between):\n      \
         {}\t{kind}\t{name}\t做不到 <why the system does not let it>\n      {}\t{kind}\t{name}\t缺 P<n>   \
         (with the gap's own line: {}\t{GAP}\tP<n>\t<what the user meets>)",
        p.name, p.name, p.name
    )
}

fn stale(r: &Row, now: &str) -> String {
    format!("{TABLE}:{}: {} {} {} is out of date: {now}. Delete the line", r.line, r.platform, r.kind, r.name)
}

fn none(problems: Vec<String>) {
    assert!(problems.is_empty(), "\n{} problem(s):\n- {}\n", problems.len(), problems.join("\n- "));
}

/// `path`'s files without tests and comments.
fn sources(path: &Path, out: &mut Vec<(String, String)>) {
    for e in fs::read_dir(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())) {
        let e = e.unwrap();
        let (path, name) = (e.path(), e.file_name().into_string().unwrap());
        if e.file_type().unwrap().is_dir() {
            if !["build", "oh_modules", "tests"].contains(&name.as_str()) {
                sources(&path, out);
            }
        } else if [".rs", ".ets", ".swift"].iter().any(|x| name.ends_with(x)) && !name.ends_with("tests.rs") {
            let at = path.strip_prefix(repo()).unwrap().to_string_lossy().into_owned();
            out.push((at, code_of(&fs::read_to_string(&path).unwrap())));
        }
    }
}

fn code_of(text: &str) -> String {
    let (mut out, mut in_tests, mut in_block, mut was) = (String::new(), false, false, "");
    for l in text.lines() {
        let t = l.trim_start();
        // rustfmt closes a module at the line's start
        in_tests |= was == "#[cfg(test)]" && t.starts_with("mod ") && t.ends_with('{');
        in_block |= t.starts_with("/*");
        if !in_tests && !in_block {
            // not a `//` within a text, as an address has
            let comment =
                l.match_indices("//").find(|(i, _)| l[..*i].chars().next_back().is_none_or(char::is_whitespace));
            out.push_str(comment.map_or(l, |(i, _)| &l[..i]));
            out.push('\n');
        }
        in_block &= !l.contains("*/");
        in_tests &= l != "}";
        was = l;
    }
    out
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn last_word(text: &str) -> &str {
    &text[text.trim_end_matches(word).len()..]
}

/// Every quoted name in `code`, `"a_key"` or `'a_key'`, and where it begins.
fn quoted(code: &str) -> Vec<(usize, &str)> {
    let name = |(i, q): (usize, char)| {
        let rest = &code[i + 1..];
        let end = rest.find(|c: char| !(word(c) || "./-".contains(c))).unwrap_or(rest.len());
        (end > 0 && rest[end..].starts_with(q)).then_some((i, &rest[..end]))
    };
    code.char_indices().filter(|(_, c)| ['"', '\''].contains(c)).filter_map(name).collect()
}

/// A platform's code, and what is in it.
struct Code {
    own: Vec<(String, String)>,
    pages: Vec<(String, String)>,
    /// Every name quoted, the pages' too: a choice's value may be handed on to a shared rule unread.
    names: HashSet<String>,
    /// The settings read out of the pages.
    read: HashSet<String>,
    /// Constants of the names: `const A = 'a_key'`, `let aKey = "a_key"`.
    constants: Vec<(String, String)>,
}

impl Code {
    fn of(p: &Platform) -> Code {
        let (mut own, mut pages) = (Vec::new(), Vec::new());
        p.code.iter().for_each(|c| sources(&repo().join(c), &mut own));
        p.pages.iter().for_each(|c| sources(&repo().join(c), &mut pages));
        let (mut names, mut constants) = (HashSet::new(), Vec::new());
        for (at, code) in &own {
            for (i, name) in quoted(code) {
                names.insert(name.to_string());
                let Some(before) = code[..i].strip_suffix(" = ") else { continue };
                let constant = last_word(before.trim_end_matches(": string"));
                constants.push((at.clone(), constant.to_string(), name.to_string()));
            }
        }
        names.extend(pages.iter().flat_map(|(_, code)| quoted(code)).map(|(_, name)| name.to_string()));
        let mut read = HashSet::new();
        for (at, code) in &own {
            for (i, _) in code.match_indices('(') {
                if !p.readers.contains(&last_word(&code[..i])) {
                    continue;
                }
                let args = code[i + 1..].split([')', '\n']).next().unwrap();
                for arg in args.split(',').take(2).map(|a| a.trim().trim_start_matches("forKey: ")) {
                    read.extend(quoted(arg).first().filter(|(i, _)| *i == 0).map(|(_, name)| name.to_string()));
                    // Swift's of another file is said with its type
                    let (typed, name) = arg.rsplit_once('.').map_or((false, arg), |(_, name)| (true, name));
                    let known =
                        constants.iter().filter(|(of, c, _)| c == name && (typed || of == at || at.ends_with(".ets")));
                    read.extend(known.map(|(_, _, key)| key.clone()));
                }
            }
        }
        Code { own, pages, names, read, constants: constants.into_iter().map(|(_, c, key)| (c, key)).collect() }
    }

    /// The pages that name the setting, or else what exports it to them.
    fn offering(&self, key: &str) -> String {
        let names = |code: &str, among: &[&str]| {
            quoted(code).iter().any(|(_, name)| *name == key) || code.split(|c| !word(c)).any(|w| among.contains(&w))
        };
        let pages = |among: &[&str]| -> Vec<&str> {
            self.pages.iter().filter(|(_, code)| names(code, among)).map(|(at, _)| at.as_str()).collect()
        };
        let constants: Vec<&str> = self.constants.iter().filter(|(_, k)| k == key).map(|(c, _)| c.as_str()).collect();
        let mut offering = pages(&constants);
        if offering.is_empty() {
            // each `export function f(`, `export const A` that has it
            let exports = self.own.iter().flat_map(|(_, code)| code.split("\nexport ").skip(1));
            let theirs = exports.filter(|e| !e.starts_with("class ") && names(e, &constants));
            let named: Vec<&str> = theirs.filter_map(|e| e.split(|c| !word(c)).nth(1)).collect();
            offering = pages(&named);
        }
        offering.join(", ")
    }
}

static CODE: LazyLock<Vec<Code>> = LazyLock::new(|| PLATFORMS.iter().map(Code::of).collect());

fn platforms() -> impl Iterator<Item = (&'static Platform, &'static Code)> {
    PLATFORMS.iter().zip(CODE.iter())
}

/// What is wrong with a 经由 line: its text is to be in the platform's own code.
fn via(p: &Platform, r: &Row, file: &str, said: &str) -> Option<String> {
    let at = format!("{TABLE}:{}: {} {} {}", r.line, r.platform, r.kind, r.name);
    if !p.code.iter().any(|c| file.starts_with(c)) {
        return Some(format!("{at}: {file} is not {}'s own code ({})", p.name, p.code.join(", ")));
    }
    let code = fs::read_to_string(repo().join(file)).map(|t| code_of(&t)).unwrap_or_default();
    (!code.contains(said)).then(|| format!("{at}: {file} has no `{said}` now. Have it read again, or say where it is"))
}

#[test]
fn the_table_reads_and_names_only_what_is_there() {
    let (rows, mut problems) = read_table();
    let defs = schema();
    for r in &rows {
        let there = match r.kind.as_str() {
            SETTING => defs.iter().any(|d| d.key == r.name),
            COMMAND => KeyCommand::of_key(&r.name).is_some(),
            BUTTON => Button::of_key(&r.name).is_some(),
            // held by its own test
            _ => true,
        };
        if !there {
            problems.push(format!("{TABLE}:{}: there is no {} {} now. Delete the line", r.line, r.kind, r.name));
        }
        if let Answer::Lacks(p) | Answer::Partly(_, Some(p)) = &r.answer
            && !rows.iter().any(|g| g.kind == GAP && g.platform == r.platform && g.name == *p)
        {
            problems.push(format!(
                "{TABLE}:{}: {} {} waits for {p}, but no line {}\t{GAP}\t{p} says what it is. Done? Then delete this line too",
                r.line, r.kind, r.name, r.platform
            ));
        }
        if matches!(r.answer, Answer::Partly(..) | Answer::Carried | Answer::AppOnly) && r.kind != SETTING {
            problems.push(format!("{TABLE}:{}: only a setting is 部分, 只带着 or 只在应用", r.line));
        }
    }
    none(problems);
}

fn setting(p: &Platform, code: &Code, d: &SettingDef) -> Option<String> {
    let (read, marked) = (code.read.contains(d.key), d.platforms.contains(&p.name));
    // what this install alone counts or was told is no setting another platform owes
    if d.store == Store::Row || (d.local && !marked) {
        return None;
    }
    // nor is a computer's alone
    if d.platforms.iter().all(|p| COMPUTERS.contains(p)) {
        return None;
    }
    let dirs = p.code.join(", ");
    match row(p, SETTING, d.key) {
        None if !marked => Some(format!(
            "{}: setting {} is not marked for it (lib/engine-rs/settings/src: `platforms`){}",
            p.name,
            d.key,
            owed(p, SETTING, d.key, &format!("read it in {dirs}, show it on its page and mark it `{}`.", p.name))
        )),
        None if !read => Some(format!(
            "{}: setting {} is marked for it, but nothing in {dirs} reads \"{}\": {}{}\n      \
             {}\t{SETTING}\t{}\t只带着   (it does nothing there; only a backup takes it back to Android)\n      \
             {}\t{SETTING}\t{}\t只在应用 <why>   (the app alone obeys it)\n      \
             {}\t{SETTING}\t{}\t经由 <file> <text>   (it is read, by a name put together or a function this test does not \
             know: where, and the text that does it)",
            p.name,
            d.key,
            d.key,
            match code.offering(d.key) {
                pages if pages.is_empty() => "a switch there would do nothing".into(),
                pages => format!("{pages} offers it and the keyboard ignores it"),
            },
            owed(p, SETTING, d.key, &format!("have the keyboard read \"{}\" and do as Android does.", d.key)),
            p.name,
            d.key,
            p.name,
            d.key,
            p.name,
            d.key
        )),
        None => None,
        Some(r) => match &r.answer {
            Answer::Via(file, said) => via(p, r, file, said),
            Answer::Partly(..) if !read => {
                Some(format!("{TABLE}:{}: nothing in {dirs} reads \"{}\": 缺, not 部分", r.line, d.key))
            }
            Answer::Partly(..) => None,
            Answer::AppOnly if !read && code.offering(d.key).is_empty() => {
                Some(format!("{TABLE}:{}: no page of {} names {}: not 只在应用", r.line, p.name, d.key))
            }
            _ if read && marked => Some(stale(r, &format!("{dirs} reads \"{}\"", d.key))),
            Answer::Carried if !marked => Some(format!(
                "{TABLE}:{}: {} is not marked `{}`, so a backup restored there drops it: nothing is 只带着",
                r.line, d.key, p.name
            )),
            _ => None,
        },
    }
}

#[test]
fn a_setting_marked_for_a_platform_is_read_there() {
    let options = youmo_host::engine_options::EngineOptions::new();
    let mut problems = Vec::new();
    for d in schema() {
        if d.store == Store::Engine {
            // the platforms hand the engine's all over at once
            if options.get(d.key).is_none() {
                problems.push(format!("engine option {} is in lib/engine-rs/settings/src/engine.rs and not read by lib/engine-rs/host/src/engine_options.rs", d.key));
            }
        } else {
            problems.extend(platforms().filter_map(|(p, code)| setting(p, code, &d)));
        }
    }
    none(problems);
}

#[test]
fn every_value_of_a_choice_is_known_to_the_platform() {
    let mut problems = Vec::new();
    for d in schema().iter().filter(|d| d.store != Store::Engine) {
        let Kind::Choice(values) = &d.kind else { continue };
        for (p, code) in platforms().filter(|(p, _)| d.platforms.contains(&p.name)) {
            let missing: Vec<&str> = values.iter().copied().filter(|v| !code.names.contains(*v)).collect();
            match row(p, SETTING, d.key) {
                None if code.read.contains(d.key) && !missing.is_empty() => problems.push(format!(
                    "{}: setting {} has {} and nothing in {} knows them: picked, they would do nothing\n    Have the keyboard do them, or \
                     add to {TABLE} (tabs between):\n      {}\t{SETTING}\t{}\t部分 {} P<n>\n      \
                     {}\t{SETTING}\t{}\t经由 <file> <text>   (they are read by a shared rule: where, and the text that does it)",
                    p.name, d.key, missing.join(", "), p.code.join(", "), p.name, d.key, missing.join(","), p.name, d.key
                )),
                Some(r) => match &r.answer {
                    Answer::Partly(lacking, _) if *lacking != missing => problems.push(format!(
                        "{TABLE}:{}: {} {} does not know {:?} now, the line says {lacking:?}. Say what is left, or delete the line",
                        r.line, p.name, d.key, missing
                    )),
                    Answer::Via(..) if missing.is_empty() && code.read.contains(d.key) => {
                        problems.push(stale(r, "its name and every value are in the platform's own code"))
                    }
                    _ => {}
                },
                None => {}
            }
        }
    }
    none(problems);
}

/// A command, button or keyboard: there, or a line why not.
fn held(p: &Platform, kind: &str, name: &str, there: bool, make: &str) -> Option<String> {
    match (row(p, kind, name), there) {
        (None, false) => Some(format!("{}: no {kind} {name}{}", p.name, owed(p, kind, name, make))),
        (Some(r), true) => Some(stale(r, "the platform has it")),
        _ => None,
    }
}

#[test]
fn every_command_is_done_or_answered_for() {
    let mut problems = Vec::new();
    for p in &PLATFORMS {
        let make = format!("run it where the platform runs the others, and put it in DONE of {}.", p.done_in);
        problems
            .extend(KeyCommand::ALL.iter().filter_map(|(c, key, ..)| held(p, COMMAND, key, p.done.contains(c), &make)));
    }
    none(problems);
}

#[test]
fn every_button_works_or_is_answered_for() {
    let mut problems = Vec::new();
    for p in &PLATFORMS {
        let (file, start) = p.buttons;
        let code = text(file);
        let list = code
            .split_once(start)
            .unwrap_or_else(|| panic!("{file} has no `{start}`: tell this test where the list is"))
            .1;
        let list = &list[..list.find("\n]").unwrap_or_else(|| list.find("\n    ]").expect("the list's end"))];
        // each entry is `['key', '名字']` or `("key", "名字")`
        let has = |key: &str| list.contains(&format!("['{key}',")) || list.contains(&format!("(\"{key}\","));
        let make = format!("have the bar do it, and put it in the list of {file}.");
        problems.extend(Button::ALL.iter().filter_map(|b| held(p, BUTTON, b.key(), has(b.key()), &make)));
    }
    none(problems);
}

/// Each board of the app's as a user's file made from it, and the maker's examples.
static LAYOUTS: LazyLock<Vec<(CustomChoice, String)>> = LazyLock::new(|| {
    let example = |id: &str| text(&format!("web/theme-maker/examples/layouts/{id}.layout"));
    let app = built_in::LAYOUTS.iter().map(|(id, t)| {
        let mine = t.replacen(&format!("id=\"{id}\""), &format!("id=\"mine\" based-on=\"{id}\""), 1);
        // the app's own is of the letters, a user's of a family its scheme alone types
        if *id == "luan17" { mine.replacen("family=\"letters\"", "family=\"luan17\"", 1) } else { mine }
    });
    app.chain(["azerty", "k17", "xiaohe17"].map(example))
        .filter_map(|t| {
            let l = user::read(&t)?;
            let choice = custom_layouts::read(&l, user::sources(), "0.8.1", "").choice;
            (choice.drawn && user::problems(&l).is_empty()).then_some((choice, t))
        })
        .collect()
});

/// The slots `p` types on the layout, of those its page offers it for.
fn drawn_for(p: &Platform, choice: &CustomChoice, text: &str, scheme: &str) -> Vec<&'static str> {
    if p.name == "ohos" {
        let uses = youmo_ohos::layouts::read(text).expect("a layout that reads").uses;
        // Layouts.ets's names of the slots
        let name = |s: &str| {
            if im::is_table(s) { s.into() } else { s.trim_start_matches("engine-").replace(im::ENGLISH, "english") }
        };
        let on = |s: &str| uses.iter().any(|u| u.slot == name(s) && u.scheme == scheme && u.usable);
        return im_keyboards::SLOTS.into_iter().filter(|s| on(s)).collect();
    }
    let dir = tempfile::tempdir().unwrap();
    let home = || dir.path().to_string_lossy().into_owned();
    let mut stored = HashMap::new();
    let said = |t: &str| youmo_ios::SettingValue::Text { text: t.into() };
    stored.insert("ShuangpinProfile".to_string(), said(scheme));
    let page = || youmo_ios::LayoutPage::new(home(), stored.clone()).unwrap();
    page().save(text.as_bytes().to_vec()).unwrap();
    let asked: Vec<String> = page().ask(choice.id.clone(), true).slots.into_iter().map(|s| s.id).collect();
    let draws = |slot: &str| {
        let mut stored = stored.clone();
        let puts = page().ticked(choice.id.clone(), asked.clone(), vec![slot.into()], true);
        stored.extend(puts.into_iter().map(|p| (p.key, said(&p.value))));
        let keyboard = youmo_ios::ChosenLayouts::new(home(), format!("{}/own", home()));
        keyboard.choose(stored);
        let boards = ["Text", "Nine", "Pinyin14", "ZhuyinFull", "ZhuyinNine", "Luan17"];
        boards.iter().any(|b| keyboard.drawn(b.to_string(), slot.into()).is_some())
    };
    im_keyboards::SLOTS.into_iter().filter(|s| asked.iter().any(|a| a == s) && draws(s)).collect()
}

/// The [pairs] of each table choosing for itself, as Android has it.
fn table_pairs(p: &Platform, mut put: impl FnMut(String, bool)) {
    for table in im::TABLES {
        let offered = match p.name {
            "ohos" => youmo_ohos::boards::choices(table, "Xiaohe"),
            _ => youmo_ios::board_choices(table.into(), "Xiaohe".into()),
        };
        for k in im_keyboards::choices(table, "XIAOHE").iter().filter(|k| **k != ImKeyboard::Full) {
            let name = format!("{k:?}");
            put(format!("{table}/{name}"), offered.contains(&name));
        }
    }
    for (choice, text) in LAYOUTS.iter() {
        let drawn = drawn_for(p, choice, text, if p.name == "ohos" { "" } else { "Xiaohe" });
        for table in im::TABLES.into_iter().filter(|t| im_keyboards::usable(t, choice, "XIAOHE")) {
            put(format!("{table}/{}", choice.family), drawn.contains(&table));
        }
    }
}

/// `{input method}/{keyboard}` and whether `p` offers it; `{slot}/{family}` of a user's layout and whether it is drawn.
fn pairs(p: &Platform) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    let mut put = |name: String, there: bool| *out.entry(name).or_insert(true) &= there;
    table_pairs(p, &mut put);
    // 小鹤, 微软 with its `;`, 乱序17 with its own keys: all that a scheme changes
    for scheme in ["Xiaohe", "MS", "Luan17"] {
        let in_app = youmo_board::scheme_page::board_name(scheme).unwrap();
        for m in [im::PINYIN, im::SHUANGPIN, im::ENGLISH] {
            let offered = match p.name {
                "ohos" => youmo_ohos::boards::choices(m, scheme),
                _ => youmo_ios::board_choices(m.into(), scheme.into()),
            };
            for k in im_keyboards::choices(m, in_app) {
                let name = format!("{k:?}");
                put(format!("{m}/{name}"), offered.contains(&name));
            }
        }
        for (choice, text) in LAYOUTS.iter() {
            // HarmonyOS asks by '' for the schemes nothing is judged by
            let drawn = drawn_for(p, choice, text, if scheme == "Xiaohe" && p.name == "ohos" { "" } else { scheme });
            for slot in im_keyboards::usable_by(choice, in_app) {
                put(format!("{slot}/{}", choice.family), drawn.contains(&slot));
            }
        }
    }
    out
}

#[test]
fn every_keyboard_of_every_input_method_is_drawn_or_answered_for() {
    let made: Vec<&str> = LAYOUTS.iter().map(|(c, _)| c.family.as_str()).collect();
    for family in ["letters", "nine", "grouped", "zhuyin", "zhuyin-nine", "luan17"] {
        assert!(made.contains(&family), "no layout of the family {family} to try: {made:?}");
    }
    let mut problems = Vec::new();
    for p in &PLATFORMS {
        let pairs = pairs(p);
        let make = "draw what im_keyboards::shown answers for it, and offer it by im_keyboards::choices or usable_by.";
        problems.extend(pairs.iter().filter_map(|(name, there)| held(p, PAIR, name, *there, make)));
        let unknown = ROWS.iter().filter(|r| r.platform == p.name && r.kind == PAIR && !pairs.contains_key(&r.name));
        problems
            .extend(unknown.map(|r| format!("{TABLE}:{}: there is no {PAIR} {} now. Delete the line", r.line, r.name)));
    }
    none(problems);
}

// a case left out for something to be done says which gap, so that filling the gap brings the case back
#[test]
fn a_case_left_out_for_a_gap_names_it() {
    let mut problems = Vec::new();
    for (i, l) in text(UAT).lines().enumerate().filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let at = format!("{UAT}:{}", i + 1);
        // uat.py holds the line's form
        let [platforms, _, why] = l.split('\t').collect::<Vec<_>>()[..] else { continue };
        let words = why.split(|c: char| !c.is_ascii_alphanumeric());
        let gaps: Vec<&str> = words.filter(|w| is_gap(w)).collect();
        if gaps.is_empty() && ["还没", "还不"].iter().any(|w| why.contains(w)) {
            problems.push(format!("{at}: {why:?} is left for later: name its gap (P<n> of {TABLE})"));
        }
        for p in PLATFORMS.iter().filter(|p| platforms.split(',').any(|n| n == p.uat)) {
            for gap in gaps.iter().filter(|g| row(p, GAP, g).is_none()) {
                problems.push(format!(
                    "{at}: waits for {gap} on {}, but no line {}\t{GAP}\t{gap} is in {TABLE}. Done? Then take these cases \
                     out of here for {} and test them there",
                    p.uat, p.name, p.uat
                ));
            }
        }
    }
    none(problems);
}

/// Said by a page and written in no code of the platform's as such: 双拼方案's names come from the shared rule, 自动's
/// level is put in.
const PUT_TOGETHER: [&str; 5] = ["小鹤", "微软", "首道", "乱序17", "自动：根据 CPU 性能推荐（本机：高）"];

/// A result is called what its page calls it, and is where it says: each title, choice, page and section's, in Chinese,
/// stands in the platform's code.
#[test]
fn settings_search_calls_a_row_what_its_page_does() {
    use youmo_settings::search::{index, pages, words::Language};
    let mut problems = Vec::new();
    // the iPhone reads the input methods' names from Rust
    let method = |name: &str| youmo_engine::runtime::im::LISTED.iter().any(|m| m.name == name);
    for (p, code) in platforms() {
        let table = pages::PLATFORMS.into_iter().find(|t| t.id == p.name).unwrap();
        let level = youmo_settings::device::Level::High;
        let now = index::Now { language: Language::Chinese, level, commands: &[] };
        let said = |title: &str| {
            code.pages
                .iter()
                .chain(&code.own)
                .any(|(_, c)| ['"', '\'', '`'].iter().any(|q| c.contains(&format!("{q}{title}{q}"))))
        };
        let mut names = HashSet::new();
        for e in index::entries(table, &now) {
            for name in e.path.iter().chain([&e.title]) {
                if names.insert(name.clone())
                    && !(said(name) || p.name == "ios" && method(name))
                    && !PUT_TOGETHER.contains(&name.as_str())
                {
                    problems.push(format!("{}: no page says {name} ({})", p.name, e.id));
                }
            }
        }
    }
    none(problems);
}

/// One said to have no page that a page offers is to be found: its place in `search/pages.rs`.
#[test]
fn a_setting_search_leaves_out_is_on_no_page() {
    use youmo_settings::search::pages::NO_PAGE_YET;
    let offered = |p: &Platform, code: &Code, key: &str| {
        let pages = code.offering(key);
        (!pages.is_empty()).then(|| format!("{}: {pages} offers {key}: take it out of NO_PAGE_YET", p.name))
    };
    none(
        platforms()
            .flat_map(|(p, code)| {
                let keys = NO_PAGE_YET.iter().filter(|n| n.0 == p.name).flat_map(|n| n.1);
                keys.filter_map(|key| offered(p, code, key)).collect::<Vec<_>>()
            })
            .collect(),
    );
}

/// What a page notes of itself, or was told, and shows as no row.
const NOTES: [&str; 7] = [
    "symbol_panel_category",
    "clipboard_page",
    "expanded_zones_hint_seen",
    "zhuyin_traditional_told",
    "guide_pending",
    "guide_step",
    "intro_seen",
];

/// A switch of this device alone (`local`), which youmo-settings' test passes over, that a page offers is found there.
#[test]
fn a_local_switch_a_page_offers_is_found_by_search() {
    use youmo_settings::search::{index, pages, words::Language};
    let mut problems = Vec::new();
    for (p, code) in platforms() {
        let table = pages::PLATFORMS.into_iter().find(|t| t.id == p.name).unwrap();
        let level = youmo_settings::device::Level::High;
        let now = index::Now { language: Language::Chinese, level, commands: &[] };
        let entries = index::entries(table, &now);
        for d in schema().iter().filter(|d| d.local && d.platforms.contains(&p.name) && !NOTES.contains(&d.key)) {
            let offered = code.offering(d.key);
            if !offered.is_empty() && !entries.iter().any(|e| e.id == format!("pref:{}", d.key)) {
                problems.push(format!("{}: {offered} offers {}, which search does not find", p.name, d.key));
            }
        }
    }
    none(problems);
}

/// A command a platform does is found there: its title is in `search/rows.rs`, the strokes' and tones' in one.
#[test]
fn every_command_done_is_found() {
    use youmo_settings::search::rows::COMMANDS;
    let titled = |c: &KeyCommand| {
        let strokes = c.group() == youmo_board::shortcut::Group::Stroke;
        strokes || COMMANDS.iter().any(|(key, _)| *key == c.key())
    };
    let done = PLATFORMS.iter().flat_map(|p| p.done.iter().map(move |c| (p, c)));
    none(done.filter(|(_, c)| !titled(c)).map(|(p, c)| format!("{}: {} has no title", p.name, c.key())).collect());
}

#[test]
fn every_page_of_the_nine_keys_letters_says_the_same() {
    let said = text("app/src/main/res/values-zh-rCN/strings.xml");
    let said = said.split_once("<string name=\"t9_letters_hint\">").unwrap().1.split_once('<').unwrap().0;
    // a table's codes too are typed by these keys
    assert!(said.contains("拼音、编码"), "{said}");
    for page in ["harmony/entry/src/main/ets/pages/NineLetters.ets", "ios/App/Settings/NineKeyLettersView.swift"] {
        assert!(text(page).contains(said), "{page}");
    }
}

/// Android's and HarmonyOS's input methods are Rust's, in its order, and say in Chinese what the iPhone shows from there.
#[test]
fn every_platform_names_the_input_methods_as_rust_does() {
    use youmo_engine::runtime::im::{ENGLISH, INSTALLED, LISTED, PINYIN};
    let strings = text("app/src/main/res/values-zh-rCN/strings.xml");
    let said = |name: &str| {
        let after = strings.split_once(&format!("name=\"{name}\">")).unwrap_or_else(|| panic!("{name}")).1;
        after.split('<').next().unwrap()
    };
    let catalog = text("lib/ime-core/src/main/kotlin/org/fcitx/fcitx5/android/engine/InputMethodCatalog.kt");
    let rows = catalog.split_once("= listOf(\n        ListedInputMethod(").unwrap().1.split_once("\n    )").unwrap().0;
    let mut listed = rows.split(" ListedInputMethod(");
    for m in LISTED {
        let mut row = listed.next().unwrap_or_else(|| panic!("{} is not listed", m.id)).splitn(3, ", ");
        assert!(catalog.contains(&format!("const val {} = \"{}\"", row.next().unwrap(), m.id)), "{}", m.id);
        assert_eq!(format!("\"{}\"", m.label), row.next().unwrap());
        let string = if m.id == "keyboard-us" { "im_english".into() } else { m.id.replace("engine-", "im_") };
        assert_eq!((m.name, m.about), (said(&string), said(&format!("{string}_about"))));
    }
    assert_eq!(None, listed.next());

    let harmony = text("harmony/entry/src/main/ets/common/InputMethods.ets");
    // [[PINYIN, '拼音'], ...], each id by its constant
    let table = |name: &str| -> Vec<(&str, &str)> {
        let rows = harmony.split_once(&format!("const {name}: string[][] = [")).unwrap().1.split_once("]];").unwrap().0;
        let pair = |row| str::split_once(row, ", '").unwrap();
        let id = |of: &str| harmony.split_once(&format!("const {of} = '")).unwrap().1.split('\'').next().unwrap();
        rows.split('[').skip(1).map(pair).map(|(of, said)| (id(of), said.split('\'').next().unwrap())).collect()
    };
    assert_eq!(LISTED.map(|m| (m.id, m.name)).to_vec(), table("INPUT_METHODS"));
    assert_eq!(LISTED.map(|m| (m.id, m.about)).to_vec(), table("ABOUTS"));

    // a restore takes a list like this one for never chosen
    assert_eq!([PINYIN, ENGLISH], INSTALLED);
    assert!(harmony.contains("const INSTALLED: string[] = [PINYIN, ENGLISH];"));
    assert!(text("ios/Shared/InputMethods.swift").contains("static let installed = [pinyin, english]"));
}

/// HarmonyOS names a backup's kinds and why one is left by strings, where a new one falls silently to 别的内容 or 这个平台没有;
/// it and the iPhone say them as Android's Chinese does, but for the kind that is Android's own.
#[test]
fn every_platform_names_what_a_backup_holds() {
    let door = text("lib/engine-rs/backup/door/door.rs");
    let of = |name: &str| -> Vec<&str> {
        let list = door.split_once(&format!("{name} {{")).unwrap().1.split_once('}').unwrap().0;
        list.split(',').map(str::trim).filter(|v| !v.is_empty()).collect()
    };
    let strings = text("app/src/main/res/values-zh-rCN/strings.xml");
    let harmony = text("harmony/entry/src/main/ets/common/BackupTexts.ets");
    let ios = text("ios/App/Backup/BackupTexts.swift");
    let quoted = |code: &str, before: &str, quote: char| {
        code.split_once(before).and_then(|c| Some(c.1.split_once(quote)?.0.to_string())).unwrap_or_default()
    };
    for kind in of("BackupKind of ItemKind") {
        let snake: String = kind
            .chars()
            .flat_map(|c| [if c.is_uppercase() { "_" } else { "" }.into(), c.to_lowercase().to_string()])
            .collect();
        let camel = kind[..1].to_lowercase() + &kind[1..];
        let said = [
            quoted(&strings, &format!("name=\"backup_item{snake}\">"), '<'),
            quoted(&harmony, &format!("'{kind}': '"), '\''),
            quoted(&ios, &format!("case .{camel}: return \""), '"'),
        ];
        assert!(
            !said.contains(&String::new()) && (kind == "Android" || said.iter().all(|s| *s == said[0])),
            "{kind}: {said:?}"
        );
    }
    for reason in of("BackupSkipReason of SkipReason") {
        let default = ["NotOnThisPlatform", "NoLearningAccess"].contains(&reason);
        assert!(default || harmony.contains(&format!("case '{reason}':")), "{reason}");
    }
}
