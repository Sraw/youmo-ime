//! The engine in the input method's own process, on a thread of its own, and what the shell does with its answers.

use crate::field::{self, MacField};
use crate::keys::MacKey;
use crate::place::Spot;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use youmo_board::candidate_window::window;
use youmo_desk::system::{Computer, Ended, Front, Setup, System};
use youmo_desk_socket::dial::Dialler;
use youmo_desk_socket::doors::Numbers;
use youmo_desk_socket::inside::{self, End};
use youmo_desk_socket::serve::{self, Sockets};
use youmo_desk_socket::system::{free, now_ms, offset_ms};
use youmo_desk_socket::watch::Own;
use youmo_desk_ui::{keys, page, reply::fit, spaces::letters};
use youmo_pack::built;
use youmo_scene::APP_VERSION;
use youmo_scene::engine::measure::{TextMeasurer, TextMetrics};
use youmo_scene::scene::Scene;
use youmo_scene::shape::Rect;
use youmo_scene::wire::{FORMAT, scene_bytes};
use youmo_wire::link::{Link, Ports};
use youmo_wire::message::{Answer, BEFORE_MOST, Field, Key, MenuLine, Program, Request, Shown};

/// What the engine asks of the app, on the engine's thread.
#[uniffi::export(with_foreign)]
pub trait MacApp: Send + Sync {
    /// False: it cannot be started.
    fn open_settings(&self, page: String) -> bool;
    /// No engine serves in this process any more; `text` says so to the user. Not to be waited in.
    fn ended(&self, text: String);
    fn note(&self, line: String);
}

/// Measures a text as the window's painter draws it: px from its start on the baseline, y down.
#[uniffi::export(with_foreign)]
pub trait MacMeasure: Send + Sync {
    fn size(&self, text: String, font: String, weight: i32, size: f64) -> MacSize;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct MacSize {
    pub advance: f64,
    pub ink_left: f64,
    pub ink_top: f64,
    pub ink_right: f64,
    pub ink_bottom: f64,
    pub top: f64,
    pub bottom: f64,
}

/// What a key or a click did, for the program's text and the window.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MacShown {
    /// The program does not get the key.
    pub taken: bool,
    /// Goes in, in place of the composition.
    pub put: String,
    /// The composition after it, underlined.
    pub preedit: String,
    /// In UTF-16 units of `preedit`.
    pub cursor: u32,
    /// Whether there is anything to have a window for.
    pub window: bool,
    /// It is a word said for a moment, which no later key takes away.
    pub passing: bool,
}

/// The window laid out: its scene's bytes, its upper left corner in px of the display, and what its shadow takes beyond it.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct MacWindow {
    pub scene: Vec<u8>,
    pub left: f64,
    pub top: f64,
    pub margin: f64,
    pub over: bool,
}

/// A line of the input method's menu; none of its own parts the groups.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MacMenuLine {
    pub id: String,
    pub label: String,
    pub checked: bool,
}

struct Typing<P: Ports> {
    link: Link<P>,
    context: Option<u32>,
    field: MacField,
    shown: Shown,
    // in a word whose letters so far went to the program, as no engine heard them: the rest of it goes there too
    unheard: bool,
    // as last told; the system's menu bar does not show it
    chinese: Option<bool>,
}

fn program(field: &MacField) -> Program {
    match field.program {
        field::Program::Ordinary => Program::Ordinary,
        field::Program::Terminal => Program::Terminal,
        field::Program::Unknown => Program::Unknown,
    }
}

fn wire(key: &MacKey) -> Key {
    let MacKey { sym, states, up, repeat, time_ms, vk, alt_gr } = *key;
    Key { sym, states, up, repeat, time_ms, vk, alt_gr, ..Key::default() }
}

impl<P: Ports> Typing<P> {
    fn new(link: Link<P>) -> Typing<P> {
        Typing {
            link,
            context: None,
            field: MacField::default(),
            shown: Shown::default(),
            unheard: false,
            chinese: None,
        }
    }

    // an engine just reached knows no field
    fn settle(&mut self) {
        if self.link.settle().is_some() {
            self.tell_field();
        }
    }

    fn tell_field(&mut self) {
        let field = Field {
            secret: self.field.secret,
            private: self.field.private,
            program: program(&self.field),
            ..Field::default()
        };
        if let Some(Answer::Shown(shown)) =
            self.link.call(Request::Focus { context: self.context, field }).map(|r| r.answer)
        {
            self.chinese = Some(shown.chinese);
        }
    }

    fn focus(&mut self, context: Option<u32>, field: MacField) {
        if self.context != context || field.secret {
            self.unheard = false;
        }
        self.shown = Shown::default();
        self.context = context;
        self.field = field;
        self.settle();
        self.tell_field();
    }

    // The text before the cursor may be asked for: nothing is composed, and the key may begin a code.
    fn reads(&self, key: &MacKey) -> bool {
        let readable = !self.field.secret && !self.field.private && program(&self.field) == Program::Ordinary;
        readable
            && self.context.is_some()
            && self.link.is_up()
            && !self.unheard
            && !key.up
            && self.shown.preedit.is_empty()
            && keys::is_letter(&wire(key))
    }

    fn key(&mut self, key: &MacKey, before: Option<&str>) -> MacShown {
        let Some(context) = self.context.filter(|_| !self.field.secret) else { return MacShown::default() };
        let key = wire(key);
        self.settle();
        if !key.up && !keys::is_letter(&key) && keys::acts(key.sym) {
            self.unheard = false;
        }
        if self.unheard && keys::is_letter(&key) {
            return MacShown::default();
        }
        if let Some(before) = before.filter(|b| b.encode_utf16().count() <= BEFORE_MOST) {
            self.link.tell(Request::Before { context, text: before.to_owned() });
        }
        let Some(Answer::Shown(shown)) = self.link.call(Request::Key { context, key }).map(|r| r.answer) else {
            if !key.up && keys::acts(key.sym) {
                self.unheard = keys::is_letter(&key);
            }
            return self.lost();
        };
        let taken = shown.taken;
        let done = self.apply(shown);
        // one the program gets may change its text, where the next letter would overwrite the composition and all in it;
        // Option goes to a menu of the program's
        let follows = !self.shown.candidates.is_empty() && self.shown.aux.is_empty() && page::predicts(&self.shown);
        if taken || !((!key.up && keys::acts(key.sym)) || (keys::is_alt(key.sym) && follows)) {
            return done;
        }
        let (tip, notice) = (self.shown.tip.is_empty(), self.shown.candidates.is_empty());
        if self.shown.preedit.is_empty() && notice && !tip {
            return done;
        }
        let left = self.leave();
        MacShown { put: done.put + &left, window: false, ..MacShown::default() }
    }

    fn apply(&mut self, shown: Shown) -> MacShown {
        let mut shown = fit(shown, false);
        let turned = self.chinese.replace(shown.chinese).is_some_and(|was| was != shown.chinese);
        if turned && shown.preedit.is_empty() && !page::on_show(&shown) {
            shown.tip = if shown.chinese { "中" } else { "英" }.to_owned();
        }
        let window = page::on_show(&shown);
        let done = MacShown {
            taken: shown.taken,
            put: shown.commit.clone(),
            preedit: shown.preedit.clone(),
            cursor: shown.preedit_cursor,
            window,
            passing: window && shown.preedit.is_empty() && shown.candidates.is_empty() && shown.card.is_none(),
        };
        self.shown = shown;
        done
    }

    // The composition goes in as the letters typed, with nobody to tell of it.
    fn lost(&mut self) -> MacShown {
        let shown = std::mem::take(&mut self.shown);
        MacShown { put: letters(&shown.preedit), ..MacShown::default() }
    }

    // the same, where the engine is there
    fn leave(&mut self) -> String {
        let left = self.lost();
        if let Some(context) = self.context {
            self.link.call(Request::Reset { context });
        }
        left.put
    }

    // The system, or a click, ends the composition: the rest of the word is the program's too.
    fn finish(&mut self) -> String {
        if self.shown.preedit.is_empty() && self.shown.candidates.is_empty() {
            return String::new();
        }
        let left = self.leave();
        self.unheard |= !left.is_empty();
        left
    }

    fn menu(&mut self) -> Vec<MenuLine> {
        self.settle();
        match self.link.call(Request::Menu).map(|r| r.answer) {
            Some(Answer::Menu(lines)) => lines,
            _ => Vec::new(),
        }
    }

    fn menu_pick(&mut self, id: String) -> MacShown {
        self.settle();
        match self.link.call(Request::MenuPick { context: self.context, id }).map(|r| r.answer) {
            Some(Answer::Shown(shown)) => self.apply(shown),
            _ => self.lost(),
        }
    }
}

/// Between the shell's thread and the engine's, one to a process.
#[derive(uniffi::Object)]
pub struct MacEngine {
    typing: Mutex<Typing<Dialler<End>>>,
    dark: Arc<AtomicBool>,
}

/// Starts the engine on `data`, the user's folder, which it makes; `app` has what the pack lacks. Once in a process. None:
/// the program's own file cannot be found any more, or there is no room for a thread.
#[uniffi::export]
pub fn mac_open(data: String, app: String, dark: bool, host: Arc<dyn MacApp>) -> Option<Arc<MacEngine>> {
    let own = Own::new().ok()?;
    let (to, heard) = channel();
    let numbers = Numbers::default();
    let connect = inside::to_engine(to.clone(), numbers.clone());
    let dark = Arc::new(AtomicBool::new(dark));
    let machine = Machine { host, dark: dark.clone() };
    let data = PathBuf::from(data);
    let sockets = Sockets { run: data.join("run"), typing: false };
    let setup = Setup { computer: Computer::Mac, data, app: PathBuf::from(app), checker: built::checker() };
    let engine = std::thread::Builder::new().name("engine".to_owned());
    engine.spawn(move || serve::serve(&machine, setup, &sockets, own, &numbers, &to, &heard)).ok()?;
    let mut typing = Typing::new(Link::new(Dialler::new(client(), APP_VERSION, connect)));
    typing.settle();
    Some(Arc::new(MacEngine { typing: Mutex::new(typing), dark }))
}

#[uniffi::export]
impl MacEngine {
    /// The system's own colours, whenever they change.
    pub fn dark(&self, dark: bool) {
        self.dark.store(dark, Ordering::Release);
    }

    pub fn focus(&self, field: Option<u32>, kind: MacField) {
        self.typing().focus(field, kind);
    }

    /// Whether the text before the cursor is wanted with `key`.
    pub fn reads(&self, key: MacKey) -> bool {
        self.typing().reads(&key)
    }

    /// `before`: at most 64 UTF-16 units, where [MacEngine::reads] and the program tells it.
    pub fn key(&self, key: MacKey, before: Option<String>) -> MacShown {
        self.typing().key(&key, before.as_deref())
    }

    /// The composition is over; what goes in, in its place.
    pub fn finish(&self) -> String {
        self.typing().finish()
    }

    pub fn menu(&self) -> Vec<MacMenuLine> {
        let line = |l: MenuLine| MacMenuLine { id: l.id, label: l.label, checked: l.checked };
        self.typing().menu().into_iter().map(line).collect()
    }

    pub fn menu_pick(&self, id: String) -> MacShown {
        self.typing().menu_pick(id)
    }

    /// The window for what is on show, by the line at `line` of a screen of `width` × `height` px. `over`: the last one
    /// for the same composition was above its line.
    pub fn window(
        &self,
        line: Spot,
        width: f64,
        height: f64,
        scale: f64,
        over: bool,
        measure: Arc<dyn MacMeasure>,
    ) -> Option<MacWindow> {
        let (page, look) = {
            let typing = self.typing();
            (page::on_show(&typing.shown)).then(|| (page::page(&typing.shown), page::look(&typing.shown)))?
        };
        Some(laid(&page, &look, line, (width, height), scale, over, &*measure))
    }
}

/// A line of the shell's own in the window, with no engine to draw one, in the plain colours.
#[uniffi::export]
pub fn mac_notice(
    text: String,
    line: Spot,
    width: f64,
    height: f64,
    scale: f64,
    measure: Arc<dyn MacMeasure>,
) -> MacWindow {
    let shown = Shown { tip: text, ..Shown::default() };
    laid(&page::page(&shown), &page::look(&shown), line, (width, height), scale, false, &*measure)
}

impl MacEngine {
    fn typing(&self) -> MutexGuard<'_, Typing<Dialler<End>>> {
        self.typing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn laid(
    page: &youmo_board::candidate_window::Page,
    look: &youmo_board::candidate_window::Look,
    line: Spot,
    (width, height): (f64, f64),
    scale: f64,
    over: bool,
    measure: &dyn MacMeasure,
) -> MacWindow {
    let line = Rect::new(line.left, line.top, line.right, line.bottom);
    let screen = Rect::new(0.0, 0.0, width, height);
    let (w, (left, top, over)) = window(page, look, &Measurer(measure), scale, &line, &screen, None, over);
    let margin = w.margin;
    let scene = scene_bytes(&Scene::new(w.width, w.height, w.ops, Vec::new(), Vec::new()));
    MacWindow {
        // as an answer of `youmo-scene` that has a scene begins
        scene: [&[FORMAT, 0], &scene[..]].concat(),
        left,
        top,
        margin,
        over,
    }
}

struct Measurer<'a>(&'a dyn MacMeasure);

impl TextMeasurer for Measurer<'_> {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let m = self.0.size(text.to_owned(), font.to_owned(), weight, size);
        TextMetrics {
            advance: m.advance,
            ink: Rect::new(m.ink_left, m.ink_top, m.ink_right, m.ink_bottom),
            top: m.top,
            bottom: m.bottom,
        }
    }
}

// one of its own for each process, from what the system seeds its hash maps with
fn client() -> u64 {
    use std::hash::{BuildHasher, Hasher, RandomState};
    RandomState::new().build_hasher().finish()
}

struct Machine {
    host: Arc<dyn MacApp>,
    dark: Arc<AtomicBool>,
}

impl System for Machine {
    fn now_ms(&self) -> u64 {
        crate::faults::at_the_clock();
        now_ms()
    }
    // a key reaches the input method only from the program the user is in
    fn front(&self) -> Front {
        Front::Whoever
    }
    // every field says its own
    fn program(&self, _: u32) -> Result<Program, String> {
        Ok(Program::Unknown)
    }
    fn dark(&self) -> bool {
        self.dark.load(Ordering::Acquire)
    }
    fn offset_ms(&self) -> i32 {
        offset_ms()
    }
    fn free(&self) -> fn(&std::path::Path) -> Option<u64> {
        free
    }
    fn open_settings(&self, page: &str) -> Result<(), String> {
        if self.host.open_settings(page.to_owned()) { Ok(()) } else { Err("not started".to_owned()) }
    }
    fn ended(&self, _: i32, why: Ended) {
        self.host.ended(said(why).to_owned());
    }
    fn note(&self, line: String) {
        self.host.note(line);
    }
}

fn said(why: Ended) -> &'static str {
    match why {
        Ended::NotOurs => "数据文件夹属于这台电脑的另一个用户，打不了中文。把它改成自己的，再点「重试」",
        Ended::Folder => "数据文件夹建不了或打不开，打不了中文。看看磁盘和文件夹的权限，再点「重试」",
        Ended::NoLock => "数据文件夹里的 data.lock 打不开，打不了中文。看看文件夹的权限，再点「重试」",
        Ended::NoLocks => "数据文件夹所在的磁盘不支持文件锁，打不了中文。换到这台电脑自己的磁盘上，再点「重试」",
        Ended::Taken => "另一个幽默输入法还开着，打不了中文。把它关掉，再点「重试」",
        Ended::NoSockets | Ended::Failed => "引擎出错了，打不了中文。在输入法菜单里点「重试」",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;
    use youmo_wire::PROTO;
    use youmo_wire::link::{Pipe, Welcome, hello};
    use youmo_wire::message::{Envelope, Reply};

    /// An engine that composes letters with a space before each `h`, puts in 你好 at a space, and turns at a Shift.
    #[derive(Default)]
    struct Model {
        there: bool,
        composed: String,
        english: bool,
        said: Vec<Request>,
        now: u64,
        answer: Option<Vec<u8>>,
    }

    #[derive(Clone, Default)]
    struct Desk(Rc<RefCell<Model>>);

    impl Pipe for Desk {
        fn send(&mut self, frame: &[u8], _: u64) -> Option<()> {
            let mut m = self.0.borrow_mut();
            if !m.there {
                return None;
            }
            let e = Envelope::read(&frame[4..])?;
            let answer = match &e.request {
                Request::Hello { .. } => {
                    m.composed.clear();
                    Answer::Welcome { proto: PROTO, version: "1".into(), chinese: true, notes: false }
                }
                Request::Key { key, .. } => {
                    let letter = keys::types(key.sym, key.states).filter(char::is_ascii_lowercase);
                    let mut shown = Shown::default();
                    if key.up {
                    } else if let Some(c) = letter {
                        let space = c == 'h' && !m.composed.is_empty();
                        m.composed.push_str(if space { " " } else { "" });
                        m.composed.push(c);
                        shown.taken = true;
                    } else if key.sym == 0x20 && !m.composed.is_empty() {
                        m.composed.clear();
                        (shown.taken, shown.commit) = (true, "你好".into());
                    }
                    m.english ^= key.sym == 0xffe1 && key.up;
                    shown.chinese = !m.english;
                    shown.preedit = m.composed.clone();
                    shown.preedit_cursor = shown.preedit.len() as u32;
                    if !m.composed.is_empty() {
                        shown.candidates = vec![Default::default()];
                    }
                    Answer::Shown(shown)
                }
                _ => {
                    m.composed.clear();
                    Answer::Shown(Shown { chinese: !m.english, ..Shown::default() })
                }
            };
            m.said.push(e.request.clone());
            m.answer = e.request.answered().then(|| Reply { seq: e.seq, engine_us: 0, answer }.frame()[4..].to_vec());
            Some(())
        }
        fn receive(&mut self, _: u64) -> Option<Vec<u8>> {
            self.0.borrow_mut().answer.take()
        }
    }

    impl Ports for Desk {
        type Pipe = Desk;
        fn now_ms(&self) -> u64 {
            self.0.borrow().now
        }
        fn dial(&mut self, _: u64) {}
        fn dialled(&mut self) -> Option<Option<(Desk, Welcome)>> {
            let mut pipe = self.clone();
            Some(hello(&mut pipe, 1, 1, "1").map(|w| (pipe, w)))
        }
    }

    fn typing() -> (Desk, Typing<Desk>) {
        let desk = Desk::default();
        desk.0.borrow_mut().there = true;
        let mut t = Typing::new(Link::new(desk.clone()));
        t.focus(Some(1), ORDINARY);
        (desk, t)
    }

    const ORDINARY: MacField = MacField { secret: false, private: false, program: field::Program::Ordinary };

    fn press(t: &mut Typing<Desk>, sym: i32) -> MacShown {
        t.key(&MacKey { sym, ..MacKey::default() }, None)
    }

    fn typed(t: &mut Typing<Desk>, text: &str) -> MacShown {
        text.chars().map(|c| press(t, c as i32)).last().unwrap()
    }

    #[test]
    fn letters_are_composed_and_a_space_puts_the_word_in() {
        let (_, mut t) = typing();
        let s = typed(&mut t, "nihao");
        assert_eq!((s.preedit.as_str(), s.cursor, s.window, s.taken), ("ni hao", 6, true, true));
        assert_eq!(press(&mut t, 0x20).put, "你好");
        assert!(!press(&mut t, 0x20).taken);
    }

    #[test]
    fn an_engine_that_goes_leaves_the_letters_and_the_rest_of_the_word_is_the_programs() {
        let (desk, mut t) = typing();
        typed(&mut t, "nih");
        desk.0.borrow_mut().there = false;
        assert_eq!(press(&mut t, 'a' as i32), MacShown { put: "nih".into(), ..MacShown::default() });
        {
            let mut m = desk.0.borrow_mut();
            (m.there, m.now) = (true, 60_000);
            m.said.clear();
        }
        assert_eq!(press(&mut t, 'o' as i32), MacShown::default());
        assert!(matches!(&desk.0.borrow().said[..], [Request::Hello { .. }, Request::Focus { context: Some(1), .. }]));
        assert!(!press(&mut t, 0x20).taken);
        assert_eq!(typed(&mut t, "ni").preedit, "ni", "the next word");
    }

    #[test]
    fn a_key_the_program_gets_ends_what_is_composed_first() {
        let (desk, mut t) = typing();
        typed(&mut t, "nih");
        let left = press(&mut t, 0xff51);
        assert_eq!(left, MacShown { put: "nih".into(), ..MacShown::default() });
        assert!(matches!(desk.0.borrow().said.last(), Some(Request::Reset { context: 1 })));
        // a Shift alone, and a key let go, leave it
        typed(&mut t, "ni");
        assert_eq!(press(&mut t, 0xffe1).preedit, "ni");
        let up = MacKey { sym: 0xff51, up: true, ..MacKey::default() };
        assert_eq!(t.key(&up, None).preedit, "ni");
    }

    #[test]
    fn a_composition_the_system_ends_goes_in_without_its_spaces_and_its_word_goes_on_in_the_program() {
        let (_, mut t) = typing();
        assert_eq!(t.finish(), "");
        typed(&mut t, "nih");
        assert_eq!(t.finish(), "nih");
        assert!(!press(&mut t, 'a' as i32).taken);
        // another field is another word
        t.focus(Some(2), ORDINARY);
        assert!(press(&mut t, 'a' as i32).taken);
    }

    #[test]
    fn a_password_is_told_to_nobody_and_its_text_not_read() {
        let (desk, mut t) = typing();
        let n = MacKey { sym: 'n' as i32, ..MacKey::default() };
        assert!(t.reads(&n));
        assert!(!t.reads(&MacKey { up: true, ..n.clone() }) && !t.reads(&MacKey { sym: 0x20, ..n.clone() }));
        typed(&mut t, "n");
        assert!(!t.reads(&n), "one word asks once");
        use field::Program::{Ordinary, Terminal, Unknown};
        for (secret, private, program) in
            [(true, false, Ordinary), (false, true, Ordinary), (false, false, Terminal), (false, false, Unknown)]
        {
            t.focus(Some(3), MacField { secret, private, program });
            assert!(!t.reads(&n), "{secret} {private} {program:?}");
            desk.0.borrow_mut().said.clear();
            assert_eq!(press(&mut t, 'n' as i32).taken, !secret);
            assert_eq!(desk.0.borrow().said.len(), usize::from(!secret));
        }
    }

    #[test]
    fn a_mode_turned_is_said_for_a_moment() {
        let (_, mut t) = typing();
        let shift = |t: &mut Typing<Desk>, up| t.key(&MacKey { sym: 0xffe1, up, ..MacKey::default() }, None);
        for tip in ["英", "中"] {
            assert!(!shift(&mut t, false).window);
            let s = shift(&mut t, true);
            assert!(s.window && s.passing && !s.taken);
            assert_eq!(t.shown.tip, tip);
        }
        assert!(!typed(&mut t, "n").passing);
    }

    #[test]
    fn the_text_before_is_told_first_and_one_too_long_is_not() {
        let (desk, mut t) = typing();
        let n = MacKey { sym: 'n' as i32, ..MacKey::default() };
        t.key(&n, Some("今天"));
        t.key(&n, Some(&"天".repeat(65)));
        let m = desk.0.borrow();
        let told: Vec<_> = m.said.iter().filter(|r| matches!(r, Request::Before { .. })).collect();
        assert_eq!(told, [&Request::Before { context: 1, text: "今天".into() }]);
    }
}
