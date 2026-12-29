// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `learn-ux`: scripted behaviour (`data/learn-ux`) run through the pinyin sessions, the candidates' order checked against
//! the learning spec. The scripts are plain lines, `#` a comment (quoting the spec line a step encodes).
//!
//! ```text
//! scenario <name>          a new scenario: a fresh user model
//! pending <why>            its expectations are pending (a later step of the plan makes them hold)
//! ctx <text>               the app's text before the cursor (Action::Context) for the next input;
//!                          in "quotes" to keep spaces at its ends ("我 ": text ending in a space)
//! ctx! <text>              the same, of a field that cleared itself (a message sent)
//! clear                    no text before the cursor (no 前文)
//! type <keys> [kb=<kb>]    keys typed: kb qp (full pinyin, the default), sp:<scheme>, t9; another (wubi, hw) is not driven yet
//! pick <text>              the candidate picked wherever it is (B; A where first); a piece of the input picks it alone (C);
//!                          the first of that text, whether it is a word or a sentence of words (点|了);
//!                          after a commit, with nothing typed, one of the 联想 offered (D)
//! space                    the first candidate (A), of what is typed: with only 联想 shown it stops the scenario
//!                          (the app's space types a space then, not driven here)
//! del <n>                  the last n commits deleted by Backspace
//! day                      a typing day passes: the clock a calendar day on, the next commit on the next
//! import <text> <pinyin>   the word imported as a list of its own: pinyin with ' between syllables
//! unimport                 the last list imported undone
//! add <text> <reading>     a word added by hand to the word list, its syllables apart by spaces
//! todo <what>              an action not driven yet: expectations after it are pending
//! show                     the candidates shown, noted
//! expect top<n> a,b,...    the first n are these, in this order
//! expect within<n> a       a among the first n
//! expect lacks<n> a        a not among the first n
//! expect first a | expect notfirst a | expect before a b | expect has a | expect lacks a
//!                          notfirst holds for no candidates; before holds where b is not in the first 200;
//!                          has / lacks: a among the first 200 or not. After a commit, with nothing typed,
//!                          an expectation (and show) is of the 联想 offered
//! repeat <n> {             the lines up to a `}` of their own, n times
//! ```

use crate::args::Options;
use crate::engine::{self, Data, Models};
use crate::learner::{EvalUser, learning_use, type_out};
use crate::random::Random;
use crate::sets::{self, Sample, grouped};
use crate::{Result, ensure, fail, read};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use youmo_engine::data::WordIndex;
use youmo_engine::learn::log::FILE;
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{
    LatinSource, LatinWords, NineKeyLetters, PinyinSegmenter, ShuangpinScheme, ShuangpinSegmenter, T9Segmenter,
};
use youmo_engine::platform::StdFile;
use youmo_engine::runtime::lexicon::spaced;
use youmo_engine::runtime::settings::SCHEMES;
use youmo_engine::session::{Action, Context, Keys, PinyinSession, Session, Snapshot};
use youmo_engine::text::{Text, code_point_count, lossy, u16s};
use youmo_engine::user::{LearningUse, UserModel};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Pass,
    Fail,
    Pending,
    /// A `show`'s list.
    Note,
}

impl Status {
    // an expectation held or not: one pending says nothing of the rules
    fn checked(self) -> bool {
        matches!(self, Status::Pass | Status::Fail)
    }

    fn name(self) -> &'static str {
        ["PASS", "FAIL", "PENDING", "NOTE"][self as usize]
    }
}

/// An expectation's outcome; [detail] what was shown, or why it is pending.
struct Outcome {
    scenario: usize,
    line: usize,
    text: String,
    status: Status,
    detail: String,
}

/// Run on a user model of its own; [pending] says why its expectations are all pending.
struct Scenario {
    name: String,
    file: String,
    pending: Option<String>,
    steps: Vec<Step>,
}

#[derive(Clone)]
struct Step {
    line: usize,
    act: Act,
}

#[derive(Clone)]
enum Act {
    Ctx {
        text: String,
        cleared: bool,
    },
    Type {
        keys: String,
        kb: String,
    },
    Pick(String),
    Space,
    Del(usize),
    Day,
    /// A word and its reading, imported as a list of its own, as another input method's list is.
    Import(String, Text),
    Unimport,
    Add(String, String),
    Todo(String),
    Show,
    Expect(Expect),
    Repeat(usize, Vec<Step>),
}

impl Act {
    /// Whether it acts on what was typed: skipped after keys typed on a keyboard not driven.
    fn on_input(&self) -> bool {
        matches!(self, Act::Pick(_) | Act::Space | Act::Del(_) | Act::Show | Act::Expect(_))
    }

    fn name(&self) -> &str {
        match self {
            Act::Ctx { .. } => "ctx",
            Act::Type { .. } => "type",
            Act::Pick(_) => "pick",
            Act::Space => "space",
            Act::Del(_) => "del",
            Act::Day => "day",
            Act::Import(..) => "import",
            Act::Unimport => "unimport",
            Act::Add(..) => "add",
            Act::Todo(_) => "todo",
            Act::Show => "show",
            Act::Expect(e) => &e.source,
            Act::Repeat(..) => "repeat",
        }
    }
}

/// `expect <kind> <words>` as written, checked on the candidates shown (or the 联想 after a commit).
#[derive(Clone)]
struct Expect {
    source: String,
    /// The kind without its count.
    kind: &'static str,
    count: usize,
    words: Vec<String>,
}

// each kind with the words it takes (`top` as many as it counts) and whether it counts
const KINDS: [(&str, usize, bool); 8] = [
    ("top", 0, true),
    ("within", 1, true),
    ("lacks", 1, true),
    ("first", 1, false),
    ("notfirst", 1, false),
    ("before", 2, false),
    ("has", 1, false),
    ("lacks", 1, false),
];

impl Expect {
    fn parse(source: &str, rest: &str) -> std::result::Result<Expect, String> {
        let (name, words) = rest.split_once(' ').unwrap_or((rest, ""));
        let words: Vec<String> =
            words.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).map(Into::into).collect();
        let counted = |kind: &str| {
            let digits = name.strip_prefix(kind)?;
            (digits.len() <= 2 && !digits.starts_with('0')).then(|| digits.parse::<usize>().ok()).flatten()
        };
        let found = KINDS.iter().find_map(|&(kind, wanted, counts)| match counts {
            true => counted(kind).map(|n| (kind, wanted, n)),
            false => (name == kind).then_some((kind, wanted, 0)),
        });
        let (kind, wanted, count) = found.ok_or("expect top<n>|within<n>|lacks<n>|first|notfirst|before|has|lacks")?;
        let wanted = if kind == "top" { count } else { wanted };
        if words.len() != wanted {
            return Err(format!("{wanted} words wanted"));
        }
        Ok(Expect { source: source.into(), kind, count, words })
    }

    fn holds(&self, list: &[String]) -> bool {
        let at = |word: &String| list.iter().position(|c| c == word);
        let first = self.words.first().and_then(at);
        match self.kind {
            "top" => list.iter().take(self.count).eq(self.words.iter()),
            "within" => first.is_some_and(|i| i < self.count),
            "first" => first == Some(0),
            "notfirst" => first != Some(0),
            "has" => first.is_some(),
            "lacks" if self.count > 0 => first.is_none_or(|i| i >= self.count),
            "lacks" => first.is_none(),
            _ => first.is_some_and(|a| at(&self.words[1]).is_none_or(|b| a < b)),
        }
    }
}

const FULL: &str = "qp";
const NINE: &str = "t9";
const SHUANGPIN: &str = "sp:";

fn parse(file: &str, text: &str) -> Result<Vec<Scenario>> {
    let mut out: Vec<Scenario> = Vec::new();
    // the repeats open, innermost last: the line, the times, the steps
    let mut open: Vec<(usize, usize, Vec<Step>)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let (n, line) = (i + 1, line.trim());
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |why: &str| fail(format!("{file}:{n}: {why}: {line}"));
        let (verb, rest) = line.split_once(' ').map_or((line, ""), |(v, r)| (v, r.trim()));
        if verb == "scenario" {
            ensure!(open.is_empty(), "{file}:{}: repeat not closed", open[open.len() - 1].0);
            if rest.is_empty() {
                return bad("no name");
            }
            out.push(Scenario { name: rest.into(), file: file.into(), pending: None, steps: Vec::new() });
            continue;
        }
        let Some(scenario) = out.last_mut() else { return bad("before any scenario") };
        let step = match verb {
            "pending" => {
                if !open.is_empty() || !scenario.steps.is_empty() {
                    return bad("pending goes first");
                }
                scenario.pending = Some(if rest.is_empty() { verb } else { rest }.into());
                continue;
            }
            "repeat" => {
                let times = rest.strip_suffix('{').and_then(|t| t.trim().parse().ok()).filter(|t| *t >= 1);
                let Some(times) = times else { return bad("repeat <n> {") };
                open.push((n, times, Vec::new()));
                continue;
            }
            "}" => {
                let Some((at, times, steps)) = open.pop() else { return bad("no repeat to close") };
                Step { line: at, act: Act::Repeat(times, steps) }
            }
            _ => match act(line, verb, rest) {
                Ok(act) => Step { line: n, act },
                Err(why) => return bad(&why),
            },
        };
        open.last_mut().map_or(&mut scenario.steps, |o| &mut o.2).push(step);
    }
    ensure!(open.is_empty(), "{file}:{}: repeat not closed", open[open.len() - 1].0);
    Ok(out)
}

fn act(line: &str, verb: &str, rest: &str) -> std::result::Result<Act, String> {
    let parts: Vec<&str> = rest.split_whitespace().collect();
    let text = |why: &str| if rest.is_empty() { Err(why.to_string()) } else { Ok(rest.to_string()) };
    Ok(match verb {
        "ctx" | "ctx!" => {
            let quoted = rest.strip_prefix('"').and_then(|r| r.strip_suffix('"'));
            let text = quoted.unwrap_or(rest).to_string();
            if text.is_empty() {
                return Err("no text".into());
            }
            Act::Ctx { text, cleared: verb == "ctx!" }
        }
        "clear" => Act::Ctx { text: String::new(), cleared: false },
        "type" => {
            if parts.is_empty() || parts.len() > 2 {
                return Err("type <keys> [kb=<kb>]".into());
            }
            let kb = parts.get(1).map_or(Some(FULL), |p| p.strip_prefix("kb=")).ok_or("not kb=")?;
            Act::Type { keys: parts[0].into(), kb: kb.into() }
        }
        "pick" => Act::Pick(text("no text")?),
        "space" => Act::Space,
        "del" => Act::Del(rest.parse().ok().filter(|n| *n > 0).ok_or("del <n>")?),
        "day" => Act::Day,
        "add" => {
            let (text, reading) = rest.split_once(' ').ok_or("add <text> <reading>")?;
            Act::Add(text.into(), reading.into())
        }
        "todo" => Act::Todo(text("todo <what>")?),
        "import" => match parts[..] {
            [text, reading] if reading.chars().all(|c| c.is_ascii_lowercase() || c == '\'') => {
                Act::Import(text.into(), spaced(&u16s(reading)))
            }
            _ => return Err("import <text> <pin'yin>".into()),
        },
        "unimport" => Act::Unimport,
        "show" => Act::Show,
        "expect" => Act::Expect(Expect::parse(line, rest)?),
        _ => return Err("unknown".into()),
    })
}

/// The expectations of [steps] in the order they are come to.
fn expects(steps: &[Step]) -> Vec<(usize, String)> {
    let each = |s: &Step| match &s.act {
        Act::Expect(e) => vec![(s.line, e.source.clone())],
        Act::Repeat(times, steps) => vec![expects(steps); *times].concat(),
        _ => Vec::new(),
    };
    steps.iter().flat_map(each).collect()
}

struct Maker {
    data: Data,
    index: &'static WordIndex<'static, 'static>,
    latin: &'static LatinWords<'static, 'static>,
    models: &'static Models,
    use_: LearningUse,
}

impl Maker {
    fn full_pinyin(&self) -> Keys<'static> {
        let latin: Vec<&'static dyn LatinSource> = vec![self.latin];
        Keys::Plain(Box::new(PinyinSegmenter::with(&[], true, true).with_latin(latin)))
    }

    fn model(&self) -> UserModel<'static> {
        UserModel::new(&self.data.dictionary, &self.data.vocabulary, Some(self.index), None, false)
    }

    /// The keyboard [kb], its spelling shown or not, and how it learns; None for one this runner does not make.
    fn keyboard(&self, kb: &str) -> Result<Option<(Keys<'static>, bool, Text)>> {
        if let Some(name) = kb.strip_prefix(SHUANGPIN) {
            let scheme = SCHEMES.iter().find(|s| s.0.eq_ignore_ascii_case(name));
            let Some((name, scheme)) = scheme.and_then(|s| Some((s.0, ShuangpinScheme::named(s.1)?))) else {
                return fail(format!("no 双拼 scheme {name}"));
            };
            let keys = Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true)));
            return Ok(Some((keys, true, kinds::shuangpin(&u16s(name)))));
        }
        Ok(match kb {
            FULL => Some((self.full_pinyin(), false, u16s(kinds::FULL))),
            NINE => {
                let keys = T9Segmenter::new(&[], false, NineKeyLetters::standard(), false);
                Some((Keys::Keyed(Box::new(keys)), true, u16s(kinds::FULL)))
            }
            _ => None,
        })
    }

    fn session(&self, kb: &str, user: &EvalUser) -> Result<Option<PinyinSession<'static>>> {
        let Some((keys, spell, kind)) = self.keyboard(kb)? else { return Ok(None) };
        let nine_keys = crate::pinyin::nine_keys(&keys);
        let mut parts = engine::pinyin_parts(self.data, self.index, keys);
        parts.spell = spell;
        parts.use_ = self.use_;
        parts.learn_to = user.learn_to(kind);
        let added = user.added.clone();
        parts.added_words = Box::new(move || added.lock().unwrap_or_else(|e| e.into_inner()).clone());
        parts.reranker = self.models.picker(nine_keys).map(|p| Box::new(p) as _);
        Ok(Some(PinyinSession::new(parts, None)))
    }
}

/// Why a run of a scenario ended early.
struct Stop(String);

/// What an expectation is searched in, and a pick (dl's 点了 is past the 50th).
const LISTED: i32 = 200;
const PICKED: i32 = 5000;
const SHOWN: usize = 5;

struct Run<'r> {
    maker: &'r Maker,
    scenario: &'r Scenario,
    number: usize,
    /// Its side is the active session's while one types.
    user: EvalUser,
    sessions: HashMap<String, PinyinSession<'static>>,
    active: Option<String>,
    /// To give the next session typed in, with whether its field cleared itself: "" for none.
    context: Option<(String, bool)>,
    /// The expectations come to.
    reached: usize,
    /// Something typed and not committed; 联想 shown after a commit, nothing typed.
    typing: bool,
    predicting: bool,
    /// Typed on a keyboard not driven yet: what is done with it is skipped.
    undriven: bool,
    commits: Vec<Text>,
    /// Why what follows is pending, if it is.
    pending: Option<String>,
    out: Vec<Outcome>,
}

impl Run<'_> {
    fn run(mut self) -> Vec<Outcome> {
        let all = expects(&self.scenario.steps);
        if let Err((step, Stop(why))) = self.steps(&self.scenario.steps) {
            let status = if self.pending.is_none() { Status::Fail } else { Status::Pending };
            let why = self.pending.as_ref().map(|p| format!("({p}) ")).unwrap_or_default() + &why;
            // each expectation not come to counts too: the count is the script's, however far a run gets
            let left = &all[self.reached..];
            // an expectation that stopped the run is come to: its own row, with why
            if matches!(step.act, Act::Expect(_)) || left.is_empty() {
                self.say(step.line, step.act.name(), status, why.clone());
            }
            for (line, source) in left {
                let detail = format!("not reached: stopped at line {} ({}): {why}", step.line, step.act.name());
                self.say(*line, source, status, detail);
            }
        }
        self.out
    }

    fn say(&mut self, line: usize, text: &str, status: Status, detail: String) {
        self.out.push(Outcome { scenario: self.number, line, text: text.into(), status, detail });
    }

    fn steps(&mut self, steps: &[Step]) -> std::result::Result<(), (Step, Stop)> {
        for step in steps {
            match &step.act {
                Act::Repeat(times, inner) => (0..*times).try_for_each(|_| self.steps(inner))?,
                _ => self.step(step).map_err(|stop| (step.clone(), stop))?,
            }
        }
        Ok(())
    }

    fn step(&mut self, step: &Step) -> std::result::Result<(), Stop> {
        let expects = matches!(step.act, Act::Expect(_));
        self.reached += expects as usize;
        if self.undriven && step.act.on_input() {
            if expects {
                let why = format!("({})", self.pending.as_deref().unwrap_or_default());
                self.say(step.line, step.act.name(), Status::Pending, why);
            }
            return Ok(());
        }
        match &step.act {
            Act::Ctx { text, cleared } => self.settle(text, *cleared),
            Act::Type { keys, kb } => self.type_(keys, kb)?,
            Act::Pick(text) => {
                let list = self.list(PICKED)?;
                let Some(at) = list.iter().position(|c| c == text) else {
                    return Err(Stop(format!("{text} not offered: {}", self.shown())));
                };
                self.act(Action::Pick(at as i32));
            }
            // the app's space selects only while composing: with only 联想 shown it types a space, not driven here
            Act::Space => {
                self.list(0)?;
                if !self.typing {
                    return Err(Stop("space with only 联想 shown: the app's space types a space then".into()));
                }
                self.act(Action::Select(0));
            }
            Act::Del(commits) => self.del(*commits)?,
            Act::Day => self.user.next_day(),
            Act::Add(text, reading) => self.home().add(text, reading),
            Act::Todo(what) => self.pend(format!("not driven yet: {what}")),
            Act::Import(text, reading) => {
                if !self.home().import(text, reading.clone()) {
                    return Err(Stop(format!("{text} not imported: a word already")));
                }
            }
            Act::Unimport => {
                if !self.home().unimport() {
                    return Err(Stop("nothing imported".into()));
                }
            }
            Act::Show => {
                self.list(0)?;
                let shown = self.shown();
                self.say(step.line, "show", Status::Note, shown);
            }
            Act::Expect(e) => {
                let list = self.list(LISTED)?;
                let passed = e.holds(&list);
                let status = match (&self.pending, passed) {
                    (Some(_), _) => Status::Pending,
                    (None, true) => Status::Pass,
                    (None, false) => Status::Fail,
                };
                let now = if passed { "passes" } else { "fails" };
                let mut detail = self.pending.as_ref().map(|p| format!("({p}; now {now}) ")).unwrap_or_default();
                if status != Status::Pass {
                    detail += &format!("shown: {}", list[..list.len().min(SHOWN)].join(" "));
                }
                self.say(step.line, &e.source, status, detail);
            }
            Act::Repeat(..) => {}
        }
        Ok(())
    }

    fn pend(&mut self, why: String) {
        self.pending.get_or_insert(why);
    }

    /// The user with no session holding the model.
    fn home(&mut self) -> &mut EvalUser {
        if self.user.side.is_none() {
            self.user.side = self.sessions.values_mut().find_map(|s| s.user.take());
        }
        &mut self.user
    }

    fn session(&mut self) -> Option<&mut PinyinSession<'static>> {
        let session = self.sessions.get_mut(self.active.as_ref()?)?;
        if session.user.is_none() {
            session.user = self.user.side.take();
        }
        Some(session)
    }

    fn act(&mut self, action: Action) {
        let Some(shown) = self.session().map(|s| s.apply(&action)) else { return };
        self.after(shown);
    }

    fn after(&mut self, shown: Snapshot) {
        self.typing = !shown.preedit.is_empty();
        self.predicting = shown.predicting;
        if !shown.commit.is_empty() {
            self.commits.push(shown.commit);
        }
    }

    fn settle(&mut self, text: &str, cleared: bool) {
        if self.typing || self.predicting {
            self.act(Action::Reset);
        }
        (self.typing, self.predicting, self.undriven) = (false, false, false);
        self.context = Some((text.into(), cleared));
    }

    fn type_(&mut self, keys: &str, kb: &str) -> std::result::Result<(), Stop> {
        if !self.sessions.contains_key(kb) {
            match self.maker.session(kb, &self.user) {
                Ok(Some(session)) => drop(self.sessions.insert(kb.into(), session)),
                Ok(None) => {
                    self.undriven = true;
                    self.pend(format!("keyboard {kb} not driven yet"));
                    return Ok(());
                }
                Err(e) => return Err(Stop(e.0)),
            }
        }
        self.undriven = false;
        if self.typing {
            return Err(Stop(format!("typed with {} not committed", self.shown())));
        }
        self.predicting = false;
        let another = self.active.as_deref() != Some(kb);
        self.home();
        self.active = Some(kb.into());
        // as the host tells it (None is the engine's own context); what another keyboard committed is no context of this
        let first = match self.context.take() {
            Some((text, cleared)) if !text.is_empty() => {
                Some(Action::Context(Context { cleared, host: true, ..Context::of(u16s(&text)) }))
            }
            Some(_) => Some(Action::Reset),
            None => another.then_some(Action::Reset),
        };
        let Some(session) = self.session() else { return Ok(()) };
        first.iter().for_each(|a| drop(session.apply(a)));
        if let Some(shown) = u16s(keys).into_iter().map(|c| session.apply(&Action::key(c))).last() {
            self.after(shown);
        }
        Ok(())
    }

    // the last commits taken back by Backspace, a code point a press (Backspace drops the 联想)
    fn del(&mut self, commits: usize) -> std::result::Result<(), Stop> {
        if self.active.is_none() {
            return Err(Stop("nothing typed".into()));
        }
        if self.typing {
            return Err(Stop(format!("del with {} not committed", self.shown())));
        }
        if commits > self.commits.len() {
            return Err(Stop(format!("del {commits}: only {} committed", self.commits.len())));
        }
        let taken = self.commits.split_off(self.commits.len() - commits);
        for _ in 0..taken.iter().map(|t| code_point_count(t)).sum::<usize>() {
            self.act(Action::Backspace);
        }
        Ok(())
    }

    /// Up to [count] of what was typed, or of the 联想 after a commit.
    fn list(&mut self, count: i32) -> std::result::Result<Vec<String>, Stop> {
        if !self.typing && !self.predicting {
            return Err(Stop("nothing typed".into()));
        }
        Ok(self.candidates(count))
    }

    fn candidates(&mut self, count: i32) -> Vec<String> {
        let all = self.session().map(|s| s.candidates(0, count)).unwrap_or_default();
        all.iter().map(|c| lossy(&c.text)).collect()
    }

    fn shown(&mut self) -> String {
        self.candidates(SHOWN as i32).join(" ")
    }
}

/// [scripts], a file or a directory of them, in their names' order.
fn scenarios(scripts: &Path) -> Result<Vec<Scenario>> {
    let mut files: Vec<PathBuf> = if scripts.is_dir() {
        let all = std::fs::read_dir(scripts).or_else(|e| fail(format!("{}: {e}", scripts.display())))?;
        let files = all.filter_map(|e| Some(e.ok()?.path()));
        files.filter(|p| p.extension().is_some_and(|x| x == "txt")).collect()
    } else {
        vec![scripts.into()]
    };
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
        out.extend(parse(&name, &read(&file.to_string_lossy())?)?);
    }
    Ok(out)
}

const SEED_SETS: [&str; 6] = ["web", "chat", "dialog", "mixed", "collide", "slips"];

/// [n] samples of the sets beside [scripts], the same every run: what a user typed before each scenario.
fn history(scripts: &Path, n: usize) -> Result<Vec<Sample>> {
    let absolute = std::path::absolute(scripts).or_else(|e| fail(e.to_string()))?;
    let dir = if scripts.is_dir() { absolute.parent() } else { absolute.parent().and_then(Path::parent) };
    let dir = dir.unwrap_or(Path::new("."));
    let mut all = Vec::new();
    for set in SEED_SETS {
        all.extend(sets::parse(&read(&dir.join(format!("pinyin-{set}.tsv")).to_string_lossy())?)?);
    }
    // `Collections.shuffle` by a Java Random of seed 7
    let mut random = Random::new(7);
    (2..=all.len()).rev().for_each(|i| all.swap(i - 1, random.int(i)));
    all.truncate(n);
    Ok(all)
}

/// The record of a user who typed [seed], all on the scenarios' first day, without the sentence models (the text
/// committed is the sample's either way).
fn seeded(maker: &Maker, seed: &[Sample], dir: &Path) -> Result<PathBuf> {
    let file = dir.join(FILE);
    let mut user = EvalUser::kept(maker.model(), Some(Arc::new(StdFile { file: file.clone() })));
    let mut parts = engine::pinyin_parts(maker.data, maker.index, maker.full_pinyin());
    parts.prediction = false;
    parts.learn_to = user.learn_to(u16s(kinds::FULL));
    let mut session = PinyinSession::new(parts, user.side.take());
    seed.iter().for_each(|s| drop(type_out(&mut session, s)));
    user.log().close();
    Ok(file)
}

fn report(scenarios: &[Scenario], outcomes: &[Outcome]) {
    let tally = |of: &[&Outcome]| {
        let count = |s: Status| format!("{} {}", s.name(), of.iter().filter(|o| o.status == s).count());
        [Status::Pass, Status::Fail, Status::Pending].map(count).join("  ")
    };
    let title = |i: usize| format!("{}: {}", scenarios[i].file, scenarios[i].name);
    let mut at = None;
    for o in outcomes {
        if at != Some(o.scenario) {
            at = Some(o.scenario);
            println!("== {}", title(o.scenario));
        }
        let place = format!("{}:{}", scenarios[o.scenario].file, o.line);
        println!("{}", format!("{:<8} {place:<22} {}   {}", o.status.name(), o.text, o.detail).trim_end());
    }
    println!();
    let counted: Vec<&Outcome> = outcomes.iter().filter(|o| o.status != Status::Note).collect();
    for (i, of) in grouped(counted.clone(), |o| o.scenario) {
        println!("{:<48} {}", title(i), tally(&of));
    }
    println!("{:<48} {}", "all", tally(&counted));
}

/// `learn-ux <pinyin.data> <scripts>`: `--gate` exits 1 where an expectation failed or none was checked, `--seed <n>`
/// commits that many samples before each scenario.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let scripts = Path::new(&operands[1]);
    let scenarios = scenarios(scripts)?;
    let seed = o.of("seed", |_: &usize| true)?.map_or(Ok(Vec::new()), |n| history(scripts, n))?;
    let data = engine::data(&operands[0])?;
    let models: &'static Models = Box::leak(Box::new(Models::new(o)));
    models.check()?;
    let latin: &'static LatinWords = Box::leak(Box::new(LatinWords::of(&data.dictionary)));
    let maker = Maker { data, index: engine::index(data), latin, models, use_: learning_use(o)? };
    let dir = Temp::new()?;
    let record = if seed.is_empty() { None } else { Some(seeded(&maker, &seed, &dir.0)?) };
    let mut outcomes = Vec::new();
    for (number, scenario) in scenarios.iter().enumerate() {
        let file = match &record {
            None => None,
            Some(record) => {
                let copy = dir.0.join(format!("{number}-{FILE}"));
                std::fs::copy(record, &copy).or_else(|e| fail(e.to_string()))?;
                Some(Arc::new(StdFile { file: copy }) as _)
            }
        };
        let run = Run {
            maker: &maker,
            scenario,
            number,
            user: EvalUser::kept(maker.model(), file),
            sessions: HashMap::new(),
            active: None,
            context: None,
            reached: 0,
            typing: false,
            predicting: false,
            undriven: false,
            commits: Vec::new(),
            pending: scenario.pending.clone(),
            out: Vec::new(),
        };
        outcomes.extend(run.run());
    }
    report(&scenarios, &outcomes);
    let checked = outcomes.iter().any(|o| o.status.checked());
    if !checked {
        println!("no expectation checked in {}", scripts.display());
    }
    let failed = !checked || outcomes.iter().any(|o| o.status == Status::Fail);
    Ok((o.has("gate") && failed) as i32)
}

/// A directory of this run's own, gone with it.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Result<Temp> {
        let dir = std::env::temp_dir().join(format!("youmo-eval-{}", std::process::id()));
        std::fs::create_dir_all(&dir).or_else(|e| fail(format!("{}: {e}", dir.display())))?;
        Ok(Temp(dir))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_reads_its_steps_repeats_unrolled() {
        let script = "# a comment\nscenario one\npending later\nctx \"我 \"\nrepeat 2 {\ntype ni kb=t9\nexpect first 你\n}\n\
                      scenario two\nimport 幽默 you'mo\nexpect within3 幽默\nexpect lacks 默\n";
        let read = parse("x.txt", script).unwrap_or_else(|e| panic!("{}", e.0));
        assert_eq!(read.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        assert_eq!(read[0].pending.as_deref(), Some("later"));
        assert!(matches!(&read[0].steps[0].act, Act::Ctx { text, cleared: false } if text == "我 "));
        assert_eq!(expects(&read[0].steps), vec![(7, "expect first 你".to_string()); 2]);
        assert!(matches!(&read[1].steps[0].act, Act::Import(_, reading) if lossy(reading) == "you mo"));
        for (wrong, why) in [
            ("type ni", "x.txt:1: before any scenario: type ni"),
            ("scenario a\nrepeat 2 {", "x.txt:2: repeat not closed"),
            ("scenario a\n}", "x.txt:2: no repeat to close: }"),
            ("scenario a\nspace\npending x", "x.txt:3: pending goes first: pending x"),
            ("scenario a\nexpect before 你", "x.txt:2: 2 words wanted: expect before 你"),
            ("scenario a\nfly", "x.txt:2: unknown: fly"),
        ] {
            assert_eq!(parse("x.txt", wrong).err().map(|e| e.0).as_deref(), Some(why));
        }
    }

    #[test]
    fn expectations_hold_as_their_kinds_say() {
        let list: Vec<String> = "甲 乙 丙 丁".split(' ').map(Into::into).collect();
        let holds = |e: &str| Expect::parse(e, e).is_ok_and(|e| e.holds(&list));
        for yes in [
            "first 甲",
            "notfirst 乙",
            "before 甲 丙",
            "before 甲 戊",
            "has 丁",
            "lacks 戊",
            "top2 甲,乙",
            "within3 丙",
            "lacks3 丁",
            "lacks3 戊",
        ] {
            assert!(holds(yes), "{yes}");
        }
        for no in [
            "first 乙",
            "notfirst 甲",
            "before 丙 甲",
            "before 戊 甲",
            "has 戊",
            "lacks 丁",
            "top2 乙,甲",
            "within3 丁",
            "lacks3 丙",
        ] {
            assert!(!holds(no) && Expect::parse(no, no).is_ok(), "{no}");
        }
        assert!(Expect::parse("", "top0 ").is_err() && Expect::parse("", "near 甲").is_err());
    }

    #[test]
    fn a_pending_expectation_checks_nothing() {
        assert_eq!(
            [Status::Pass, Status::Fail, Status::Pending, Status::Note].map(Status::checked),
            [true, true, false, false]
        );
    }

    #[test]
    fn every_script_parses() {
        let dir = format!("{}/../../ime-eval/data/learn-ux", env!("CARGO_MANIFEST_DIR"));
        let files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
        assert!(files.len() >= 10);
        for f in files {
            let name = f.display().to_string();
            assert!(parse(&name, &std::fs::read_to_string(&f).unwrap()).is_ok_and(|s| !s.is_empty()), "{name}");
        }
    }
}
