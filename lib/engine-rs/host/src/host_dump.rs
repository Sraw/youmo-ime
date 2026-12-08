// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! HostDump: a script of the app's calls into a [HostCore], each line echoed and followed by what the core
//! answered and told, one line each. The Kotlin `HostDump` (lib/engine-binding's tests) writes the same lines for
//! the Kotlin `HostCore`; the two are held line for line (youmo-replay, which also runs them through every binding).
//!
//! Before the first other line, `@` lines set the core up (`@halfwidth 0|1`, `@chttrans a,b`, `@info 0|1`,
//! `@firstrun 0|1`, `@options <ini, escaped>`). Then `> <entry> <args>` calls an entry point, `? <question>` asks,
//! `tick <ms>` moves the clock; `> ownkeys <groups,…|->` tells the layout's own keys, `? conf <path> [<old>]` asks
//! a module's file, `? due` the next timer; `> reload <halfwidth 0|1> <chttrans a,b|-> <mine 0|1>` reads the module
//! files anew, as `reloadConfig` does, with or without the user's own quick input entries. Text arguments run to the end of the line, escaped (`\\`, `\t`, `\n`, `\r`).
//! Two calls are the platform's rather than the core's: `> context <flags> <before>` tells the engines the field's
//! text for the current input method (flags of `lcsSx`, `-` for none: learning, cleared, started, said,
//! selected), and `> remember|unremember|offershown` send the virtual `REMEMBER` key with its payload, as the
//! offer strip's taps do.

use youmo_engine::runtime::keyboard::REMEMBER;
use youmo_engine::session::{Action, Context};
use youmo_engine::text::Text;

use crate::FormattedText;
use crate::chinese_modules::ModuleFiles;
use crate::engine_options::EngineOptions;
use crate::host_core::HostCore;
use crate::host_events::{CandidateEntry, HostEvent, Persist};
use crate::input_contexts::SwitchReason;
use crate::key::{Key, KeySyms};
use crate::panel::LayoutHint;
use crate::status_area::StatusEntry;

/// The `@` lines: how the core is made.
pub struct DumpSetup {
    pub half_width: bool,
    pub chttrans: Vec<String>,
    pub show_info: bool,
    pub first_run: bool,
    pub options: EngineOptions,
}

impl Default for DumpSetup {
    fn default() -> Self {
        Self {
            half_width: false,
            chttrans: Vec::new(),
            show_info: true,
            first_run: true,
            options: EngineOptions::new(),
        }
    }
}

impl DumpSetup {
    /// False if [line] is not an `@` line.
    pub fn line(&mut self, line: &str) -> bool {
        let Some(rest) = line.strip_prefix('@') else { return false };
        let (key, value) = rest.split_once(' ').unwrap_or((rest, ""));
        match key {
            "halfwidth" => self.half_width = value == "1",
            "chttrans" => self.chttrans = list(value),
            "info" => self.show_info = value == "1",
            "firstrun" => self.first_run = value == "1",
            "options" => self.options.load(&unesc(value), false),
            _ => panic!("unknown setup line {line}"),
        }
        true
    }
}

/// `> reload`'s arguments: what the module files say now.
pub struct DumpReload {
    pub half_width: bool,
    pub chttrans: Vec<String>,
    pub mine: bool,
}

/// The platform's side of a dump: the engines' clock, their `context`, and the module files read anew.
pub struct DumpPlatform<'a> {
    /// Told the clock's time before the core runs at it (the engines' clock follows the host's).
    pub at: &'a mut dyn FnMut(i64),
    /// The platform's `engines.context`.
    pub context: &'a mut dyn FnMut(&str, &Context, bool) -> bool,
    pub files: &'a mut dyn FnMut(DumpReload) -> ModuleFiles,
}

/// [line] on [core], echoed, with its answer and the events it made.
pub fn line(core: &mut HostCore<'_>, line: &str, platform: &mut DumpPlatform<'_>, out: &mut String) {
    let at = &mut platform.at;
    if line.is_empty() || line.starts_with('#') {
        return;
    }
    out.push_str(line);
    out.push('\n');
    if let Some(ms) = line.strip_prefix("tick ") {
        let until = core.uptime() + ms.parse::<i64>().expect("tick's millis");
        while let Some(due) = core.next_due().filter(|d| *d <= until) {
            at(due);
            core.advance_to(due);
        }
        at(until);
        core.advance_to(until);
    }
    // the answer after what the call told, as the Kotlin side's listener writes events as they come
    let mut answer = String::new();
    if let Some(entry) = line.strip_prefix("> ") {
        call(core, entry, platform, &mut answer);
    } else if let Some(question) = line.strip_prefix("? ") {
        ask(core, question, &mut answer);
    } else if !line.starts_with("tick ") {
        panic!("unknown line {line}");
    }
    for e in core.take_events() {
        event(&e, out);
    }
    out.push_str(&answer);
}

fn call(core: &mut HostCore<'_>, entry: &str, platform: &mut DumpPlatform<'_>, out: &mut String) {
    let (verb, args) = entry.split_once(' ').unwrap_or((entry, ""));
    let a: Vec<&str> = args.split(' ').collect();
    let int = |i: usize| a[i].parse::<i32>().expect("a number");
    let rest = |i: usize| unesc(&a[i..].join(" "));
    let answer = match verb {
        "activate" => {
            core.activate(int(0));
            None
        }
        "deactivate" => {
            core.deactivate(int(0));
            None
        }
        "focus" => {
            core.focus(a[0] == "1");
            None
        }
        "focusoutin" => {
            core.focus_out_in();
            None
        }
        "caps" => {
            core.set_capabilities(a[0].parse().expect("flags"));
            None
        }
        "key" => {
            let flag = |f: &str| a[2..].contains(&f);
            let ts = a[2..].iter().find_map(|f| f.strip_prefix("ts=")).map_or(-1, |t| t.parse().expect("ts"));
            Some(core.send_key(Key::new(int(0), int(1)), flag("up"), flag("virtual"), ts, None))
        }
        "type" => {
            let mut took = true;
            for c in rest(0).encode_utf16() {
                took &= core.send_key(Key::new(i32::from(c), 0), false, true, -1, None);
            }
            Some(took)
        }
        "select" => Some(core.select(int(0), &if a.len() > 1 { rest(1) } else { String::new() })),
        "quick" => {
            core.trigger_quick_phrase();
            None
        }
        "requick" => {
            core.refresh_quick_phrase();
            None
        }
        "unicode" => {
            core.trigger_unicode();
            None
        }
        "action" => {
            core.activate_action(int(0));
            None
        }
        "options" => {
            let mut options = EngineOptions::new();
            options.load(&rest(0), false);
            core.configure(&options);
            None
        }
        "reset" => {
            core.reset(a[0] == "drop");
            None
        }
        "commitcode" => Some(core.commit_code()),
        "droppred" => Some(core.drop_predictions()),
        "cursor" => {
            core.move_cursor(int(0));
            None
        }
        "ownkeys" => {
            let own = rest(0);
            core.set_own_keys((own != "-").then(|| own.split(',').map(String::from).collect()));
            None
        }
        "reload" => {
            let chttrans = if a[1] == "-" { Vec::new() } else { list(a[1]) };
            core.reload_modules((platform.files)(DumpReload { half_width: a[0] == "1", chttrans, mine: a[2] == "1" }));
            None
        }
        "candaction" => {
            core.trigger_candidate_action(int(0), int(1), &rest(2));
            None
        }
        // no text: the one shown at the index, as the random scripts cannot know it
        "act" => {
            let text = if a.len() > 2 {
                rest(2)
            } else {
                core.candidates(int(0), 1).first().map_or(String::new(), |c| String::from_utf16_lossy(&c.text))
            };
            Some(core.act_on_candidate(int(0), int(1), &text))
        }
        "paging" => {
            core.set_candidate_paging_mode(int(0));
            None
        }
        "page" => {
            core.offset_candidate_page(int(0));
            None
        }
        "toggle" => {
            core.toggle();
            None
        }
        "enumerate" => {
            core.enumerate(a[0] == "1");
            None
        }
        "im" => {
            core.set_current_input_method(a[0]);
            None
        }
        "switch" => {
            core.switch_input_method(a[0]);
            None
        }
        "ims" => {
            core.set_input_methods(&list(a[0]));
            None
        }
        "context" => {
            let flag = |f: char| a[0].contains(f);
            let mut c = Context::of(u16s(&rest(1)));
            c.cleared = flag('c');
            c.started = flag('s');
            c.said = flag('S');
            c.selected = flag('x');
            Some((platform.context)(&core.current_input_method(), &c, flag('l')))
        }
        "remember" => Some(remember(core, Action::Remember { id: int(0), index: int(1), before: u16s(&rest(2)) })),
        "unremember" => Some(remember(core, Action::Unremember { text: u16s(&unesc(a[0])), code: u16s(&unesc(a[1])) })),
        "offershown" => Some(remember(core, Action::OfferShown(int(0)))),
        _ => panic!("unknown entry {entry}"),
    };
    if let Some(took) = answer {
        out.push_str(&format!("= {}\n", u8::from(took)));
    }
}

// the offer strip's tap: a virtual key carrying what was tapped
fn remember(core: &mut HostCore<'_>, payload: Action) -> bool {
    core.send_key(Key::new(KeySyms::from_unicode(REMEMBER), 0), false, true, -1, Some(payload))
}

fn u16s(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn ask(core: &mut HostCore<'_>, question: &str, out: &mut String) {
    let (verb, args) = question.split_once(' ').unwrap_or((question, ""));
    let a: Vec<&str> = args.split(' ').collect();
    let int = |i: usize| a[i].parse::<i32>().expect("a number");
    match verb {
        "empty" => out.push_str(&format!("= {}\n", u8::from(core.is_empty()))),
        "im" => out.push_str(&format!("= {}\n", core.current_input_method())),
        "candidates" => {
            let list = core.candidates(int(0), int(1));
            out.push_str(&format!("= {}\n", list.len()));
            candidates(&list, out);
        }
        "actions" => {
            for (id, text) in core.candidate_actions(int(0)) {
                out.push_str(&format!("a\t{id}\t{}\n", esc(&text)));
            }
        }
        "status" => statuses(&core.status_area(), out),
        "punc" => out.push_str(&format!("= {}\n", pairs(&core.punctuation_keys()))),
        "startpunc" => out.push_str(&format!("= {}\n", pairs(&core.start_punctuation_keys()))),
        "shown" => {
            let shown = core.shown_text(&unesc(args));
            out.push_str(&format!("= {}\n", t(&shown)));
        }
        "profile" => out.push_str(&format!("= {}\n", esc(&core.profile().text()))),
        "conf" => {
            let (path, old) = args.split_once(' ').map_or((args, None), |(p, o)| (p, Some(unesc(o))));
            out.push_str(&format!("= {}\n", core.conf(path, old.as_deref()).map_or("-".into(), |t| esc(&t))));
        }
        "due" => out.push_str(&format!("= {}\n", core.next_due().map_or("-".into(), |d| d.to_string()))),
        _ => panic!("unknown question {question}"),
    }
}

/// One event's lines.
pub fn event(e: &HostEvent, out: &mut String) {
    let line = match e {
        HostEvent::Commit(text, cursor) => format!("commit\t{}\t{cursor}", t(text)),
        HostEvent::ClientPreedit(text) => format!("clientpreedit\t{}", ft(text)),
        HostEvent::InputPanel { preedit, aux_up, aux_down, quick_phrase, code } => format!(
            "panel\t{}\t{}\t{}\t{}\t{}",
            ft(preedit),
            ft(aux_up),
            ft(aux_down),
            u8::from(*quick_phrase),
            u8::from(*code)
        ),
        HostEvent::Candidates { total, candidates: list, predicting, lead, lead_in } => {
            out.push_str(&format!("e\tcandidates\t{total}\t{}\t{lead}\t{lead_in}\n", u8::from(*predicting)));
            candidates(list, out);
            return;
        }
        HostEvent::Paged { candidates: list, cursor_index, has_prev, has_next, layout_hint } => {
            let hint = match layout_hint {
                LayoutHint::NotSet => "NotSet",
                LayoutHint::Vertical => "Vertical",
                LayoutHint::Horizontal => "Horizontal",
            };
            out.push_str(&format!(
                "e\tpaged\t{cursor_index}\t{}\t{}\t{hint}\n",
                u8::from(*has_prev),
                u8::from(*has_next)
            ));
            candidates(list, out);
            return;
        }
        HostEvent::Key { sym, states, unicode, up, timestamp } => {
            format!("key\t{sym}\t{states}\t{unicode}\t{}\t{timestamp}", u8::from(*up))
        }
        HostEvent::DeleteSurrounding(before, after) => format!("delete\t{before}\t{after}"),
        HostEvent::InputMethodChanged(im) => format!("imchanged\t{im}"),
        HostEvent::SwitchInputMethod(reason, old) => format!("switch\t{}\t{old}", reason_name(*reason)),
        HostEvent::StatusArea { entries, im, punctuation, full_width } => {
            out.push_str(&format!("e\tstatus\t{im}\t{}\t{}\n", u8::from(*full_width), pairs(punctuation)));
            statuses(entries, out);
            return;
        }
        HostEvent::PunctuationAsTyped(marks) => {
            let mut m: Vec<String> = marks.iter().map(|s| esc(s)).collect();
            m.sort();
            format!("astyped\t{}", m.join(" "))
        }
        HostEvent::WordOffer(None) => "offer\t-".to_string(),
        HostEvent::WordOffer(Some(o)) => {
            let words: Vec<String> = o.words.iter().map(|w| format!("{}:{}", t(&w.text), t(&w.code))).collect();
            format!("offer\t{}\t{}", o.id, words.join(" "))
        }
        HostEvent::WordRemembered(w) => format!("remembered\t{}\t{}", t(&w.text), t(&w.code)),
        HostEvent::Tip(text) => format!("tip\t{}", esc(text)),
        HostEvent::QuickPhraseUsed(entry, at) => format!(
            "quickused\t{}\t{}\t{}\t{}\t{at}",
            esc(&entry.key),
            esc(&entry.content),
            esc(&entry.note),
            esc(&entry.folder)
        ),
        HostEvent::QuickPhraseAdd => "quickadd".to_string(),
        HostEvent::Persist(Persist::ProfileChanged(p)) => format!("persist\tprofile\t{}", esc(&p.text())),
        HostEvent::Persist(Persist::ConfChanged(path)) => format!("persist\tconf\t{}", esc(path)),
    };
    out.push_str("e\t");
    out.push_str(&line);
    out.push('\n');
}

fn reason_name(r: SwitchReason) -> &'static str {
    match r {
        SwitchReason::Trigger => "Trigger",
        SwitchReason::Deactivate => "Deactivate",
        SwitchReason::AltTrigger => "AltTrigger",
        SwitchReason::Activate => "Activate",
        SwitchReason::Enumerate => "Enumerate",
        SwitchReason::GroupChange => "GroupChange",
        SwitchReason::CapabilityChanged => "CapabilityChanged",
        SwitchReason::Other => "Other",
    }
}

fn candidates(list: &[CandidateEntry], out: &mut String) {
    for c in list {
        let readings: Vec<String> = c.readings.iter().map(|r| t(r)).collect();
        out.push_str(&format!("c\t{}\t{}\t{}\t{}\n", t(&c.label), t(&c.text), t(&c.comment), readings.join(" ")));
    }
}

fn statuses(entries: &[StatusEntry], out: &mut String) {
    for s in entries {
        out.push_str(&format!(
            "s\t{}\t{}\t{}\t{}\t{}\n",
            s.id,
            esc(&s.name),
            esc(&s.icon),
            esc(&s.short_text),
            u8::from(s.active)
        ));
    }
}

/// Key to mark, sorted by key: the Kotlin side's is a map.
fn pairs(p: &[(Text, Text)]) -> String {
    let mut v: Vec<String> = p.iter().map(|(k, m)| format!("{}={}", t(k), t(m))).collect();
    v.sort();
    v.join(" ")
}

fn ft(f: &FormattedText) -> String {
    let segments: Vec<String> = f.strings.iter().zip(&f.flags).map(|(s, flag)| format!("{}:{flag}", t(s))).collect();
    format!("{}@{}", segments.join(";"), f.cursor)
}

fn t(text: &[u16]) -> String {
    esc(&String::from_utf16_lossy(text))
}

fn list(s: &str) -> Vec<String> {
    s.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

pub fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}
