//! The engine in the input method's own process, on a thread of its own, and what the shell does with its answers.

use crate::border::{caught, hush};
use crate::field::{self, MacField};
use crate::keys::{MacKey, OTHER};
use crate::place::Spot;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use youmo_board::candidate_window::{Target, window};
use youmo_desk::run::Heard;
use youmo_desk::system::{Computer, Ended, Front, Setup, System};
use youmo_desk::voice::Listener;
use youmo_desk_socket::dial::Dialler;
use youmo_desk_socket::doors::Numbers;
use youmo_desk_socket::inside::{self, End};
use youmo_desk_socket::serve::{self, Sockets};
use youmo_desk_socket::system::{free, left_out_of_backups, now_ms, offset_ms, waited_for};
use youmo_desk_socket::watch::Own;
use youmo_desk_ui::voice::{END_AGAIN_MS, LAST_MS, Talk};
use youmo_desk_ui::{keys, page, reply::fit, spaces::letters, spoken::spoken};
use youmo_pack::built;
use youmo_scene::APP_VERSION;
use youmo_scene::engine::measure::{TextMeasurer, TextMetrics};
use youmo_scene::scene::Scene;
use youmo_scene::shape::Rect;
use youmo_scene::wire::{FORMAT, scene_bytes};
use youmo_wire::link::{Link, Ports, Wait};
use youmo_wire::message::{Answer, Field, Key, MenuLine, Program, Request, Shown, TELLS_MS};

/// What the engine asks of the app, on the engine's thread.
#[uniffi::export(with_foreign)]
pub trait MacApp: Send + Sync {
    /// Starts the settings program, or brings it to the front. False: it is not there.
    fn open_settings(&self) -> bool;
    /// Puts `text` on the clipboard. False: it is not there.
    fn copy(&self, text: String) -> bool;
    /// No engine serves in this process any more; `text` says so to the user. Not to be waited in.
    fn ended(&self, text: String);
    /// For the system's log: never what is typed.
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
    /// How long a line said by itself is there, which no later key may take away; 0: nothing is.
    pub passes_ms: u32,
    /// There is a talk: [MacEngine::speak] is due after this many ms.
    pub again_ms: Option<u32>,
    /// Asked by the clock, what the window says is what it said before.
    pub same: bool,
}

/// The window laid out: its scene's bytes, its upper left corner in px of the display, and what its shadow takes beyond it.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct MacWindow {
    pub scene: Vec<u8>,
    pub left: f64,
    pub top: f64,
    pub margin: f64,
    pub over: bool,
    /// What a click says it was on.
    #[uniffi(default = 0)]
    pub page: u32,
    /// It is a word's card.
    #[uniffi(default = false)]
    pub card: bool,
    #[uniffi(default = [])]
    pub parts: Vec<MacPart>,
    /// What a screen reader is told: the list's name, its items, and what to say as it comes up.
    #[uniffi(default = "")]
    pub name: String,
    #[uniffi(default = [])]
    pub items: Vec<MacItem>,
    #[uniffi(default = None)]
    pub chosen: Option<u32>,
    #[uniffi(default = "")]
    pub said: String,
}

/// A place in the window a click is for, in px from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct MacPart {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub what: MacTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MacTarget {
    Item { at: u32 },
    Previous,
    Next,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MacItem {
    pub name: String,
    pub help: String,
    pub enabled: bool,
}

/// What the user did with the window, on what was there: its page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MacDid {
    /// On a candidate, or on a row of the card.
    Clicked {
        page: u32,
        item: u32,
    },
    /// With the other button, for its card.
    Held {
        page: u32,
        item: u32,
    },
    /// The other button on a card.
    Shut {
        page: u32,
    },
    Turned {
        next: bool,
    },
}

/// A line of the input method's menu; none of its own parts the groups.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MacMenuLine {
    pub id: String,
    pub label: String,
    pub checked: bool,
}

/// What to say of an engine that does not answer.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MacSilence {
    pub text: String,
    /// It has been so for longer than a moment: the user is to be told beside what is typed.
    pub long: bool,
}

// a busy machine's hiccup is over by then
const LONG_MS: u64 = 2_000;

struct Typing<P: Ports> {
    link: Link<P>,
    context: Option<u32>,
    field: MacField,
    shown: Shown,
    // what is on show was composed in an engine since lost
    orphaned: bool,
    // an engine was there once; and since when none has answered
    reached: bool,
    silent: Option<u64>,
    // in a word whose letters so far went to the program, as no engine heard them: the rest of it goes there too
    unheard: bool,
    // the letter before went to the program too, and how it was typed: the next one like it is of the same word
    passed: Option<(bool, bool)>,
    // as last told; the system's menu bar does not show it
    chinese: Option<bool>,
    talk: Talk,
    // the line said is a sentence to read, not a mode's name
    notice: bool,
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

const ESCAPE: i32 = 0xff1b;

impl<P: Ports> Typing<P> {
    fn new(link: Link<P>) -> Typing<P> {
        Typing {
            link,
            context: None,
            field: MacField::default(),
            shown: Shown::default(),
            orphaned: false,
            reached: false,
            silent: None,
            unheard: false,
            passed: None,
            chinese: None,
            talk: Talk::default(),
            notice: false,
        }
    }

    // an engine just reached knows no field
    fn settle(&mut self) {
        if self.link.settle().is_some() {
            (self.reached, self.silent) = (true, None);
            let talks = self.tell_field();
            // a talk goes on over a new line, but not in another engine
            self.orphaned = !self.shown.preedit.is_empty() && !(talks && self.talk.spoken());
        }
    }

    fn told_field(&self) -> Field {
        Field {
            secret: self.field.secret,
            private: self.field.private,
            program: program(&self.field),
            of: self.field.of,
            ..Field::default()
        }
    }

    // whether the engine knows of a talk there
    fn tell_field(&mut self) -> bool {
        let field = self.told_field();
        match self.link.call(Request::Focus { context: self.context, field }).map(|r| r.answer) {
            Some(Answer::Shown(shown)) => {
                self.chinese = Some(shown.chinese);
                shown.voice.is_some()
            }
            _ => false,
        }
    }

    // nothing else gives the letters back: the engine there now never had them
    fn orphan(&mut self) -> String {
        if !std::mem::take(&mut self.orphaned) {
            return String::new();
        }
        self.unheard = !self.talk.spoken();
        self.lost().put
    }

    fn silence(&mut self) -> Option<MacSilence> {
        if self.link.is_up() {
            self.silent = None;
            return None;
        }
        let now = self.link.ports.now_ms();
        let long = self.reached && now - *self.silent.get_or_insert(now) >= LONG_MS;
        let text = if self.reached {
            "引擎没有反应，打不了中文。在输入法菜单里点「重试」"
        } else {
            "引擎还没启动好，先等一会儿。一直这样就点「重试」"
        };
        Some(MacSilence { text: text.to_owned(), long })
    }

    fn focus(&mut self, context: Option<u32>, field: MacField) {
        if self.context != context || field.secret {
            self.unheard = false;
            self.talk.enter(context.unwrap_or_default());
        }
        self.passed = None;
        self.shown = Shown::default();
        self.orphaned = false;
        self.context = context;
        self.field = field;
        self.settle();
        self.tell_field();
    }

    // Chinese or English, and in Chinese capital or not, as capitals are the program's there
    fn typed_as(&self, key: &Key) -> (bool, bool) {
        let chinese = self.chinese != Some(false);
        (chinese, chinese && u8::try_from(key.sym).is_ok_and(|c| c.is_ascii_uppercase()))
    }

    // The text before the cursor may be asked for: nothing is composed, and the key may begin a word.
    fn reads(&self, key: &MacKey) -> bool {
        let readable = !self.field.secret && !self.field.private && program(&self.field) == Program::Ordinary;
        readable
            && self.context.is_some()
            && self.link.is_up()
            && !self.unheard
            && !key.up
            && self.shown.preedit.is_empty()
            && keys::is_letter(&wire(key))
            && self.passed != Some(self.typed_as(&wire(key)))
    }

    fn key(&mut self, key: &MacKey, before: Option<&str>) -> MacShown {
        let Some(context) = self.context.filter(|_| !self.field.secret) else { return MacShown::default() };
        crate::faults::at_a_key(&self.shown.preedit);
        self.settle();
        let left = self.orphan();
        let done = self.press(context, wire(key), before);
        MacShown { put: left + &done.put, ..done }
    }

    fn press(&mut self, context: u32, key: Key, before: Option<&str>) -> MacShown {
        if !key.up && !keys::is_letter(&key) && keys::acts(key.sym) {
            self.unheard = false;
            self.passed = None;
        }
        if self.unheard && keys::is_letter(&key) {
            if !key.up {
                // a Shift held with it is no tap
                let key = Key { sym: OTHER, time_ms: key.time_ms, ..Key::default() };
                self.link.tell(Request::Seen { context, key });
            }
            return MacShown::default();
        }
        if let Some(before) = before {
            self.link.tell(Request::Before { context, text: before.into() });
        }
        let letter = (!key.up && keys::is_letter(&key)).then(|| self.typed_as(&key));
        let wait = self.link.wait_from_now();
        let answer = self.link.call_in(Request::Key { context, key }, wait).map(|r| r.answer);
        let Some(Answer::Shown(shown)) = answer else {
            let spoken = self.talk.spoken();
            let left = self.lost();
            self.cut(Some(&key), if spoken { "" } else { &left.put });
            return left;
        };
        let taken = shown.taken;
        if letter.is_some() {
            self.passed = letter.filter(|_| !taken);
        }
        let last = piece_of(&shown);
        let mut done = self.apply(shown, key.states == 0 && !keys::may_be_shortcut(&key));
        // the voice key's own press writes nothing
        if !key.up && !taken && key.sym != self.talk.key() {
            done = self.rest_of(last, done, wait);
        }
        // one the program gets may change its text, where the next letter would overwrite the composition and all in it;
        // Option goes to a menu of the program's
        let follows = !self.shown.candidates.is_empty() && self.shown.aux.is_empty() && page::predicts(&self.shown);
        if taken || !((!key.up && keys::acts(key.sym)) || (!key.up && keys::is_for_menu(&key) && follows)) {
            return done;
        }
        let (tip, notice) = (self.shown.tip.is_empty(), self.shown.candidates.is_empty());
        if self.shown.preedit.is_empty() && notice && !tip {
            return done;
        }
        let left = self.leave();
        MacShown { put: done.put + &left, window: false, ..MacShown::default() }
    }

    // The key that ends a talk has the last words go in first. None: `key` is no such one.
    fn last_words(&mut self, key: &Key) -> Option<MacShown> {
        self.context.filter(|_| !self.field.secret)?;
        if key.up || key.repeat || key.sym == self.talk.key() || key.sym == ESCAPE || !self.talk.lasts() {
            return None;
        }
        let since = self.link.ports.now_ms();
        self.talk.end();
        let (mut put, mut last) = (String::new(), None);
        while let Some(more) = self.speak(None) {
            put += &more.put;
            last = Some(more);
            let late = self.link.ports.now_ms().saturating_sub(since) >= LAST_MS;
            if late || !self.talk.owes() || !self.link.is_up() {
                break;
            }
            self.link.ports.pause(END_AGAIN_MS);
        }
        last.map(|l| MacShown { put, same: false, ..l })
    }

    // A key has the sentence there was first of all, and the words after it are to go in ahead of the key as well, all in
    // the key's own `wait`.
    fn rest_of(&mut self, mut last: Option<(u32, u32)>, mut done: MacShown, wait: Wait) -> MacShown {
        for _ in 0..3 {
            let left = last.filter(|_| self.link.has_time(wait));
            let Some(more) = left.and_then(|_| self.speak_in(None, wait)) else { break };
            done = MacShown { taken: false, put: done.put + &more.put, same: false, ..more };
            let next = piece_of(&self.shown);
            last = next.filter(|_| next != last);
        }
        done
    }

    // `typed`: a key that no shortcut is on brought it, or a talk, which names no mode.
    fn apply(&mut self, shown: Shown, typed: bool) -> MacShown {
        let mut shown = fit(shown, false);
        // there once this returns, as the shell gives it to the field in front and nothing refuses it
        let piece = self.talk.heard(&mut shown);
        piece.iter().for_each(|p| self.talk.put(p, &mut shown));
        let again_ms = self.talk.again_ms();
        let turned = self.chinese.replace(shown.chinese).is_some_and(|was| was != shown.chinese);
        if turned && shown.preedit.is_empty() && !page::on_show(&shown) {
            shown.tip = if shown.chinese { "中" } else { "英" }.to_owned();
        }
        if shown.tip != self.shown.tip {
            self.notice = typed && !turned;
        }
        let window = page::on_show(&shown);
        let alone = window
            && shown.preedit.is_empty()
            && shown.candidates.is_empty()
            && shown.card.is_none()
            && again_ms.is_none();
        let done = MacShown {
            taken: shown.taken,
            put: piece.map(|p| p.text).unwrap_or_default() + &shown.commit,
            preedit: shown.preedit.clone(),
            cursor: shown.preedit_cursor,
            window,
            passes_ms: match (alone, self.notice) {
                (false, _) => 0,
                (_, true) => mac_notice_ms(),
                (_, false) => MOMENT_MS,
            },
            again_ms,
            same: false,
        };
        self.shown = shown;
        done
    }

    // The engine did not do `key`, or what else it was asked, and `left` went in: whether the word goes on in the program.
    fn cut(&mut self, key: Option<&Key>, left: &str) {
        match key.filter(|k| !k.up && keys::acts(k.sym)) {
            Some(key) => self.unheard = keys::is_letter(key),
            None => self.unheard |= !left.is_empty(),
        }
    }

    // The composition goes in as the letters typed, with nobody to tell of it.
    fn lost(&mut self) -> MacShown {
        let shown = std::mem::take(&mut self.shown);
        self.orphaned = false;
        let put = if self.talk.spoken() { shown.preedit } else { letters(&shown.preedit) };
        self.talk.tail_left();
        MacShown { put, again_ms: self.talk.again_ms(), ..MacShown::default() }
    }

    // the same, where the engine is there
    fn leave(&mut self) -> String {
        let spoken = self.talk.spoken();
        let left = self.lost();
        // a talk goes on after them
        if let Some(context) = self.context.filter(|_| !spoken) {
            self.link.call(Request::Reset { context });
        }
        left.put
    }

    /// The mouse went down in the field: what is typed next is another word, and a Shift held with it is no tap.
    fn clicked(&mut self) -> MacShown {
        self.unheard = false;
        self.passed = None;
        if self.talk.again_ms().is_some() {
            self.talk.clicked();
            return self.speak(None).unwrap_or_default();
        }
        self.key(&MacKey { sym: OTHER, ..MacKey::default() }, None)
    }

    // The system ends the composition: the rest of the word is the program's too.
    fn finish(&mut self) -> String {
        if self.shown.preedit.is_empty() && self.shown.candidates.is_empty() {
            return String::new();
        }
        let spoken = self.talk.spoken();
        let left = self.leave();
        self.unheard |= !spoken && !left.is_empty();
        left
    }

    // How the talk goes; None: there is none.
    fn speak(&mut self, down: Option<bool>) -> Option<MacShown> {
        self.speak_in(down, self.link.wait_from_now())
    }

    fn speak_in(&mut self, down: Option<bool>, wait: Wait) -> Option<MacShown> {
        self.talk.again_ms()?;
        self.context.filter(|_| !self.field.secret)?;
        self.settle();
        let left = self.orphan();
        let ask = self.talk.ask(self.told_field(), down);
        let says = |s: &Shown| (s.aux.clone(), s.tip.clone(), page::on_show(s));
        let was = says(&self.shown);
        let spoken = self.talk.spoken();
        let done = match self.link.call_in(Request::Voice(ask), wait).map(|r| r.answer) {
            Some(Answer::Shown(shown)) => self.apply(shown, true),
            _ if self.talk.missed(self.link.ports.now_ms()) => MacShown {
                preedit: self.shown.preedit.clone(),
                cursor: self.shown.preedit_cursor,
                window: page::on_show(&self.shown),
                again_ms: self.talk.again_ms(),
                ..MacShown::default()
            },
            _ => {
                let preedit = std::mem::take(&mut self.shown).preedit;
                MacShown { put: if spoken { preedit } else { letters(&preedit) }, ..MacShown::default() }
            }
        };
        // one there for a while from now on is shown anew, as that begins its time
        let same = was == says(&self.shown) && done.passes_ms == 0;
        Some(MacShown { put: left + &done.put, same, ..done })
    }

    fn menu(&mut self) -> Vec<MenuLine> {
        self.settle();
        match self.link.call(Request::Menu).map(|r| r.answer) {
            Some(Answer::Menu(lines)) => lines,
            _ => Vec::new(),
        }
    }

    fn menu_pick(&mut self, id: String) -> MacShown {
        self.asked(Request::MenuPick { context: self.context, id })
    }

    // None: nothing there does anything.
    fn mouse(&mut self, did: MacDid) -> Option<MacShown> {
        let context = self.context.filter(|_| !self.field.secret)?;
        Some(self.asked(match did {
            MacDid::Clicked { page, item } => match page::rows(&self.shown) {
                Some(rows) => Request::Choose { context, page, row: rows.get(item as usize).copied().flatten()? },
                None => Request::Pick { context, page, index: item },
            },
            MacDid::Held { page, item } => Request::Hold { context, page, index: item },
            MacDid::Shut { page } => Request::Choose { context, page, row: u32::MAX },
            MacDid::Turned { next } => {
                let there = if next { self.shown.has_next } else { self.shown.has_previous };
                if self.shown.card.is_some() || !there {
                    return None;
                }
                Request::Turn { context, page: self.shown.page, next }
            }
        }))
    }

    fn asked(&mut self, request: Request) -> MacShown {
        self.settle();
        self.passed = None;
        let left = self.orphan();
        let done = match self.link.call(request).map(|r| r.answer) {
            Some(Answer::Shown(shown)) => self.apply(shown, false),
            _ => {
                let spoken = self.talk.spoken();
                let left = self.lost();
                self.cut(None, if spoken { "" } else { &left.put });
                left
            }
        };
        MacShown { put: left + &done.put, ..done }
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
    hush(&host);
    caught(|| open(data, app, dark, host)).flatten()
}

fn open(data: String, app: String, dark: bool, host: Arc<dyn MacApp>) -> Option<Arc<MacEngine>> {
    let own = Own::new().ok()?;
    let (to, heard) = channel();
    let numbers = Numbers::default();
    let connect = inside::to_engine(to.clone(), numbers.clone());
    let data = PathBuf::from(data);
    let dark = Arc::new(AtomicBool::new(dark));
    let _ = COPIES.set(host.clone());
    let machine =
        Machine { host, run: data.join("run"), packs: data.join("packs"), dark: dark.clone(), wakes: to.clone() };
    let sockets = Sockets { run: data.join("run"), typing: false };
    let setup =
        Setup { computer: Computer::Mac, data, app: PathBuf::from(app), shared: None, checker: built::checker() };
    let engine = std::thread::Builder::new().name("engine".to_owned());
    let serves = move || {
        waited_for();
        serve::serve(&machine, setup, &sockets, own, &numbers, &to, &heard)
    };
    engine.spawn(serves).ok()?;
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
        caught(|| self.typing().focus(field, kind));
    }

    /// Whether the text before the cursor is wanted with `key`.
    pub fn reads(&self, key: MacKey) -> bool {
        caught(|| self.typing().reads(&key)).unwrap_or(false)
    }

    /// `before`: the text before the cursor, where [MacEngine::reads] and the program tells it.
    pub fn key(&self, key: MacKey, before: Option<String>) -> MacShown {
        caught(|| self.typing().key(&key, before.as_deref())).unwrap_or_else(|| self.broke(Some(&wire(&key))))
    }

    /// Before [MacEngine::key], which it may hold for up to 1.5 s: the last words of the talk that `key` ends, to go in ahead
    /// of it. nil: it ends none.
    pub fn last_words(&self, key: MacKey) -> Option<MacShown> {
        caught(|| self.typing().last_words(&wire(&key))).unwrap_or_else(|| Some(self.broke(None)))
    }

    /// The mouse went down in the field, what was to be ended by it ended before.
    pub fn clicked(&self) -> MacShown {
        caught(|| self.typing().clicked()).unwrap_or_else(|| self.broke(None))
    }

    /// How the talk goes, asked as [MacShown::again_ms] has it. `flags`: the modifiers held now, as an event has them;
    /// `wheeled`: the wheel was turned since the last key. nil: there is none any more.
    pub fn speak(&self, flags: u64, wheeled: bool) -> Option<MacShown> {
        caught(|| {
            let mut typing = self.typing();
            if wheeled {
                typing.talk.wheeled();
            }
            let down = crate::keys::held(typing.talk.key(), flags);
            typing.speak(down)
        })
        .unwrap_or_else(|| Some(self.broke(None)))
    }

    /// The composition is over; what goes in, in its place.
    pub fn finish(&self) -> String {
        caught(|| self.typing().finish()).unwrap_or_else(|| self.broke(None).put)
    }

    pub fn menu(&self) -> Vec<MacMenuLine> {
        let line = |l: MenuLine| MacMenuLine { id: l.id, label: l.label, checked: l.checked };
        caught(|| self.typing().menu()).unwrap_or_default().into_iter().map(line).collect()
    }

    /// None: it answers.
    pub fn silence(&self) -> Option<MacSilence> {
        caught(|| self.typing().silence()).flatten()
    }

    pub fn menu_pick(&self, id: String) -> MacShown {
        caught(|| self.typing().menu_pick(id)).unwrap_or_else(|| self.broke(None))
    }

    /// nil: nothing came of it.
    pub fn mouse(&self, did: MacDid) -> Option<MacShown> {
        caught(|| self.typing().mouse(did)).unwrap_or_else(|| Some(self.broke(None)))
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
        caught(|| {
            let shown = Some(self.typing().shown.clone()).filter(page::on_show)?;
            Some(laid(&shown, line, (width, height), scale, over, &*measure))
        })
        .flatten()
    }
}

// a mode's name, seen at a glance
const MOMENT_MS: u32 = 1_500;

/// How long [mac_notice]'s line is there.
#[uniffi::export]
pub fn mac_notice_ms() -> u32 {
    TELLS_MS as u32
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
    caught(|| laid(&shown, line, (width, height), scale, false, &*measure)).unwrap_or_default()
}

impl MacEngine {
    // The letters go in as for an engine that is gone, and the one there forgets them.
    fn broke(&self, key: Option<&Key>) -> MacShown {
        let left = caught(|| self.typing().lost()).unwrap_or_default();
        caught(|| {
            let mut typing = self.typing();
            typing.cut(key, &left.put);
            typing.leave()
        });
        left
    }

    fn typing(&self) -> MutexGuard<'_, Typing<Dialler<End>>> {
        self.typing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn laid(
    shown: &Shown,
    line: Spot,
    (width, height): (f64, f64),
    scale: f64,
    over: bool,
    measure: &dyn MacMeasure,
) -> MacWindow {
    let line = Rect::new(line.left, line.top, line.right, line.bottom);
    let screen = Rect::new(0.0, 0.0, width, height);
    let page = page::page(shown);
    let (w, (left, top, over)) =
        window(&page, &page::look(shown), &Measurer(measure), scale, &line, &screen, None, over);
    let margin = w.margin;
    let part = |(r, target): &(Rect, Target)| MacPart {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
        what: match target {
            Target::Item(at) => MacTarget::Item { at: *at as u32 },
            Target::Previous => MacTarget::Previous,
            Target::Next => MacTarget::Next,
        },
    };
    let parts = w.targets.iter().map(part).collect();
    let spoken = spoken(shown, &page);
    let said = match spoken.chosen.and_then(|c| Some((c, spoken.items.get(c)?))) {
        Some((at, item)) => format!("{}，{}", at + 1, item.name),
        // a mode turned, or why nothing can be typed; a card by its word
        None if spoken.items.is_empty() || shown.card.is_some() => spoken.name.clone(),
        None => String::new(),
    };
    let scene = scene_bytes(&Scene::new(w.width, w.height, w.ops, Vec::new(), Vec::new()));
    MacWindow {
        // as an answer of `youmo-scene` that has a scene begins
        scene: [&[FORMAT, 0], &scene[..]].concat(),
        left,
        top,
        margin,
        over,
        page: shown.page,
        card: shown.card.is_some(),
        parts,
        name: spoken.name,
        items: spoken.items.into_iter().map(|i| MacItem { name: i.name, help: i.help, enabled: i.enabled }).collect(),
        chosen: spoken.chosen.map(|c| c as u32),
        said,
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

// the app's, for a row of a card that copies: there is one of it in a process
static COPIES: OnceLock<Arc<dyn MacApp>> = OnceLock::new();

struct Machine {
    host: Arc<dyn MacApp>,
    run: PathBuf,
    packs: PathBuf,
    dark: Arc<AtomicBool>,
    wakes: Sender<Heard>,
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
    fn clipboard(&self) -> Option<fn(&str) -> bool> {
        Some(|text| COPIES.get().is_some_and(|app| app.copy(text.to_owned())))
    }
    fn open_settings(&self, page: &str) -> Result<(), String> {
        // one that runs is brought to the front by the system, which tells it nothing: it looks here
        let told = std::fs::write(self.run.join("page"), page).map_err(|e| e.kind().to_string());
        // on whichever page, where that cannot be written
        if self.host.open_settings() { told } else { Err("not there".to_owned()) }
    }
    fn shut(&self, data: &std::path::Path) -> Result<(), String> {
        // hundreds of megabytes the user can put in again
        let packs = data.join("packs");
        let done = std::fs::create_dir_all(&packs).and_then(|()| left_out_of_backups(&packs));
        done.map_err(|e| e.kind().to_string())
    }
    fn listener(&self) -> Option<Listener> {
        if !cfg!(feature = "voice") {
            return None;
        }
        let program = std::env::current_exe().ok()?.with_file_name("youmo-voice");
        let fake = cfg!(feature = "fake-voice");
        let how = if fake { "--fake".to_owned() } else { format!("--packs={}", self.packs.display()) };
        // the app may have been built again without it
        program.is_file().then(|| Listener::new(program, vec![how], self.wakes.clone()))
    }
    fn failed(&self, line: String) {
        self.host.note(line);
    }
    fn ended(&self, _: i32, why: Ended) {
        self.host.note(format!("no engine: {why:?}"));
        self.host.ended(said(why).to_owned());
    }
}

fn piece_of(shown: &Shown) -> Option<(u32, u32)> {
    shown.voice.as_ref().and_then(|v| v.piece.as_ref()).map(|p| (p.talk, p.number))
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
    use std::collections::VecDeque;
    use std::rc::Rc;
    use youmo_desk::blank::Blank;
    use youmo_wire::PROTO;
    use youmo_wire::link::{FIRST_MS, Pipe, Welcome, hello};
    use youmo_wire::message::{self, Envelope, Look, Reply};

    /// An engine that composes letters with a space before each `h`, puts in 你好 at a space, and turns at a Shift.
    #[derive(Default)]
    struct Model {
        there: bool,
        composed: String,
        english: bool,
        tip: String,
        said: Vec<Request>,
        now: u64,
        answer: Option<Vec<u8>>,
        // what the voice key and a talk's asking are answered
        talk: Option<Shown>,
        // and the ones after it, the last for good
        then: VecDeque<Shown>,
        // ms to each answer
        takes: VecDeque<u64>,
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
                Request::Key { key: Key { sym: 0xffea | 0xff0d, .. }, .. } | Request::Voice(_) => {
                    let shown = m.talk.clone().unwrap_or_default();
                    m.talk = m.then.pop_front().or(m.talk.take());
                    Answer::Shown(shown)
                }
                Request::Key { key, .. } => {
                    let letter = keys::types(key.sym, key.states).filter(|c| c.is_ascii_lowercase() && !m.english);
                    let mut shown = Shown { tip: m.tip.clone(), ..Shown::default() };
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
        fn receive(&mut self, most: u64) -> Option<Vec<u8>> {
            let mut m = self.0.borrow_mut();
            let takes = m.takes.pop_front().unwrap_or(0);
            m.now += takes.min(most);
            m.answer.take().filter(|_| takes <= most)
        }
    }

    impl Ports for Desk {
        type Pipe = Desk;
        fn now_ms(&self) -> u64 {
            self.0.borrow().now
        }
        fn pause(&self, ms: u64) {
            self.0.borrow_mut().now += ms;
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

    const ORDINARY: MacField = MacField { secret: false, private: false, program: field::Program::Ordinary, of: 1 };

    fn press(t: &mut Typing<Desk>, sym: i32) -> MacShown {
        t.key(&MacKey { sym, ..MacKey::default() }, None)
    }

    fn typed(t: &mut Typing<Desk>, text: &str) -> MacShown {
        text.chars().map(|c| press(t, c as i32)).last().unwrap()
    }

    #[test]
    fn an_error_of_the_engines_is_in_the_systems_log_and_no_note() {
        #[derive(Default)]
        struct App(std::sync::Mutex<Vec<String>>);
        impl MacApp for App {
            fn open_settings(&self) -> bool {
                false
            }
            fn copy(&self, _: String) -> bool {
                false
            }
            fn ended(&self, _: String) {}
            fn note(&self, line: String) {
                self.0.lock().unwrap().push(line);
            }
        }
        let app = Arc::new(App::default());
        let machine = Machine {
            host: app.clone(),
            run: PathBuf::new(),
            packs: PathBuf::new(),
            dark: Arc::default(),
            wakes: channel().0,
        };
        machine.note("opened in 3 ms".into());
        machine.failed("the engine ended: why".into());
        assert_eq!(*app.0.lock().unwrap(), ["the engine ended: why"]);
    }

    #[test]
    fn the_engine_is_told_which_program_a_field_is_of() {
        let (desk, mut t) = typing();
        let mut told = |bundle: Option<&str>| {
            desk.0.borrow_mut().said.clear();
            t.focus(Some(1), field::mac_field(bundle.map(str::to_owned), field::Holder::Nobody));
            let said = &desk.0.borrow().said;
            match said.last() {
                Some(Request::Focus { field, .. }) => field.of,
                last => panic!("{last:?}"),
            }
        };
        let notes = told(Some("com.apple.Notes"));
        assert_ne!(notes, 0);
        assert_eq!(told(Some("com.apple.Notes")), notes, "the same field, or another of the program");
        assert_ne!(told(Some("com.apple.mail")), notes);
        assert_eq!(told(None), 0);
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
        assert!(matches!(
            &desk.0.borrow().said[..],
            [
                Request::Hello { .. },
                Request::Focus { context: Some(1), .. },
                Request::Seen { context: 1, key: Key { sym: OTHER, .. } }
            ]
        ));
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
            t.focus(Some(3), MacField { secret, private, program, of: 1 });
            assert!(!t.reads(&n), "{secret} {private} {program:?}");
            desk.0.borrow_mut().said.clear();
            assert_eq!(press(&mut t, 'n' as i32).taken, !secret);
            assert_eq!(desk.0.borrow().said.len(), usize::from(!secret));
        }
    }

    #[test]
    fn letters_the_program_gets_are_one_word_that_asks_for_the_text_once() {
        let (_, mut t) = typing();
        let asks = |t: &mut Typing<Desk>, text: &str| -> String {
            let key = |c| MacKey { sym: c as i32, ..MacKey::default() };
            text.chars().filter(|c| (t.reads(&key(*c)), t.key(&key(*c), None)).0).collect()
        };
        let shift = |t: &mut Typing<Desk>| {
            for up in [false, true] {
                t.key(&MacKey { sym: 0xffe1, up, ..MacKey::default() }, None);
            }
        };
        shift(&mut t);
        assert_eq!(asks(&mut t, "Hello World don't"), "HWdt");
        t.clicked();
        assert_eq!(asks(&mut t, "ab"), "a", "the cursor may be elsewhere");
        press(&mut t, 0xff51);
        assert_eq!(asks(&mut t, "cd"), "c");
        t.focus(Some(2), ORDINARY);
        assert_eq!(asks(&mut t, "ef"), "e");
        shift(&mut t);
        assert_eq!(asks(&mut t, "ni"), "n", "Chinese begins right after it");
        press(&mut t, 0x20);
        assert_eq!(asks(&mut t, "NBAni"), "Nn", "and after capitals");
    }

    #[test]
    fn the_mouse_asks_for_what_is_there() {
        let (desk, mut t) = typing();
        typed(&mut t, "ni");
        let shown = Shown { page: 5, has_next: true, ..t.shown.clone() };
        let card = message::Card {
            rows: vec![
                message::Row { id: Some(9), ..Default::default() },
                message::Row { id: None, ..Default::default() },
            ],
            ..Default::default()
        };
        let carded = Shown { card: Some(Box::new(card)), ..shown.clone() };
        let mut asks = |shown: &Shown, did| {
            t.shown = shown.clone();
            let there = t.mouse(did);
            assert!(there.is_none_or(|s| !s.window && s.preedit.is_empty()));
            desk.0.borrow_mut().said.drain(..).find(|r| r.answered())
        };
        let context = 1;
        for (on, did, want) in [
            (&shown, MacDid::Clicked { page: 5, item: 2 }, Some(Request::Pick { context, page: 5, index: 2 })),
            (&shown, MacDid::Held { page: 5, item: 2 }, Some(Request::Hold { context, page: 5, index: 2 })),
            (&shown, MacDid::Turned { next: true }, Some(Request::Turn { context, page: 5, next: true })),
            (&shown, MacDid::Turned { next: false }, None),
            (&carded, MacDid::Turned { next: true }, None),
            (&carded, MacDid::Clicked { page: 5, item: 0 }, Some(Request::Choose { context, page: 5, row: 9 })),
            (&carded, MacDid::Clicked { page: 5, item: 1 }, None),
            (&carded, MacDid::Shut { page: 5 }, Some(Request::Choose { context, page: 5, row: u32::MAX })),
        ] {
            desk.0.borrow_mut().said.clear();
            assert_eq!(asks(on, did), want, "{did:?}");
        }
    }

    #[test]
    fn a_window_says_what_is_chosen_or_else_its_line() {
        struct Square;
        impl MacMeasure for Square {
            fn size(&self, text: String, _: String, _: i32, size: f64) -> MacSize {
                let advance = size * text.chars().count() as f64;
                MacSize {
                    advance,
                    ink_left: 0.0,
                    ink_top: -size,
                    ink_right: advance,
                    ink_bottom: 0.0,
                    top: -size,
                    bottom: 0.0,
                }
            }
        }
        let of = |shown: &Shown| {
            let line = Spot { display: 0, left: 100.0, top: 100.0, right: 102.0, bottom: 130.0 };
            laid(shown, line, (1000.0, 800.0), 1.0, false, &Square)
        };
        let one = |text: &str| message::Candidate { label: "1".into(), text: text.into(), ..Default::default() };
        let mut shown = Shown {
            page: 3,
            candidates: vec![one("银行"), one("因")],
            highlighted: Some(1),
            has_next: true,
            ..Shown::default()
        };
        let w = of(&shown);
        assert_eq!((w.said.as_str(), w.chosen, w.page, w.card, w.items.len()), ("2，因", Some(1), 3, false, 2));
        let whats: Vec<_> = w.parts.iter().map(|p| p.what).collect();
        assert!(
            whats.starts_with(&[MacTarget::Item { at: 0 }, MacTarget::Item { at: 1 }])
                && whats.contains(&MacTarget::Next)
        );
        shown.highlighted = None;
        assert_eq!(of(&shown).said, "");
        assert_eq!(of(&Shown { tip: "英".into(), ..Shown::default() }).said, "英");
        shown.card = Some(Box::new(message::Card {
            title: "银行".into(),
            rows: vec![Default::default()],
            ..Default::default()
        }));
        assert_eq!((of(&shown).said.as_str(), of(&shown).card), ("银行", true));
    }

    #[test]
    fn a_mode_turned_is_said_for_a_moment() {
        let (_, mut t) = typing();
        let shift = |t: &mut Typing<Desk>, up| t.key(&MacKey { sym: 0xffe1, up, ..MacKey::default() }, None);
        for tip in ["英", "中"] {
            assert!(!shift(&mut t, false).window);
            let s = shift(&mut t, true);
            assert!(s.window && s.passes_ms == MOMENT_MS && !s.taken);
            assert_eq!(t.shown.tip, tip);
        }
        assert_eq!(typed(&mut t, "n").passes_ms, 0);
    }

    #[test]
    fn a_sentence_said_as_a_word_is_typed_is_there_as_long_as_any_notice() {
        let (desk, mut t) = typing();
        let say = |tip: &str| desk.0.borrow_mut().tip = tip.into();
        let ctrl =
            |t: &mut Typing<Desk>| t.key(&MacKey { sym: '.' as i32, states: 4, ..MacKey::default() }, None).passes_ms;
        say("why");
        assert_eq!(typed(&mut t, "ni").passes_ms, 0, "over the word");
        assert_eq!(press(&mut t, 0x20).passes_ms, mac_notice_ms());
        let up = MacKey { sym: 0x20, up: true, ..MacKey::default() };
        assert_eq!(t.key(&up, None).passes_ms, mac_notice_ms());
        say("全角");
        assert_eq!(ctrl(&mut t), MOMENT_MS);
        say("why");
        assert_eq!(press(&mut t, 0x31).passes_ms, mac_notice_ms());
        assert_eq!(ctrl(&mut t), mac_notice_ms(), "still the one the letters brought");
        say("拼音");
        assert_eq!(press(&mut t, 0xffc2).passes_ms, MOMENT_MS, "a shortcut may be on an F key alone");
    }

    /// What answers while there is no text pack.
    #[derive(Clone, Default)]
    struct Empty(Rc<RefCell<(Blank, Option<Vec<u8>>)>>);

    impl Pipe for Empty {
        fn send(&mut self, frame: &[u8], _: u64) -> Option<()> {
            let e = Envelope::read(&frame[4..])?;
            let (blank, answer) = &mut *self.0.borrow_mut();
            let said = blank.hear(1, &e, "1", "why", &Look::default(), |_| true);
            *answer = said.map(|answer| Reply { seq: e.seq, engine_us: 0, answer }.frame()[4..].to_vec());
            Some(())
        }
        fn receive(&mut self, _: u64) -> Option<Vec<u8>> {
            self.0.borrow_mut().1.take()
        }
    }

    impl Ports for Empty {
        type Pipe = Empty;
        fn now_ms(&self) -> u64 {
            0
        }
        fn dial(&mut self, _: u64) {}
        fn dialled(&mut self) -> Option<Option<(Empty, Welcome)>> {
            let mut pipe = self.clone();
            Some(hello(&mut pipe, 1, 1, "1").map(|w| (pipe, w)))
        }
    }

    #[test]
    fn with_no_pack_why_is_said_once_in_each_program_and_the_keys_are_the_programs() {
        let mut t = Typing::new(Link::new(Empty::default()));
        let mut at = |of, time_ms, sym: u32| {
            t.focus(Some(of as u32), MacField { of, ..ORDINARY });
            let s = t.key(&MacKey { sym: sym as i32, time_ms, ..MacKey::default() }, None);
            (s.taken, s.put, s.passes_ms)
        };
        let (n, long) = ('n' as u32, mac_notice_ms());
        assert_eq!(at(1, 0, n), (true, "n".into(), long));
        for other in [0x20, 0xff0d, 0xff08] {
            assert_eq!(at(1, 100, other), (false, String::new(), long), "{other:x}");
        }
        assert_eq!(at(1, 8000, n), (false, String::new(), 0));
        assert_eq!(at(2, 8100, n), (true, "n".into(), long));
        assert_eq!(at(1, 8200, n), (false, String::new(), 0));
    }

    // two calls, then a new connection to an engine that has nothing
    fn menu_hangs(desk: &Desk, t: &mut Typing<Desk>) {
        desk.0.borrow_mut().there = false;
        assert!(t.menu().is_empty());
        desk.0.borrow_mut().there = true;
    }

    #[test]
    fn what_was_composed_is_not_lost_with_an_engine_lost_between_two_keys() {
        let (desk, mut t) = typing();
        typed(&mut t, "nih");
        menu_hangs(&desk, &mut t);
        assert_eq!(press(&mut t, 'a' as i32), MacShown { put: "nih".into(), ..MacShown::default() });
        assert_eq!(press(&mut t, 'o' as i32), MacShown::default(), "once, and the word goes on in the program");
        press(&mut t, 0x20);
        typed(&mut t, "nih");
        menu_hangs(&desk, &mut t);
        desk.0.borrow_mut().now += 60_000;
        assert_eq!(t.menu_pick("x".into()).put, "nih");
        press(&mut t, 0x20);
        typed(&mut t, "nih");
        menu_hangs(&desk, &mut t);
        assert_eq!(t.finish(), "nih");
        t.focus(Some(2), ORDINARY);
        assert_eq!(typed(&mut t, "n").put, "");
    }

    #[test]
    fn a_word_cut_by_a_key_let_go_a_shift_a_click_or_the_menu_goes_on_in_the_program() {
        type Cut = fn(&mut Typing<Desk>) -> MacShown;
        let cuts: [(&str, Cut); 4] = [
            ("let go", |t| t.key(&MacKey { sym: 'h' as i32, up: true, ..MacKey::default() }, None)),
            ("Shift", |t| press(t, 0xffe1)),
            ("click", Typing::clicked),
            ("menu", |t| t.menu_pick("x".into())),
        ];
        for (name, cut) in cuts {
            let (desk, mut t) = typing();
            typed(&mut t, "nih");
            desk.0.borrow_mut().there = false;
            assert_eq!(cut(&mut t).put, "nih", "{name}");
            {
                let mut m = desk.0.borrow_mut();
                (m.there, m.now) = (true, 60_000);
            }
            assert_eq!(typed(&mut t, "ao"), MacShown::default(), "{name}");
            press(&mut t, 0x20);
            assert_eq!(typed(&mut t, "ni").preedit, "ni", "{name}: the next word");
            // with nothing composed no word is cut
            press(&mut t, 0x20);
            desk.0.borrow_mut().there = false;
            assert_eq!(cut(&mut t).put, "", "{name}");
            {
                let mut m = desk.0.borrow_mut();
                (m.there, m.now) = (true, 120_000);
            }
            // the second time it is not dialled at once
            t.settle();
            assert_eq!(typed(&mut t, "ni").preedit, "ni", "{name}");
        }
    }

    #[test]
    fn a_shift_with_a_letter_the_engine_does_not_get_is_told_with_no_letter() {
        let (desk, mut t) = typing();
        typed(&mut t, "ni");
        t.finish();
        desk.0.borrow_mut().said.clear();
        let a = MacKey { sym: 'A' as i32, states: 1, time_ms: 7, ..MacKey::default() };
        assert!(!t.key(&a, None).taken);
        assert!(!t.key(&MacKey { up: true, ..a }, None).taken);
        let nameless = Key { sym: OTHER, time_ms: 7, ..Key::default() };
        assert_eq!(desk.0.borrow().said, [Request::Seen { context: 1, key: nameless }]);
    }

    #[test]
    fn a_click_begins_another_word_and_is_no_tap_of_a_shift_held() {
        let (desk, mut t) = typing();
        typed(&mut t, "ni");
        assert_eq!(t.finish(), "ni");
        assert_eq!(t.clicked().put, "");
        let nameless = Key { sym: OTHER, ..Key::default() };
        assert_eq!(desk.0.borrow().said.last(), Some(&Request::Key { context: 1, key: nameless }));
        assert_eq!(typed(&mut t, "hao").preedit, "hao");
        // inside what is composed it ends nothing
        assert_eq!(t.clicked().preedit, "hao");
    }

    #[test]
    fn an_engine_that_stopped_answering_is_told_of_after_a_moment() {
        let (desk, mut t) = typing();
        assert_eq!(t.silence(), None);
        desk.0.borrow_mut().there = false;
        typed(&mut t, "n");
        assert!(!t.silence().unwrap().long);
        desk.0.borrow_mut().now += LONG_MS;
        assert!(t.silence().unwrap().long);
        {
            let mut m = desk.0.borrow_mut();
            (m.there, m.now) = (true, m.now + 60_000);
        }
        // nobody asks while it answers
        assert_eq!(typed(&mut t, " n").preedit, "n");
        desk.0.borrow_mut().there = false;
        typed(&mut t, "i");
        assert!(!t.silence().unwrap().long, "from its own beginning");
        // one never reached is only starting
        let mut t = Typing::new(Link::new(Desk::default()));
        let text = t.silence().unwrap().text;
        t.link.ports.0.borrow_mut().now += 60_000;
        assert_eq!(t.silence(), Some(MacSilence { text, long: false }));
    }

    #[test]
    fn the_text_before_is_told_first_and_no_more_than_its_end() {
        let (desk, mut t) = typing();
        let n = MacKey { sym: 'n' as i32, ..MacKey::default() };
        t.key(&n, Some("今天"));
        t.key(&n, Some(&format!("今{}", "天".repeat(64))));
        let m = desk.0.borrow();
        let told: Vec<_> = m.said.iter().filter(|r| matches!(r, Request::Before { .. })).collect();
        let of = |text: &str| Request::Before { context: 1, text: text.into() };
        assert_eq!(told, [&of("今天"), &of(&"天".repeat(64))]);
        let at = m.said.iter().position(|r| r == told[0]).unwrap();
        assert!(matches!(m.said[at + 1], Request::Key { .. }), "straight before its key");
    }

    fn talk(preedit: &str, piece: Option<(u32, &str)>) -> Shown {
        let piece = piece.map(|(number, text)| message::Piece { talk: 1, number, text: text.into() });
        let voice = message::Voice { again_ms: 100, key: 0xffea, spoken: !preedit.is_empty(), lasts: false, piece };
        Shown { chinese: true, preedit: preedit.into(), voice: Some(Box::new(voice)), ..Shown::default() }
    }

    fn talks(desk: &Desk, t: &mut Typing<Desk>, shown: Shown) -> MacShown {
        desk.0.borrow_mut().talk = Some(shown);
        if t.talk.again_ms().is_none() { press(t, 0xffea) } else { t.speak(None).unwrap() }
    }

    fn told(desk: &Desk) -> message::VoiceAsk {
        match desk.0.borrow().said.last() {
            Some(Request::Voice(ask)) => *ask,
            last => panic!("{last:?}"),
        }
    }

    #[test]
    fn a_piece_goes_in_once_ahead_of_the_rest_and_is_told_of() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        let shown = talks(&desk, &mut t, talk("hello w", Some((1, "今天，"))));
        assert_eq!((shown.put.as_str(), shown.preedit.as_str(), shown.again_ms), ("今天，", "hello w", Some(100)));
        let shown = talks(&desk, &mut t, talk("hello w", Some((1, "今天，"))));
        assert_eq!((shown.put.as_str(), shown.same), ("", true));
        assert_eq!(told(&desk).put, Some((1, 1)));
    }

    #[test]
    fn all_that_was_said_goes_in_ahead_of_the_key_that_ends_the_talk() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        talks(&desk, &mut t, talk("c", Some((1, "A B."))));
        // not known to be in yet, so the key's answer has it once more
        desk.0.borrow_mut().then = [talk("", Some((2, "c")))].into();
        desk.0.borrow_mut().talk = Some(talk("", Some((1, "A B."))));
        let shown = press(&mut t, 0xff0d);
        assert_eq!((shown.put.as_str(), shown.preedit.as_str(), shown.taken), ("c", "", false));
        let told = |r: &Request| matches!(r, Request::Voice(ask) if ask.put == Some((1, 2)));
        assert!(desk.0.borrow().said.iter().any(told));
    }

    // a talk with `tail` underlined and `then` its next answers, and what `sym` has go in ahead of it
    fn waited(tail: &str, then: impl IntoIterator<Item = Shown>, sym: i32) -> (Desk, Typing<Desk>, Option<MacShown>) {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, going(tail));
        talks(&desk, &mut t, going(tail));
        {
            let mut m = desk.0.borrow_mut();
            m.then = then.into_iter().collect();
            m.talk = m.then.pop_front().or(m.talk.take());
            (m.now, m.said) = (0, Vec::new());
        }
        let last = t.last_words(&Key { sym, ..Key::default() });
        (desk, t, last)
    }

    fn going(tail: &str) -> Shown {
        let mut shown = talk(tail, None);
        shown.voice.as_mut().unwrap().lasts = true;
        shown
    }

    #[test]
    fn a_key_that_ends_a_talk_has_the_words_not_known_yet_go_in_first() {
        let pieces = [(1, "今天天气，"), (2, "好。")].map(|p| talk("", Some(p)));
        let then = [going("今天"), going("今天天")].into_iter().chain(pieces).chain([Shown::default()]);
        let (desk, mut t, last) = waited("今天", then, 0xff0d);
        let last = last.unwrap();
        assert_eq!((last.put.as_str(), last.preedit.as_str(), last.same), ("今天天气，好。", "", false));
        assert!(!t.talk.lasts() && desk.0.borrow().now < LAST_MS);
        let told: Vec<_> = desk.0.borrow().said.iter().map(|r| matches!(r, Request::Voice(ask) if ask.end)).collect();
        assert_eq!(told, [true, true, true, false, false], "no more once it is over");
        assert_eq!(press(&mut t, 0xff0d).put, "");
    }

    #[test]
    fn a_key_waits_a_second_and_a_half_at_most_for_the_last_words() {
        let (desk, t, last) = waited("今天", [going("今天")], 0xff0d);
        assert_eq!((last.unwrap().preedit.as_str(), t.talk.lasts()), ("今天", true));
        assert!((LAST_MS..LAST_MS + END_AGAIN_MS).contains(&desk.0.borrow().now));
    }

    #[test]
    fn a_key_does_not_wait_for_an_engine_that_is_gone() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, going("今天"));
        talks(&desk, &mut t, going("今天"));
        desk.0.borrow_mut().there = false;
        let before = desk.0.borrow().now;
        let last = t.last_words(&Key { sym: 0xff0d, ..Key::default() }).unwrap();
        assert_eq!((last.put.as_str(), last.preedit.as_str()), ("", "今天"));
        assert!(desk.0.borrow().now - before <= FIRST_MS + END_AGAIN_MS);
    }

    #[test]
    fn no_words_are_waited_for_by_the_voice_key_esc_a_repeat_a_release_or_where_no_talk_goes_on() {
        for sym in [0xffea, ESCAPE] {
            assert_eq!(waited("今天", [], sym).2, None);
        }
        let (desk, mut t, _) = waited("今天", [], ESCAPE);
        for key in [Key { repeat: true, ..Key::default() }, Key { up: true, ..Key::default() }] {
            assert_eq!(t.last_words(&Key { sym: 0xff0d, ..key }), None);
        }
        talks(&desk, &mut t, talk("", Some((1, "A"))));
        assert_eq!(t.last_words(&Key { sym: 0xff0d, ..Key::default() }), None);
    }

    // the key that ends a talk, with `rest` said after the piece it is answered with
    fn ended(
        rest: impl IntoIterator<Item = Shown>,
        takes: impl IntoIterator<Item = u64>,
    ) -> (Desk, Typing<Desk>, MacShown) {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        talks(&desk, &mut t, talk("", Some((1, "A"))));
        {
            let mut m = desk.0.borrow_mut();
            (m.then, m.takes, m.now) = (rest.into_iter().collect(), takes.into_iter().collect(), 0);
            m.said.clear();
        }
        let shown = press(&mut t, 0xff0d);
        (desk, t, shown)
    }

    fn asks(desk: &Desk) -> usize {
        desk.0.borrow().said.iter().filter(|r| matches!(r, Request::Voice(_))).count()
    }

    #[test]
    fn a_key_asks_three_times_at_most_for_what_was_said() {
        let (desk, _, shown) = ended([(2, "b"), (3, "c"), (4, "d"), (5, "e")].map(|p| talk("", Some(p))), []);
        assert_eq!((shown.put.as_str(), asks(&desk)), ("bcd", 3));
    }

    #[test]
    fn a_key_and_what_it_asks_after_wait_no_longer_than_a_key() {
        let rest = || [(2, "b"), (3, "c"), (4, "d")].map(|p| talk("x y", Some(p)));
        // no answer to the second asking: what there is goes in, the underlined words behind it
        let (desk, _, shown) = ended(rest(), [0, 100, 1_000]);
        assert_eq!((shown.put.as_str(), shown.preedit.as_str(), asks(&desk)), ("bx y", "", 2));
        assert_eq!(desk.0.borrow().now, FIRST_MS);
        // an engine that answers slowly keeps its connection
        for (each, asked) in [(130, 1), (250, 0)] {
            let (desk, t, _) = ended(rest(), [each; 4]);
            assert!(t.link.is_up() && asks(&desk) == asked, "{each}");
        }
    }

    #[test]
    fn the_voice_keys_own_press_asks_for_no_more() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        talks(&desk, &mut t, talk("", Some((1, "A B."))));
        press(&mut t, 0xffea);
        assert!(matches!(desk.0.borrow().said.last(), Some(Request::Key { .. })));
    }

    #[test]
    fn words_said_keep_their_spaces_where_they_are_left_and_the_talk_goes_on() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        talks(&desk, &mut t, talk("hello w", None));
        assert_eq!(t.finish(), "hello w");
        assert!(!desk.0.borrow().said.iter().any(|r| matches!(r, Request::Reset { .. })));
        talks(&desk, &mut t, talk("orld", None));
        assert_eq!(told(&desk).left, 7);
        assert!(t.shown.preedit == "orld" && !t.unheard);
    }

    #[test]
    fn an_engine_silent_in_a_talk_leaves_the_words_underlined_for_a_while() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        talks(&desk, &mut t, talk("hello w", None));
        desk.0.borrow_mut().there = false;
        let shown = t.speak(None).unwrap();
        assert_eq!((shown.put.as_str(), shown.preedit.as_str(), shown.same), ("", "hello w", true));
        desk.0.borrow_mut().now += 6_000;
        let shown = t.speak(None).unwrap();
        assert_eq!((shown.put.as_str(), shown.preedit.as_str(), shown.again_ms), ("hello w", "", None));
        assert_eq!(t.speak(None), None);
    }

    #[test]
    fn why_a_talk_ended_is_there_as_long_as_any_notice_once_nothing_more_is_asked() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        let shown = talks(&desk, &mut t, Shown { tip: "why".into(), ..talk("", Some((1, "今天，"))) });
        assert_eq!((shown.window, shown.passes_ms, shown.again_ms), (true, 0, Some(100)));
        let shown = talks(&desk, &mut t, Shown { tip: "why".into(), chinese: true, ..Shown::default() });
        assert_eq!((shown.passes_ms, shown.again_ms, shown.same), (mac_notice_ms(), None, false));
    }

    #[test]
    fn letters_typed_while_a_piece_waits_are_left_without_the_spaces_between_their_syllables() {
        let (desk, mut t) = typing();
        let mut shown = talk("ni hao", None);
        shown.voice.as_mut().unwrap().spoken = false;
        talks(&desk, &mut t, shown);
        desk.0.borrow_mut().there = false;
        t.speak(None);
        desk.0.borrow_mut().now += 6_000;
        assert_eq!(t.speak(None).unwrap().put, "nihao");
    }

    #[test]
    fn another_engine_that_knows_of_no_talk_leaves_the_words_as_text() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        talks(&desk, &mut t, talk("hello w", None));
        desk.0.borrow_mut().there = false;
        t.speak(None);
        (desk.0.borrow_mut().there, desk.0.borrow_mut().now, desk.0.borrow_mut().talk) = (true, 1_000, None);
        let shown = t.speak(None).unwrap();
        assert_eq!((shown.put.as_str(), shown.preedit.as_str(), shown.again_ms), ("hello w", "", None));
        assert!(!t.unheard);
    }

    #[test]
    fn a_click_in_a_talk_is_told_as_one_and_no_key() {
        let (desk, mut t) = typing();
        talks(&desk, &mut t, talk("", None));
        t.clicked();
        assert!(told(&desk).clicked);
    }
}
