//! What a swipe or a shortcut does to the field as Kotlin's ime-core has it (parity/keys/): 滑选 with the editor's reports late, lost or of another's making, 复制 to 恢复 and the runs of
//! deletions put back, on the fake editor.

mod keys;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use keys::{or_null, said, same};
use youmo_board::backspace_swipe::BackspaceSwipe;
use youmo_board::cleared_text::{self, ClearedText, FieldId};
use youmo_board::context::Context;
use youmo_board::cursor::CursorRange;
use youmo_board::edit_plan::{self, Cleared, Clearing, Menu, Read, Step, collapse_at};
use youmo_board::editor::Editor;
use youmo_board::fake::FakeEditor;
use youmo_board::pieces::cluster_bounds;
use youmo_board::posted::NEVER;
use youmo_board::shortcut::{KeyCommand, KeyShortcut};
use youmo_board::shortcut_commands::{self, Dropped, Port, Said};
use youmo_board::swipe_selection::SwipeSelection;
use youmo_board::text::length_of_last;
use youmo_board::watched::WatchedEditor;
use youmo_engine::phrase::Now;

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn esc(text: &[u16]) -> String {
    let each = |&u: &u16| char::from_u32(u32::from(u)).map_or_else(|| format!("<{u:04X}>"), String::from);
    text.iter().map(each).collect()
}

fn last(text: &[u16], n: i32) -> Vec<u16> {
    text[text.len().saturating_sub(n as usize)..].to_vec()
}

fn first(text: &[u16], n: i32) -> Vec<u16> {
    text[..text.len().min(n as usize)].to_vec()
}

fn range(r: Option<CursorRange>) -> String {
    or_null(r.map(|r| format!("{},{}", r.start, r.end)))
}

/// The field as the editor has it, and its selections on their way to the keyboard.
#[derive(Default)]
struct Field {
    text: Vec<u16>,
    editor: CursorRange,
    reported: CursorRange,
    reports: VecDeque<CursorRange>,
    limit: i32,
    at_known: i32,
}

impl Field {
    fn set(&mut self, range: Option<CursorRange>) {
        if let Some(range) = range.filter(|r| r.end <= self.text.len() as i32) {
            self.told(range.start, range.end);
        }
    }

    fn told(&mut self, start: i32, end: i32) {
        self.editor = CursorRange::new(start, end);
        self.reports.push_back(self.editor);
    }

    fn tap(&mut self, at: i32) {
        let at = at.min(self.text.len() as i32);
        self.told(at, at);
    }

    fn around(&self) -> Option<Context> {
        if self.limit == 0 || self.editor.start < 0 {
            return None;
        }
        let (start, end) = (self.editor.start as usize, self.editor.end as usize);
        Some(Context {
            before: last(&self.text[..start], self.limit),
            selected: self.text[start..end].to_vec(),
            after: first(&self.text[end..], self.limit),
        })
    }

    fn at(&self) -> Option<i32> {
        (self.at_known != 0 && self.editor.start >= 0).then_some(self.editor.start)
    }

    fn line(&mut self, way: i32, head: i32, anchor: i32) {
        let newline = |&c: &u16| c == u16::from(b'\n');
        let head = if way < 0 {
            self.text.iter().take(head.max(0) as usize).rposition(newline)
        } else {
            let from = head.max(0) as usize;
            Some(self.text[from..].iter().position(newline).map_or(0, |i| from + i + 1))
        };
        if let Some(head) = head {
            self.told(anchor.min(head as i32), anchor.max(head as i32));
        }
    }
}

// @Uat("KB-69", "KB-85")
#[test]
fn swipe_selection_as_kotlin() {
    let (mut field, mut select, mut touch) = (Field::default(), SwipeSelection::default(), 0);
    same("swipe-selection", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let n = |i: usize| op[i].parse::<i32>().unwrap();
        let (mut answer, mut more) = (None, String::new());
        let (reported, settled) = (Some(field.reported), field.reports.is_empty());
        match op[0] {
            "new" => {
                field = Field { text: units(f[1]), limit: n(2), at_known: n(3), ..Field::default() };
                field.tap(n(1));
                field.reported = field.reports.pop_front().unwrap();
                (select, touch) = (SwipeSelection::default(), 0);
            }
            "reach" => touch = select.reached(),
            "begin" => {
                let touch = if op[1] == "stale" { touch - 1 } else { touch };
                let selection = if op[1] == "late" { field.reported } else { field.editor };
                answer = select.begin(touch, selection, field.around().as_ref(), field.at());
                field.set(answer);
            }
            "move" => {
                answer = select.move_by(n(1), reported, settled);
                field.set(answer);
            }
            "line" if select.lineable(n(1) > 0) => {
                select.line_sent();
                if op[2] == "true" {
                    field.line(n(1), select.head_at(), select.anchor_at());
                }
            }
            "line" => {}
            "report" => {
                if let Some(report) = field.reports.pop_front() {
                    field.reported = report;
                    if select.awaiting_lines() {
                        answer = select.line_landed(report, || {
                            more = "read".into();
                            (field.at_known != 2).then(|| (field.around(), field.at()))
                        });
                        field.set(answer);
                    }
                }
            }
            "tap" => field.tap(n(1)),
            "unknown" => field.told(-1, -1),
            "end" => answer = select.end(reported, settled),
            "cancel" => answer = select.cancel(reported, settled),
            "wait" => select.lines_wait(1000, op[1] == "true"),
            "done" => select.lines_wait_done(),
            "forget" => select.lines_forgotten(),
            _ => {
                more = or_null(select.lines_timed_out(1000 + i64::from(n(1))));
                answer = select.lines_unreported();
                field.set(answer);
            }
        }
        said![
            range(answer),
            more,
            range(select.untaken()),
            select.anchor_at(),
            select.head_at(),
            format!("{} {} {}", select.lineable(false), select.lining(), select.awaiting_lines()),
            select.lines_wake_at() == NEVER,
            format!("({}, {})", field.editor.start, field.editor.end),
        ]
    });
}

#[test]
fn backspace_swipe_as_kotlin() {
    let mut swipe = BackspaceSwipe::default();
    same("backspace-swipe", |f| {
        let effect = match f[0].split_once(' ') {
            None => {
                swipe.on_touch_down();
                String::new()
            }
            Some(("move", composing)) => swipe.on_move(composing == "true").to_string(),
            Some((_, total)) => format!("{:?}", swipe.on_release(total.parse().unwrap())),
        };
        said![effect, format!("{swipe:?}")]
    });
}

fn steps(steps: &[Step]) -> String {
    let each = |s: &Step| match s {
        Step::ContextMenu(action) => format!("{action:?}"),
        Step::Select(start, end) => format!("select {start} {end}"),
        Step::Replace(text) => format!("replace {}", String::from_utf16(text).unwrap()),
        Step::Delete { before, after } => format!("delete {before} {after}"),
    };
    steps.iter().map(each).collect::<Vec<_>>().join(", ")
}

// @Uat("KB-62", "KB-88")
#[test]
fn edit_plan_as_kotlin() {
    same("edit-plan", |f| {
        let n = |i: usize| f[i].parse::<i32>().unwrap();
        let field = Context { before: units(f[0]), selected: units(f[1]), after: units(f[2]) };
        let (start, end) = (n(3), if n(4) == -9 { n(3) } else { n(4) });
        let read = Read { field: field.clone(), before_given: f[7] == "true", after_given: f[8] == "true" };
        let Clearing::<()> { steps: plan, cleared } = edit_plan::clear(read, start, end, n(5), f[6] == "0");
        let c = cleared.as_ref();
        let left = c.map(|c| {
            let Context { before, selected, after } = &c.left;
            let [before, selected, after] = [before, selected, after].map(|t| String::from_utf16(t).unwrap());
            format!("{before}|{selected}|{after} {} {} {}", steps(&c.restore), c.whole, c.cursor_before)
        });
        let after = Context { after: units(f[2]), ..Context::default() };
        said![
            steps(&plan),
            or_null(left),
            or_null(c.map(|c| steps(&c.restore_at(n(9))))),
            or_null(c.map(|c| format!("{} {} {}", c.leaves(&c.left), c.leaves(&field), c.leaves(&after)))),
            edit_plan::nothing_to_take(start, end, Some(&field), f[6] == "1"),
            edit_plan::nothing_to_take(start, end, None, false),
            steps(&edit_plan::copy(start, end)),
            steps(&edit_plan::cut(start, end)),
            or_null(collapse_at(start, end, true)),
            or_null(collapse_at(start, end, false)),
        ]
    });
}

/// `set`: connected, each side and the selection given, raw keys, sensitive, a copy said (a read's cursor known), typing,
/// the selection reported right, a field, and how much a read gives.
struct Board {
    told: Vec<String>,
    cleared: Rc<RefCell<ClearedText<String>>>,
    editor: WatchedEditor<FakeEditor>,
    on: FieldId,
    set: Vec<i32>,
    undo: bool,
}

impl Board {
    fn new(text: &[u16], cursor: i32, tells: bool) -> Self {
        let cleared = Rc::<RefCell<ClearedText<String>>>::default();
        let edited = cleared.clone();
        let editor = WatchedEditor::new(
            FakeEditor::new(text, cursor, true),
            Box::new(move || {
                if tells {
                    edited.borrow_mut().edited()
                }
            }),
        );
        Self { told: Vec::new(), cleared, editor, on: 0, set: Vec::new(), undo: false }
    }

    fn text(&self) -> &[u16] {
        self.editor.inner.text()
    }

    fn at(&self) -> (usize, usize) {
        let (a, b) = self.editor.inner.selection();
        (a.min(b) as usize, a.max(b) as usize)
    }

    fn on(&self, i: usize) -> bool {
        self.set[i] == 1
    }

    /// As the service tells a Backspace, then the editor's own idea of a character.
    fn delete(&mut self, unit: &str) {
        let (start, end) = self.at();
        let text = self.text().to_vec();
        let mut asked = None;
        self.cleared.borrow_mut().deleting(self.on, start != end, |before, after| {
            asked = Some(format!("read {before} {after}"));
            let field = Context {
                before: last(&text[..start], before.min(self.set[10])),
                selected: text[start..end].to_vec(),
                after: first(&text[end..], after),
            };
            self.on(0).then(|| cleared_text::Read { field, at: self.on(6).then_some(start as i32) })
        });
        self.told.extend(asked);
        let before = &text[..start];
        let n = match unit {
            _ if start != end => {
                self.editor.inner.commit_text(&[], 1);
                return;
            }
            _ if before.is_empty() => 0,
            "none" => 0,
            "cp" => length_of_last(before, 1).unwrap_or(1),
            _ => start - cluster_bounds(before).iter().rev().nth(1).unwrap(),
        };
        self.editor.inner.delete_surrounding_text(n as i32, 0, false);
    }
}

impl Port<String> for Board {
    fn now(&self) -> Now {
        Now::new(2026, 12, 8, 9, 5, 7)
    }

    fn field(&self) -> Option<FieldId> {
        self.on(9).then_some(self.on)
    }

    fn selection(&self) -> CursorRange {
        let (start, end) = self.at();
        let off = (start + 1).min(self.text().len());
        let (start, end) = if self.on(8) { (start, end) } else { (off, off) };
        CursorRange::new(start as i32, end as i32)
    }

    fn remember(&mut self, field: FieldId, cleared: Option<Cleared<String>>) {
        self.cleared.borrow_mut().remember(field, cleared);
    }

    fn take(&mut self, field: FieldId, now: &Context, typing: bool) -> Option<Cleared<String>> {
        self.cleared.borrow_mut().take(field, now, typing)
    }

    fn editor(&mut self) -> &mut dyn Editor {
        &mut self.editor
    }

    fn connected(&self) -> bool {
        self.on(0)
    }

    fn text_before(&mut self, limit: i32) -> Option<Vec<u16>> {
        self.on(1).then(|| last(&self.text()[..self.at().0], limit.min(self.set[10])))
    }

    fn text_after(&mut self, limit: i32) -> Option<Vec<u16>> {
        self.on(2).then(|| first(&self.text()[self.at().1..], limit.min(self.set[10])))
    }

    fn selected_text(&mut self) -> Option<Vec<u16>> {
        let (start, end) = self.at();
        self.on(3).then(|| self.text()[start..end].to_vec())
    }

    fn raw_keys(&self) -> bool {
        self.on(4)
    }

    fn sensitive(&self) -> bool {
        self.on(5)
    }

    fn copy_said(&self) -> bool {
        self.on(6)
    }

    fn typing(&self) -> bool {
        self.on(7)
    }

    fn say(&mut self, said: Said, undo: bool) {
        self.told.push(format!("say {said:?} {undo}"));
        self.undo = undo;
    }

    fn commit(&mut self, text: &str) {
        self.told.push(format!("commit {text}"));
        self.editor.commit_text(&units(text), 1);
    }

    fn quietly(&mut self, quiet: bool) {
        if quiet { self.editor.begin_quiet() } else { self.editor.end_quiet() }
    }

    fn changed_past_session(&mut self) {
        self.told.push("past".into());
    }

    fn menu(&mut self, action: Menu) {
        self.told.push(format!("menu {action:?}"));
        self.editor.changing();
        match action {
            Menu::SelectAll => {
                let all = self.text().len() as i32;
                self.editor.inner.set_selection(0, all);
            }
            Menu::Copy => {}
            Menu::Cut => {
                self.editor.inner.commit_text(&[], 1);
            }
        }
    }

    fn field_edge(&mut self, start: bool, shift: bool) {
        self.told.push(format!("edge {start} {shift}"));
    }

    fn retype(&mut self, typed: String) {
        self.told.push(format!("retype {typed}"));
    }

    fn pass(&mut self, command: KeyCommand) {
        self.told.push(format!("pass {}", command.key()));
    }
}

// @Uat("KB-62", "KB-116")
#[test]
fn shortcut_commands_as_kotlin() {
    let mut board = Board::new(&[], 0, true);
    same("shortcut-commands", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let numbers = |from: usize| -> Vec<i32> { op[from..].iter().map(|n| n.parse().unwrap()).collect() };
        match op[0] {
            "new" => {
                let n = numbers(1);
                let text = units(f[1]).repeat(n[2] as usize);
                let len = text.len() as i32;
                board = Board::new(&text, len - (n[0] / 5).min(len), n[1] == 1);
                board.set = n[3..].to_vec();
            }
            "set" => board.set = numbers(1),
            "run" => {
                let command = KeyCommand::of_key(op[1]).unwrap();
                shortcut_commands::run(&mut board, &KeyShortcut::Command(command));
            }
            "text" => {
                let text = KeyShortcut::Text { text: op[2].into(), variables: op[1] == "true" };
                shortcut_commands::run(&mut board, &text);
            }
            "typed" => {
                let dropped = if op[1] == "lost" { Dropped::Lost } else { Dropped::Typed("im".into()) };
                let field = if op[1] == "moved" { Some(1 - board.on) } else { board.field() };
                shortcut_commands::clear(&mut board, dropped, field);
            }
            "delete" => board.delete(op[1]),
            "app" => {
                let len = board.text().len() as i32;
                board.editor.inner.app_replace(len, len, &units(op[1]));
            }
            "type" => {
                board.editor.commit_text(&units(op[1]), 1);
            }
            "select" => {
                let (n, len) = (numbers(1), board.text().len() as i32);
                board.editor.inner.set_selection(n[0].min(len), n[1].min(len));
            }
            "moved" => board.cleared.borrow_mut().moved(),
            "edited" => board.cleared.borrow_mut().edited(),
            "forget" => board.cleared.borrow_mut().forget(),
            "field" => board.on = op[1].parse().unwrap(),
            _ => {
                if board.undo {
                    shortcut_commands::restore(&mut board);
                }
            }
        }
        let mut told = std::mem::take(&mut board.told);
        let text = board.text();
        told.push(if text.len() > 60 {
            let hash = text.iter().fold(0i32, |h, &c| h.wrapping_mul(31).wrapping_add(c.into()));
            format!("{} {} {hash}", text.len(), esc(&last(text, 20)))
        } else {
            esc(text)
        });
        let (start, end) = board.at();
        told.push(format!("{start} {end}"));
        told
    });
}

// a terminal's connection has no menu: a copy there would say 已复制 with nothing copied
#[test]
fn a_terminal_takes_nothing_and_says_so() {
    for command in [KeyCommand::Copy, KeyCommand::Cut, KeyCommand::SelectAll] {
        let mut board = Board::new(&units("ls -la"), 6, true);
        board.set = vec![1, 1, 1, 1, 1, 0, 1, 0, 1, 1, 1000];
        shortcut_commands::run(&mut board, &KeyShortcut::Command(command));
        assert_eq!(board.told, ["say CannotSelectHere false"], "{command:?}");
        assert_eq!(board.text(), units("ls -la").as_slice());
    }
}
