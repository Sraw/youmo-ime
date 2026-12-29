// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 编码行「输入框里」: the code in the field till a word is chosen, or on the strip where the field is not its place.

use std::cell::Cell;
use std::rc::Rc;

use youmo_board::code_route::{CodeInField, Route};
use youmo_board::fake::FakeEditor;
use youmo_board::field::EditorTraits;
use youmo_board::formatted::FormattedText;
use youmo_board::session::{CursorUpdate, EditingSession};

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

struct Typing {
    session: EditingSession<FakeEditor>,
    code: CodeInField,
    fell_back: Rc<Cell<bool>>,
}

/// In a plain field with `text`, `start..end` of it selected.
fn typing(text: &str, start: i32, end: i32) -> Typing {
    let mut session = EditingSession::new(FakeEditor::new(&u(text), end, true));
    session.editor.report_selection(start, end);
    session.selection.reset_to(start, end);
    let mut code = CodeInField::new();
    code.start_input(&EditorTraits { is_plain_text: true, ..Default::default() }, false);
    let fell_back = Rc::new(Cell::new(false));
    let told = fell_back.clone();
    session.code.fell_back = Some(Box::new(move || told.set(true)));
    Typing { session, code, fell_back }
}

impl Typing {
    fn place(&mut self, code: Option<&str>) {
        let code = code.map(|c| FormattedText { strings: vec![u(c)], flags: vec![0], cursor: c.len() as i32 });
        self.code.place(&mut self.session, true, code);
        self.report();
    }

    /// The field tells its cursor, as after every write.
    fn report(&mut self) {
        let ((s, e), (from, to)) = (self.session.editor.selection(), self.session.editor.composing());
        self.session.on_cursor_update(s, e, from, to);
        if self.fell_back.take() {
            self.code.fall_back();
        }
    }

    /// Each longer code of `letters`, as they are typed.
    fn types(&mut self, letters: &str) {
        for n in 1..=letters.len() {
            self.place(Some(&letters[..n]));
        }
    }

    fn chooses(&mut self, word: &str) {
        self.session.commit_text(&u(word), -1);
        self.place(None);
    }

    fn text(&self) -> String {
        String::from_utf16_lossy(self.session.editor.text())
    }
}

// @Uat("LC-21")
#[test]
fn the_code_is_the_fields_composing_text_till_a_word_is_chosen_and_goes_with_the_keyboard() {
    let mut t = typing("说：", 2, 2);
    t.types("nihao");
    assert_eq!(("说：nihao".to_string(), (2, 7)), (t.text(), t.session.editor.composing()));
    assert_eq!(Some(Route::Field), t.code.route());
    t.chooses("你好");
    assert_eq!("说：你好", t.text());
    t.types("ni");
    assert_eq!("说：你好ni", t.text());
    // the keyboard put away
    t.session.leave_composition(false);
    assert_eq!(("说：你好".to_string(), (-1, -1)), (t.text(), t.session.editor.composing()));
}

// @Uat("LC-22")
#[test]
fn with_text_selected_the_code_is_on_the_strip_and_the_selection_whole() {
    let mut t = typing("前面选中的后面", 2, 4);
    t.types("ni");
    assert_eq!(Some(Route::Strip), t.code.route());
    assert_eq!(("前面选中的后面".to_string(), (2, 4)), (t.text(), t.session.editor.selection()));
    // cleared, then typed again with the cursor put elsewhere
    t.place(None);
    assert_eq!((2, 4), t.session.editor.selection());
    t.types("ni");
    t.session.editor.report_selection(6, 6);
    t.report();
    t.session.leave_composition(false);
    assert_eq!("前面选中的后面", t.text());
}

// @Uat("PY-430")
#[test]
fn a_tap_in_the_code_lists_its_syllable_and_one_at_its_end_the_whole_again() {
    let mut t = typing("说：", 2, 2);
    t.place(Some("ni hao"));
    let mut taps = |at: i32| {
        let ((from, to), before) = (t.session.editor.composing(), t.session.editor.selection().0);
        t.session.editor.report_selection(at, at);
        let told = t.session.on_cursor_update(at, at, from, to);
        // the engine's cursor comes there too: nothing to write
        let code = FormattedText { strings: vec![u("ni hao")], flags: vec![0], cursor: at - 2 };
        assert!(t.session.write_code(code));
        assert_eq!((t.text(), t.session.editor.composing(), before != at), ("说：ni hao".into(), (from, to), true));
        match told {
            CursorUpdate::MovePreeditCursor { code_point_position, lists, .. } => (code_point_position, lists),
            other => panic!("{at}: {other:?}"),
        }
    };
    assert_eq!([taps(6), taps(2), taps(8), taps(7)], [(4, true), (0, true), (6, false), (5, true)]);
}

/// What of the code ends up in a field that `does` something to it, the next of it on the strip.
fn left_in(mut t: Typing, does: impl Fn(&mut FakeEditor)) -> (String, String) {
    for n in 1..="nihao".len() {
        t.place(Some(&"nihao"[..n]));
        does(&mut t.session.editor);
        t.report();
    }
    assert_eq!(Some(Route::Strip), t.code.route());
    let typing = t.text();
    t.chooses("你好");
    (typing, t.text())
}

// @Uat("LC-26")
#[test]
fn an_apps_own_restart_leaves_the_code_as_text_and_the_next_is_on_the_strip() {
    let mut t = typing("AB", 2, 2);
    t.types("n");
    // maybe another field: never read
    t.session.code_restarted(false);
    assert!(t.fell_back.take());
    t.code.start_input(&EditorTraits { is_plain_text: true, ..Default::default() }, true);
    t.code.fall_back();
    assert_eq!("ABn", t.text());
    t.types("ni");
    assert_eq!(("ABn".to_string(), Some(Route::Strip)), (t.text(), t.code.route()));
    t.chooses("你");
    assert_eq!("ABn你", t.text());
}

// @Uat("LC-27")
#[test]
fn a_field_that_rewrites_the_code_keeps_what_it_made_of_it() {
    let mut t = typing("", 0, 0);
    t.session.editor.rewriter =
        Some(Box::new(|text| String::from_utf16_lossy(text).to_uppercase().encode_utf16().collect()));
    assert_eq!(("N".to_string(), "N你好".to_string()), left_in(t, |_| ()));
}

// @Uat("LC-28")
#[test]
fn a_field_that_will_not_be_read_never_has_the_code() {
    let mut t = typing("", 0, 0);
    t.session.editor.reveal_limit = None;
    assert_eq!((String::new(), "你好".to_string()), left_in(t, |_| ()));
}

// @Uat("LC-29")
#[test]
fn a_field_that_cuts_the_code_short_keeps_what_it_took() {
    let mut t = typing("", 0, 0);
    t.session.editor.rewriter = Some(Box::new(|text| text[..text.len().min(10)].to_vec()));
    let code = "ni hao zhong guo";
    t.types(code);
    assert_eq!(("ni hao zho".to_string(), Some(Route::Strip)), (t.text(), t.code.route()));
}

// @Uat("LC-30")
#[test]
fn a_field_that_ends_the_composing_text_has_the_code_taken_out() {
    let (typing, chosen) = left_in(typing("AB", 2, 2), FakeEditor::app_drop_span);
    assert_eq!(("AB".to_string(), "AB你好".to_string()), (typing, chosen));
}
