//! The session writing through [ContextCaret] into a field it sees only around the cursor leaves the text it leaves
//! writing into the field itself, cursor reports and all.

use std::cell::Cell;
use std::rc::Rc;

use youmo_board::context::{Context, ContextCaret, Edit};
use youmo_board::editor::Editor;
use youmo_board::fake::FakeEditor;
use youmo_board::field::EditorTraits;
use youmo_board::formatted::FormattedText;
use youmo_board::session::EditingSession;

const PIECES: [&str; 7] = ["a", "中", "。", "\u{1F600}", "ab", "(", "\""];

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

struct Random(u64);

impl Random {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }

    fn piece(&mut self) -> Vec<u16> {
        units(PIECES[self.next(PIECES.len() as u64) as usize])
    }
}

#[derive(Clone, Debug)]
enum Op {
    Pre(Vec<u16>, i32),
    Put(Vec<u16>),
    Leave,
    Finish,
    Del(i32, i32, bool),
    Back,
    Type(Vec<u16>),
    /// The user puts the cursor here (a fraction of the text, in hundredths).
    Tap(i32),
    /// The user selects from here to there (fractions as for Tap).
    Drag(i32, i32),
    /// The app replaces this part of the text (fractions as for Tap).
    App(i32, i32, Vec<u16>),
    Report,
}

fn script(r: &mut Random) -> (Vec<u16>, Vec<Op>) {
    let start: Vec<u16> = (0..r.next(3)).flat_map(|_| r.piece()).collect();
    let ops = (0..30)
        .map(|_| match r.next(12) {
            0 | 1 => {
                let t: Vec<u16> = (0..1 + r.next(3)).flat_map(|_| r.piece()).collect();
                let cursor = r.next(t.len() as u64 + 2) as i32 - 1;
                Op::Pre(t, cursor)
            }
            2 => Op::Put(r.piece()),
            3 => Op::Leave,
            4 => Op::Finish,
            5 => Op::Del(r.next(3) as i32, r.next(2) as i32, r.next(2) == 0),
            6 => Op::Back,
            7 => Op::Type(r.piece()),
            8 if r.next(3) == 0 => Op::Drag(r.next(101) as i32, r.next(101) as i32),
            8 => Op::Tap(r.next(101) as i32),
            9 => {
                let (a, b) = (r.next(101) as i32, r.next(101) as i32);
                let t = if r.next(2) == 0 { Vec::new() } else { r.piece() };
                Op::App(a.min(b), a.max(b), t)
            }
            _ => Op::Report,
        })
        .collect();
    (start, ops)
}

fn at(field: &FakeEditor, hundredths: i32) -> i32 {
    field.text().len() as i32 * hundredths / 100
}

fn report_of(field: &FakeEditor) -> (i32, i32, i32, i32) {
    let (s, e) = field.selection();
    let (cs, ce) = field.composing();
    (s, e, cs, ce)
}

fn context_of(field: &FakeEditor) -> Context {
    let (s, e) = field.selection();
    let (a, b) = (s.min(e) as usize, s.max(e) as usize);
    let t = field.text();
    Context { before: t[..a].to_vec(), selected: t[a..b].to_vec(), after: t[b..].to_vec() }
}

/// What iOS does with each edit, on a field that has the text.
/// False when the field does not hold what the edit deletes.
fn apply(field: &mut FakeEditor, edit: &Edit) -> bool {
    match edit {
        Edit::Move(by) => {
            let (s, e) = field.selection();
            let p = (s.max(e) + by).clamp(0, field.text().len() as i32);
            field.report_selection(p, p);
        }
        Edit::Delete(gone) => {
            let c = context_of(field);
            if c.selected.is_empty() {
                if !c.before.ends_with(gone) {
                    return false;
                }
                field.delete_surrounding_text(gone.len() as i32, 0, false);
            } else {
                if &c.selected != gone {
                    return false;
                }
                field.commit_text(&[], 1);
            }
        }
        Edit::Insert(t) => {
            field.commit_text(t, 1);
        }
        Edit::Mark { text, cursor } => {
            field.set_composing_text(text, 1);
            let (cs, _) = field.composing();
            field.report_selection(cs + cursor, cs + cursor);
        }
        Edit::Unmark => field.finish_composing_text(),
    }
    true
}

trait Side {
    type E: Editor;
    fn session(&mut self) -> &mut EditingSession<Self::E>;
    fn field(&mut self) -> &mut FakeEditor;
    /// The keyboard's writes reach the field.
    fn written(&mut self);
    fn report(&mut self);
    /// The user or the app changed the field: iOS makes marked text plain then, and so does the field here on both
    /// sides, so that the two differ only in what the keyboard sees.
    fn changed(&mut self) {
        self.field().app_drop_span();
    }
}

struct Direct(EditingSession<FakeEditor>);

impl Side for Direct {
    type E = FakeEditor;
    fn session(&mut self) -> &mut EditingSession<FakeEditor> {
        &mut self.0
    }
    fn field(&mut self) -> &mut FakeEditor {
        &mut self.0.editor
    }
    fn written(&mut self) {}
    fn report(&mut self) {
        let (s, e, cs, ce) = report_of(&self.0.editor);
        self.0.on_cursor_update(s, e, cs, ce);
    }
}

struct Seen {
    session: EditingSession<ContextCaret>,
    field: FakeEditor,
    edits: Vec<Edit>,
    /// An edit deleted what the field did not hold.
    broken: bool,
}

impl Side for Seen {
    type E = ContextCaret;
    fn session(&mut self) -> &mut EditingSession<ContextCaret> {
        &mut self.session
    }
    fn field(&mut self) -> &mut FakeEditor {
        &mut self.field
    }
    fn written(&mut self) {
        for edit in self.session.editor.take_edits() {
            self.broken |= !apply(&mut self.field, &edit);
            self.edits.push(edit);
        }
    }
    fn report(&mut self) {
        let (s, e, cs, ce) = self.session.editor.observed(&context_of(&self.field));
        self.session.on_cursor_update(s, e, cs, ce);
    }
}

fn run(side: &mut impl Side, ops: &[Op]) {
    let traits = EditorTraits { accepts_delete_surrounding: true, ..Default::default() };
    side.report();
    for op in ops {
        let (s, e) = side.field().selection();
        if s != e && matches!(op, Op::Del(..)) {
            // a deletion beside the user's selection: iOS cannot keep the selection, so what is typed next goes at the
            // cursor rather than over it
            continue;
        }
        let s = side.session();
        let handed_back = match op {
            Op::Pre(t, cursor) => {
                s.update_composing_text(
                    FormattedText { strings: vec![t.clone()], flags: vec![0], cursor: *cursor },
                    false,
                );
                false
            }
            Op::Put(t) => {
                s.commit_text(t, 1);
                false
            }
            Op::Leave => {
                s.leave_composition(false);
                false
            }
            Op::Finish => {
                s.finish_composition();
                false
            }
            Op::Del(before, after, cp) => {
                s.delete_surrounding(*before, *after, *cp);
                false
            }
            Op::Back => !s.backspace(&traits),
            Op::Type(t) => {
                s.type_paired(t);
                false
            }
            Op::Tap(_) | Op::Drag(..) | Op::App(..) | Op::Report => false,
        };
        side.written();
        let f = side.field();
        let was = context_of(f);
        match op {
            Op::Tap(h) => {
                let p = at(f, *h);
                f.report_selection(p, p);
            }
            Op::Drag(a, b) => {
                // forwards: the field tells no direction
                let (a, b) = (at(f, *a.min(b)), at(f, *a.max(b)));
                f.report_selection(a, b);
            }
            Op::App(a, b, t) => {
                let (a, b) = (at(f, *a), at(f, *b));
                // nor can the same text written over itself be seen, where Android moves the composing span
                if a <= b && f.text()[a as usize..b as usize] != t[..] {
                    f.app_replace(a, b, t);
                }
            }
            _ if handed_back => {
                // the key event the keyboard hands back: one code point before the cursor
                f.delete_surrounding_text(1, 0, true);
            }
            _ => {}
        }
        if context_of(side.field()) != was && matches!(op, Op::Tap(_) | Op::Drag(..) | Op::App(..)) {
            side.changed();
        }
        if matches!(op, Op::Tap(_) | Op::Drag(..) | Op::App(..) | Op::Report) || handed_back {
            side.report();
            side.written();
        }
    }
}

/// The two texts when they differ.
fn differs(start: &[u16], ops: &[Op]) -> Option<(String, String)> {
    let end = start.len() as i32;
    let mut direct = Direct(EditingSession::new(FakeEditor::new(start, end, true)));
    run(&mut direct, ops);
    let mut seen = Seen {
        session: EditingSession::new(ContextCaret::new(false)),
        field: FakeEditor::new(start, end, true),
        edits: Vec::new(),
        broken: false,
    };
    run(&mut seen, ops);
    let (a, b) = (String::from_utf16_lossy(seen.field.text()), String::from_utf16_lossy(direct.0.editor.text()));
    (a != b || seen.broken).then_some((a, b))
}

/// A failing script with every op it fails without taken out.
fn shrunk(start: &[u16], mut ops: Vec<Op>) -> Vec<Op> {
    let mut i = 0;
    while i < ops.len() {
        let mut fewer = ops.clone();
        fewer.remove(i);
        if differs(start, &fewer).is_some() { ops = fewer } else { i += 1 }
    }
    ops
}

#[test]
fn writing_through_the_context_leaves_the_text_as_writing_into_the_field() {
    let mut r = Random(20261207);
    let (mut edits, mut marks, mut moves) = (0, 0, 0);
    for _ in 0..500 {
        let (start, ops) = script(&mut r);
        if differs(&start, &ops).is_some() {
            let ops = shrunk(&start, ops);
            panic!("{start:?} {ops:?}: {:?}", differs(&start, &ops));
        }
        let mut seen = Seen {
            session: EditingSession::new(ContextCaret::new(false)),
            field: FakeEditor::new(&start, start.len() as i32, true),
            edits: Vec::new(),
            broken: false,
        };
        run(&mut seen, &ops);
        edits += seen.edits.len();
        marks += seen.edits.iter().filter(|e| matches!(e, Edit::Mark { .. })).count();
        moves += seen.edits.iter().filter(|e| matches!(e, Edit::Move(_))).count();
    }
    assert!(edits > 5000 && marks > 1000 && moves > 500, "{edits} {marks} {moves}");
}

#[test]
fn a_field_that_cuts_short_what_it_shows_has_not_changed() {
    let context =
        |before: &str, after: &str| Context { before: units(before), selected: Vec::new(), after: units(after) };
    let mut caret = ContextCaret::new(true);
    assert_eq!(caret.observed(&context("abc", "de")), (3, 3, -1, -1));
    caret.set_composing_text(&units("x"), 1);
    assert_eq!(caret.take_edits(), [Edit::Mark { text: units("x"), cursor: 1 }]);
    assert_eq!(caret.observed(&context("bcx", "d")), (4, 4, 3, 4));
    assert_eq!(caret.observed(&context("x", "de")), (4, 4, 3, 4));
    // nothing at all is no field cutting short: the text before went
    assert_eq!(caret.observed(&context("", "de")), (0, 0, -1, -1));
    let mut strict = ContextCaret::new(false);
    strict.observed(&context("abc", "de"));
    assert_eq!(strict.observed(&context("bc", "de")), (2, 2, -1, -1));
}

fn untok(t: &str) -> Vec<u16> {
    let mut out = Vec::new();
    let mut rest = t.strip_prefix('=').unwrap();
    while !rest.is_empty() {
        if let Some(hex) = rest.strip_prefix("\\u") {
            out.push(u16::from_str_radix(&hex[..4], 16).unwrap());
            rest = &hex[4..];
        } else {
            let c = rest.chars().next().unwrap();
            out.extend(c.encode_utf16(&mut [0; 2]).iter());
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn formatted(token: &str) -> FormattedText {
    let p: Vec<&str> = token.split(',').collect();
    FormattedText {
        strings: p[1..].iter().map(|t| untok(&t[t.find('=').unwrap()..])).collect(),
        flags: p[1..].iter().map(|t| t[..t.find('=').unwrap()].parse().unwrap()).collect(),
        cursor: p[0].parse().unwrap(),
    }
}

/// Lines of the session golden iOS has no such thing for: reports late or made up (iOS reads the field when it
/// changes), a watcher, Android editors' quirks, an app taking the composing span away (marked text is the field's),
/// and selections the keyboard makes (the field cannot keep them).
fn ios_has(line: &str) -> bool {
    let op = line.split(' ').next().unwrap();
    !matches!(
        op,
        "stash"
            | "late"
            | "jump"
            | "changing"
            | "avail"
            | "drops"
            | "reveal"
            | "snap"
            | "fails"
            | "appDrop"
            | "sel"
            | "from"
            | "offset"
    )
}

/// One line of the session golden on a side; what the app does lands in the field, a report and a key handed back as
/// in [run].
fn session_line(side: &mut impl Side, line: &str, now: &Cell<i64>) {
    let f: Vec<&str> = line.split(' ').collect();
    let i = |k: usize| f[k].parse::<i32>().unwrap();
    let b = |k: usize| f[k] == "1";
    let maybe = |k: usize| (f[k] != "null").then(|| untok(f[k]));
    let (s, e) = side.field().selection();
    if s != e && f[0] == "del" {
        return;
    }
    let s = side.session();
    let mut handed_back = false;
    match f[0] {
        "pre" => s.update_composing_text(formatted(f[1]), false),
        "voice" => s.update_composing_text(formatted(f[1]), true),
        "code" => _ = s.write_code(formatted(f[1])),
        "record" => s.set_composing_text(formatted(f[1])),
        "put" => _ = s.commit_text(&untok(f[1]), i(2)),
        "around" => s.replace_around(i(1), i(2), &untok(f[3]), i(4)),
        "leave" => s.leave_composition(b(1)),
        "finishC" => s.finish_composition(),
        "resetC" => s.reset_composing_state(),
        "restart" => s.code_restarted(b(1)),
        "vrestart" => s.provisional_restarted(b(1), i(2), i(3)),
        "delsel" => s.delete_selection(),
        "cancel" => s.cancel_selection(),
        "del" => s.delete_surrounding(i(1), i(2), b(3)),
        "back" => {
            let traits =
                EditorTraits { accepts_delete_surrounding: b(1), is_raw_key_input: b(2), ..Default::default() };
            handed_back = !s.backspace(&traits);
        }
        "type" => _ = s.type_paired(&untok(f[1])),
        "pcommitted" => s.pairs.committed(&untok(f[1]), i(2), i(3)),
        "pback" => s.backspace_pair(),
        "pforget" => s.pairs.forget(),
        "judge" => s.judge_commit(),
        "tick" => now.set(now.get() + i64::from(i(1))),
        "on" => s.commits.set_on(b(1)),
        "inline" => s.code.inline_completion = b(1),
        "bcode" => _ = s.before_code(maybe(1)),
        "acode" => _ = s.after_code(maybe(1)),
        "report" | "appSelect" | "appSets" | "appReplace" => {}
        _ => panic!("{line}"),
    }
    side.written();
    let field = side.field();
    let was = context_of(field);
    let length = field.text().len() as i32;
    let app = matches!(f[0], "appSelect" | "appSets" | "appReplace");
    match f[0] {
        // the golden's positions were for its own text; a field tells no selection's direction
        "appSelect" => field.report_selection(i(1).min(i(2)).min(length), i(1).max(i(2)).min(length)),
        "appSets" => field.app_sets_text(&untok(f[1])),
        "appReplace" => {
            let (a, b, t) = (i(1).min(length), i(2).min(length), untok(f[3]));
            if field.text()[a as usize..b as usize] != t[..] {
                field.app_replace(a, b, &t);
            }
        }
        _ if handed_back => field.delete_surrounding_text(1, 0, true),
        _ => {}
    }
    if app && context_of(side.field()) != was {
        side.changed();
    }
    if app || handed_back || f[0] == "report" {
        side.report();
        side.written();
    }
}

fn session<E: Editor>(editor: E, on: bool, now: &Rc<Cell<i64>>) -> EditingSession<E> {
    let mut s = EditingSession::with(editor, 4, Box::new(|_| {}));
    s.commits.set_on(on);
    let now = now.clone();
    s.clock = Box::new(move || now.get());
    s
}

/// The session golden's script written into the field and through the context.
fn both(new: &str, lines: &[&str]) -> (Direct, Seen) {
    let f: Vec<&str> = new.split(' ').collect();
    let (start, cursor, on) = (untok(f[1]), f[2].parse::<i32>().unwrap(), f[3] == "1");
    let (now, seen_now) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let mut direct = Direct(session(FakeEditor::new(&start, cursor, false), on, &now));
    let mut seen = Seen {
        session: session(ContextCaret::new(false), on, &seen_now),
        field: FakeEditor::new(&start, cursor, true),
        edits: Vec::new(),
        broken: false,
    };
    direct.report();
    seen.report();
    for line in lines {
        session_line(&mut direct, line, &now);
        session_line(&mut seen, line, &seen_now);
    }
    (direct, seen)
}

/// The two texts the session golden's script leaves, when they differ.
fn session_differs(new: &str, lines: &[&str]) -> Option<(String, String)> {
    let (direct, seen) = both(new, lines);
    let (a, b) = (String::from_utf16_lossy(seen.field.text()), String::from_utf16_lossy(direct.0.editor.text()));
    (a != b || seen.broken).then_some((a, b))
}

/// The session golden's scripts (parity/editing/session-in.txt), Kotlin's made-up typing, leave through the context the
/// text they leave writing into the field, but for what [ios_has] takes out.
#[test]
fn the_session_golden_leaves_the_text_through_the_context_as_into_the_field() {
    let input =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/editing/session-in.txt")).unwrap();
    let all: Vec<&str> = input.lines().map(|l| l.strip_prefix("quiet ").unwrap_or(l)).collect();
    let (mut edits, mut marks, mut moves) = (0, 0, 0);
    for script in all.chunk_by(|_, b| !b.starts_with("new ")) {
        let mut lines: Vec<&str> = script[1..].iter().copied().filter(|l| ios_has(l)).collect();
        let seen = both(script[0], &lines).1;
        edits += seen.edits.len();
        marks += seen.edits.iter().filter(|e| matches!(e, Edit::Mark { .. })).count();
        moves += seen.edits.iter().filter(|e| matches!(e, Edit::Move(_))).count();
        if differs_now(script[0], &lines) {
            let mut i = 0;
            while i < lines.len() {
                let mut fewer = lines.clone();
                fewer.remove(i);
                if differs_now(script[0], &fewer) { lines = fewer } else { i += 1 }
            }
            panic!("{} {lines:?}: {:?}", script[0], session_differs(script[0], &lines));
        }
    }
    assert!(edits > 3000 && marks > 500 && moves > 800, "{edits} {marks} {moves}");
}

fn differs_now(new: &str, lines: &[&str]) -> bool {
    session_differs(new, lines).is_some()
}
