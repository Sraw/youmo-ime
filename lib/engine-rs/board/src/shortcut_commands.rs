// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key's shortcut does to the field, what was typed already put in (ime-core's `KeyShortcutCommands`); clears kept
//! ([ClearedText](crate::cleared_text::ClearedText)) and said with 撤销. The commands that only open or send something are [Port::pass]'s.

use youmo_engine::phrase::Now;

use crate::cleared_text::FieldId;
use crate::context::Context;
use crate::cursor::CursorRange;
use crate::edit_plan::{self, Cleared, Menu, Read, Step, collapse_at};
use crate::editor::Editor;
use crate::shortcut::{KeyCommand, KeyShortcut, typed};

/// The input method's side, read each time. `T`: what it types again.
pub trait Port<T> {
    fn now(&self) -> Now;

    /// The field input started in; None with none.
    fn field(&self) -> Option<FieldId>;
    fn selection(&self) -> CursorRange;

    /// [remember](crate::cleared_text::ClearedText::remember) and [take](crate::cleared_text::ClearedText::take): the platform's, as each of the editor's edits tells it
    /// [edited](crate::cleared_text::ClearedText::edited).
    fn remember(&mut self, field: FieldId, cleared: Option<Cleared<T>>);
    fn take(&mut self, field: FieldId, now: &Context, typing: bool) -> Option<Cleared<T>>;
    fn editor(&mut self) -> &mut dyn Editor;

    /// No connection: nothing read.
    fn connected(&self) -> bool;
    fn text_before(&mut self, limit: i32) -> Option<Vec<u16>>;
    fn text_after(&mut self, limit: i32) -> Option<Vec<u16>>;
    fn selected_text(&mut self) -> Option<Vec<u16>>;

    /// A terminal's: keys go to it raw.
    fn raw_keys(&self) -> bool;

    /// Kept from learning.
    fn sensitive(&self) -> bool;

    /// Not where the system says a copy itself.
    fn copy_said(&self) -> bool;

    /// No clear is put back over it.
    fn typing(&self) -> bool;

    /// `undo`: with 撤销, which runs [restore].
    fn say(&mut self, said: Said, undo: bool);
    fn commit(&mut self, text: &str);

    /// Kotlin's `quietly { }` as a pair: every true is followed by its false.
    fn quietly(&mut self, quiet: bool);

    /// Past the session: a commit waiting can no longer be read back.
    fn changed_past_session(&mut self);
    fn menu(&mut self, action: Menu);

    /// Home or End, Ctrl as the field takes it.
    fn field_edge(&mut self, start: bool, shift: bool);

    /// On the same keyboard it was typed with; [Said::NothingToRestore] said where the input method, its keyboard or the
    /// field changed since.
    fn retype(&mut self, typed: T);

    /// The commands that open or send something and decide nothing of the field.
    fn pass(&mut self, command: KeyCommand);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    NothingToCopy,
    TextCopied,
    NothingToCut,
    FieldCleared,
    NothingToRestore,
    CannotSelectHere,
}

/// What was being typed as 清除 dropped it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dropped<T> {
    Nothing,
    /// Kept to type again.
    Typed(T),
    /// It cannot be typed again.
    Lost,
}

// a field longer is cleared with nothing kept
const READ_LIMIT: i32 = 10_000;

pub fn run<T>(port: &mut dyn Port<T>, shortcut: &KeyShortcut) {
    match shortcut {
        KeyShortcut::Text { text, variables } => {
            let text = typed(text, *variables, &port.now());
            // filling in nothing, nothing typed
            if !text.is_empty() {
                port.commit(&text);
            }
        }
        KeyShortcut::Command(command) => run_command(port, *command),
        // the keyboard's own to tap
        KeyShortcut::Press(_) | KeyShortcut::None => {}
    }
}

fn run_command<T>(port: &mut dyn Port<T>, command: KeyCommand) {
    let CursorRange { start, end } = port.selection();
    match command {
        // a terminal's connection has no menu: nothing would be selected or copied, 已复制 said all the same
        KeyCommand::SelectAll | KeyCommand::Copy | KeyCommand::Cut if port.raw_keys() => {
            port.say(Said::CannotSelectHere, false)
        }
        KeyCommand::SelectAll => port.menu(Menu::SelectAll),
        // nothing selected in a field read empty: the clipboard kept, that said (one not read is taken whole)
        KeyCommand::Copy if nothing_to_take(port, start, end) => port.say(Said::NothingToCopy, false),
        KeyCommand::Copy => {
            // the field as it was: a run of Backspaces goes on after it, as after the panel's copy
            port.quietly(true);
            apply(port, &edit_plan::copy(start, end));
            port.quietly(false);
            if port.copy_said() {
                port.say(Said::TextCopied, false);
            }
        }
        KeyCommand::Cut if nothing_to_take(port, start, end) => port.say(Said::NothingToCut, false),
        KeyCommand::Cut => apply(port, &edit_plan::cut(start, end)),
        // 清除 drops what is typed first, 恢复 must not commit it
        KeyCommand::Clear => {
            let field = port.field();
            clear(port, Dropped::Nothing, field);
        }
        KeyCommand::Restore => restore(port),
        KeyCommand::FieldStart => port.field_edge(true, false),
        KeyCommand::FieldEnd => port.field_edge(false, false),
        KeyCommand::SelectToStart => select_to_edge(port, true, collapse_at(start, end, true)),
        KeyCommand::SelectToEnd => select_to_edge(port, false, collapse_at(start, end, false)),
        // selects as a swipe that reached it moves on (KeySwipeTouch); run any other way, nothing to select by
        KeyCommand::SwipeSelect => {}
        // sent by the listener as a stroke drawn is, 全/单 as its button: nothing here
        KeyCommand::StrokeHeng
        | KeyCommand::StrokeShu
        | KeyCommand::StrokePie
        | KeyCommand::StrokeDian
        | KeyCommand::StrokeZhe
        | KeyCommand::Singles
        | KeyCommand::Tone1
        | KeyCommand::Tone2
        | KeyCommand::Tone3
        | KeyCommand::Tone4 => {}
        KeyCommand::Paste
        | KeyCommand::Undo
        | KeyCommand::Redo
        | KeyCommand::RepeatCommit
        | KeyCommand::CursorLeft
        | KeyCommand::CursorRight
        | KeyCommand::CursorUp
        | KeyCommand::CursorDown
        | KeyCommand::EditMenu
        | KeyCommand::Panel
        | KeyCommand::Clipboard
        | KeyCommand::QuickInput
        | KeyCommand::Emoji
        | KeyCommand::Voice
        | KeyCommand::Symbols
        | KeyCommand::NumberPad
        | KeyCommand::Chaizi
        | KeyCommand::TradSimp
        | KeyCommand::FullWidth
        | KeyCommand::Punctuation
        | KeyCommand::CandidateReading
        | KeyCommand::Handwriting
        | KeyCommand::Floating
        | KeyCommand::ChooseKeyboard
        | KeyCommand::SwitchInputMethod
        | KeyCommand::ChooseInputMethod
        | KeyCommand::HideKeyboard
        | KeyCommand::FilterKind
        | KeyCommand::Toolbar
        | KeyCommand::Candidate2
        | KeyCommand::Candidate3
        | KeyCommand::NewLine
        | KeyCommand::DeleteWord
        | KeyCommand::Kaomoji
        | KeyCommand::ClipboardFavorites
        | KeyCommand::SwitchLanguage
        | KeyCommand::ImPinyin
        | KeyCommand::ImShuangpin
        | KeyCommand::ImWubi
        | KeyCommand::ImCangjie
        | KeyCommand::ImZiranma
        | KeyCommand::ImErbi
        | KeyCommand::ImWubiPinyin
        | KeyCommand::ImStroke
        | KeyCommand::ImEnglish
        | KeyCommand::OneHanded
        | KeyCommand::KeySound
        | KeyCommand::KeyVibration
        | KeyCommand::VoiceBoard => port.pass(command),
    }
}

/// Nothing done once input has moved on from `field` to another.
pub fn clear<T>(port: &mut dyn Port<T>, dropped: Dropped<T>, field: Option<FieldId>) {
    let Some(field) = field.filter(|_| field == port.field()) else { return };
    let kept = match dropped {
        // a field not read is said cleared. With a side not given, text committed there since cannot be told: not whole
        Dropped::Typed(typed) => read(port, READ_LIMIT, false).map(|now| {
            let whole = now.before_given && now.after_given;
            Cleared { typed: Some(typed), whole, ..Cleared::new(now.field, Vec::new()) }
        }),
        Dropped::Lost => None,
        Dropped::Nothing => {
            let Some(now) = read(port, READ_LIMIT, false) else { return };
            let CursorRange { start, end } = port.selection();
            let clearing = edit_plan::clear(now, start, end, READ_LIMIT, port.sensitive());
            if clearing.steps.is_empty() {
                return;
            }
            apply(port, &clearing.steps);
            clearing.cleared
        }
    };
    let undo = kept.is_some();
    port.remember(field, kept);
    port.say(Said::FieldCleared, undo);
}

pub fn restore<T>(port: &mut dyn Port<T>) {
    // a side not given reads as nothing on it: where that does not match what a clear left, the clears kept are forgotten
    let field = port.field().and_then(|field| Some((field, read(port, READ_LIMIT, false)?.field)));
    let typing = port.typing();
    let Some(back) = field.and_then(|(field, now)| port.take(field, &now, typing)) else {
        return port.say(Said::NothingToRestore, false);
    };
    let CursorRange { start, end } = port.selection();
    let steps = back.restore_at(start.min(end));
    match back.typed {
        Some(typed) => port.retype(typed),
        None => apply(port, &steps),
    }
}

// no text read is no empty field. A side the app gives none of is read as nothing on it: an app with no text before its
// cursor returned null here for all it had after it. `both_sides`: None where either is not given
fn read<T>(port: &mut dyn Port<T>, limit: i32, both_sides: bool) -> Option<Read> {
    if !port.connected() {
        return None;
    }
    let (before, after) = (port.text_before(limit), port.text_after(limit));
    let (before_given, after_given) = (before.is_some(), after.is_some());
    if if both_sides { !before_given || !after_given } else { !before_given && !after_given } {
        return None;
    }
    let selected = port.selected_text().unwrap_or_default();
    let field = Context { before: before.unwrap_or_default(), selected, after: after.unwrap_or_default() };
    Some(Read { field, before_given, after_given })
}

// a character each side tells an empty field. A side not read is no empty one: the field is then taken whole
fn nothing_to_take<T>(port: &mut dyn Port<T>, start: i32, end: i32) -> bool {
    start == end && {
        let read = read(port, 1, true);
        edit_plan::nothing_to_take(start, end, read.as_ref().map(|r| &r.field), port.raw_keys())
    }
}

// a terminal selects nothing by keys: Termux sends Shift+Home on as ESC[1;2H, which a shell types out
fn select_to_edge<T>(port: &mut dyn Port<T>, start: bool, collapse_at: Option<i32>) {
    if port.raw_keys() {
        return port.say(Said::CannotSelectHere, false);
    }
    if let Some(at) = collapse_at {
        apply(port, &[Step::Select(at, at)]);
    }
    port.field_edge(start, true);
}

fn apply<T>(port: &mut dyn Port<T>, steps: &[Step]) {
    if steps.is_empty() {
        return;
    }
    port.changed_past_session();
    port.editor().begin_batch();
    for step in steps {
        match step {
            // the editor has no such call
            Step::ContextMenu(action) => port.menu(*action),
            Step::Select(start, end) => port.editor().set_selection(*start, *end),
            Step::Replace(text) => {
                port.editor().commit_text(text, 1);
            }
            Step::Delete { before, after } => port.editor().delete_surrounding_text(*before, *after, false),
        }
    }
    port.editor().end_batch();
}
