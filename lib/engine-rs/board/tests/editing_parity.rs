//! Editing as Kotlin's ime-core does it (parity/editing/, written by ime-eval's EditingParityTest): code points,
//! the cursor tracker and the fake editor, a state line after each script line. Surrogates are written `\uXXXX`.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use youmo_board::arrows::ArrowKeys;
use youmo_board::code_route::{CodeInField, Route, takes};
use youmo_board::commit_check::CommitCheck;
use youmo_board::context::{Context, ContextCaret, Edit};
use youmo_board::cursor::{CursorRange, CursorTracker};
use youmo_board::editor::Editor;
use youmo_board::fake::FakeEditor;
use youmo_board::field::{ArrowAction, ContextReads, Direction, EditorTraits, NumberKind, on_arrow, on_return};
use youmo_board::formatted::FormattedText;
use youmo_board::forwarded::{self, StickyMetaState};
use youmo_board::memory::ContextMemory;
use youmo_board::pieces::{cluster_bounds, split};
use youmo_board::policy::FieldPolicy;
use youmo_board::posted::{Deletion, KeptCommits, LastPosted, PostedCommit, PostedField, Sent, SettleWaiters};
use youmo_board::session::{CursorUpdate, EditingSession, Kind, Taken};
use youmo_board::text::{is_high_surrogate, is_low_surrogate, length_of_first, length_of_last};
use youmo_board::watched::WatchedEditor;

const TRIM: usize = 6;

fn esc(s: &[u16]) -> String {
    let mut out = String::new();
    for &u in s {
        if is_high_surrogate(u) || is_low_surrogate(u) {
            out.push_str(&format!("\\u{u:04X}"));
        } else {
            out.push(char::from_u32(u32::from(u)).unwrap());
        }
    }
    out
}

fn untok(t: &str) -> Vec<u16> {
    let s = t.strip_prefix('=').unwrap();
    let mut out = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        if let Some(hex) = rest.strip_prefix("\\u") {
            out.push(u16::from_str_radix(&hex[..4], 16).unwrap());
            rest = &hex[4..];
        } else {
            let c = rest.chars().next().unwrap();
            let mut b = [0; 2];
            out.extend_from_slice(c.encode_utf16(&mut b));
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn opt(n: Option<usize>) -> String {
    n.map_or_else(|| "null".into(), |n| n.to_string())
}

fn same(name: &str, run: impl Fn(&[&str]) -> Vec<String>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/editing");
    let input = std::fs::read_to_string(format!("{dir}/{name}-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/{name}.tsv")).unwrap();
    let lines: Vec<&str> = input.lines().collect();
    let made = run(&lines);
    let expected: Vec<&str> = expected.lines().collect();
    assert_eq!(made.len(), expected.len(), "{name}: line count");
    for (i, (m, e)) in made.iter().zip(&expected).enumerate() {
        assert_eq!(m, e, "{name}.tsv line {}: {}", i + 1, lines[i]);
    }
}

#[test]
fn code_points_as_kotlin() {
    same("code-points", |lines| {
        lines
            .iter()
            .map(|line| {
                let t = untok(line);
                let last: Vec<String> = (0..=5).map(|n| opt(length_of_last(&t, n))).collect();
                let first: Vec<String> = (0..=5).map(|n| opt(length_of_first(&t, n))).collect();
                format!("{}\t{}", last.join(" "), first.join(" "))
            })
            .collect()
    });
}

#[test]
fn cursor_tracker_as_kotlin() {
    same("cursor", |lines| {
        let mut t = CursorTracker::new();
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let i = |k: usize| f[k].parse::<i32>().unwrap();
                let result = match f[0] {
                    "new" => {
                        t = CursorTracker::new();
                        "-".to_string()
                    }
                    "reset" => {
                        t.reset_to(i(1), i(2));
                        "-".into()
                    }
                    "start" => {
                        t.start_input(i(1) == 1, i(2), i(3));
                        "-".into()
                    }
                    "predict" => {
                        t.predict(i(1), i(2));
                        "-".into()
                    }
                    "offset" => {
                        t.predict_offset(i(1), i(2));
                        "-".into()
                    }
                    "consume" => t.consume(i(1), i(2)).to_string(),
                    _ => panic!("{line}"),
                };
                format!("{result}\t{}\t{}\t{}\t{}", t.current, t.latest(), t.settled(), t.changes())
            })
            .collect()
    });
}

fn apply(e: &mut FakeEditor, line: &str) -> String {
    let f: Vec<&str> = line.split(' ').collect();
    let i = |k: usize| f[k].parse::<i32>().unwrap();
    let s = |k: usize| untok(f[k]);
    let done = "-".to_string();
    match f[0] {
        "commit" => e.commit_text(&s(1), i(2)).to_string(),
        "compose" => {
            e.set_composing_text(&s(1), i(2));
            done
        }
        "select" => {
            e.set_selection(i(1), i(2));
            done
        }
        "finish" => {
            e.finish_composing_text();
            done
        }
        "region" => {
            e.set_composing_region(i(1), i(2));
            done
        }
        "before" => e.text_before_cursor(i(1)).map_or_else(|| "null".into(), |t| esc(&t)),
        "after" => e.text_after_cursor(i(1)).map_or_else(|| "null".into(), |t| esc(&t)),
        "delete" => {
            e.delete_surrounding_text(i(1), i(2), i(3) == 1);
            done
        }
        "batch" => {
            e.begin_batch();
            let r = e.commit_text(&s(1), 1);
            e.end_batch();
            r.to_string()
        }
        "appSets" => {
            e.app_sets_text(&s(1));
            done
        }
        "appReplace" => {
            e.app_replace(i(1), i(2), &s(3));
            done
        }
        "appDrop" => {
            e.app_drop_span();
            done
        }
        "appSelect" => {
            e.report_selection(i(1), i(2));
            done
        }
        "avail" => {
            e.available = i(1) == 1;
            done
        }
        "drops" => {
            e.drops_writes = i(1) == 1;
            done
        }
        "reveal" => {
            e.reveal_limit = f[1].parse().ok();
            done
        }
        "snap" => {
            e.snapshots = i(1) == 1;
            done
        }
        "region?" => e.composing_region().map_or_else(|| "null".into(), |r| r.to_string()),
        "rewriter" => {
            e.rewriter = (f[1] == "trim")
                .then(|| -> youmo_board::fake::Rewriter { Box::new(|t: &[u16]| t[..t.len().min(TRIM)].to_vec()) });
            done
        }
        "fails" => {
            let n: Option<usize> = f[1].parse().ok();
            e.commit_fails = Box::new(move |t: &[u16]| n.is_some_and(|n| t.len() > n));
            done
        }
        _ => panic!("{line}"),
    }
}

#[test]
fn fake_editor_as_kotlin() {
    same("fake-editor", |lines| {
        let mut e = FakeEditor::with_text("");
        let mut seen = 0;
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let result = if f[0] == "new" {
                    e = FakeEditor::new(&untok(f[1]), f[2].parse().unwrap(), f[3] == "1");
                    seen = 0;
                    "-".to_string()
                } else {
                    apply(&mut e, line)
                };
                let calls: Vec<String> = e.calls[seen..].iter().map(|c| esc(c)).collect();
                seen = e.calls.len();
                let (ss, se) = e.selection();
                let (cs, ce) = e.composing();
                format!(
                    "{}\t{}\t{ss} {se}\t{cs} {ce}\t{} {}\t{result}\t{}",
                    esc(e.text()),
                    String::from_utf8(e.owners().to_vec()).unwrap(),
                    e.batch_depth(),
                    e.max_batch_depth(),
                    calls.join(" ; ")
                )
            })
            .collect()
    });
}

fn traits(token: &str) -> EditorTraits {
    let p: Vec<&str> = token.split(',').collect();
    let b = |i: usize| p[0].as_bytes()[i] == b'1';
    EditorTraits {
        is_raw_key_input: b(0),
        is_uri: b(1),
        is_email: b(2),
        is_password: b(3),
        is_number: b(4),
        is_search: b(5),
        is_sensitive: b(6),
        accepts_delete_surrounding: b(7),
        no_enter_action: b(8),
        sends: b(9),
        is_multi_line: b(10),
        shows_lines: b(11),
        is_short_message: b(12),
        is_plain_text: b(13),
        number: match p[1] {
            "N" => Some(NumberKind::Number),
            "P" => Some(NumberKind::Phone),
            "D" => Some(NumberKind::DateTime),
            _ => None,
        },
        custom_action_id: p[2].parse().ok(),
        ime_action: p[3].parse().ok(),
    }
}

fn route_name(r: Option<Route>) -> &'static str {
    match r {
        None => "null",
        Some(Route::Field) => "FIELD",
        Some(Route::Strip) => "STRIP",
    }
}

#[test]
fn field_rules_as_kotlin() {
    same("field", |lines| {
        let mut code = CodeInField::new();
        let mut sticky = StickyMetaState::default();
        let mut reads = ContextReads::default();
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let i = |k: usize| f[k].parse::<i32>().unwrap();
                let text = |k: usize| (f[k] != "null").then(|| untok(f[k]));
                let unit = |code: &CodeInField| format!("-\t{} {}", code.fallen_back(), route_name(code.route()));
                match f[0] {
                    "traits" => {
                        let t = traits(f[1]);
                        let (before, after) = (text(5), text(6));
                        let dir = if f[2] == "L" { Direction::Left } else { Direction::Right };
                        let arrow = on_arrow(
                            &t,
                            dir,
                            i(3),
                            i(4),
                            |n| before.map(|b| b[b.len().saturating_sub(n as usize)..].to_vec()),
                            |n| after.map(|a| a[..a.len().min(n as usize)].to_vec()),
                        );
                        format!("{}\t{}\t{arrow}", on_return(&t), takes(&t))
                    }
                    "start" => {
                        code.start_input(&traits(f[1]), i(2) == 1);
                        unit(&code)
                    }
                    "view" => {
                        code.start_input_view(&traits(f[1]));
                        unit(&code)
                    }
                    "finish" => {
                        code.finish_input();
                        unit(&code)
                    }
                    "fallBack" => {
                        code.fall_back();
                        unit(&code)
                    }
                    "floats" => {
                        code.floats();
                        unit(&code)
                    }
                    "route" => {
                        let r = code.decide(i(1) == 1, text(2).as_deref(), CursorRange::new(i(3), i(4)), i(5) == 1);
                        format!("{}\t{} {}", route_name(r), code.fallen_back(), route_name(code.route()))
                    }
                    "decide" => forwarded::decide(i(1), i(2) == 1, i(3)).to_string(),
                    "down" => {
                        sticky.on_modifier_down(i(1));
                        "-".into()
                    }
                    "up" => sticky.on_modifier_up(i(1)).to_string(),
                    "picker" => forwarded::opens_character_picker(i(1)).to_string(),
                    "ask" => reads.ask().to_string(),
                    "latest" => reads.is_latest(i(1)).to_string(),
                    "forget" => {
                        reads.forget();
                        "-".into()
                    }
                    _ => panic!("{line}"),
                }
            })
            .collect()
    });
}

fn units(line: &str) -> Vec<u16> {
    if line == "-" { Vec::new() } else { line.split(' ').map(|h| u16::from_str_radix(h, 16).unwrap()).collect() }
}

#[test]
fn graphemes_as_kotlin() {
    same("graphemes", |lines| {
        lines
            .iter()
            .map(|line| {
                let t = units(line);
                let bounds: Vec<String> = cluster_bounds(&t).iter().map(usize::to_string).collect();
                let cuts: Vec<String> = [2, 3, 4, 5, 8]
                    .iter()
                    .map(|&max| split(&t, max).iter().map(|p| p.len().to_string()).collect::<Vec<_>>().join(" "))
                    .collect();
                format!("{}\t{}", bounds.join(" "), cuts.join("\t"))
            })
            .collect()
    });
}

fn tok(s: &[u16]) -> String {
    format!("={}", esc(s))
}

fn maybe(t: &str) -> Option<Vec<u16>> {
    (t != "null").then(|| untok(t))
}

#[test]
fn context_memory_as_kotlin() {
    same("context-memory", |lines| {
        let mut m = ContextMemory::new(5, 10, 3);
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let n = |k: usize| f[k].parse::<i64>().unwrap();
                match f[0] {
                    "focus" => m.focus((f[1] != "null").then(|| f[1].to_owned())),
                    "remembers" => return m.remembers(n(1)).to_string(),
                    "context" => {
                        let mut asked = false;
                        let got = m.context(&untok(f[1]), n(2), || {
                            asked = true;
                            maybe(f[3])
                        });
                        return format!("{} {asked}", tok(&got));
                    }
                    "committed" => m.committed(&untok(f[1]), n(2) as i32, n(3)),
                    "cut" => m.cut(),
                    "deleted" => m.deleted(),
                    "backspace" => m.backspace(n(1) as i32, n(2) as i32),
                    _ => panic!("{line}"),
                }
                "-".into()
            })
            .collect()
    });
}

#[test]
fn field_policy_as_kotlin() {
    same("field-policy", |lines| {
        let mut p = FieldPolicy::new(ContextMemory::new(5, 10, 3));
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let reads = std::cell::RefCell::new(String::new());
                let before = || {
                    reads.borrow_mut().push('b');
                    maybe(f[2])
                };
                let after = || {
                    reads.borrow_mut().push('a');
                    maybe(f[3])
                };
                let out = match f[0] {
                    "focus" => p.focus_another(f[1], f[2] == "1", f[3] == "1").to_string(),
                    "im" => p.input_method_changed(f[1]).to_string(),
                    "finish" => {
                        p.finish();
                        "-".into()
                    }
                    "pairs" => p.pairs(f[1] == "1", f[2] == "1", f[3] == "1").to_string(),
                    "committed" => {
                        p.memory.committed(&untok(f[1]), -1, f[2].parse().unwrap());
                        "-".into()
                    }
                    "context" => p.context(f[1].parse().unwrap(), before, after).map_or("null".into(), |c| tok(&c)),
                    "told" => p.told(f[1].parse().unwrap(), before, after, f[4] == "1", f[5] == "1").map_or_else(
                        || "null".into(),
                        |c| {
                            format!(
                                "{} {} {} {} {} {} {}",
                                tok(&c.before),
                                c.cleared,
                                c.host,
                                c.started,
                                c.after.map_or("null".into(), |a| tok(&a)),
                                c.selected,
                                c.said
                            )
                        },
                    ),
                    _ => panic!("{line}"),
                };
                let reads = reads.into_inner();
                format!("{out}\t{}\t{} {}", if reads.is_empty() { "-" } else { &reads }, p.password(), p.sensitive())
            })
            .collect()
    });
}

#[test]
fn arrow_keys_as_kotlin() {
    same("arrow-keys", |lines| {
        let mut selection = CursorTracker::new();
        let mut keys = ArrowKeys::new(4);
        let mut text: Vec<u16> = Vec::new();
        let (mut start, mut end) = (0usize, 0usize);
        let mut moved: VecDeque<i32> = VecDeque::new();
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let mut reads = Vec::new();
                let mut report = |selection: &mut CursorTracker, keys: &mut ArrowKeys, text: &[u16], s: i32, e: i32| {
                    start = s.clamp(0, text.len() as i32) as usize;
                    end = e.clamp(0, text.len() as i32) as usize;
                    let consumed = selection.consume(start as i32, end as i32);
                    keys.cursor_reported(selection, start as i32, end as i32);
                    consumed.to_string()
                };
                let out = match f[0] {
                    "new" => {
                        text = untok(f[1]);
                        start = f[2].parse().unwrap();
                        end = start;
                        selection = CursorTracker::new();
                        selection.reset_to(start as i32, end as i32);
                        keys = ArrowKeys::new(4);
                        moved.clear();
                        "-".into()
                    }
                    "arrow" => {
                        let answers = f[3] == "1";
                        let reads = std::cell::RefCell::new(&mut reads);
                        let direction = if f[1] == "L" { Direction::Left } else { Direction::Right };
                        let action = keys.on_arrow(
                            &selection,
                            &traits(f[2]),
                            direction,
                            |n| {
                                reads.borrow_mut().push(format!("b{n}"));
                                answers.then(|| text[start.saturating_sub(n as usize)..start].to_vec())
                            },
                            |n| {
                                reads.borrow_mut().push(format!("a{n}"));
                                answers.then(|| text[end..(end + n as usize).min(text.len())].to_vec())
                            },
                        );
                        if let ArrowAction::MoveCursor(p) = action {
                            moved.push_back(p);
                        }
                        action.to_string()
                    }
                    "report" if f[1] == "next" => match moved.pop_front() {
                        Some(p) => report(&mut selection, &mut keys, &text, p, p),
                        None => "none".into(),
                    },
                    "report" => report(&mut selection, &mut keys, &text, f[1].parse().unwrap(), f[2].parse().unwrap()),
                    "predict" => {
                        selection.predict(f[1].parse().unwrap(), f[2].parse().unwrap());
                        "-".into()
                    }
                    "text" => {
                        text = untok(f[1]);
                        start = start.min(text.len());
                        end = end.min(text.len());
                        "-".into()
                    }
                    "forget" => {
                        keys.forget();
                        "-".into()
                    }
                    _ => panic!("{line}"),
                };
                let reads = if reads.is_empty() { "-".into() } else { reads.join(" ") };
                format!("{out}\t{reads}\t{}", selection.latest())
            })
            .collect()
    });
}

#[test]
fn commit_check_as_kotlin() {
    same("commit-check", |lines| {
        let mut e = FakeEditor::new(&[], 0, false);
        let mut now = 0i64;
        let changes = std::rc::Rc::new(std::cell::Cell::new(0));
        let mut c = CommitCheck::default();
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let i = |k: usize| f[k].parse::<i32>().unwrap();
                let out = match f[0] {
                    "new" => {
                        e = FakeEditor::new(&untok(f[1]), i(2), false);
                        c = CommitCheck::default();
                        c.set_on(true);
                        let counted = changes.clone();
                        c.changed = Some(Box::new(move |_| counted.set(counted.get() + 1)));
                        changes.set(0);
                        "-".into()
                    }
                    "send" => {
                        let t = untok(f[1]);
                        let plain = f[2] == "1";
                        let at = e.selection().0;
                        let before = c.before(&mut e, &t, at, plain);
                        let r = e.commit_text(&t, 1);
                        c.committed(&mut e, &t, before.as_deref(), if plain { at + t.len() as i32 } else { -1 }, now);
                        format!("{} {r}", before.map_or("null".into(), |b| esc(&b)))
                    }
                    "on" => {
                        c.set_on(f[1] == "1");
                        "-".into()
                    }
                    "toWrite" => {
                        c.to_write = f[1] == "1";
                        "-".into()
                    }
                    "committed" => {
                        c.committed(&mut e, &untok(f[1]), None, i(2), now);
                        "-".into()
                    }
                    "tick" => {
                        now += i64::from(i(1));
                        "-".into()
                    }
                    "left" => c.wait_left(now).to_string(),
                    "reported" => {
                        c.reported();
                        "-".into()
                    }
                    "moved" => {
                        c.moved();
                        "-".into()
                    }
                    "judge" => c.judge(&mut e).to_string(),
                    "take" => esc(&c.take()),
                    "forget" => {
                        c.forget();
                        "-".into()
                    }
                    _ => apply(&mut e, line),
                };
                format!(
                    "{out}\t{} {} {} {}\t{}",
                    esc(c.kept()),
                    c.is_waiting(),
                    c.to_write,
                    changes.get(),
                    esc(e.text())
                )
            })
            .collect()
    });
}

struct SessionRun {
    session: EditingSession<WatchedEditor<FakeEditor>>,
    now: Rc<Cell<i64>>,
    changed: Rc<Cell<i32>>,
    fell: Rc<Cell<i32>>,
    taken: Rc<RefCell<String>>,
    paused: Rc<Cell<i64>>,
    seen: usize,
    queue: VecDeque<[i32; 4]>,
    posted: Option<Posted>,
}

/// What the posted golden adds to a session: kept commits, settle waiters and commits posted to land later.
#[derive(Default)]
struct Posted {
    kept: KeptCommits,
    started: bool,
    shown: Rc<Cell<i32>>,
    settle: SettleWaiters<u64>,
    ids: u64,
    woke: String,
    last_posted: LastPosted,
    asked: VecDeque<PostedCommit>,
    sensitive: bool,
    field: Option<u64>,
    fields: u64,
    field_no: i32,
    deleted: String,
    delay: i64,
    line_no: i64,
    last_due: i64,
    sent: Sent<(i64, PostedCommit)>,
    answered: String,
}

impl Posted {
    fn land(&mut self, session: &mut EditingSession<WatchedEditor<FakeEditor>>, asked: PostedCommit) -> &'static str {
        if !asked.lands(self.field) {
            return "x";
        }
        let mut field = Field {
            session,
            kept: &mut self.kept,
            started: self.started,
            sensitive: self.sensitive,
            deleted: &mut self.deleted,
        };
        self.last_posted.put_in(asked, &mut field);
        "in"
    }

    fn answer(&mut self, session: &mut EditingSession<WatchedEditor<FakeEditor>>) {
        self.answered.clear();
        while let Some((seq, &(due, _))) = self.sent.oldest() {
            if due > self.line_no {
                break;
            }
            let (_, asked) = self.sent.answered(seq).unwrap();
            let landed = self.land(session, asked);
            self.answered.push_str(&format!("{seq}{landed},"));
        }
        self.line_no += 1;
    }

    fn waiter(&mut self, settled: bool, now: i64, id: u64) {
        self.woke.push_str(&format!("{id},"));
        match id % 4 {
            0 => self.settle.drop_all(),
            1 => {
                self.ids += 1;
                if let Some(next) = self.settle.add(now, 0, settled, self.ids) {
                    self.waiter(settled, now, next);
                }
            }
            _ => {}
        }
    }
}

struct Field<'a> {
    session: &'a mut EditingSession<WatchedEditor<FakeEditor>>,
    kept: &'a mut KeptCommits,
    started: bool,
    sensitive: bool,
    deleted: &'a mut String,
}

impl PostedField for Field<'_> {
    fn sensitive(&self) -> bool {
        self.sensitive
    }

    fn composing(&self) -> bool {
        !self.session.composing.is_empty()
    }

    fn cursor(&self) -> &CursorTracker {
        &self.session.selection
    }

    fn text_before(&mut self, length: i32) -> Option<Vec<u16>> {
        self.session.editor.inner.text_before_cursor(length)
    }

    fn delete(&mut self, d: Deletion) {
        self.deleted.push_str(&format!("{}{}", d.count, if d.in_code_points { "c" } else { "u" }));
        self.session.delete_surrounding(d.count, 0, d.in_code_points);
        self.kept.heard(self.session);
    }

    fn commit(&mut self, text: &[u16]) {
        self.kept.write_before_commit(self.session, self.started);
        self.session.commit_text(text, -1);
        self.kept.heard(self.session);
    }
}

fn update_name(u: CursorUpdate) -> String {
    match u {
        CursorUpdate::None => "none".into(),
        CursorUpdate::ResetIfNotEmpty => "reset".into(),
        CursorUpdate::FocusOutIn => "focus".into(),
        CursorUpdate::MovePreeditCursor { code_point_position, update_index } => {
            format!("move {code_point_position} {update_index}")
        }
    }
}

fn formatted(token: &str) -> FormattedText {
    let p: Vec<&str> = token.split(',').collect();
    let pieces = &p[1..];
    FormattedText {
        strings: pieces.iter().map(|t| untok(&t[t.find('=').unwrap()..])).collect(),
        flags: pieces.iter().map(|t| t[..t.find('=').unwrap()].parse().unwrap()).collect(),
        cursor: p[0].parse().unwrap(),
    }
}

impl SessionRun {
    fn new() -> Self {
        let mut run = Self {
            session: EditingSession::new(WatchedEditor::new(FakeEditor::with_text(""), Box::new(|| {}))),
            now: Rc::default(),
            changed: Rc::default(),
            fell: Rc::default(),
            taken: Rc::default(),
            paused: Rc::default(),
            seen: 0,
            queue: VecDeque::new(),
            posted: None,
        };
        run.start(&[], 0, false);
        run
    }

    fn start(&mut self, text: &[u16], cursor: i32, on: bool) {
        self.now.set(0);
        self.changed.set(0);
        self.fell.set(0);
        self.taken.borrow_mut().clear();
        self.paused.set(0);
        self.seen = 0;
        self.queue.clear();
        let changed = self.changed.clone();
        let watched =
            WatchedEditor::new(FakeEditor::new(text, cursor, false), Box::new(move || changed.set(changed.get() + 1)));
        let paused = self.paused.clone();
        let mut s = EditingSession::with(watched, 4, Box::new(move |ms| paused.set(paused.get() + ms)));
        s.commits.set_on(on);
        let now = self.now.clone();
        s.clock = Box::new(move || now.get());
        let fell = self.fell.clone();
        s.code.fell_back = Some(Box::new(move || fell.set(fell.get() + 1)));
        let taken = self.taken.clone();
        s.provisional_taken = Some(Box::new(move |how| {
            taken.borrow_mut().push(match how {
                Taken::Away => 'A',
                Taken::Gone => 'G',
                Taken::Left => 'L',
            })
        }));
        if self.posted.is_some() {
            let mut p = Posted { started: true, field: Some(1), fields: 1, field_no: 1, ..Default::default() };
            let shown = p.shown.clone();
            p.kept.shown_changed = Some(Box::new(move || shown.set(shown.get() + 1)));
            s.commits.changed = Some(p.kept.listener());
            self.posted = Some(p);
        }
        self.session = s;
    }

    fn posted_op(&mut self, f: &[&str]) -> Option<String> {
        let p = self.posted.as_mut()?;
        let s = &mut self.session;
        let now = self.now.get();
        let i = |k: usize| f[k].parse::<i64>().unwrap();
        let b = |k: usize| f[k] == "1";
        match f[0] {
            "kchanged" => p.kept.changed(s),
            "ktick" => p.kept.tick(now, s, p.started),
            "kwrite" => p.kept.write(s, p.started),
            "kbefore" => p.kept.write_before_commit(s, p.started),
            "kcancel" => p.kept.cancel(),
            "started" => p.started = b(1),
            "wadd" => {
                p.ids += 1;
                if let Some(id) = p.settle.add(now, i(1), s.selection.settled(), p.ids) {
                    p.waiter(s.selection.settled(), now, id);
                }
            }
            "wwake" => {
                for id in p.settle.woken(s.selection.settled()) {
                    if let Some(id) = p.settle.take(id) {
                        p.waiter(s.selection.settled(), now, id);
                    }
                }
            }
            "wtick" => {
                while let Some(id) = p.settle.due(now) {
                    p.waiter(s.selection.settled(), now, id);
                }
            }
            "wdrop" => p.settle.drop_all(),
            "post" => p.asked.push_back(PostedCommit::new(p.field, &untok(f[1]), &untok(f[2]))),
            "land" | "postland" => {
                let asked = if f[0] == "land" {
                    let Some(asked) = p.asked.pop_front() else { return Some("-".into()) };
                    asked
                } else {
                    PostedCommit::new(p.field, &untok(f[1]), &untok(f[2]))
                };
                return Some(p.land(s, asked).into());
            }
            "sens" => p.sensitive = b(1),
            "field" => {
                // 2: the same field restarted
                if i(1) < 2 {
                    p.fields += 1;
                    p.field = (i(1) == 1).then_some(p.fields);
                    p.field_no = if i(1) == 0 { 0 } else { p.field_no + 1 };
                    p.last_posted.forget();
                }
            }
            "lforget" => p.last_posted.forget(),
            "~delay" => p.delay = i(1),
            "send" => {
                // the host answers in order: never before the one sent earlier
                let due = (p.line_no + p.delay).max(p.last_due);
                p.last_due = due;
                let seq = p.sent.send((due, PostedCommit::new(p.field, &untok(f[1]), &untok(f[2]))));
                return Some(seq.to_string());
            }
            _ => return None,
        }
        Some("-".into())
    }

    fn e(&mut self) -> &mut FakeEditor {
        &mut self.session.editor.inner
    }

    fn op(&mut self, f: &[&str]) -> String {
        let i = |k: usize| f[k].parse::<i32>().unwrap();
        let b = |k: usize| f[k] == "1";
        let maybe = |k: usize| (f[k] != "null").then(|| untok(f[k]));
        let report = |u: CursorUpdate| update_name(u);
        let s = &mut self.session;
        match f[0] {
            "new" => {
                self.start(&untok(f[1]), i(2), b(3));
                "-".into()
            }
            "pre" => {
                s.update_composing_text(formatted(f[1]), false);
                "-".into()
            }
            "voice" => {
                s.update_composing_text(formatted(f[1]), true);
                "-".into()
            }
            "code" => s.write_code(formatted(f[1])).to_string(),
            "record" => {
                s.set_composing_text(formatted(f[1]));
                "-".into()
            }
            "put" => esc(&s.commit_text(&untok(f[1]), i(2))),
            "around" => {
                s.replace_around(i(1), i(2), &untok(f[3]), i(4));
                "-".into()
            }
            "leave" => {
                s.leave_composition(b(1));
                "-".into()
            }
            "finishC" => {
                s.finish_composition();
                "-".into()
            }
            "resetC" => {
                s.reset_composing_state();
                "-".into()
            }
            "restart" => {
                s.code_restarted(b(1));
                "-".into()
            }
            "vrestart" => {
                s.provisional_restarted(b(1), i(2), i(3));
                "-".into()
            }
            "report" => {
                let (ss, se) = s.editor.inner.selection();
                let (cs, ce) = s.editor.inner.composing();
                report(s.on_cursor_update(ss, se, cs, ce))
            }
            "stash" => {
                let (ss, se) = s.editor.inner.selection();
                let (cs, ce) = s.editor.inner.composing();
                self.queue.push_back([ss, se, cs, ce]);
                "-".into()
            }
            "late" => match self.queue.pop_front() {
                Some([a, b, c, d]) => report(s.on_cursor_update(a, b, c, d)),
                None => "-".into(),
            },
            "jump" => report(s.on_cursor_update(i(1), i(2), i(3), i(4))),
            "delsel" => {
                s.delete_selection();
                "-".into()
            }
            "offset" => {
                s.apply_selection_offset(i(1), i(2));
                "-".into()
            }
            "sel" => {
                s.select(i(1), i(2));
                "-".into()
            }
            "from" => {
                s.select_from(i(1), i(2));
                "-".into()
            }
            "cancel" => {
                s.cancel_selection();
                "-".into()
            }
            "del" => {
                s.delete_surrounding(i(1), i(2), b(3));
                "-".into()
            }
            "back" => {
                let traits =
                    EditorTraits { accepts_delete_surrounding: b(1), is_raw_key_input: b(2), ..Default::default() };
                s.backspace(&traits).to_string()
            }
            "type" => s.type_paired(&untok(f[1])).to_string(),
            "pcommitted" => {
                s.pairs.committed(&untok(f[1]), i(2), i(3));
                "-".into()
            }
            "pback" => {
                s.backspace_pair();
                "-".into()
            }
            "pforget" => {
                s.pairs.forget();
                "-".into()
            }
            "judge" => {
                s.judge_commit();
                "-".into()
            }
            "tick" => {
                self.now.set(self.now.get() + i64::from(i(1)));
                "-".into()
            }
            "on" => {
                s.commits.set_on(b(1));
                "-".into()
            }
            "inline" => {
                s.code.inline_completion = b(1);
                "-".into()
            }
            "changing" => {
                s.editor.changing();
                "-".into()
            }
            "bcode" => s.before_code(maybe(1)).map_or_else(|| "null".into(), |t| esc(&t)),
            "acode" => s.after_code(maybe(1)).map_or_else(|| "null".into(), |t| esc(&t)),
            _ => apply(self.e(), &f.join(" ")),
        }
    }

    fn line(&mut self, line: &str) -> String {
        let f: Vec<&str> = line.split(' ').collect();
        let out = if f[0] == "quiet" {
            self.session.editor.begin_quiet();
            let out = self.op(&f[1..]);
            self.session.editor.end_quiet();
            out
        } else if let Some(out) = self.posted_op(&f) {
            out
        } else {
            self.op(&f)
        };
        if let Some(p) = &mut self.posted {
            p.answer(&mut self.session);
            p.kept.heard(&mut self.session);
        }
        let seen = self.seen;
        let e = self.e();
        let calls: Vec<String> = e.calls[seen..].iter().map(|c| esc(c)).collect();
        let seen = e.calls.len();
        let (ss, se) = e.selection();
        let (cs, ce) = e.composing();
        let editor = format!(
            "{}\t{}\t{ss} {se}\t{cs} {ce}\t{} {}\t{}",
            esc(e.text()),
            String::from_utf8(e.owners().to_vec()).unwrap(),
            e.batch_depth(),
            e.max_batch_depth(),
            calls.join(" ; ")
        );
        self.seen = seen;
        let s = &self.session;
        let (latest, current) = (s.selection.latest(), s.selection.current);
        let composed = s.composing_text();
        let kind = match s.kind() {
            Kind::Text => "TEXT",
            Kind::Provisional => "PROVISIONAL",
            Kind::Code => "CODE",
        };
        let state = format!(
            "{out}\t{editor}\t{} {} {} {} {}\t{} {} {}@{} {kind}\t{} {} {} {} {}\t{} {} {} {} _{} {}",
            latest.start,
            latest.end,
            current.start,
            current.end,
            s.selection.settled(),
            s.composing.start,
            s.composing.end,
            esc(&composed.text()),
            composed.cursor,
            s.code_in_field(),
            s.commit_start().map_or_else(|| "null".into(), |n| n.to_string()),
            s.cursor_update_index(),
            s.quote_left_open(),
            s.pairs.quote_open(),
            esc(s.commits.kept()),
            s.commits.is_waiting(),
            self.changed.get(),
            self.fell.get(),
            self.taken.borrow(),
            self.paused.get()
        );
        let Some(p) = &self.posted else { return state };
        format!(
            "{state}\t{} _{} {} {} {}\t{} _{}\t{} {} {} _{}\t{} {} _{}",
            p.kept.wake_at(),
            p.kept.shown().map_or_else(|| "null".into(), |t| esc(&t)),
            p.shown.get(),
            p.started,
            s.commits.to_write,
            p.settle.wake_at(),
            p.woke,
            p.asked.len(),
            p.field_no,
            p.sensitive,
            p.deleted,
            p.sent.len(),
            p.delay,
            p.answered
        )
    }
}

#[test]
fn editing_session_as_kotlin() {
    same("session", |lines| {
        let mut run = SessionRun::new();
        lines.iter().map(|line| run.line(line)).collect()
    });
}

#[test]
fn posted_as_kotlin() {
    same("posted", |lines| {
        let mut run = SessionRun::new();
        run.posted = Some(Posted::default());
        lines.iter().map(|line| run.line(line)).collect()
    });
}

#[test]
fn delayed_as_kotlin() {
    same("delayed", |lines| {
        let mut run = SessionRun::new();
        run.posted = Some(Posted::default());
        lines.iter().map(|line| run.line(line)).collect()
    });
}

/// Sent commits answered late, in order, among cursor reports and late ones, leave the field's text as answered at once
/// (where the field may be read: a password's take-back waits on the reports, so there it may differ).
#[test]
fn late_answers_leave_the_text_as_prompt_ones() {
    const PIECES: [&str; 6] = ["a", "中", "。", "\\uD83D\\uDE00", "\\uD83D", "b中"];
    let mut seed: u64 = 20261207;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    let mut replaced = 0;
    for _ in 0..300 {
        let mut lines = vec![format!("new ={} 0 {}", PIECES[next(6) as usize], next(2))];
        let mut last = "";
        for _ in 0..30 {
            lines.push(match next(6) {
                0 => format!("~delay {}", next(6)),
                1 => "report".into(),
                2 => if next(2) == 0 { "stash" } else { "late" }.into(),
                _ => {
                    let replacing = if next(2) == 0 { last } else { PIECES[next(6) as usize] };
                    last = PIECES[next(6) as usize];
                    format!("send ={replacing} ={last}")
                }
            });
        }
        lines.extend(std::iter::repeat_n("report".to_string(), 8));
        let end = |delayed: bool| {
            let mut run = SessionRun::new();
            run.posted = Some(Posted::default());
            for line in &lines {
                let line = if !delayed && line.starts_with("~delay") { "~delay 0" } else { line };
                run.line(line);
            }
            let text = esc(run.e().text());
            let p = run.posted.as_ref().unwrap();
            assert!(p.sent.is_empty());
            (text, p.deleted.len())
        };
        let (prompt, deleted) = end(false);
        assert_eq!(end(true).0, prompt, "{lines:?}");
        replaced += deleted;
    }
    assert!(replaced > 100, "{replaced}");
}

#[test]
fn context_caret_as_kotlin() {
    same("context", |lines| {
        let mut c = ContextCaret::new(false);
        lines
            .iter()
            .map(|line| {
                let f: Vec<&str> = line.split(' ').collect();
                let i = |k: usize| f[k].parse::<i32>().unwrap();
                let s = |k: usize| untok(f[k]);
                let read = |r: Option<Vec<u16>>| r.map_or_else(|| "null".into(), |t| esc(&t));
                let out = match f[0] {
                    "new" => {
                        c = ContextCaret::new(i(1) == 1);
                        "-".into()
                    }
                    "commit" => c.commit_text(&s(1), i(2)).to_string(),
                    "compose" => {
                        c.set_composing_text(&s(1), i(2));
                        "-".into()
                    }
                    "select" => {
                        c.set_selection(i(1), i(2));
                        "-".into()
                    }
                    "finish" => {
                        c.finish_composing_text();
                        "-".into()
                    }
                    "region" => {
                        c.set_composing_region(i(1), i(2));
                        "-".into()
                    }
                    "delete" => {
                        c.delete_surrounding_text(i(1), i(2), i(3) == 1);
                        "-".into()
                    }
                    "batch" => {
                        c.begin_batch();
                        let r = c.commit_text(&s(1), 1);
                        c.set_composing_text(&s(2), 1);
                        c.end_batch();
                        r.to_string()
                    }
                    "seen" => {
                        let (a, b, cs, ce) = c.observed(&Context { before: s(1), selected: s(2), after: s(3) });
                        format!("{a} {b} {cs} {ce}")
                    }
                    "before" => read(c.text_before_cursor(i(1))),
                    "after" => read(c.text_after_cursor(i(1))),
                    _ => panic!("{line}"),
                };
                let edits: Vec<String> = c
                    .take_edits()
                    .iter()
                    .map(|e| match e {
                        Edit::Move(by) => format!("move {by}"),
                        Edit::Delete(gone) => format!("delete {}", tok(gone)),
                        Edit::Insert(t) => format!("insert {}", tok(t)),
                        Edit::Mark { text, cursor } => format!("mark {} {cursor}", tok(text)),
                        Edit::Unmark => "unmark".into(),
                    })
                    .collect();
                let around = format!("{} {}", read(c.text_before_cursor(100)), read(c.text_after_cursor(100)));
                format!("{out}\t{}\t{around}", edits.join(" ; "))
            })
            .collect()
    });
}
