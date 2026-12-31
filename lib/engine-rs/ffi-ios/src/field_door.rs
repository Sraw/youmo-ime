//! The proxy's field for Swift: [Editing] kept on the main thread, its types as UniFFI's.

use crate::editing::{Editing, News, Ready, Told, Write};
use std::cell::RefCell;
use youmo_board::context::Context;

/// `documentContextBeforeInput`, `selectedText`, `documentContextAfterInput`; empty for nil.
#[derive(uniffi::Record)]
pub struct Around {
    pub before: String,
    pub selected: String,
    pub after: String,
}

impl Around {
    pub(crate) fn context(&self) -> Context {
        let units = |t: &str| t.encode_utf16().collect();
        Context { before: units(&self.before), selected: units(&self.selected), after: units(&self.after) }
    }
}

/// One write, in order: `insertText`, `deleteBackward` once, or `adjustTextPosition` by so many UTF-16 units.
#[derive(uniffi::Enum)]
pub enum FieldEdit {
    Insert { text: String },
    Delete,
    Move { units: i32 },
}

fn edits(writes: Vec<Write>) -> Vec<FieldEdit> {
    let edit = |w| match w {
        Write::Insert(text) => FieldEdit::Insert { text },
        Write::Delete => FieldEdit::Delete,
        Write::Move(units) => FieldEdit::Move { units },
    };
    writes.into_iter().map(edit).collect()
}

/// [News]: `textDidChange`, `selectionDidChange`, or asked again after [FieldTold::Later].
#[derive(uniffi::Enum)]
pub enum FieldNews {
    Text,
    Selection,
    Again,
}

/// [Told].
#[derive(uniffi::Enum)]
pub enum FieldTold {
    Own,
    Later { ms: u32 },
    Moved,
}

thread_local! {
    // the main thread's: the one controller showing the keyboard starts its field anew (the session is not Send)
    static FIELD: RefCell<Editing> = RefCell::default();
}

/// The time the field's windows read.
#[cfg(test)]
pub(crate) fn field_now() -> i64 {
    FIELD.with_borrow_mut(Editing::now)
}

// after a panic the field's state may be half changed: it starts anew, as at another field
fn reset() {
    FIELD.take();
}

/// [f] of the field, or [none], the field anew, where it panicked.
fn calm<T>(none: T, f: impl FnOnce(&mut Editing) -> T) -> T {
    crate::panics::calm(
        || {
            reset();
            none
        },
        || FIELD.with_borrow_mut(f),
    )
}

/// Another field, or the same shown anew.
#[uniffi::export]
pub fn field_start(seen: Around) {
    calm((), |f| f.start(&seen.context()));
}

/// Whether marks are paired in this field: 括号成对输入 on, and not a password's or a phone number's.
#[uniffi::export]
pub fn field_pairs(on: bool) {
    calm((), |f| f.pairs(on));
}

/// [Editing::quote_open].
#[uniffi::export]
pub fn field_quote_open() -> bool {
    calm(false, |f| f.quote_open())
}

/// [Editing::quote_left_open].
#[uniffi::export]
pub fn field_quote_left_open() -> bool {
    calm(false, |f| f.quote_left_open())
}

/// The keyboard goes: nothing of the field's text is kept.
#[uniffi::export]
pub fn field_end() {
    crate::panics::calm(reset, reset);
}

/// [Ready].
#[derive(uniffi::Enum)]
pub enum FieldReady {
    Go,
    /// Asked again after a look ([field_look]).
    Look,
    Reset,
    Not,
    /// [Ready::Unseen]: [before] to the engine's `unseen_field`, then on as [FieldReady::Go].
    Unseen {
        before: String,
    },
}

/// Before [key] goes to the input method [im], or a pick of the text [picked] (both nil: it is left): whether to reset the
/// engine first, or not to ask it ([Editing::ask]). [wanted]: it is for what is on the bar, also with nothing [composing].
#[uniffi::export]
pub fn field_ready(
    seen: Around,
    im: String,
    key: Option<String>,
    picked: Option<String>,
    composing: bool,
    wanted: bool,
) -> FieldReady {
    let (seen, key, picked) = (seen.context(), key.as_deref(), picked.as_deref());
    calm(Ready::Reset, |f| f.ask(&seen, &im, key, picked, composing, wanted)).into()
}

impl From<Ready> for FieldReady {
    fn from(ready: Ready) -> Self {
        match ready {
            Ready::Go => FieldReady::Go,
            Ready::Look => FieldReady::Look,
            Ready::Reset => FieldReady::Reset,
            Ready::Not => FieldReady::Not,
            Ready::Unseen(before) => FieldReady::Unseen { before },
        }
    }
}

/// [Editing::look]: the move to make, then each text the app tells goes to [field_looked].
#[uniffi::export]
pub fn field_look(seen: Around) -> Vec<FieldEdit> {
    edits(calm(Vec::new(), |f| f.look(&seen.context())))
}

/// [Editing::looked]: the edits that end the look; nil to wait on. [told]: nil where the app told nothing for
/// [field_look_ms].
#[uniffi::export]
pub fn field_looked(told: Option<Around>) -> Option<Vec<FieldEdit>> {
    let told = told.map(|t| t.context());
    calm(Some(Vec::new()), |f| f.looked(told.as_ref())).map(edits)
}

/// [Editing::look_ms]
#[uniffi::export]
pub fn field_look_ms() -> i64 {
    calm(0, |f| f.look_ms())
}

/// [Editing::sure]: [units] before the cursor, or English's word (nil).
#[uniffi::export]
pub fn field_sure(units: Option<u32>, seen: Around) -> FieldReady {
    calm(Ready::Reset, |f| f.sure(units.map(|n| n as usize), &seen.context())).into()
}

/// [Editing::rewrites]
#[uniffi::export]
pub fn field_rewrites(typed: String, seen: Around) -> bool {
    calm(false, |f| f.rewrites(&typed, &seen.context()))
}

/// [Editing::found].
#[uniffi::export]
pub fn field_found() -> bool {
    calm(false, |f| f.found())
}

/// [Editing::glided].
#[uniffi::export]
pub fn field_glided() {
    calm((), Editing::glided);
}

/// The engine was reset: a word being typed stays in the field as it is.
#[uniffi::export]
pub fn field_drop() {
    calm((), Editing::drop_word);
}

/// [Editing::blind].
#[uniffi::export]
pub fn field_blind() -> bool {
    calm(false, |f| f.blind())
}

/// The last [presses] Backspaces were one run, which the app may take longer to tell of.
#[uniffi::export]
pub fn field_ran(presses: u32) {
    calm((), |f| f.ran(presses));
}

#[uniffi::export]
pub fn field_told(seen: Around, news: FieldNews) -> FieldTold {
    let news = match news {
        FieldNews::Text => News::Text,
        FieldNews::Selection => News::Selection,
        FieldNews::Again => News::Again,
    };
    let (told, others) = calm((Told::Moved, true), |f| {
        let others = f.others(news);
        (f.told(&seen.context(), news), others)
    });
    if others || told == Told::Moved {
        crate::clears::left();
    }
    match told {
        Told::Own => FieldTold::Own,
        Told::Later(ms) => FieldTold::Later { ms: ms as u32 },
        Told::Moved => FieldTold::Moved,
    }
}

/// The engine's reply to [key] (nil: a pick or none): [delete] code points go, then [commit] goes in, its mark paired,
/// and after it [typed], the word English is typing into the field (else empty), in place of the one there; [offered]:
/// the bar's candidates. Nil, and nothing to do, where that may not be deleted: the engine is to be reset. [cursor_back]:
/// the reply's, above 0 where the engine paired its commit itself (none paired again).
#[uniffi::export]
pub fn field_write(
    commit: String,
    typed: String,
    delete: i32,
    offered: Vec<String>,
    seen: Around,
    key: Option<String>,
    cursor_back: i32,
) -> Option<Vec<FieldEdit>> {
    // the engine never deletes a negative count: one would wrap where it is read as a length
    let delete = delete.max(0);
    calm(None, |f| f.reply_to(&commit, &typed, delete, &offered, &seen.context(), key.as_deref(), cursor_back))
        .map(edits)
}

/// After the edits of a [field_write], the reply's `cursor_back`: how far back to move the cursor.
#[uniffi::export]
pub fn field_back(count: i32) -> i32 {
    calm(0, |f| f.back(count))
}

/// [text] past the engine (a symbol, a digit).
#[uniffi::export]
pub fn field_type(text: String, seen: Around) -> Vec<FieldEdit> {
    edits(calm(Vec::new(), |f| f.type_text(&text, &seen.context())))
}

/// A paste past the engine: [field_type] with no bracket paired.
#[uniffi::export]
pub fn field_paste(text: String, seen: Around) -> Vec<FieldEdit> {
    edits(calm(Vec::new(), |f| f.paste(&text, &seen.context())))
}

/// [text] past the engine in place of [replacing] before the cursor (a letter keyboard's run on one key, 连按两下空格's
/// first space); nil: asked again after a look.
#[uniffi::export]
pub fn field_replace(text: String, replacing: String, seen: Around) -> Option<Vec<FieldEdit>> {
    calm(Some(Vec::new()), |f| f.replace(&text, &replacing, &seen.context())).map(edits)
}

/// Return's [text], the key handed back by the engine.
#[uniffi::export]
pub fn field_enter(text: String, seen: Around) -> Vec<FieldEdit> {
    edits(calm(Vec::new(), |f| f.enter(&text, &seen.context())))
}

#[uniffi::export]
pub fn field_backspace(seen: Around) -> Vec<FieldEdit> {
    edits(calm(Vec::new(), |f| f.backspace(&seen.context())))
}
