//! One engine typing for the fields of many programs: a desktop has one engine process, and a text service in every
//! program asks it. Only one field is typed in at a time, so there is one [Typist]; a field that takes over starts
//! clean. What each request means is in [youmo_wire::message].

mod before;
pub mod bindings;
pub mod blank;
mod card;
mod errors;
pub mod home;
pub mod look;
pub mod manage;
pub mod pace;
pub mod packs;
pub mod run;
pub mod settings;
pub mod system;
pub mod talk;
pub mod voice;

use before::{Just, Stands};
use bindings::{Act, Bindings, Through};
use blank::{Blank, Known};
use card::Held;
use settings::{HABITS, Settings};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use voice::Voice;
use youmo_board::hardware_keys::{HardwareKeys, Switching, TakenKey};
use youmo_board::hardware_shortcuts::{self as shortcuts, Action, Press};
use youmo_desk_voice::line::Manner;
use youmo_engine::runtime::im;
use youmo_host::full_width::FullWidth;
use youmo_host::key::{KeyStates, KeySyms};
use youmo_typist::menu::TABLES;
use youmo_typist::typist::{Level, Reply, Typist, Went, to_sink};
use youmo_wire::message::{
    Answer, Before, Candidate, Card, Envelope, Field as Kind, Key, Look, MenuLine, Program, Request, Shown, TELLS_MS,
    VOICE_PROTO, VoiceAsk,
};
use youmo_wire::{PROTO, speaks};

const SHIFTS: [i32; 2] = [0xffe1, 0xffe2];
const CTRLS: [i32; 2] = [0xffe3, 0xffe4];

// a field not told of: typed in, and nothing learned of it
const UNTOLD: Kind = Kind { secret: false, private: true, address: false, program: Program::Untold, of: 0 };

// input methods of a touch screen: the nine keys, and strokes, which filter pinyin's words here
const TOUCH: [&str; 2] = [im::T9, im::STROKE];

/// The keys that switch input methods here; the rest of Android's are the system's on this desktop.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shortcuts {
    /// Shift tapped, Ctrl+Space, Ctrl+Shift.
    All,
    /// Shift tapped alone; and a desktop's own: Ctrl+Shift+; for quick input, Shift+Space for full width,
    /// Shift+Delete for the highlighted candidate, and the candidates' keys ([Desk::on_list]).
    Shift,
}

const UNKEPT: &str = "学到的词暂时无法保存：只记在内存里，电脑重启后就会丢失（以前存下的不受影响）。清出一些磁盘空间后会照常保存；还不行就重启电脑。";
const TOGGLE_UNKEPT: &str = "刚才切换的标点或繁简还没存下来，正在重试。可能是磁盘满了，或文件被别的程序占着、没有权限；一直存不了，电脑重启后会变回原来的。";
const ORDER_CHANGED: &str = "候选现在会按前文和你的选择排。要某个字一直第一，右键点它选固定首位。";

// as long as a code gets: each letter past it costs every program more time
const CODE_MOST: usize = 256;

/// A program's field: its text service's number and the field's own there.
type Field = (u64, u32);

struct Client {
    id: u64,
    // the highest number heard
    last: u64,
    // the field it last told of, and its kind
    told: Option<(u32, Kind)>,
    // its own, as another's would tell how much was typed there
    page: Page,
    program: Program,
    // hears of a talk
    voice: bool,
}

/// What its number in the answers stands for.
struct Page {
    number: u32,
    words: Vec<String>,
    card: Option<Card>,
}

pub struct Desk {
    typist: Typist,
    version: String,
    notes: bool,
    which: Shortcuts,
    keys: HardwareKeys,
    switching: Switching,
    // the key of a shortcut of its own, held
    shortcut: TakenKey,
    settings: Settings,
    // what Auto stands for in the settings' ModelLevel
    level: String,
    // not told to the engine yet
    level_waits: bool,
    methods: Vec<String>,
    // by connection; a client has one, its last
    clients: HashMap<u32, Client>,
    focus: Option<Field>,
    // the program that spoke last is the one the user is in
    front: bool,
    vouched: bool,
    // the user is in the settings program's window, by its own word
    in_settings: bool,
    // a program may ask about one key several times, and each time it is told of again
    seen: Option<Key>,
    tip: String,
    look: Look,
    // on show in the candidates' place
    card: Option<Held>,
    // with what the candidate is read as and its characters' cards; else its menu alone
    cards: bool,
    // a page of the settings asked for
    opens_settings: Option<&'static str>,
    // as the menu asked for it, for who has the settings' file
    use_habits: Option<bool>,
    // the learning was not read in full as it opened, and the file set aside
    kept_aside: bool,
    // a toggle turned is in no file, and whether that was said
    toggle_unkept: bool,
    toggle_told: bool,
    // said over what is typed, and since when by its keys' clock
    notice: Option<(&'static str, i64)>,
    // of this engine
    unkept_told: bool,
    // whether the order's notice is due, for this field, input method and settings
    order_asked: bool,
    // what the engine knows of the text before the cursor
    stands: Stands,
    just: Just,
    // the last act on a candidate that can be taken back: what was said of it, and its token
    undo: Option<(String, i64)>,
    clipboard: Option<fn(&str) -> bool>,
    // the candidate the highlight was moved to, on the list of that number ([Typist::lists])
    moved: (u64, usize),
    voice: Option<Voice>,
    // of the message heard last
    now_ms: u64,
}

impl Desk {
    /// `version` and `notes` go into the greeting.
    pub fn new(mut typist: Typist, version: &str, notes: bool, which: Shortcuts) -> Result<Desk, String> {
        fit(&mut typist)?;
        let keys = HardwareKeys::default();
        let mut desk = Desk {
            switching: keys.switching(),
            typist,
            version: version.to_owned(),
            notes,
            which,
            keys,
            shortcut: TakenKey::default(),
            settings: Settings::default(),
            level: HIGH.to_owned(),
            level_waits: false,
            methods: Vec::new(),
            clients: HashMap::new(),
            focus: None,
            front: false,
            vouched: false,
            in_settings: false,
            seen: None,
            tip: String::new(),
            look: Look::default(),
            card: None,
            cards: true,
            kept_aside: false,
            opens_settings: None,
            use_habits: None,
            toggle_unkept: false,
            toggle_told: false,
            notice: None,
            unkept_told: false,
            order_asked: false,
            stands: Stands::default(),
            just: Just::default(),
            undo: None,
            clipboard: None,
            moved: (0, 0),
            voice: None,
            now_ms: 0,
        };
        desk.set(Settings::default())?;
        Ok(desk)
    }

    /// Types by `settings` from now on. What is typed is lost, there being no reply to put it in with, so best where
    /// [Desk::rests]. Gives back what could not be had. Another list of input methods starts with its first.
    pub fn set(&mut self, settings: Settings) -> Result<Vec<String>, String> {
        self.typist.set_desk_english(Some(settings.autocorrect))?;
        options_told(&self.typist, &self.level, &settings)?;
        self.level_waits = false;
        self.typist.set_use_habits(settings.use_habits)?;
        self.typist.set_auto_backup(settings.auto_backup)?;
        let there = self.all_methods();
        let (mut methods, not): (Vec<_>, Vec<_>) = settings.methods.iter().cloned().partition(|m| there.contains(m));
        let mut wrong: Vec<_> = not.iter().map(|m| format!("{}: no {m} here", settings::METHODS)).collect();
        if settings.options.iter().any(|(k, v)| k == "WubiVersion" && v == "98") && !self.typist.has_wubi98() {
            wrong.push("WubiVersion: the pack has no 98".into());
        }
        if methods.is_empty() {
            methods = Settings::default().methods;
        }
        if methods != self.methods {
            self.typist.set_method(&methods[0], false)?;
            self.methods = methods;
        }
        let now = self.typist.method();
        self.switching.input_method_changed(now, now, &self.methods);
        if !settings.use_habits {
            self.forget_typed();
        }
        self.settings = settings;
        self.order_asked = false;
        self.stands = Stands::default();
        Ok(wrong)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// What puts a text on the system's clipboard, from now on; without one no row of a card copies.
    pub fn set_clipboard(&mut self, copy: Option<fn(&str) -> bool>) {
        self.clipboard = copy;
    }

    /// The candidate window's from now on.
    pub fn set_look(&mut self, look: Look) {
        self.look = look;
    }

    /// A card is the candidate's menu alone from now on, where the window that shows it has room for no more.
    pub fn menus_alone(&mut self) {
        self.cards = false;
    }

    /// Those a desktop may enable.
    pub fn all_methods(&self) -> Vec<String> {
        let mut all = self.typist.methods();
        all.retain(|m| !TOUCH.contains(&m.as_str()));
        all
    }

    /// What `ModelLevel`'s `Auto` is on this machine: `HIGH`, `MEDIUM` or `LOW`. The engine drops what is typed as its
    /// options change, and cannot pick what is on show, so it is told once the desk rests: here, or by the first
    /// [Desk::settle] after.
    pub fn set_level(&mut self, level: &str) -> Result<(), String> {
        (self.level, self.level_waits) = (level.to_owned(), true);
        self.settle()
    }

    /// Does what waits for nothing to be typed.
    pub fn settle(&mut self) -> Result<(), String> {
        if self.level_waits && self.rests() {
            options_told(&self.typist, &self.level, &self.settings)?;
            self.level_waits = false;
            self.stands = Stands::default();
        }
        Ok(())
    }

    /// Another engine from `open` in place of this one, closed before, with the same settings and input method. Where
    /// none opens every key is the program's until one does.
    pub fn reopen(&mut self, open: impl FnOnce() -> Result<Typist, String>) -> Result<(), String> {
        let (focus, method) = (self.focus, self.typist.method().to_owned());
        self.leave();
        let _ = self.typist.close(1_000);
        self.typist = open()?;
        fit(&mut self.typist)?;
        self.unkept_told = false;
        self.undo = None;
        self.methods.clear();
        self.set(self.settings.clone())?;
        if self.methods.contains(&method) {
            self.typist.set_method(&method, false)?;
            self.switching.input_method_changed(&method, &method, &self.methods);
        }
        focus.into_iter().for_each(|f| self.take_focus(f));
        Ok(())
    }

    /// Each letter typed to nobody, and Unicode input opened, for what the engine makes on first use, for as long as `most`.
    pub fn warm(&mut self, most: Duration) -> Result<(), String> {
        let start = Instant::now();
        // the characters' names are read as Ctrl+Shift+U is first pressed, which takes longer than a program waits
        let keys = [('U', KeyStates::CTRL | KeyStates::SHIFT)].into_iter().chain(('a'..='z').map(|c| (c, 0)));
        for (key, states) in keys {
            self.typist.hardware_key(key as i32, states, false, false)?;
            self.typist.reset()?;
            if start.elapsed() > most {
                break;
            }
        }
        Ok(())
    }

    /// Nothing typed and nothing on show.
    pub fn rests(&self) -> bool {
        let now = self.typist.shown_now();
        now.preedit.is_empty() && now.candidates.is_empty() && now.aux.is_empty()
    }

    pub fn typist(&self) -> &Typist {
        &self.typist
    }

    /// Whether the learning was not read in full as this engine opened, its file set aside: the same each time asked.
    pub fn kept_aside(&mut self) -> bool {
        self.kept_aside |= self.typist.take_kept_aside();
        self.kept_aside
    }

    /// Whether a toggle the user turned is in no file, which is said once until one is.
    pub fn set_toggle_unkept(&mut self, unkept: bool) {
        self.toggle_unkept = unkept;
        self.toggle_told &= unkept;
    }

    /// The answer to `e`, where it has one. None too for what comes too late or twice, or before a greeting: nobody
    /// waits for that, and the key in it was the program's. `in_front`: whether a connection's program is the one the
    /// user is in, which another cannot take the field from. `sandboxed`: in a sandbox or of low integrity, so that it
    /// cannot read what was learned by itself, and types only while the user is in it.
    pub fn hear(
        &mut self,
        connection: u32,
        sandboxed: bool,
        e: &Envelope,
        now_ms: u64,
        in_front: impl Fn(u32) -> bool,
    ) -> Option<Answer> {
        if let Request::Hello { proto, client, .. } = e.request {
            if !speaks(proto) {
                return Some(Answer::Refused { proto: PROTO });
            }
            self.greeted(connection, client, e.seq, proto >= VOICE_PROTO);
            let (version, chinese) = (self.version.clone(), self.mode());
            return Some(Answer::Welcome { proto: PROTO, version, chinese, notes: self.notes });
        }
        let client = self.clients.get_mut(&connection)?;
        if e.seq <= client.last || now_ms > e.expires_ms {
            return None;
        }
        client.last = e.seq;
        let id = client.id;
        self.now_ms = now_ms;
        self.hear_voice(now_ms);
        if let Request::Before { context, text } = &e.request {
            // of a field left since it is nobody's, and takes no field from another
            if self.focus == Some((id, *context)) {
                self.front = in_front(connection);
                self.stands_before(text);
            }
            return None;
        }
        let was = self.kind();
        if let Request::Focus { context: Some(context), field } | Request::Voice(VoiceAsk { context, field, .. }) =
            e.request
        {
            self.clients.get_mut(&connection)?.told = Some((context, field));
        }
        // a line of the menu is kept for good, so it is only the user's
        if matches!(e.request, Request::MenuPick { .. }) && !in_front(connection) {
            return Some(if self.holds(id) { Answer::Shown(self.told(self.now())) } else { self.elsewhere() });
        }
        let ends = matches!(
            e.request,
            Request::Focus { context: None, .. } | Request::Reset { .. } | Request::Menu | Request::Note(_)
        );
        // its button in the task bar was clicked, the bar then in front; what is typed stays the program's it is in
        let turns = matches!(e.request, Request::Mode { context: Some(c), .. } if self.focus == Some((id, c)));
        if sandboxed && !ends && !turns && !in_front(connection) {
            return match e.request {
                Request::WouldTake { .. } => Some(Answer::Would(false)),
                Request::Seen { .. } => None,
                _ => Some(self.elsewhere()),
            };
        }
        if let Request::WouldTake { context, .. }
        | Request::Key { context, .. }
        | Request::Seen { context, .. }
        | Request::Focus { context: Some(context), .. }
        | Request::Voice(VoiceAsk { context, .. })
        | Request::Mode { context: Some(context), .. }
        | Request::MenuPick { context: Some(context), .. } = e.request
        {
            let field = (id, context);
            if self.focus.is_none_or(|f| f.0 != id) && !self.yields(connection, &in_front) {
                return match e.request {
                    Request::WouldTake { .. } => Some(Answer::Would(false)),
                    Request::Seen { .. } => None,
                    _ => Some(self.elsewhere()),
                };
            }
            // told again before each key that may teach: a question changes nothing
            if self.focus != Some(field) || !matches!(e.request, Request::WouldTake { .. }) {
                self.front = in_front(connection);
            }
            self.take_focus(field);
        } else if let Request::Mode { context: None, .. } | Request::MenuPick { context: None, .. } = e.request {
            if !self.yields(connection, &in_front) {
                return Some(self.elsewhere());
            }
            if !self.holds(id) {
                self.outside(connection);
            }
            self.front = in_front(connection);
        } else if self.holds(id) {
            self.front = in_front(connection);
        } else if matches!(e.request, Request::Menu) && (self.focus.is_none() || in_front(connection)) {
            self.outside(connection);
        }
        let here = |context: u32, desk: &Desk| desk.focus == Some((id, context)) && !desk.kind().secret;
        // Not as one is entered: on Windows the field of the settings' page says it is private too, and has the focus before
        // the page asks what the word is to be made of.
        if let Request::Key { key, .. } | Request::Seen { key, .. } = &e.request
            && self.kind().private
            && !(key.up || key.repeat)
            && !is_held(key.sym)
        {
            self.just.private();
        }
        if let Request::WouldTake { key, .. } = &e.request {
            return Some(Answer::Would(self.would_take(key)));
        }
        if self.typist.begins() {
            to_sink(Level::Error, &format!("failed between requests: {}", self.typist.failed_calls()), "");
        }
        let before = self.typist.shown_now().preedit;
        let shown = match &e.request {
            Request::Key { key, .. } => {
                self.tells(key);
                match self.voice_key(key) {
                    voice::Went::On => self.key(key),
                    voice::Went::Began => self.key(key).and_then(|s| self.fold(s)),
                    voice::Went::Dropped => Ok(taken(self.now())),
                }
            }
            Request::Seen { key, .. } => {
                if let Some(voice) = &mut self.voice {
                    voice.passed(key);
                }
                self.note(key);
                self.stands.passed(key);
                self.just.passed(self.focus, key);
                return None;
            }
            Request::Pick { .. } if self.kind().secret => Ok(Shown::default()),
            Request::Pick { context, page, index } if self.focus == Some((id, *context)) => {
                match self.on_page(*page, *index).filter(|_| self.card.is_none()) {
                    Some((index, text)) => self.typist.pick(index, &text, self.learns()).map(|r| {
                        self.adds(&r);
                        shown(r, true)
                    }),
                    None => Ok(self.now()),
                }
            }
            Request::Turn { context, page, next }
                if here(*context, self) && self.card.is_none() && self.page().is_some_and(|p| p.number == *page) =>
            {
                self.typist.turn_page(*next).map(|r| shown(r, true))
            }
            Request::Turn { context, .. } if here(*context, self) => Ok(self.now()),
            Request::Hold { context, page, index } if here(*context, self) => self.hold(*page, *index),
            Request::Choose { context, page, row }
                if here(*context, self) && self.page().is_some_and(|p| p.number == *page) =>
            {
                self.choose(*row)
            }
            Request::Choose { context, .. } if here(*context, self) => Ok(self.now()),
            Request::Menu => return Some(Answer::Menu(self.menu())),
            Request::MenuPick { id, .. } => self.menu_pick(id),
            Request::Voice(ask) => {
                if self.kind() != was {
                    self.leave();
                    self.take_focus((id, ask.context));
                }
                let (hears, line) = (self.hears_voice(), self.kind().address);
                let (began, put) = match &mut self.voice {
                    Some(voice) if hears && !self.focus.is_none_or(|f| f.0 != id) => {
                        voice.set_there(self.front, self.vouched, line);
                        voice.asked((id, ask.context), ask, now_ms)
                    }
                    _ => (false, None),
                };
                if let Some(put) = put {
                    self.stands.put(&put, 0, self.mode());
                }
                if let Some(voice) = &mut self.voice {
                    voice.turn(now_ms);
                }
                let now = self.now();
                if began { self.fold(now) } else { Ok(now) }
            }
            Request::Focus { context: Some(context), .. } => {
                if self.kind() != was {
                    // the same field turned into another kind
                    self.leave();
                    self.take_focus((id, *context));
                }
                Ok(self.now())
            }
            Request::Focus { context: None, .. } if self.focus.is_some_and(|f| f.0 == id) => {
                self.leave();
                self.voice_left(None);
                Ok(Shown::default())
            }
            // nothing there shows which it is, so nothing changes either
            Request::Mode { .. } if self.kind().secret => Ok(self.now()),
            Request::Mode { chinese, .. } if *chinese != self.chinese() => {
                self.switch(Action::Toggle).map(|r| r.map_or_else(|| self.now(), |r| shown(r, false)))
            }
            Request::Mode { .. } => Ok(self.now()),
            Request::Reset { context } if self.focus == Some((id, *context)) => {
                self.card = None;
                self.stands = Stands::default();
                self.just.ends();
                self.typist.reset().map(|r| shown(r, false))
            }
            Request::Pick { .. }
            | Request::Turn { .. }
            | Request::Hold { .. }
            | Request::Choose { .. }
            | Request::Focus { .. }
            | Request::Reset { .. } => Ok(Shown::default()),
            Request::Hello { .. } | Request::Before { .. } | Request::WouldTake { .. } | Request::Note(_) => {
                return None;
            }
        };
        let shown = shown.unwrap_or_else(|failure| {
            // its kind alone: the rest may quote what was typed
            let kind = failure.split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default();
            to_sink(Level::Error, &format!("a request failed: {kind}, {}", self.typist.failed_calls()), &failure);
            let went = self.typist.went();
            // the next key starts clean
            let _ = self.typist.reset();
            self.card = None;
            self.stands = Stands::default();
            left(&before, went, &e.request)
        });
        self.stands.put(&shown.commit, shown.cursor_back, self.mode());
        if self.learns() && self.settings.use_habits && !shown.commit.is_empty() {
            self.just.put(self.focus, &shown.commit);
        }
        if let Request::Key { key, .. } = &e.request
            && (!shown.taken || key.sym == KeySyms::ESCAPE)
        {
            // what Esc puts away goes with what the engine went on from
            self.stands.passed(key);
        }
        if let Request::Key { key, .. } = &e.request
            && !shown.taken
        {
            self.just.passed(self.focus, key);
        }
        if self.opens_settings == Some(ADD_WORD) {
            self.just.ask(id, self.focus);
        }
        if !self.holds(id) {
            return Some(self.elsewhere());
        }
        // a notice stays while the keys it came by are held and let go, and while a talk's words are fetched
        let stays = match &e.request {
            Request::Key { key, .. } => key.up || key.repeat,
            other => matches!(other, Request::Voice(_)),
        };
        self.tip = if shown.tip.is_empty() && stays { std::mem::take(&mut self.tip) } else { shown.tip.clone() };
        let types = matches!(e.request, Request::Key { .. } | Request::Pick { .. } | Request::Turn { .. });
        if let Some((notice, _)) = self.notice.filter(|_| types && self.tip.is_empty() && !self.kind().secret) {
            self.tip = notice.to_owned();
        }
        Some(Answer::Shown(self.told(shown)))
    }

    // `text` stands before the cursor of the field typed in: for ranking alone, never learned or kept, and not at all where
    // nothing may be learned. The engine is not told again of what it put there itself, as learning would then not know the
    // words before; while a word is typed it can only be late.
    fn stands_before(&mut self, text: &Before) {
        let now = self.typist.shown_now();
        if now.preedit.is_empty() {
            self.just.stands(text);
        }
        if !self.learns()
            || !now.preedit.is_empty()
            || !now.aux.is_empty()
            || now.quick_phrase
            || !self.stands.told(text)
        {
            return;
        }
        if !now.candidates.is_empty() {
            // the words that may follow, of where the cursor was: a context does not end them
            self.card = None;
            let _ = self.typist.reset();
        }
        let _ = self.typist.read_before(text);
    }

    // Begins what the user is to be told, as a word begins: it stands over the word, as the next letter is there before
    // a notice between two words could be read.
    fn tells(&mut self, key: &Key) {
        self.notice = self.notice.filter(|(_, since)| (0..TELLS_MS).contains(&(key.time_ms - since)));
        let letter = key.states == 0 && typed(key.sym).is_some_and(|c| c.is_ascii_lowercase());
        let begins = letter && !key.up && !key.repeat && self.typist.shown_now().preedit.is_empty();
        if self.notice.is_some() || !begins || !self.front || self.kind().secret {
            return;
        }
        if !self.order_asked && self.learns() {
            self.order_asked = true;
            if self.typist.take_order_notice(true).unwrap_or(false) {
                self.notice = Some((ORDER_CHANGED, key.time_ms));
                return;
            }
        }
        // one with nowhere to keep it never had a disk to refuse it
        if !self.unkept_told && self.typist.keeps() && self.typist.take_unkept() {
            self.unkept_told = true;
            self.notice = Some((UNKEPT, key.time_ms));
        } else if self.toggle_unkept && !self.toggle_told {
            self.toggle_told = true;
            self.notice = Some((TOGGLE_UNKEPT, key.time_ms));
        }
    }

    fn holds(&self, id: u64) -> bool {
        self.focus.is_some_and(|f| f.0 == id)
    }

    /// Everyone's, so what a program is told that holds no field: [Desk::chinese] tells of the one held.
    pub fn mode(&self) -> bool {
        self.typist.method() != im::ENGLISH
    }

    // to whoever does not hold the field: nothing of what is typed or where
    fn elsewhere(&self) -> Answer {
        Answer::Shown(Shown { chinese: self.mode(), ..Shown::default() })
    }

    // of the program that holds the field
    fn page(&mut self) -> Option<&mut Page> {
        let id = self.focus?.0;
        self.clients.values_mut().find(|c| c.id == id).map(|c| &mut c.page)
    }

    // `shown` with what else is on show, for who holds the field
    fn told(&mut self, shown: Shown) -> Shown {
        let mut shown = Shown { chinese: self.chinese(), tip: self.tip.clone(), ..shown };
        shown.vertical = self.settings.vertical.unwrap_or(shown.vertical);
        if let (true, Some(voice), Some(field)) = (self.kind().secret, &mut self.voice, self.focus) {
            voice.drop_in(field, self.now_ms);
        }
        if self.hears_voice()
            && let (Some(voice), Some(field)) = (&mut self.voice, self.focus)
        {
            voice.told(field, &mut shown, self.now_ms);
            self.tip.clone_from(&shown.tip);
        }
        shown.aux.extend(self.tabs());
        shown.highlighted = shown.highlighted.map(|first| self.lit().map_or(first, |at| at as u32));
        shown.card = self.card.as_ref().map(|c| Box::new(c.card.clone()));
        let shows = !(shown.candidates.is_empty() && shown.aux.is_empty() && shown.tip.is_empty());
        shown.look = (shows || shown.card.is_some()).then(|| Box::new(self.look.clone()));
        let Some(page) = self.page() else { return shown };
        let same = page.words.iter().eq(shown.candidates.iter().map(|c| &c.text));
        if !same || page.card.as_ref() != shown.card.as_deref() {
            let words = shown.candidates.iter().map(|c| c.text.clone()).collect();
            *page = Page { number: page.number.wrapping_add(1), words, card: shown.card.as_deref().cloned() };
        }
        let some = !shown.candidates.is_empty() || shown.card.is_some();
        shown.page = if some { page.number } else { 0 };
        shown
    }

    // what is at `index` of the page `page`, none where that is on show no more
    fn on_page(&mut self, page: u32, index: u32) -> Option<(i32, String)> {
        let text = self.page().filter(|p| p.number == page)?.words.get(index as usize)?;
        Some((i32::try_from(index).ok()?, text.clone()))
    }

    /// The connection ended.
    pub fn gone(&mut self, connection: u32) {
        let Some(c) = self.clients.remove(&connection) else { return };
        if !self.clients.values().any(|other| other.id == c.id) {
            self.just.gone(c.id);
        }
        if self.focus.is_some_and(|f| f.0 == c.id) {
            self.leave();
        }
    }

    /// Not in a secret field: nothing is composed there.
    pub fn chinese(&self) -> bool {
        self.mode() && !(self.focus.is_some() && self.kind().secret)
    }

    /// Who listens, and by which key; None: nobody.
    pub fn set_voice(&mut self, voice: Option<Voice>) {
        self.voice = voice;
    }

    /// Whether a talk is on, or its words on their way.
    pub fn talks(&self) -> bool {
        self.voice.as_ref().is_some_and(Voice::talks)
    }

    /// What was said since, and what is to be forgotten by now.
    pub(crate) fn hear_voice(&mut self, now_ms: u64) {
        if let Some(voice) = &mut self.voice {
            voice.turn(now_ms);
            voice.answer(&self.typist.voice());
        }
    }

    pub fn has_voice(&self) -> bool {
        self.voice.is_some()
    }

    /// A keysym; 0: none.
    pub fn set_voice_key(&mut self, key: i32) {
        if let Some(voice) = &mut self.voice {
            voice.set_key(key);
        }
    }

    /// How what is said is written, the field's part aside.
    pub fn set_voice_manner(&mut self, manner: Manner) {
        if let Some(voice) = &mut self.voice {
            voice.set_manner(manner);
        }
    }

    /// Whether a tap of the voice key begins a talk; held, it always does.
    pub fn set_taps(&mut self, taps: bool) {
        if let Some(voice) = &mut self.voice {
            voice.set_taps(taps);
        }
    }

    /// The system's word for whether a key is down, where it has one ([System::holds](system::System::holds)).
    pub fn set_holds(&mut self, holds: Option<fn(i32) -> bool>) {
        if let Some(voice) = &mut self.voice {
            voice.set_holds(holds);
        }
    }

    /// Whether who speaks next is known not to be in a sandbox nor of low integrity ([talk::Caller]).
    pub fn set_vouched(&mut self, vouched: bool) {
        self.vouched = vouched;
    }

    // whether the text service in whose field the user is knows of talks, and may have one there
    fn hears_voice(&self) -> bool {
        let id = self.focus.map(|f| f.0);
        !self.kind().secret && self.clients.values().any(|c| Some(c.id) == id && c.voice)
    }

    fn voice_key(&mut self, key: &Key) -> voice::Went {
        let (hears, line) = (self.hears_voice(), self.kind().address);
        match (&mut self.voice, self.focus) {
            (Some(voice), Some(field)) if hears => {
                voice.set_there(self.front, self.vouched, line);
                voice.key(field, key, self.now_ms)
            }
            _ => voice::Went::On,
        }
    }

    // Before a talk what was being typed goes in as its letters, as at a switch of the mode.
    fn fold(&mut self, shown: Shown) -> Result<Shown, String> {
        self.typist.reset()?;
        let letters = shown.preedit.replace(' ', "");
        Ok(Shown { commit: shown.commit + &letters, ..self.now() }).map(|s| Shown { taken: shown.taken, ..s })
    }

    // the user is in the field `to`, or in none
    fn voice_left(&mut self, to: Option<Field>) {
        if let Some(voice) = &mut self.voice {
            voice.left(to, self.now_ms);
        }
    }

    // the kind of the field typed in now
    fn kind(&self) -> Kind {
        let Some((id, context)) = self.focus else { return UNTOLD };
        let told = self.clients.values().find(|c| c.id == id).and_then(|c| c.told);
        let kind = told.filter(|t| t.0 == context).map_or(UNTOLD, |t| t.1);
        Kind { private: kind.private || self.in_settings, ..kind }
    }

    /// Whether the user is in the settings program's window, whose fields then are private whatever is told of them: a
    /// framework may have another name for the program they are in.
    pub fn set_in_settings(&mut self, is: bool) {
        if self.in_settings != is {
            self.in_settings = is;
            self.told_field();
        }
    }

    // not what a program types that the user is not in, as any may where no field is held
    fn learns(&self) -> bool {
        self.front && !self.kind().secret && !self.kind().private && self.program() == Program::Ordinary
    }

    // of the field typed in now
    fn program(&self) -> Program {
        let told = self.kind().program;
        if told != Program::Untold {
            return told;
        }
        let held = self.focus.and_then(|f| self.clients.values().find(|c| c.id == f.0));
        held.map_or(Program::Unknown, |c| c.program)
    }

    fn in_terminal(&self) -> bool {
        self.program() == Program::Terminal
    }

    // words offered and learning, as the field and its program are
    fn told_field(&mut self) {
        let _ = self.typist.set_terminal(self.in_terminal());
        self.typist.set_word_hints(!self.in_terminal() && !self.kind().address);
        let _ = self.typist.tell_field_kind(self.learns());
    }

    /// Whether the connection has greeted.
    pub fn knows(&self, connection: u32) -> bool {
        self.clients.contains_key(&connection)
    }

    /// The time zone's offset now, for the words of dates.
    pub fn set_offset(&self, offset_ms: i32) {
        self.typist.set_offset(offset_ms);
    }

    /// Lets the engine go.
    pub fn close(mut self) {
        let _ = self.typist.close(1_000);
    }

    // a client greeting anew has given up the keys it had out, and what they typed
    fn greeted(&mut self, connection: u32, id: u64, seq: u64, voice: bool) {
        self.clients.retain(|_, c| c.id != id);
        // past any number it had before: it heard no more pages than it asked
        let page = Page { number: seq as u32, words: Vec::new(), card: None };
        self.clients.insert(connection, Client { id, last: seq, told: None, page, program: Program::Unknown, voice });
        if self.focus.is_some_and(|f| f.0 == id) {
            self.leave();
        }
    }

    // Whether the field typed in now goes to `to`, another program: not while its own is in front and `to` is behind.
    fn yields(&self, to: u32, in_front: impl Fn(u32) -> bool) -> bool {
        let held = self.focus.and_then(|f| self.clients.iter().find(|(_, c)| c.id == f.0));
        held.is_none_or(|(&holder, _)| in_front(to) || !in_front(holder))
    }

    fn take_focus(&mut self, field: Field) {
        if self.focus != Some(field) {
            self.leave();
            self.voice_left(Some(field));
            self.focus = Some(field);
            self.order_asked = false;
            let kind = self.kind();
            // one connection a program, or one for all of them
            let of = if kind.program == Program::Untold { Some(0) } else { Some(kind.of).filter(|of| *of != 0) };
            self.just.entered(field, of.map(|of| (field.0, of)));
            if !self.learns() {
                self.just.ends();
            }
            if self.kind().secret {
                self.just.private();
            }
            self.told_field();
            let _ = self.typist.field("", None, false, true, self.learns());
        }
    }

    /// Every connection `blank` answered until now is this desk's: greeted, its program known, in the field it is in. A key
    /// asks anew who is in front.
    pub fn take_over(&mut self, blank: &mut Blank) {
        for Known { connection, hello, program, focus } in blank.known() {
            self.hear(connection, false, &hello, 0, |_| false);
            if let Some(program) = program {
                self.told_program(connection, program);
            }
            if let Some(focus) = focus {
                self.hear(connection, false, &focus, 0, |_| false);
            }
        }
    }

    /// The program the connection is from, as the platform found it on its greeting, for the fields that do not say
    /// ([Kind::program]). Until it is told, nothing typed there is learned.
    pub fn told_program(&mut self, connection: u32, program: Program) {
        if let Some(c) = self.clients.get_mut(&connection) {
            c.program = program;
            let id = c.id;
            if self.focus.is_some_and(|f| f.0 == id) {
                self.told_field();
            }
        }
    }

    // The program has the word with no field of its own held: what is typed in another is not its to have, and the marks
    // are its own, not those of the field held last. A connection for every program does not say which it is, so not a
    // terminal: one of those has its field while the user is in it.
    fn outside(&mut self, connection: u32) {
        self.leave();
        self.voice_left(None);
        let terminal = self.clients.get(&connection).is_some_and(|c| c.program == Program::Terminal);
        let _ = self.typist.set_terminal(terminal);
        let _ = self.typist.tell_field_kind(false);
    }

    fn leave(&mut self) {
        self.focus = None;
        self.seen = None;
        self.card = None;
        self.stands = Stands::default();
        self.tip.clear();
        // a Shift held from one field to the next is no tap
        self.keys.down(NO_PRESS, true);
        self.shortcut = TakenKey::default();
        let _ = self.typist.reset();
        let _ = self.typist.field("", None, false, true, false);
    }

    fn would_take(&self, key: &Key) -> bool {
        if self.hears_voice()
            && let (Some(voice), Some(field)) = (&self.voice, self.focus)
            && voice.wants(field, key)
        {
            return true;
        }
        let Some(key) = &self.through(key) else { return self.ends_english(key) };
        if self.kind().secret {
            return false;
        }
        if held(&mut self.shortcut.clone(), &self.settings.shortcuts, key, || self.own(key).is_some())
            || self.closes(key)
        {
            return true;
        }
        let decision = self.decide(&mut self.keys.clone(), key);
        decision.consumed
            || decision.action.is_some()
            || self.typist.would_take(key.sym, key.states, key.up).unwrap_or(false)
    }

    // past the program already: only the taps and the engine's own note of what went by
    fn note(&mut self, key: &Key) {
        let Some(key) = &self.through(key) else { return };
        if self.kind().secret {
            return;
        }
        if !key.up && !is_held(key.sym) {
            self.card = None;
        }
        // pressed anew, so a shortcut's is no longer held, its release lost
        held(&mut self.shortcut, &self.settings.shortcuts, key, || false);
        if self.seen != Some(*key) {
            let did = self.press(key);
            self.seen = Some(*key);
            if did.is_ok_and(|s| s.taken || !s.commit.is_empty()) {
                // the answer was wrong: the program has the key, so nothing of it may stay here to be typed again
                to_sink(Level::Error, "desk", "a key it was told is its own was taken");
                let _ = self.typist.reset();
            }
        }
    }

    // the key as the host knows the act the user set on it; None: the program's
    fn through(&self, key: &Key) -> Option<Key> {
        match self.settings.shortcuts.through(key) {
            Through::Itself => Some(*key),
            Through::As(as_host) => Some(as_host),
            Through::Program => None,
        }
    }

    fn key(&mut self, key: &Key) -> Result<Shown, String> {
        let Some(key) = &self.through(key) else {
            if !self.ends_english(key) {
                return Ok(self.now());
            }
            return Ok(shown(self.typist.commit_first(self.learns())?, false));
        };
        // a program that was told no and gives the key all the same
        if self.seen.take_if(|s| s == key).is_some() {
            return Ok(self.now());
        }
        self.seen = None;
        if self.kind().secret {
            return Ok(Shown::default());
        }
        if self.closes(key) {
            self.card = None;
            return Ok(taken(self.now()));
        }
        if !key.up && !is_held(key.sym) {
            self.card = None;
        }
        let own = self.own(key);
        if held(&mut self.shortcut, &self.settings.shortcuts, key, || own.is_some()) {
            self.keys.down(NO_PRESS, self.settings.switching);
            return if let Some(own) = own { self.act(own) } else { Ok(taken(self.now())) };
        }
        if self.full(key) {
            return Ok(taken(self.now()));
        }
        if let Some(next) = self.turns_folder(key) {
            return self.typist.turn_quick_folder(next).map(|r| shown(r, true));
        }
        if let Some(shown) = self.on_list(key)? {
            self.keys.down(NO_PRESS, self.settings.switching);
            return Ok(shown);
        }
        if self.picks_unseen(key) {
            // a digit picks only from a list the user sees: the word goes in as typed, and the digit after it
            let r = self.typist.commit_first(self.learns())?;
            return Ok(typed_after(shown(r, false), key));
        }
        let would = self.would_take(key);
        let picked = self.ends_with(key)?;
        let out = self.press(key)?;
        let mut out = if would { typed_after(out, key) } else { out };
        out.commit.insert_str(0, &picked);
        Ok(out)
    }

    // the place the highlight was moved to, where that list is still on show
    fn lit(&self) -> Option<usize> {
        Some(self.moved.1).filter(|at| *at > 0 && self.moved.0 == self.typist.lists())
    }

    // A desktop's keys over the candidates of what is typed, none where the key is of the code: ↑ ↓ and Tab move the
    // highlight, from a page to the next, Space picks it, ; and ' pick the second and the third, and the pair the user
    // set turns the page.
    fn on_list(&mut self, key: &Key) -> Result<Option<Shown>, String> {
        let plain = key.states & (COMMANDS | KeyStates::SHIFT) == 0;
        if key.up || key.states & COMMANDS != 0 || self.which != Shortcuts::Shift || !self.mode() {
            return Ok(None);
        }
        // the keypad's own marks are none of these
        let c = u8::try_from(key.sym).map_or('\0', char::from);
        let Some((code, _)) = self.typist.reads_next(c)? else { return Ok(None) };
        let now = self.typist.shown_now();
        let (at, last) = (self.lit().unwrap_or(0), now.candidates.len() - 1);
        let turns = self.settings.page_keys.filter(|_| !code);
        let on = match key.sym {
            KeySyms::DOWN if plain => true,
            KeySyms::UP if plain => false,
            KeySyms::TAB => plain,
            KeySyms::ISO_LEFT_TAB => false,
            KeySyms::SPACE if at > 0 => return self.pick(at).map(Some),
            _ => {
                return match c {
                    ';' if !code && last >= 1 => self.pick(1).map(Some),
                    '\'' if !code && last >= 2 => self.pick(2).map(Some),
                    c if turns.is_some_and(|(back, on)| c == back || c == on) => {
                        self.typist.turn_page(turns.is_some_and(|t| c == t.1)).map(|r| Some(shown(r, true)))
                    }
                    _ => Ok(None),
                };
            }
        };
        let to = match on {
            true if at < last => at + 1,
            false if at > 0 => at - 1,
            true if now.has_next_page => {
                self.typist.turn_page(true)?;
                0
            }
            false if now.has_previous_page => self.typist.turn_page(false)?.candidates.len().saturating_sub(1),
            _ => at,
        };
        self.moved = (self.typist.lists(), to);
        Ok(Some(taken(self.now())))
    }

    fn pick(&mut self, at: usize) -> Result<Shown, String> {
        let text = self.typist.shown_now().candidates.get(at).cloned().unwrap_or_default();
        self.typist.pick(at as i32, &text, self.learns()).map(|r| shown(r, true))
    }

    // The place the highlight is on where it is not the list's first, which a page turned to has not.
    fn off_first(&self) -> Option<usize> {
        let later = self.which == Shortcuts::Shift && self.typist.shown_now().has_previous_page;
        self.lit().or_else(|| later.then_some(0))
    }

    // The highlighted candidate put in where `key` ends what is typed: the engine would put in the first.
    fn ends_with(&mut self, key: &Key) -> Result<String, String> {
        let Some(at) = self.off_first().filter(|_| !key.up && key.states & COMMANDS == 0) else {
            return Ok(String::new());
        };
        let mark = typed(key.sym).filter(|c| !" 0123456789-=".contains(*c));
        let ends = mark.map(|c| self.typist.reads_next(c)).transpose()?.flatten().is_some_and(|(_, ends)| ends);
        if ends { self.pick(at).map(|s| s.commit) } else { Ok(String::new()) }
    }

    // Whether the key would make a code as long as it gets longer. A mark ends one in pinyin, and may be part of a table's.
    fn full(&self, key: &Key) -> bool {
        let now = self.typist.shown_now();
        let codes = |c: char| {
            c.is_ascii_alphabetic()
                || c == '\''
                || im::is_table(self.typist.method()) && !" 0123456789-=".contains(c)
                || !now.aux.is_empty()
        };
        let text = key.states & COMMANDS == 0 && typed(key.sym).is_some_and(codes);
        !key.up && text && now.preedit.chars().count() >= CODE_MOST
    }

    // The folders of quick input's open list; none where a code is typed, whose cursor the arrows then move.
    fn folders(&self) -> Vec<String> {
        let now = self.typist.shown_now();
        let open = now.quick_phrase && now.preedit.is_empty();
        if open { self.typist.quick_list_folders().unwrap_or_default() } else { Vec::new() }
    }

    fn turns_folder(&self, key: &Key) -> Option<bool> {
        let next = match key.sym {
            KeySyms::RIGHT => true,
            KeySyms::LEFT => false,
            _ => return None,
        };
        (!key.up && key.states == 0 && !self.folders().is_empty()).then_some(next)
    }

    // the folders as the phones' tabs over the list, the one it is viewed by in brackets
    fn tabs(&self) -> Option<String> {
        let folders = self.folders();
        if folders.is_empty() {
            return None;
        }
        let on = self.typist.quick_list_folder().unwrap_or_default();
        let tab = |of: Option<&str>| {
            let name = match of {
                None => "全部",
                Some("") => "未分类",
                Some(name) => name,
            };
            if of == on.as_deref() { format!("［{name}］") } else { name.to_owned() }
        };
        let all: Vec<String> = [None].into_iter().chain(folders.iter().map(|f| Some(f.as_str()))).map(tab).collect();
        Some(format!("{}　← → 换目录", all.join("　")))
    }

    // Shift+Delete with a candidate highlighted, learned or not: let through, it would cut the program's text
    fn forgets(&self) -> bool {
        let now = self.typist.shown_now();
        now.page_cursor >= 0 && !now.candidates.is_empty()
    }

    // a key the shortcuts give the program while an English word is typed: the word goes in first, as before a Ctrl+key
    fn ends_english(&self, key: &Key) -> bool {
        !key.up && !self.mode() && !self.kind().secret && !self.typist.shown_now().preedit.is_empty()
    }

    // English's digit where the text service cannot show the list it would pick from
    fn picks_unseen(&self, key: &Key) -> bool {
        key.unseen
            && !key.up
            && key.states & (COMMANDS | KeyStates::SHIFT) == 0
            && typed(key.sym).is_some_and(|c| c.is_ascii_digit())
            && !self.mode()
            && !self.typist.shown_now().preedit.is_empty()
    }

    fn forget(&mut self) -> Result<Shown, String> {
        let at = self.lit().map_or_else(|| self.typist.shown_now().page_cursor, |at| at as i32);
        let done = self.typist.forget_at(at, self.learns())?;
        Ok(match done {
            Some(done) => self.did(done),
            None => taken(self.now()),
        })
    }

    // the shortcut of a desktop's own that the key presses: Android's keys for quick input are the system's here, and full
    // width's is none
    fn own(&self, key: &Key) -> Option<Own> {
        if key.up || key.repeat || self.which != Shortcuts::Shift {
            return None;
        }
        match self.settings.shortcuts.act(key)? {
            Act::Forget if self.forgets() => Some(Own::Forget),
            Act::Quick => Some(Own::Quick),
            Act::Next => Some(Own::Next),
            Act::Wide if self.mode() && self.rests() => Some(Own::Wide),
            Act::AddWord if self.front => Some(Own::AddWord),
            _ => None,
        }
    }

    fn act(&mut self, what: Own) -> Result<Shown, String> {
        match what {
            Own::Forget => self.forget(),
            Own::Quick => self.typist.quick_phrase(self.learns()).map(|r| shown(r, true)),
            Own::AddWord => self.add_word().map(taken),
            Own::Next => {
                let switched = self.switch(Action::Next)?;
                let tip = name(self.typist.method());
                Ok(Shown { tip, ..switched.map_or_else(|| self.now(), |r| shown(r, true)) })
            }
            Own::Wide => {
                let all = self.typist.toggles()?;
                let Some(wide) = all.iter().find(|t| t.name == FullWidth::ACTION) else { return Ok(taken(self.now())) };
                let tip = if wide.on { "半角" } else { "全角" };
                Ok(Shown { tip: tip.into(), ..shown(self.typist.toggle(wide.id)?, true) })
            }
        }
    }

    // what is typed goes in first: the settings take the field's place, and it would be lost
    fn add_word(&mut self) -> Result<Shown, String> {
        let now = self.typist.shown_now();
        let typing = !now.preedit.is_empty() && !now.quick_phrase;
        let at = self.off_first().filter(|_| typing);
        let picked = at.map(|at| self.pick(at)).transpose()?.map(|s| s.commit).unwrap_or_default();
        let left = typing && !self.typist.shown_now().preedit.is_empty();
        let mut done = if left { shown(self.typist.commit_first(self.learns())?, false) } else { self.now() };
        done.commit.insert_str(0, &picked);
        self.opens_settings = Some(ADD_WORD);
        Ok(done)
    }

    fn press(&mut self, key: &Key) -> Result<Shown, String> {
        let mut keys = self.keys.clone();
        let decision = self.decide(&mut keys, key);
        self.keys = keys;
        let switched = decision.action.map_or(Ok(None), |a| self.switch(a))?;
        if decision.consumed {
            return Ok(Shown { taken: true, ..switched.map_or_else(|| self.now(), |r| shown(r, true)) });
        }
        let (reply, taken) = self.typist.hardware_key(key.sym, key.states, key.up, self.learns())?;
        self.adds(&reply);
        let mut out = shown(reply, taken);
        if let Some(before) = switched {
            out.commit.insert_str(0, &before.commit);
        }
        Ok(out)
    }

    // quick input's ＋添加: one is written on the settings' page
    fn adds(&mut self, r: &Reply) {
        if r.add_phrase {
            self.opens_settings = Some("quick");
        }
    }

    fn now(&self) -> Shown {
        shown(self.typist.shown_now(), false)
    }

    fn decide(&self, keys: &mut HardwareKeys, key: &Key) -> shortcuts::Decision {
        let held = |state: i32| key.states & state != 0;
        let which = match key.sym {
            s if SHIFTS.contains(&s) => shortcuts::Key::Shift,
            s if self.which == Shortcuts::All && CTRLS.contains(&s) => shortcuts::Key::Ctrl,
            KeySyms::SPACE if self.which == Shortcuts::All => shortcuts::Key::Space,
            _ => shortcuts::Key::Other,
        };
        if key.up {
            return keys.up(which, key.time_ms, self.settings.switching);
        }
        let (ctrl, shift) = (held(KeyStates::CTRL), held(KeyStates::SHIFT));
        let others = held(KeyStates::ALT | KeyStates::SUPER | KeyStates::SUPER2 | KeyStates::META);
        let press = Press { key: which, ctrl, shift, others, repeat: key.repeat, time_ms: key.time_ms };
        keys.down(press, self.settings.switching)
    }

    // Esc shuts the card, and what is typed stays
    fn closes(&self, key: &Key) -> bool {
        self.card.is_some() && !key.up && key.sym == KeySyms::ESCAPE && key.states & COMMANDS == 0
    }

    // the Chinese input method typed with, or gone back to from English
    fn chinese_method(&self) -> &str {
        let now = self.typist.method();
        if now != im::ENGLISH {
            return now;
        }
        self.switching.switch(Action::Toggle, now, &self.methods).unwrap_or(im::PINYIN)
    }

    fn menu(&self) -> Vec<MenuLine> {
        let now = self.chinese_method();
        let method = |m: &String| MenuLine { id: m.clone(), label: name(m), checked: m == now, one_of: true };
        let mut out: Vec<_> = self.methods.iter().filter(|m| *m != im::ENGLISH).map(method).collect();
        // English has none
        let toggles = self.typist.toggles().unwrap_or_default();
        let toggles = TOGGLES.iter().filter_map(|(id, label)| {
            let on = toggles.iter().find(|t| t.name == *id)?.on;
            Some(MenuLine { id: (*id).into(), label: (*label).into(), checked: on, one_of: false })
        });
        let toggles: Vec<_> = toggles.collect();
        if !toggles.is_empty() {
            out.push(MenuLine::default());
            out.extend(toggles);
        }
        let plain = !self.settings.use_habits;
        let line =
            |id: &str, label: &str, checked| MenuLine { id: id.into(), label: label.into(), checked, one_of: false };
        let habits = line(HABITS, "不用我的输入习惯", plain);
        out.extend([MenuLine::default(), habits, line(ADD_WORD, "加词…", false), settings_line()]);
        out
    }

    /// The page of the settings asked for since the last look: `home`, `quick` for one of quick input's own, or
    /// [ADD_WORD].
    pub fn opens_settings(&mut self) -> Option<&'static str> {
        self.opens_settings.take()
    }

    /// 用我的输入习惯 as the menu asked for it since the last look, for [settings::HABITS] to be written.
    pub(crate) fn wants_habits(&mut self) -> Option<bool> {
        self.use_habits.take()
    }

    /// Nothing of what was just typed is kept for a word.
    pub(crate) fn forget_typed(&mut self) {
        self.just = Just::default();
    }

    #[cfg(test)]
    pub(crate) fn just_typed(&mut self, text: &str) {
        self.just.put(self.focus, text);
    }

    /// How long what was just typed is kept still, forgotten here once that is over; None: there is nothing.
    pub(crate) fn typed_left(&mut self, now: Instant) -> Option<Duration> {
        self.just.left(now)
    }

    /// The characters just typed as [ADD_WORD]'s page was asked for: once.
    pub(crate) fn take_to_add(&mut self) -> String {
        self.just.take()
    }

    fn menu_pick(&mut self, id: &str) -> Result<Shown, String> {
        self.card = None;
        self.stands = Stands::default();
        if id == SETTINGS {
            self.opens_settings = Some("home");
        }
        if id == HABITS {
            self.use_habits = Some(!self.settings.use_habits);
        }
        if id == ADD_WORD {
            self.just.menu_picked(self.focus);
            return self.add_word();
        }
        if self.methods.iter().any(|m| m == id) {
            let reply = if id == self.typist.method() { None } else { self.switch_to(id.to_owned())? };
            return Ok(reply.map_or_else(|| self.now(), |r| shown(r, false)));
        }
        let toggles = self.typist.toggles()?;
        match toggles.iter().find(|t| t.name == id && TOGGLES.iter().any(|o| o.0 == id)) {
            Some(t) => self.typist.toggle(t.id).map(|r| shown(r, false)),
            None => Ok(self.now()),
        }
    }

    // what was typed goes in, as Android's switch puts it
    fn switch(&mut self, action: Action) -> Result<Option<Reply>, String> {
        match self.switching.switch(action, self.typist.method(), &self.methods).map(str::to_owned) {
            Some(to) => self.switch_to(to),
            None => Ok(None),
        }
    }

    fn switch_to(&mut self, to: String) -> Result<Option<Reply>, String> {
        self.card = None;
        let reply = self.typist.set_method(&to, self.learns())?;
        self.switching.input_method_changed(&to, &to, &self.methods);
        self.order_asked = false;
        self.stands = Stands::default();
        self.typist.field("", None, false, false, self.learns())?;
        Ok(reply)
    }
}

fn options_told(typist: &Typist, level: &str, s: &Settings) -> Result<(), String> {
    if s.stand_in { typist.set_options_for_now(level, &s.options) } else { typist.set_options(level, &s.options) }
}

const HIGH: &str = "HIGH";

// the mode's menu's, after the input methods
const TOGGLES: [(&str, &str); 3] = [(FullWidth::ACTION, "全角"), ("chttrans", "繁體"), ("punctuation", "中文标点")];

/// The menu's line that opens the settings program.
pub const SETTINGS: &str = "settings";

/// The menu's line that adds a word, and the settings' page it opens.
pub const ADD_WORD: &str = "add";

fn settings_line() -> MenuLine {
    MenuLine { id: SETTINGS.into(), label: "设置…".into(), ..MenuLine::default() }
}

/// An input method's, as the menu and the settings have it.
pub(crate) fn name(method: &str) -> String {
    let known = [(im::PINYIN, "拼音"), (im::SHUANGPIN, "双拼"), (im::ENGLISH, "英文")];
    let all = known.iter().chain(&TABLES);
    all.clone().find(|n| n.0 == method).map_or(method, |n| n.1).to_owned()
}

// Shift, Ctrl, Caps Lock and the like: pressed with others
fn is_held(sym: i32) -> bool {
    (0xffe1..=0xffee).contains(&sym)
}

#[derive(Clone, Copy)]
enum Own {
    Forget,
    Quick,
    /// The user's next input method here, not the system's: Ctrl+Shift alone is Windows' own.
    Next,
    Wide,
    /// The settings' page that adds a word, with the characters just typed.
    AddWord,
}

// whether one of them goes no further: a press where `take` says so, its repeats and its release with it
fn held(shortcut: &mut TakenKey, set: &Bindings, key: &Key, take: impl FnOnce() -> bool) -> bool {
    set.holds(key).is_some_and(|id| if key.up { shortcut.up(id) } else { shortcut.down(id, key.repeat, take) })
}

// as a hardware keyboard has it, with no keys of the screen's to say anything on
fn fit(typist: &mut Typist) -> Result<(), String> {
    typist.hardware_paging(true)?;
    Ok(())
}

fn taken(now: Shown) -> Shown {
    Shown { taken: true, ..now }
}

// what makes a key a command and not a character
const COMMANDS: i32 = KeyStates::CTRL | KeyStates::ALT | KeyStates::SUPER | KeyStates::SUPER2;

const NO_PRESS: Press =
    Press { key: shortcuts::Key::Other, ctrl: false, shift: false, others: false, repeat: false, time_ms: 0 };

fn shown(r: Reply, taken: bool) -> Shown {
    let hint = |i: usize| r.hints.get(i).cloned().unwrap_or_default();
    // no numbers where a digit types itself: the words that may follow, quick input's own with nothing typed, and the
    // characters found by name, the only page laid out top to bottom
    let typed = r.vertical || r.preedit.is_empty() && (r.aux.is_empty() || r.quick_phrase);
    let label = |i: usize| if typed { String::new() } else { ((i + 1) % 10).to_string() };
    let candidates = r.candidates.iter().enumerate();
    Shown {
        taken,
        candidates: candidates
            .map(|(i, t)| Candidate {
                label: label(i),
                text: t.clone(),
                comment: hint(i),
                readings: r.readings.get(i).cloned().unwrap_or_default(),
            })
            .collect(),
        commit: r.commit,
        cursor_back: r.cursor_back.max(0) as u32,
        preedit: r.preedit,
        preedit_cursor: r.preedit_cursor.max(0) as u32,
        aux: r.aux,
        highlighted: u32::try_from(r.page_cursor).ok().filter(|_| !r.candidates.is_empty()),
        has_previous: r.has_previous_page,
        has_next: r.has_next_page,
        chinese: false,
        tip: r.tip,
        vertical: r.vertical,
        // in [Desk::told]
        page: 0,
        card: None,
        look: None,
        voice: None,
    }
}

// A key the program was told is taken, but that the engine leaves it. Not every program types it then, nor after what
// the engine put in because of it, so its character goes in here.
fn typed_after(mut out: Shown, key: &Key) -> Shown {
    if !out.taken
        && !key.up
        && key.states & COMMANDS == 0
        && let Some(c) = typed(key.sym)
    {
        out.commit.push(c);
        out.taken = true;
    }
    out
}

// What an answer lost to a failure leaves in the field: the word that went in, else what was typed (`before`) as its letters,
// without the spaces put between syllables, and any mark after it.
fn left(before: &str, went: Went, request: &Request) -> Shown {
    let letters = |preedit: &str| preedit.replace(' ', "");
    let itself = match request {
        // the program has them already
        Request::Reset { .. } => return Shown::default(),
        Request::Key { key, .. } => typed(key.sym),
        _ => None,
    };
    // a session that failed at a mark or a digit has not put its word in, though the key itself went in
    let beside = itself.and_then(|c| went.commit.strip_suffix(c)).unwrap_or(&went.commit);
    let word = match itself {
        // a mark may go in as its Chinese one
        Some(c) if c.is_ascii_punctuation() => beside.contains(char::is_alphanumeric),
        _ => !beside.is_empty(),
    };
    let next = if went.preedit == before { String::new() } else { letters(&went.preedit) };
    let commit = if word { String::new() } else { letters(before) } + &went.commit + &next;
    let cursor_back = if next.is_empty() { went.cursor_back.max(0) as u32 } else { 0 };
    let out = Shown { commit, cursor_back, ..Shown::default() };
    let Request::Key { key, .. } = request else { return out };
    if went.done {
        return taken(out);
    }
    let out = typed_after(out, key);
    // meant for what was typed: Return would send it, Backspace take a letter of it
    let meant = !key.up && !is_held(key.sym) && key.states & COMMANDS == 0 && !out.commit.is_empty();
    Shown { taken: out.taken || meant, ..out }
}

// the character a key types, the keypad's too
fn typed(sym: i32) -> Option<char> {
    u8::try_from(KeySyms::to_unicode(sym)).ok().filter(|c| (b' '..=b'~').contains(c)).map(char::from)
}

#[cfg(test)]
mod tests;
