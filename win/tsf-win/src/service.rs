//! The text service on one of a program's threads: its keys to the engine, the engine's answers into the field.
//!
//! TSF calls back in while one of its own calls is out, so nothing here is held borrowed over one.

use crate::attribute;
use crate::edit::{Edited, edit};
use crate::engine::{self, Dialer};
use crate::guard;
use crate::list::List;
use crate::menu;
use crate::mode::{self, Ear, Mode};
use crate::module::{Alive, Here};
use crate::mouse::Mouse;
use crate::open::{self, Open};
use crate::scope::{self, Read, Told};
use crate::secure;
use crate::text::{Later, Text};
use crate::touch::{self, Pane};
use crate::window::{Did, Window, tells_alone};
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_FAIL, E_INVALIDARG, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::HiDpi::{AreDpiAwarenessContextsEqual, GetWindowDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, GetKeyboardLayout, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MapVirtualKeyW, SendInput, ToUnicodeEx, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL,
    VK_LBUTTON, VK_LWIN, VK_MENU, VK_PACKET, VK_RCONTROL, VK_RMENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_EMPTYCONTEXT, GUID_COMPARTMENT_KEYBOARD_DISABLED, IEnumTfDisplayAttributeInfo, ITfCompartmentMgr,
    ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfContextView, ITfDisplayAttributeInfo,
    ITfDisplayAttributeProvider, ITfDisplayAttributeProvider_Impl, ITfDocumentMgr, ITfKeyEventSink,
    ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfLangBarItemButton, ITfLangBarItemMgr, ITfSource,
    ITfTextInputProcessor_Impl, ITfTextInputProcessorEx, ITfTextInputProcessorEx_Impl, ITfTextLayoutSink,
    ITfTextLayoutSink_Impl, ITfThreadFocusSink, ITfThreadFocusSink_Impl, ITfThreadMgr, ITfThreadMgrEventSink,
    ITfThreadMgrEventSink_Impl, TF_E_NOLAYOUT, TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC,
    TF_PRESERVEDKEY, TF_SD_READONLY, TS_E_READONLY, TfLayoutCode,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GUITHREADINFO, GetAncestor, GetClientRect, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo, IsChild,
    WindowFromPoint,
};
use windows::core::{BOOL, ComObject, GUID, IUnknownImpl, Interface, Ref, Result, implement};
use youmo_desk_ui::clicks::Clicks;
use youmo_desk_ui::keys::{self, Held};
use youmo_desk_ui::page::{on_show, predicts};
use youmo_desk_ui::reply::fit;
use youmo_desk_ui::voice::{END_AGAIN_MS, Talk};
use youmo_win_common::diag;
#[cfg(not(test))]
use youmo_win_common::held_keys;
use youmo_win_common::held_keys::HeldKey;
use youmo_win_common::now_ms;
use youmo_win_common::program::is_terminal;
use youmo_win_common::who;
use youmo_wire::link::{Link, Wait, Welcome};
use youmo_wire::message::{self, Answer, Before, Key, Look, Piece, Reply, Request, Shown};

// a key message, and whether of its release
type Pressed = (WPARAM, LPARAM, bool);

const SAME_KEY_MS: i64 = 100;
// a tap from before this is no wish for the microphone now
const LATE_MS: i32 = 1_000;

// a held key's next message comes sooner, the longest first wait Windows can be set to being a second
const REPEATS_WITHIN: Duration = Duration::from_millis(1_200);

fn kept_id(key: HeldKey) -> GUID {
    const FIRST: GUID = GUID::from_u128(0x6f0c0000_52b1_4f0e_9d0a_6c1b7e2f9a41);
    GUID { data2: key.held as u16, data3: key.vk, ..FIRST }
}

// a key no keyboard has
const NOTHING: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);

// The program saw Alt pressed and nothing since, and would open its menu as Alt is let go.
fn types_nothing() {
    let input = |flags| {
        let ki = KEYBDINPUT { wVk: NOTHING, dwFlags: flags, ..KEYBDINPUT::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
    };
    #[cfg(test)]
    tests::NOTHINGS.fetch_add(1, Ordering::Relaxed);
    if cfg!(not(test)) {
        // SAFETY: whole inputs, with their size.
        unsafe { SendInput(&[input(KEYBD_EVENT_FLAGS(0)), input(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) };
    }
}

// the shortcuts pressed with Alt, as the engine wrote them last
fn held_keys_now() -> Option<Vec<HeldKey>> {
    #[cfg(test)]
    return tests::held_keys();
    #[cfg(not(test))]
    held_keys::read()
}

fn preserved(ask: impl FnOnce() -> Result<()>) -> bool {
    // TSF keeps keys for a text service it activated itself, which a test's is not
    #[cfg(test)]
    return ask().is_ok() || !tests::REFUSED.get();
    #[cfg(not(test))]
    ask().inspect_err(|e| diag::note(|| format!("a shortcut not kept: {e}"))).is_ok()
}

// Turns over at each press of the key, and not at its repeats.
fn toggled(vk: u16) -> bool {
    #[cfg(test)]
    return tests::TOGGLED.with_borrow(|on| on.contains(&vk));
    // SAFETY: a plain call.
    #[cfg(not(test))]
    return unsafe { GetKeyState(vk.into()) } & 1 != 0;
}

// Turns over at each press of the mouse's left button, which may move the cursor.
fn clicks() -> i16 {
    // SAFETY: a plain call.
    unsafe { GetKeyState(VK_LBUTTON.0.into()) & 1 }
}

// Whether the voice key is held, at this moment and not as of the thread's last message, as its release may never come
// here. None: there is none.
fn is_down(voice: i32) -> Option<bool> {
    let key = match voice {
        0xffe4 => VK_RCONTROL,
        _ => return None,
    };
    #[cfg(test)]
    return Some(tests::DOWN.with_borrow(|down| down.contains(&key)));
    // SAFETY: a plain question.
    #[cfg(not(test))]
    Some(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key.0.into()) } < 0)
}

// When the message this thread has now was sent, by the clock of `now_ms`, which goes round in its 32 bits.
fn message_time() -> u32 {
    #[cfg(test)]
    return tests::SENT.get().unwrap_or(now_ms() as u32);
    // SAFETY: a plain question.
    #[cfg(not(test))]
    (unsafe { windows::Win32::UI::WindowsAndMessaging::GetMessageTime() } as u32)
}

// Whether the user is at no program: the screen is locked, or an administrator's prompt is over it, which tell the field
// nothing.
fn is_away() -> bool {
    #[cfg(test)]
    return tests::AWAY.get();
    // SAFETY: a plain question.
    #[cfg(not(test))]
    unsafe { GetForegroundWindow() }.is_invalid()
}

// `shown` for a field that has no words underlined
fn untail(shown: &mut Shown) {
    if let Some(voice) = shown.voice.as_mut().filter(|v| v.spoken) {
        voice.spoken = false;
        shown.preedit.clear();
        shown.preedit_cursor = 0;
    }
}

// Whether `shown` has nothing over `before` but the time to ask again.
fn is_same(before: &Shown, shown: &Shown) -> bool {
    before.voice.is_some()
        && shown.voice.is_some()
        && *shown == Shown { voice: shown.voice.clone(), taken: shown.taken, ..before.clone() }
}

// Whether the mouse is over the window typed in: not over a keyboard on the screen, nor another program.
fn over_program() -> bool {
    #[cfg(test)]
    if let Some(over) = tests::over() {
        return over;
    }
    let mut at = POINT::default();
    // SAFETY: plain questions, and an out parameter.
    unsafe {
        let typed_in = Some(GetFocus()).filter(|w| !w.is_invalid()).unwrap_or_else(|| GetForegroundWindow());
        let root = |w| GetAncestor(w, GA_ROOT);
        GetCursorPos(&mut at).is_ok() && root(WindowFromPoint(at)) == root(typed_in)
    }
}

// a program that took longer to tell the text before the cursor is not asked again for so long
// (a test's machine may be slow itself)
const SLOW: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 10 });
const SLOW_RESTS_MS: i64 = 60_000;
// nor for an hour once it took this long, as nothing ends a read before the program does
const HOLDS: Duration = Duration::from_millis(if cfg!(test) { 2_000 } else { 100 });
const HELD_RESTS_MS: i64 = 3_600_000;
// until when, in the whole program
static HELD: AtomicI64 = AtomicI64::new(0);

// A key waits this long for the last words, and not [youmo_desk_ui::voice::LAST_MS]: a fairly quick computer took 1.15 s,
// and a program is said not to answer only after five.
const LAST_WORDS: Duration = Duration::from_millis(2_000);
// And this long after the engine gave them, for it to hear that they are there: a program may fail to take them each
// time, which looks the same.
const TELLS: Duration = Duration::from_millis(200);

// a sentence the field does not let in is given up after this, as the engine forgets one nobody asks for
const OWED_MS: u64 = 10_000;
const NOTHING_IN: &str = "这个框不让写字，刚才说的没有写上";

// of a field that does not say what it is yet
const UNTOLD: message::Field =
    message::Field { secret: false, private: true, address: false, program: message::Program::Untold, of: 0 };

#[cfg(test)]
pub mod tests;

#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfTextLayoutSink,
    ITfDisplayAttributeProvider,
    Agile = false
)]
pub struct TextService {
    here: Here<State>,
    _alive: Alive,
}

pub struct State {
    on: RefCell<Option<On>>,
    link: RefCell<Option<Link<Dialer>>>,
    // the engine logs times, for measuring
    notes: Cell<bool>,
    // the engine told the mode it has
    greeted: Cell<bool>,
    field: RefCell<Option<Field>>,
    // goes up with each field entered, and is its name to the engine
    entered: Cell<u32>,
    // the program has more rights than the engine
    raised: Cell<bool>,
    // in a word whose letters so far went to the program, as no engine heard them: the rest of it goes there too
    unheard: Cell<bool>,
    // the last key, when it was pressed, and when it was last asked about
    asked: Cell<Option<(Pressed, i64, i64)>>,
    // the key that waited for the last words, and its time: a program may ask about it again
    waited: Cell<Option<(u16, i64)>>,
    // the time of the message of the last key that went down
    pressed_at: Cell<u32>,
    // whether the text before the cursor was read for the key being asked about, and until when it is not read
    was_read: Cell<bool>,
    rests: Cell<i64>,
    // in a word whose letters go to the program, as in 英
    passing: Cell<bool>,
    clicks: Clicks,
    // a terminal: what is before the cursor there is not read
    terminal: Cell<bool>,
    shown: RefCell<Shown>,
    window: RefCell<Option<Rc<Window>>>,
    // the candidates as told to the program, while there are any
    list: RefCell<Option<List>>,
    // where the window was put last, for a field not laid out yet
    at: Cell<RECT>,
    pane: Pane,
    // the shortcuts TSF keeps for this, and the last of them pressed: with its toggle, and when
    kept: RefCell<Vec<HeldKey>>,
    kept_last: Cell<Option<((u16, bool), Instant)>>,
    // Ctrl or Shift was pressed over the Alt held now: the beginning of a shortcut
    alt_joined: Cell<bool>,
    talk: RefCell<Talk>,
    // while the voice key is held
    mouse: RefCell<Option<Mouse>>,
    // the sentence the engine gives that is not in the field yet, and since when
    owed: Cell<Option<((u32, u32), u64)>>,
    // how the window last looked in a talk: an answer with nothing to show has none
    dressed: RefCell<Option<Box<Look>>>,
    // a write session of ours is on
    putting: Cell<bool>,
}

impl Deref for TextService {
    type Target = State;

    fn deref(&self) -> &State {
        &self.here
    }
}

// between Activate and Deactivate
#[derive(Clone)]
struct On {
    manager: ITfThreadMgr,
    client: u32,
    sinks: Vec<u32>,
    mode: ComObject<Mode>,
    ear: Option<Rc<Ear>>,
    open: Option<Open>,
    // let go in Deactivate, as it holds this
    service: ComObject<TextService>,
}

impl Field {
    fn secret(&self) -> bool {
        self.kind.get().is_some_and(|k| k.secret)
    }

    // whether its keys are the engine's: one not read yet may be a password's
    fn ours(&self) -> bool {
        self.kind.get().is_some_and(|k| !k.secret)
    }

    fn told(&self) -> Request {
        Request::Focus { context: Some(self.number), field: self.kind.get().unwrap_or(UNTOLD) }
    }
}

#[derive(Clone)]
struct Field {
    text: Rc<Text>,
    number: u32,
    // None: not known yet
    kind: Rc<Cell<Option<message::Field>>>,
    // the program is to let it be read later
    reading: Rc<Cell<bool>>,
    // hears where its text went on the screen
    layout: Option<u32>,
    // it has said where its text is
    placed: Rc<Cell<bool>>,
}

impl TextService {
    pub fn new() -> TextService {
        let state = State {
            on: RefCell::default(),
            link: RefCell::default(),
            notes: Cell::new(false),
            greeted: Cell::default(),
            field: RefCell::default(),
            entered: Cell::new(0),
            raised: Cell::new(true),
            unheard: Cell::new(false),
            asked: Cell::new(None),
            waited: Cell::default(),
            pressed_at: Cell::new(0),
            was_read: Cell::new(false),
            rests: Cell::new(0),
            passing: Cell::new(false),
            clicks: Clicks::default(),
            terminal: Cell::new(std::env::current_exe().is_ok_and(|e| is_terminal(&e))),
            shown: RefCell::default(),
            window: RefCell::default(),
            list: RefCell::default(),
            at: Cell::default(),
            pane: Pane::default(),
            kept: RefCell::default(),
            kept_last: Cell::default(),
            alt_joined: Cell::default(),
            talk: RefCell::default(),
            mouse: RefCell::default(),
            owed: Cell::default(),
            dressed: RefCell::default(),
            putting: Cell::default(),
        };
        TextService { here: Here::new(state), _alive: Alive::new() }
    }
}

impl State {
    fn client(&self) -> u32 {
        self.on.borrow().as_ref().map_or(0, |on| on.client)
    }

    fn field(&self) -> Option<Field> {
        self.field.borrow().clone()
    }

    // the mode by the clock, and the system's word for it
    fn mode(&self, chinese: bool) {
        self.passing.set(false);
        let on = self.on.borrow().as_ref().map(|on| (on.mode.clone(), on.open.clone()));
        if let Some((mode, open)) = on {
            mode.set(chinese);
            if let Some(open) = open {
                open.set(chinese);
            }
        }
    }

    fn note(&self, text: impl FnOnce() -> String) {
        if self.notes.get() {
            self.tell(Request::Note(text()));
        }
    }

    fn tell(&self, request: Request) {
        let went = {
            let mut link = self.link.borrow_mut();
            let Some(link) = link.as_mut().filter(|l| l.is_up()) else { return };
            link.tell(request);
            !link.is_up()
        };
        // a talk's words wait for the next asking
        if went && !self.spoken() {
            self.finish();
        }
    }

    // whether what is typed is words said
    fn spoken(&self) -> bool {
        self.talk.borrow().spoken()
    }

    // When to ask next how the talk goes, and the mouse watched while the voice key is held.
    fn wait(&self) {
        let (again_ms, key) = {
            let talk = self.talk.borrow();
            (talk.again_ms(), talk.key())
        };
        if let Some(field) = self.field().filter(|_| again_ms.is_none()) {
            field.text.forget();
        }
        if again_ms.is_none() || is_down(key) != Some(true) {
            self.mouse.take();
        } else if self.mouse.borrow().is_none() {
            self.mouse.replace(Mouse::watch());
        }
        let ear = self.on.borrow().as_ref().and_then(|on| on.ear.clone());
        if let Some(ear) = ear {
            ear.ticks(again_ms);
        }
    }

    // Whether the mouse did something since the voice key went down, which the next asking tells.
    fn moused(&self) -> bool {
        let did = self.mouse.borrow().as_ref().map(Mouse::did).unwrap_or_default();
        let mut talk = self.talk.borrow_mut();
        if did.clicked {
            talk.clicked();
        }
        if did.wheeled {
            talk.wheeled();
        }
        did.clicked || did.wheeled
    }

    // The field has none of the talk's words underlined, or none any more: none is left there as text later.
    fn unsaid(&self) {
        untail(&mut self.shown.borrow_mut());
        self.talk.borrow_mut().unsaid();
    }

    // Words said for good that went into `text`, no more to be given; whether the ones after them are due there now.
    fn landed(&self, text: &Rc<Text>) -> bool {
        let here = self.field().is_some_and(|f| Rc::ptr_eq(&f.text, text));
        let Some(piece) = text.landed().filter(|_| here) else { return false };
        let mut talk = self.talk.borrow_mut();
        talk.put(&piece, &mut self.shown.borrow_mut());
        if talk.spoken() {
            // what was to be committed went in with it
            text.add(&Shown { commit: String::new(), ..self.shown.borrow().clone() }, true);
        }
        talk.spoken()
    }

    fn composing(&self) -> bool {
        self.field().is_some_and(|f| f.text.composing())
    }

    fn window(&self) -> Option<Rc<Window>> {
        self.window.borrow().clone()
    }

    // The key, and whether the candidates are ours to show and not on show: the program draws them where the list is
    // its own, and ours may be off screen, scrolled out of sight or not placed yet.
    fn as_seen(&self, key: Key) -> Key {
        let ours = self.list.borrow().as_ref().is_none_or(|l| l.ours());
        Key { unseen: ours && !self.window().is_some_and(|w| w.visible()), ..key }
    }

    // Asks the engine; None: it did not answer, and the key is the program's.
    fn ask(&self, request: Request) -> Option<Reply> {
        self.meet(matches!(request, Request::Voice(_)), matches!(request, Request::Focus { .. }));
        self.call(request)
    }

    // Greets an engine that is new, before a request is made of what is typed: what was typed or said to another stays in
    // the field, and that counts. `asks_on`: the request is an asking how a talk goes; `focuses`: it tells of the field.
    fn meet(&self, asks_on: bool, focuses: bool) {
        let (up, welcome) = {
            let mut link = self.link.borrow_mut();
            let Some(link) = link.as_mut() else { return };
            let welcome = link.settle();
            (link.is_up(), welcome)
        };
        // another engine, or none, knows nothing of what is typed here; for words said it is another asking that decides
        let spoken = self.spoken();
        if (!up && !asks_on || welcome.is_some() && !spoken) && self.composing() {
            self.finish();
        }
        if let Some(Welcome { chinese, notes, .. }) = welcome {
            self.notes.set(notes);
            self.greeted.set(true);
            self.mode(chinese);
            self.note(|| format!("hello from {}", program()));
            // it may have greeted long ago, and the mode changed since in another program
            let field = self.field().filter(|_| !focuses);
            // the talk goes on over a new connection, but not in another engine
            if !field.is_some_and(|f| self.focused(&f)) && spoken {
                self.finish();
            }
        }
    }

    fn call(&self, request: Request) -> Option<Reply> {
        self.call_in(request, self.wait_from_now()?)
    }

    // None: there is no engine.
    fn wait_from_now(&self) -> Option<Wait> {
        self.link.borrow().as_ref().map(Link::wait_from_now)
    }

    fn call_in(&self, request: Request, wait: Wait) -> Option<Reply> {
        let what = match request {
            Request::WouldTake { .. } => "would_take",
            Request::Key { .. } => "key",
            _ => "other",
        };
        let asks_on = matches!(request, Request::Voice(_));
        let start = Instant::now();
        let reply = {
            let mut link = self.link.borrow_mut();
            let link = link.as_mut().filter(|l| l.is_up())?;
            link.call_in(request, wait)
        };
        let took = start.elapsed().as_micros();
        match &reply {
            // it was there until now
            None if !asks_on => self.finish(),
            None => {}
            Some(r) => self.note(|| format!("{what} {took} us, engine {}", r.engine_us)),
        }
        reply
    }

    // whether the engine knows of a talk there
    fn focused(&self, field: &Field) -> bool {
        let Some(Reply { answer: Answer::Shown(shown), .. }) = self.call(field.told()) else { return false };
        self.mode(shown.chinese);
        shown.voice.is_some()
    }

    // When a key was pressed or let go. Not its message's time, which in programs that read keys another way is an
    // earlier message's; asked about and then given, it is one key.
    fn time_of(&self, key: Pressed) -> i64 {
        let now = now_ms() as i64;
        let same = self.asked.get().filter(|(k, _, last)| *k == key && now - last < SAME_KEY_MS);
        if same.is_none() {
            self.was_read.set(false);
        }
        let time = same.map_or(now, |(_, at, _)| at);
        self.asked.set(Some((key, time, now)));
        time
    }

    // Whether the key now let go was so long ago, in a program that hung since: nobody waits for a microphone then. In a
    // program that reads keys another way the time is an earlier message's, the same at the press as now.
    fn is_late(&self) -> bool {
        let at = message_time();
        at != self.pressed_at.get() && (now_ms() as u32).wrapping_sub(at) as i32 > LATE_MS
    }

    // the engine may have taken longer over the question than two presses of a key are apart
    fn was_asked(&self) {
        self.asked.set(self.asked.get().map(|(key, at, _)| (key, at, now_ms() as i64)));
    }

    // Whether the text before the cursor is to be read for `key`: once, as it may begin a word.
    fn reads_before(&self, key: &Key, ours: bool) -> bool {
        let now = now_ms() as i64;
        let reads = (keys::is_letter(key) || ours && keys::may_be_shortcut(key))
            && !self.terminal.get()
            // what an administrator's program holds is not for the engine, an ordinary one
            && !self.raised.get()
            && now >= HELD.load(Ordering::Relaxed)
            && !self.unheard.get()
            && !self.passing.get()
            && now >= self.rests.get()
            && !self.was_read.get()
            && self.link.borrow().as_ref().is_some_and(Link::is_up);
        if reads {
            self.was_read.set(true);
        }
        reads
    }

    fn passes(&self, letter: bool) {
        self.passing.set(letter);
    }

    fn finish(&self) {
        if let Some(field) = self.field() {
            self.unheard.set(self.unheard.get() || field.text.composing() && !self.spoken());
            self.leave(&field.text);
        }
    }

    // Ends the composition as the letters typed, or the words said.
    fn leave(&self, text: &Rc<Text>) {
        self.shown.take();
        self.hide();
        self.talk.borrow_mut().tail_left();
        self.unsaid();
        if text.composing() || text.owes() {
            text.leave();
            // at once where the program allows it, so that it is over before the key goes in
            self.put(text);
        }
    }

    fn hide(&self) {
        self.hide_window();
        let list = self.list.take();
        if let Some(list) = list {
            list.end();
        }
    }

    fn hide_window(&self) {
        if let Some(w) = self.window() {
            w.hide();
        }
    }

    pub fn window_visible(&self) -> bool {
        self.window().is_some_and(|w| w.visible())
    }

    // Tells the program of the candidates; whether our window is to show them.
    fn list(&self, text: &Text, shown: &Shown) -> bool {
        let before = self.list.borrow().clone();
        if let Some(list) = before {
            list.update(shown.clone());
            return list.ours();
        }
        let Some(on) = self.on.borrow().clone() else { return true };
        let begun = List::begin(&on.manager, on.service, (&text.context, on.client), shown.clone());
        let Ok(list) = begun else { return true };
        let ours = list.ours();
        self.list.replace(Some(list));
        ours
    }

    // Puts what is due into the field; false: it never goes in.
    fn put(&self, text: &Rc<Text>) -> bool {
        let Some(sink) = self.on.borrow().as_ref().map(|on| on.service.clone()) else { return false };
        let late = Rc::new(Cell::new(false));
        let change = |later: Option<Later>| {
            let (sink, text, late) = (sink.clone(), text.clone(), late.clone());
            move |cookie| {
                drop(later);
                let _putting = Putting::new(&sink);
                let here = || sink.field().is_some_and(|f| Rc::ptr_eq(&f.text, &text));
                // SAFETY: in the edit session.
                let secret = unsafe { scope::is_secret(&text.context, cookie) };
                if secret && here() {
                    text.only_typed();
                    text.leave();
                } else if secret {
                    // a browser's context answers for the field the user is in now, and this was typed in another
                    text.stop();
                }
                let due = diag::ON.then(|| text.state());
                // SAFETY: as above.
                let mut put = unsafe { text.write(cookie, &sink.to_interface()) };
                diag::note(|| {
                    format!("written, late {}, here {}: {due:?}; then {}, {put:?}", late.get(), here(), text.state())
                });
                // the next key reads what the field is now, and the rest is done then
                if secret && here() {
                    sink.shown.take();
                    sink.hide();
                    return put;
                }
                if sink.landed(&text) {
                    // SAFETY: as above.
                    put = put.and(unsafe { text.write(cookie, &sink.to_interface()) });
                }
                if text.lost() && here() {
                    sink.talk.borrow_mut().tail_left();
                    sink.unsaid();
                }
                if put.is_err() && late.get() && text.refuses() && here() && sink.spoken() {
                    text.drop_due();
                    sink.unsaid();
                } else if put.is_err() && late.get() && text.refuses() {
                    // the keys were taken long since: their letters go in as they are
                    text.leave();
                    // SAFETY: as above.
                    let _ = unsafe { text.write(cookie, &sink.to_interface()) };
                    if let Some(field) = sink.field().filter(|f| Rc::ptr_eq(&f.text, &text)) {
                        sink.abandon(&field);
                    }
                }
                put?;
                sink.show(&text, cookie);
                Ok(())
            }
        };
        let ask = |how, later| edit(&text.context, self.client(), TF_ES_READWRITE | how, change(later));
        let edited = match ask(TF_ES_SYNC, None) {
            Edited::Refused(why) if why != TS_E_READONLY => match text.later() {
                Some(later) => ask(TF_ES_ASYNCDONTCARE, Some(later)),
                None => Edited::Later,
            },
            edited => edited,
        };
        match edited {
            Edited::Now(Ok(())) => true,
            Edited::Later => {
                late.set(true);
                true
            }
            Edited::Now(Err(_)) => {
                self.hide();
                !text.refuses()
            }
            Edited::Refused(_) => false,
        }
    }
}

// While a write session is on. A program may run its messages in one, and a tick there would have the engine give the
// sentence again that is just going in.
struct Putting(ComObject<TextService>, bool);

impl Putting {
    fn new(service: &ComObject<TextService>) -> Putting {
        Putting(service.clone(), service.putting.replace(true))
    }
}

impl Drop for Putting {
    fn drop(&mut self) {
        self.0.putting.set(self.1);
    }
}

// which of the sentences of a talk it has
fn said(shown: &Shown) -> Option<(u32, u32)> {
    shown.voice.as_ref().and_then(|v| v.piece.as_ref()).map(|p| (p.talk, p.number))
}

// Whether the field takes text from a keyboard at all. Not asked whether the keyboard is open: closed is 英, whose keys
// the engine has to hear too.
fn takes_keys(context: &ITfContext) -> bool {
    // SAFETY: a plain read.
    let read_only = unsafe { context.GetStatus() }.is_ok_and(|s| s.dwDynamicFlags & TF_SD_READONLY != 0);
    // SAFETY: plain reads of the field's compartments.
    let set = |id: &GUID| unsafe {
        let value = || context.cast::<ITfCompartmentMgr>()?.GetCompartment(id)?.GetValue();
        value().is_ok_and(|v| i32::try_from(&v).unwrap_or(0) != 0)
    };
    !read_only && !set(&GUID_COMPARTMENT_KEYBOARD_DISABLED) && !set(&GUID_COMPARTMENT_EMPTYCONTEXT)
}

// the window `window` is in, where that has the same idea of pixels
fn top(window: HWND) -> HWND {
    // SAFETY: plain questions.
    unsafe {
        let root = GetAncestor(window, GA_ROOT);
        let context = |w| GetWindowDpiAwarenessContext(w);
        let same = !root.is_invalid() && AreDpiAwarenessContextsEqual(context(root), context(window)).as_bool();
        if same { root } else { window }
    }
}

// Where typing goes on as the program's window has it, for a field that does not say: its caret, or else the field
// itself where that is one line, or else the corner of what may be the whole program.
fn guessed(window: Option<HWND>) -> Option<RECT> {
    const LINE_MOST: i32 = 64;
    let placed = |of: HWND, at: RECT| {
        let mut corners = [POINT { x: at.left, y: at.top }, POINT { x: at.right, y: at.bottom }];
        for corner in &mut corners {
            // SAFETY: an out parameter; a window that is gone is refused.
            unsafe { ClientToScreen(of, corner) }.ok().ok()?;
        }
        Some(RECT { left: corners[0].x, top: corners[0].y, right: corners[1].x, bottom: corners[1].y })
    };
    // SAFETY: the thread's own windows; the structure carries its size, the others are out parameters.
    unsafe {
        let mut thread = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let caret =
            GetGUIThreadInfo(GetCurrentThreadId(), &mut thread).ok().map(|()| (thread.hwndCaret, thread.rcCaret));
        let caret =
            caret.filter(|(of, at)| at.bottom > at.top && window.is_none_or(|w| *of == w || IsChild(w, *of).as_bool()));
        caret.and_then(|(of, at)| placed(of, at)).or_else(|| {
            let (window, mut client) = (window?, RECT::default());
            GetClientRect(window, &mut client).ok()?;
            if client.bottom - client.top > LINE_MOST {
                client = RECT { right: client.left + 1, bottom: client.top + 1, ..client };
            }
            placed(window, client)
        })
    }
}

fn program() -> String {
    let exe = std::env::current_exe().ok();
    exe.and_then(|e| Some(e.file_name()?.to_string_lossy().into_owned())).unwrap_or_default()
}

fn key_of(w: WPARAM, l: LPARAM, up: bool, time_ms: i64) -> Option<Key> {
    if w.0 == usize::from(NOTHING.0) {
        return None;
    }
    // SAFETY: the thread's own keyboard state, as of the message it is handling.
    let held = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
    let (key, (shift, ctrl, alt)) = (w.0 as u16, (held(VK_SHIFT.0), held(VK_CONTROL.0), held(VK_MENU.0)));
    let mut state = Held { shift, ctrl, alt, windows: held(VK_LWIN.0) || held(VK_RWIN.0) };
    let (mut typed, mut alt_gr) = (None, false);
    if keys::is_typing(key) {
        let scan = (l.0 >> 16 & 0xff) as u32;
        // the right Alt of some layouts, which is Ctrl and Alt together, is for more characters
        let third = (ctrl && held(VK_RMENU.0)).then(|| on_layout(key, scan, shift, true)).flatten();
        alt_gr = third.is_some();
        if alt_gr {
            (state.ctrl, state.alt) = (false, false);
        }
        typed = third.or_else(|| on_layout(key, scan, shift, false));
    }
    let (sym, states) = keys::read(key, l.0 & 1 << 24 != 0, up, state, typed)?;
    Some(Key { sym, states, up, repeat: !up && l.0 & 1 << 30 != 0, time_ms, vk: key, unseen: false, alt_gr })
}

// The character the keyboard's layout has on `key`.
fn on_layout(key: u16, scan: u32, shift: bool, third: bool) -> Option<char> {
    const CHANGES_NOTHING: u32 = 1 << 2;
    let (mut state, mut typed) = ([0; 256], [0; 8]);
    for held in [(shift, VK_SHIFT), (third, VK_CONTROL), (third, VK_MENU)].into_iter().filter(|h| h.0) {
        state[usize::from(held.1.0)] = 0x80;
    }
    // SAFETY: the thread's own keyboard; buffers with their lengths. The lock is the lowest bit.
    let length = unsafe {
        state[usize::from(VK_CAPITAL.0)] = (GetKeyState(VK_CAPITAL.0.into()) & 1) as u8;
        ToUnicodeEx(key.into(), scan, &state, &mut typed, CHANGES_NOTHING, Some(GetKeyboardLayout(0)))
    };
    // fewer than none: an accent
    let typed = String::from_utf16(typed.get(..usize::try_from(length).ok()?)?).ok()?;
    let mut typed = typed.chars().filter(|c| !c.is_control());
    typed.next().filter(|_| typed.next().is_none())
}

impl TextService_Impl {
    // The field of `context`, entered if it was another, and whether it was.
    fn enter(&self, context: Option<&ITfContext>) -> (Option<Field>, bool) {
        let before = self.field();
        if before.as_ref().map(|f| &f.text.context) == context {
            return (before, false);
        }
        if let Some(f) = before {
            diag::note(|| format!("field {} left: {}, spoken {}", f.number, f.text.state(), self.spoken()));
            self.leave(&f.text);
            if let (Some(cookie), Ok(source)) = (f.layout, f.text.context.cast::<ITfSource>()) {
                // SAFETY: the cookie this source gave.
                let _ = unsafe { source.UnadviseSink(cookie) };
            }
        }
        self.unheard.set(false);
        self.passing.set(false);
        let number = self.entered.get().wrapping_add(1);
        self.entered.set(number);
        self.talk.borrow_mut().enter(number);
        self.wait();
        let field = context.map(|context| {
            let sink: ITfTextLayoutSink = self.to_interface();
            // SAFETY: the sink is let go when the field is left.
            let layout =
                context.cast::<ITfSource>().and_then(|s| unsafe { s.AdviseSink(&ITfTextLayoutSink::IID, &sink) }).ok();
            Field {
                text: Rc::new(Text::new(context.clone())),
                number,
                kind: Rc::default(),
                reading: Rc::default(),
                layout,
                placed: Rc::default(),
            }
        });
        self.field.replace(field.clone());
        (field, true)
    }

    // `again`: the engine is told of the field, and tells the mode, even where it was this one before.
    fn focus(&self, context: Option<&ITfContext>, again: bool) {
        let (field, entered) = self.enter(context);
        if !entered && !again {
            return;
        }
        // the user may have set another since
        if let Some(keys) = held_keys_now().filter(|_| field.is_some()) {
            self.keep_keys(keys);
        }
        if let Some(field) = &field {
            self.read_kind(field, None);
        }
        self.told_of(
            field.map_or(Request::Focus { context: None, field: message::Field::default() }, |field| field.told()),
        );
    }

    // `focus`: of the field typed in now
    fn told_of(&self, focus: Request) {
        self.note(|| format!("{} {focus:?}", program()));
        if let Some(Reply { answer: Answer::Shown(shown), .. }) = self.ask(focus) {
            self.mode(shown.chinese);
        }
    }

    // Reads what the field is, now or as soon as the program lets it be; whether that is another kind than before.
    fn read_kind(&self, field: &Field, before: Option<Told>) -> bool {
        let was = field.kind.get();
        match scope::read(&field.text.context, self.client(), before) {
            Read::Is(kind) => field.kind.set(Some(kind)),
            // what it was still holds; with nothing known it is typed in, and teaches nothing
            Read::Failed => field.kind.set(was.or(Some(UNTOLD))),
            Read::Refused => {
                if !field.reading.replace(true) {
                    let (service, of) = (self.to_object(), field.clone());
                    let read = scope::read_later(&field.text.context, self.client(), move |kind| {
                        of.reading.set(false);
                        let before = of.kind.get();
                        of.kind.set(kind.or(before).or(Some(UNTOLD)));
                        let here = service.field().is_some_and(|f| Rc::ptr_eq(&f.kind, &of.kind));
                        if here && of.kind.get() != before {
                            service.turned_into(&of);
                        }
                    });
                    if !read {
                        field.reading.set(false);
                    }
                }
                return false;
            }
        }
        field.kind.get() != was
    }

    // The field is of another kind from now on: what is typed in it stays as its letters, and nothing is on show over it.
    // Of what was still to go in only what was typed goes into a password.
    fn turned_into(&self, field: &Field) {
        diag::note(|| format!("another kind of field: {}", field.text.state()));
        if field.secret() {
            field.text.only_typed();
        }
        self.finish();
        if field.secret() {
            self.unheard.set(false);
            self.talk.borrow_mut().enter(field.number);
            self.wait();
        }
        self.told_of(field.told());
    }

    // The field a key is for, the engine told of it first. None: one whose keys are the program's, and then nothing of
    // ours stays over it. `ours`: the engine has said that it takes it.
    fn typed_in(&self, context: &ITfContext, key: &Key, ours: bool) -> Option<Field> {
        let takes = takes_keys(context);
        if takes {
            self.focus(Some(context), false);
            // before each key that may start a code: a browser has one context for many fields, private windows' among them
            if let Some(field) = self.field().filter(|f| !key.up && !f.text.composing()) {
                let clicked = self.clicks.moved(clicks(), over_program);
                if clicked {
                    self.passing.set(false);
                }
                let before = self.reads_before(key, ours).then(Told::default);
                if self.read_kind(&field, before.clone()) {
                    self.turned_into(&field);
                }
                if clicked && field.ours() {
                    self.moved(&field);
                }
                if let Some((text, took)) = before.and_then(|b| b.take()) {
                    self.stands_before(&field, text, took);
                }
            }
        }
        let field = self.field().filter(|_| takes);
        if field.as_ref().is_some_and(|f| f.kind.get().is_none()) {
            self.not_heard(key);
        }
        let ours = field.filter(Field::ours);
        if ours.is_none() {
            self.give_up();
        }
        ours
    }

    // The cursor may be elsewhere after a click, which nothing else tells of where the text is not read: what is typed next
    // is another word.
    fn moved(&self, field: &Field) {
        if self.shown.borrow().candidates.is_empty() {
            self.tell(Request::Seen { context: field.number, key: keys::NAMELESS });
        } else {
            self.give_up();
        }
    }

    // not waited for
    fn stands_before(&self, field: &Field, text: Option<Before>, took: Duration) {
        if took > HOLDS {
            HELD.store(now_ms() as i64 + HELD_RESTS_MS, Ordering::Relaxed);
        } else if took > SLOW {
            self.rests.set(now_ms() as i64 + SLOW_RESTS_MS);
        }
        self.note(|| format!("text before {} us", took.as_micros()));
        if let Some(text) = text {
            self.tell(Request::Before { context: field.number, text });
        }
    }

    // An answer put into the field, and the window under it. False: the field lets nothing in, and the engine has
    // forgotten what was typed there.
    fn apply(&self, shown: Shown) -> bool {
        self.takes(shown) || {
            if let Some(field) = self.field() {
                field.text.drop_due();
                self.unsaid();
                self.abandon(&field);
            }
            false
        }
    }

    // The same, but what the field did not let in is due there still.
    fn takes(&self, shown: Shown) -> bool {
        let mut shown = fit(shown, self.raised.get());
        let field = self.field();
        if shown.voice.is_some() && shown.look.is_some() {
            self.dressed.replace(shown.look.clone());
        }
        if let Some(field) = &field {
            if self.talk.borrow().again_ms().is_none() {
                field.text.tries_again();
            } else if field.text.refuses() {
                untail(&mut shown);
            }
        }
        // while an edit is on, the one it puts in may not be told of yet
        let piece = self.talk.borrow_mut().heard(&mut shown).filter(|_| !self.putting.get());
        self.wait();
        if let (Some(field), Some(piece)) = (&field, &piece) {
            // not with a key's answer, whose letters are to go in
            if self.is_owed(piece) && !shown.taken && shown.commit.is_empty() {
                self.gives_up(field, piece);
                return true;
            }
        } else {
            self.owed.take();
        }
        // ten times a second for as long as a talk lasts
        if is_same(&self.shown.borrow(), &shown) && piece.is_none() && field.as_ref().is_some_and(|f| f.text.settled())
        {
            return true;
        }
        self.mode(shown.chinese);
        let Some(field) = field else { return true };
        if let Some(piece) = &piece {
            field.text.add_piece(piece);
        }
        field.text.add(&shown, self.spoken());
        let shows = on_show(&shown);
        self.shown.replace(shown);
        if !shows {
            // now, whenever the program lets the rest in
            self.hide();
        }
        if field.text.settled() {
            // one that cannot be placed at all would stay with what it had
            if shows && !self.place(&field.text) {
                self.hide();
            }
            return true;
        }
        self.put(&field.text)
    }

    // A key has the sentence there was first of all, and the words after it are to go in ahead of the key as well, all in
    // the key's own `wait`.
    fn rest_of(&self, mut piece: Option<(u32, u32)>, wait: Wait) {
        for _ in 0..3 {
            if piece.is_none() || !self.link.borrow().as_ref().is_some_and(|l| l.has_time(wait)) {
                return;
            }
            let down = is_down(self.talk.borrow().key());
            self.speak_in(down, Some(wait));
            let next = said(&self.shown.borrow());
            piece = next.filter(|_| next != piece);
        }
    }

    // Whether the field has not let in `piece` for so long that it never will.
    fn is_owed(&self, piece: &Piece) -> bool {
        let (name, now) = ((piece.talk, piece.number), now_ms());
        let since = self.owed.get().filter(|o| o.0 == name).map_or(now, |o| o.1);
        self.owed.set(Some((name, since)));
        now.saturating_sub(since) >= OWED_MS
    }

    // No more is asked of the talk, which closes the microphone and has the engine forget it. The words underlined for
    // `piece` stay, so it is never to come again; where there are none the user is told that nothing went in.
    fn gives_up(&self, field: &Field, piece: &Piece) {
        self.owed.take();
        let (before, stays) = (self.shown.take(), field.text.has_words());
        self.hide();
        {
            let mut talk = self.talk.borrow_mut();
            talk.put(piece, &mut Shown::default());
            talk.enter(field.number);
        }
        self.wait();
        field.text.stop();
        if stays {
            if !field.text.settled() {
                self.put(&field.text);
            }
            return;
        }
        let (chinese, look) = (before.chinese, before.look.or_else(|| self.dressed.take()));
        self.shown.replace(Shown { chinese, look, tip: NOTHING_IN.to_owned(), ..Shown::default() });
        if !self.place(&field.text) {
            self.hide();
            self.shown.replace(Shown { chinese, ..Shown::default() });
        }
    }

    // How the talk goes: asked again and again while there is one, and at once where the mouse did something.
    fn speak(&self) {
        // before all else: let go from here on, its release is a message of its own that comes after this
        let down = is_down(self.talk.borrow().key());
        self.speak_with(down);
    }

    // `down`: whether the voice key is
    fn speak_with(&self, down: Option<bool>) {
        self.speak_in(down, None);
    }

    // `wait`: what is left of a key's. Whether the engine answered.
    fn speak_in(&self, down: Option<bool>, wait: Option<Wait>) -> bool {
        if self.putting.get() {
            return false;
        }
        let Some(field) = self.field().filter(|_| self.talk.borrow().again_ms().is_some()) else {
            self.wait();
            return false;
        };
        // not asked after, the microphone closes within a second
        if is_away() {
            self.unanswered(&field);
            return false;
        }
        // it may have become one that cannot be typed in, or a password's, since
        if !takes_keys(&field.text.context) {
            self.focus(None, false);
            return false;
        }
        if self.read_kind(&field, None) {
            self.turned_into(&field);
        }
        let Some(kind) = field.kind.get().filter(|_| field.ours()) else {
            self.wait();
            return false;
        };
        self.meet(true, false);
        self.moused();
        let ask = self.talk.borrow_mut().ask(kind, down);
        let answer = wait.or_else(|| self.wait_from_now()).and_then(|w| self.call_in(Request::Voice(ask), w));
        if let Some(Reply { answer: Answer::Shown(shown), .. }) = answer {
            // where it allows no composition, what is said for good goes in all the same
            if !self.takes(shown) && field.text.refuses() {
                field.text.drop_due();
                self.unsaid();
                self.place(&field.text);
            }
            return true;
        }
        self.unanswered(&field);
        false
    }

    // The last words said go in ahead of the key that ends their talk. The program stands still meanwhile, so its next
    // keys come after this one. Of a talk that is over the engine may still have to hear that its words are there, or it
    // claims the key for them. Whether there was a wait, by which the key is of a later time.
    fn hear_out(&self, context: &ITfContext, key: &mut Key, up: bool) -> bool {
        const ESCAPE: i32 = 0xff1b;
        let ends = |talk: &Talk| if talk.lasts() { key.sym != ESCAPE } else { talk.owes() };
        if up || key.repeat || key.sym == self.talk.borrow().key() || !ends(&self.talk.borrow()) {
            return false;
        }
        let Some(field) = self.field().filter(|f| f.text.context == *context) else { return false };
        if self.waited.get() == Some((key.vk, key.time_ms)) {
            return false;
        }
        self.talk.borrow_mut().end();
        let since = Instant::now();
        // since when the engine has given the last words
        let mut given = None;
        loop {
            let late = if self.talk.borrow().lasts() {
                since.elapsed() >= LAST_WORDS
            } else {
                given.get_or_insert_with(Instant::now).elapsed() >= TELLS
            };
            if late {
                break;
            }
            let down = is_down(self.talk.borrow().key());
            if !self.speak_in(down, None) {
                break;
            }
            let (lasts, owes) = (self.talk.borrow().lasts(), self.talk.borrow().owes());
            // a sentence the program puts off or refuses goes in no sooner for waiting
            if !lasts && !(owes && field.text.settled()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(END_AGAIN_MS));
        }
        // its release is timed after the wait too, and a Shift tapped is still a tap
        key.time_ms = now_ms() as i64;
        self.asked.set(self.asked.get().map(|(pressed, _, last)| (pressed, key.time_ms, last)));
        self.waited.set(Some((key.vk, key.time_ms)));
        true
    }

    // Nothing is known of the talk now: its words stay underlined for a while, and then as text.
    fn unanswered(&self, field: &Field) {
        let spoken = self.spoken();
        let stays = self.talk.borrow_mut().missed(now_ms());
        match (stays, spoken) {
            (true, _) => {}
            (_, true) => self.leave(&field.text),
            _ => self.finish(),
        }
        self.wait();
    }

    // what is typed goes to nobody
    fn abandon(&self, field: &Field) {
        self.shown.take();
        self.hide();
        self.ask(Request::Reset { context: field.number });
    }

    // The window moved to where the composition is now; false: the program never lets it be read.
    fn place(&self, text: &Rc<Text>) -> bool {
        let Some(service) = self.on.borrow().as_ref().map(|on| on.service.clone()) else { return false };
        let (context, text) = (text.context.clone(), text.clone());
        let how = TF_ES_READ | TF_ES_ASYNCDONTCARE;
        let edited = edit(&context, self.client(), how, move |cookie| {
            service.show(&text, cookie);
            Ok(())
        });
        !matches!(edited, Edited::Refused(_))
    }

    pub fn place_again(&self) {
        if let Some(field) = self.field() {
            self.place(&field.text);
        }
    }

    // in an edit session
    fn show(&self, text: &Rc<Text>, cookie: u32) {
        if self.field().is_none_or(|f| !Rc::ptr_eq(&f.text, text)) {
            return;
        }
        // the composition stays typed where the window cannot be
        if let Err(e) = self.show_window(text, cookie) {
            self.hide();
            self.note(|| format!("no window in {}: {:08x}", program(), e.code().0));
        }
    }

    fn show_window(&self, text: &Text, cookie: u32) -> Result<()> {
        let shown = self.shown.borrow().clone();
        if !on_show(&shown) {
            self.hide();
            return Ok(());
        }
        let range = match text.composition() {
            // SAFETY: in the caller's edit session.
            Some(composition) => Some(unsafe { composition.GetRange()? }),
            // the words that may follow, or a notice: where typing goes on
            // SAFETY: as above.
            None => unsafe { scope::selected(&text.context, cookie)? },
        };
        let Some(range) = range else {
            self.hide();
            return Ok(());
        };
        if !self.list(text, &shown) {
            self.hide_window();
            return Ok(());
        }
        let mut at = RECT::default();
        // SAFETY: in the caller's edit session; out parameters.
        let (laid_out, owner) = unsafe {
            let view = text.context.GetActiveView()?;
            let mut clipped = BOOL::default();
            let laid_out = view.GetTextExt(cookie, &range, &mut at, &mut clipped);
            let owner = view.GetWnd().ok().filter(|w| !w.is_invalid());
            (laid_out, owner.or_else(|| Some(GetFocus()).filter(|w| !w.is_invalid())))
        };
        // one window for all of a program's window's fields
        let top = owner.map(top);
        match laid_out {
            // OnLayoutChange comes once it is; until then it stays where the last key had it
            Err(e) if e.code() == TF_E_NOLAYOUT => match self.window() {
                Some(w) if w.of(top) && w.visible() => at = self.at.get(),
                _ => {
                    self.hide_window();
                    return Ok(());
                }
            },
            Ok(()) if at != RECT::default() => {
                if let Some(field) = self.field() {
                    field.placed.set(true);
                }
            }
            // scrolled out of sight
            Ok(()) if self.field().is_some_and(|f| f.placed.get()) => {
                self.hide_window();
                return Ok(());
            }
            none => at = guessed(owner).ok_or_else(|| none.err().unwrap_or(E_FAIL.into()))?,
        }
        let window = match self.window().filter(|w| w.of(top)) {
            Some(window) => window,
            None => {
                let window = Rc::new(self.make_window(top)?);
                let before = self.window.replace(Some(window.clone()));
                drop(before);
                window
            }
        };
        self.at.set(at);
        if !window.visible() {
            self.pane.ask(window.hwnd());
        }
        let painted = window.painted();
        window.show(&shown, &at, self.pane.place())?;
        if let Some((measured, painted)) = painted {
            self.note(|| format!("window {painted} us, layout {measured}"));
        }
        if let Some(f) = window.first_use() {
            let program = program();
            self.note(|| {
                format!(
                    "{program} first window: factories {} us, text {} us, paint {} us",
                    f.factories, f.measured, f.painted
                )
            });
        }
        Ok(())
    }

    fn make_window(&self, owner: Option<HWND>) -> Result<Window> {
        // the window goes in Deactivate, so this holds nothing for good
        let service = self.to_object();
        Window::new(owner, move |did| service.did(did))
    }

    fn did(&self, did: Did) {
        if matches!(did, Did::Pressed) {
            return self.clicks.ours(clicks());
        }
        if matches!(did, Did::Told) {
            // on its way as words came up
            if !tells_alone(&self.shown.borrow()) {
                return;
            }
            self.shown.take();
            return self.hide();
        }
        let Some(context) = self.field().map(|f| f.number) else { return };
        if matches!(did, Did::Picked { .. }) {
            engine::may_open();
        }
        let request = match did {
            Did::Picked { page, index } => Request::Pick { context, page, index },
            Did::Held { page, index } => Request::Hold { context, page, index },
            Did::Chose { page, row } => Request::Choose { context, page, row },
            Did::Turned { next } => {
                let shown = self.shown.borrow();
                if shown.card.is_some() || !(if next { shown.has_next } else { shown.has_previous }) {
                    return;
                }
                Request::Turn { context, page: shown.page, next }
            }
            Did::Shut { page } => Request::Choose { context, page, row: u32::MAX },
            Did::Moved => return self.place_again(),
            Did::Told | Did::Pressed => return,
        };
        if let Some(Reply { answer: Answer::Shown(shown), .. }) = self.ask(request) {
            self.apply(shown);
        }
    }

    pub fn pick(&self, index: u32) {
        let (page, Some(field)) = (self.shown.borrow().page, self.field()) else { return };
        if let Some(Reply { answer: Answer::Shown(shown), .. }) =
            self.ask(Request::Pick { context: field.number, page, index })
        {
            self.apply(shown);
        }
    }

    fn pressed(&self, what: mode::Pressed) {
        match what {
            mode::Pressed::Turned => self.toggle(),
            mode::Pressed::Menu(at, area) => self.menu(at, area),
        }
    }

    // the menu of the mode by the clock
    fn menu(&self, at: POINT, area: Option<RECT>) {
        let Some(Reply { answer: Answer::Menu(lines), .. }) = self.ask(Request::Menu) else { return };
        // SAFETY: a plain question.
        let owner = Some(unsafe { GetFocus() }).filter(|w| !w.is_invalid());
        let _ = menu::choose(owner, at, area, &lines, |chosen| {
            let Some(id) = lines.get(chosen).map(|l| l.id.clone()) else { return };
            let context = self.field().filter(|f| !f.secret()).map(|f| f.number);
            engine::may_open();
            if let Some(Reply { answer: Answer::Shown(shown), .. }) = self.ask(Request::MenuPick { context, id }) {
                self.apply(shown);
            }
        });
    }

    // the mode by the clock was clicked
    fn toggle(&self) {
        let chinese = self.on.borrow().as_ref().is_some_and(|on| on.mode.chinese());
        self.turn(!chinese);
    }

    // The system's switch was turned, here or by a program. Windows turns that of a new thread off by itself before anything
    // there has the focus, as a file dialog's: so one says something of the user only in a field, with the mode shown the
    // engine's. The field that comes next puts it right.
    fn turned(&self) {
        let Some((open, shown)) = self.on.borrow().as_ref().and_then(|on| Some((on.open.clone()?, on.mode.chinese())))
        else {
            return;
        };
        if let Some(is) = open.turned() {
            let theirs = self.greeted.get() && self.field().is_some();
            // the engine's log has none of what is said before it greets
            diag::note(|| format!("the system's switch turned: open {is}, in a field {theirs}, chinese {shown}"));
            if theirs {
                let chinese = open.says(is, open::by_keys(), shown);
                if chinese != shown {
                    self.turn(chinese);
                }
            }
        }
    }

    fn turn(&self, chinese: bool) {
        let context = self.field().filter(|f| !f.secret()).map(|f| f.number);
        if let Some(Reply { answer: Answer::Shown(shown), .. }) = self.ask(Request::Mode { context, chinese }) {
            self.apply(shown);
        }
    }

    // A key the program gets may change its text, where the next letter would overwrite the composition and all in it.
    pub fn give_up(&self) {
        let offers = !self.shown.borrow().candidates.is_empty();
        if let Some(field) = self.field().filter(|f| f.text.composing() || offers) {
            let spoken = self.spoken();
            self.leave(&field.text);
            // a talk goes on after them
            if !spoken {
                self.ask(Request::Reset { context: field.number });
            }
        } else {
            // a notice
            self.shown.take();
            self.hide();
        }
    }

    // Alt goes to the program's menu as it is let go, which in Edge is told to nobody; of it Edge gives here only that.
    fn leaves_what_is_offered(&self, key: &Key, up: bool) -> bool {
        let follows = |shown: &Shown| !shown.candidates.is_empty() && shown.aux.is_empty() && predicts(shown);
        if !up {
            self.alt_joined.set(keys::joins_alt(key, self.alt_joined.get()));
            return keys::acts(key.sym);
        }
        // of this Alt alone, whatever is still held as it is let go
        let joined = keys::is_alt(key.sym) && self.alt_joined.take();
        keys::is_for_menu(key) && !joined && follows(&self.shown.borrow())
    }

    // the key that turns a page, where one of the keyboard on the screen's for it was pressed over candidates
    fn page_key(&self, w: WPARAM) -> WPARAM {
        let offers = !self.shown.borrow().candidates.is_empty();
        let key = touch::page_key(w.0 as u16).filter(|_| offers);
        key.map_or(w, |k| WPARAM(k.into()))
    }

    // TSF's question: no more than a question, as a program may ask it and never give the key. But for the key that ends a
    // talk and types nothing.
    fn would_take(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM, up: bool) -> Result<BOOL> {
        let would = || {
            let field = context.ok()?;
            let w = self.page_key(w);
            if w.0 == usize::from(VK_PACKET.0) && !up {
                self.give_up();
            }
            let Some(mut key) = key_of(w, l, up, self.time_of((w, l, up))).map(|k| self.as_seen(k)) else {
                return Ok(false);
            };
            // A window with many fields sees no Tab once it was said to be taken, whatever is said later. What types a
            // character can wait: it is typed for the program.
            if keys::types(key.sym, key.states).is_none() {
                self.hear_out(field, &mut key, up);
            }
            let Some(Field { number: context, .. }) = self.typed_in(field, &key, false) else { return Ok(false) };
            let would = match self.ask(Request::WouldTake { context, key }) {
                Some(Reply { answer: Answer::Would(would), .. }) => !self.goes_on(&key, up) && would,
                _ => {
                    self.not_heard(&key);
                    return Ok(false);
                }
            };
            if !up && keys::acts(key.sym) {
                self.passes(!would && keys::is_letter(&key));
            }
            if !would {
                self.tell(Request::Seen { context, key });
                if self.leaves_what_is_offered(&key, up) {
                    self.give_up();
                }
            }
            Ok(would)
        };
        // a failure is a key not taken, which the program then has
        let would = guard(would).unwrap_or(false);
        self.was_asked();
        Ok(would.into())
    }

    fn key(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM, up: bool) -> Result<BOOL> {
        let key = || {
            let field = context.ok()?;
            let w = self.page_key(w);
            let Some(mut key) = key_of(w, l, up, self.time_of((w, l, up))).map(|k| self.as_seen(k)) else {
                return Ok(false);
            };
            // before the wait, in which it may go: the test before it said that the key is taken
            let was_up = self.link.borrow().as_ref().is_some_and(Link::is_up);
            let waited = self.hear_out(field, &mut key, up);
            let Some(Field { number: context, .. }) = self.typed_in(field, &key, true) else { return Ok(false) };
            if self.goes_on(&key, up) {
                return Ok(false);
            }
            // the engine takes it for a tap unless it has heard of these
            if up && key.sym == self.talk.borrow().key() {
                if self.is_late() {
                    self.speak_with(Some(false));
                } else if self.moused() {
                    self.speak();
                }
            }
            if !up {
                self.pressed_at.set(message_time());
            }
            if keys::may_open(&key, !self.shown.borrow().candidates.is_empty()) {
                let leave = engine::may_open();
                self.note(|| format!("the engine's leave to the front: {leave:?}"));
            }
            self.meet(false, false);
            let wait = self.wait_from_now();
            let answer = wait.and_then(|w| self.call_in(Request::Key { context, key }, w));
            if let (Some(Reply { answer: Answer::Shown(shown), .. }), Some(wait)) = (answer, wait) {
                let (taken, piece) = (shown.taken, said(&shown));
                let mut taken = self.apply(shown) && taken;
                // the voice key writes nothing, and an asking may find it up before the engine has heard that it went up
                if !up && !taken && key.sym != self.talk.borrow().key() {
                    self.rest_of(piece, wait);
                }
                // It was said to be taken only for the talk, now over. Not every program types it then.
                if waited && !taken {
                    taken = keys::types(key.sym, key.states).is_some_and(|c| self.type_in(c));
                }
                if !up && keys::acts(key.sym) {
                    self.passes(!taken && keys::is_letter(&key));
                }
                if !taken && self.leaves_what_is_offered(&key, up) {
                    self.give_up();
                }
                return Ok(taken);
            }
            self.not_heard(&key);
            // The engine went between the question, which said yes, and this. Not every program types a key it was told
            // is taken, so its character goes in here.
            let typed = keys::types(key.sym, key.states).filter(|_| was_up && !up);
            Ok(typed.is_some_and(|c| self.type_in(c)))
        };
        Ok(guard(key).unwrap_or(false).into())
    }

    // A key pressed with no Alt: the kept one pressed after it is no repeat, whatever its toggle says. Our own comes between
    // two repeats.
    fn parted(&self, w: WPARAM) {
        // SAFETY: a plain question.
        let alt = unsafe { GetKeyState(VK_MENU.0.into()) } < 0;
        if !alt && w.0 != usize::from(NOTHING.0) {
            self.kept_last.take();
        }
    }

    // The key is the program's, and the engine was not told: a letter begins a word that goes on there, and any other ends it.
    fn not_heard(&self, key: &Key) {
        if !key.up && keys::acts(key.sym) {
            self.unheard.set(keys::is_letter(key));
        }
    }

    // Whether the key is of a word begun with no engine, which any other key ends.
    fn goes_on(&self, key: &Key, up: bool) -> bool {
        if !up && !keys::is_letter(key) && keys::acts(key.sym) {
            self.unheard.set(false);
        }
        self.unheard.get() && keys::is_letter(key)
    }

    fn type_in(&self, c: char) -> bool {
        self.field().is_some_and(|field| {
            field.text.add_typed(c);
            self.put(&field.text) || {
                field.text.drop_due();
                false
            }
        })
    }

    fn turn_on(&self, manager: &ITfThreadMgr, client: u32) -> Result<()> {
        self.raised.set(who::raised());
        let mode = ComObject::new(Mode::new());
        // the ear goes in `turn_off`, as it holds this
        let speaks = self.to_object();
        let ear = Ear::new(mode.clone(), move || speaks.speak())
            .inspect_err(|e| diag::note(|| format!("the taskbar is not heard: {:08x}", e.code().0)));
        let on = On {
            manager: manager.clone(),
            client,
            sinks: Vec::new(),
            mode: mode.clone(),
            ear: ear.ok().map(Rc::new),
            open: None,
            service: self.to_object(),
        };
        self.on.replace(Some(on));
        // both let go in `turn_off`, as they hold this
        let (clicked, turned) = (self.to_object(), self.to_object());
        mode.on_click(Some(Rc::new(move |what| clicked.pressed(what))));
        let open = Open::new(manager, client, move || turned.turned()).ok();
        if let Some(on) = self.on.borrow_mut().as_mut() {
            on.open = open;
        }
        let advised = |cookie: u32| {
            if let Some(on) = self.on.borrow_mut().as_mut() {
                on.sinks.push(cookie);
            }
        };
        // SAFETY: the sinks are let go in `turn_off`.
        unsafe {
            let source: ITfSource = manager.cast()?;
            let (events, focus): (ITfThreadMgrEventSink, ITfThreadFocusSink) =
                (self.to_interface(), self.to_interface());
            advised(source.AdviseSink(&ITfThreadMgrEventSink::IID, &events)?);
            advised(source.AdviseSink(&ITfThreadFocusSink::IID, &focus)?);
            let button: ITfLangBarItemButton = mode.to_interface();
            if let Ok(bar) = manager.cast::<ITfLangBarItemMgr>() {
                let _ = bar.AddItem(&button);
            }
        }
        let _ = touch::advise(manager, client);
        self.greeted.set(false);
        self.link.replace(Some(Link::new(Dialer::new())));
        Ok(())
    }

    // Apart from the rest: TSF gives keys to no client but a text service it activated itself.
    fn take_keys(&self, manager: &ITfThreadMgr, client: u32) -> Result<()> {
        let keys: ITfKeyEventSink = self.to_interface();
        // SAFETY: let go in `turn_off`.
        unsafe { manager.cast::<ITfKeystrokeMgr>()?.AdviseKeyEventSink(client, &keys, true) }
    }

    // Asks TSF for the shortcuts pressed with Alt, and gives back those that are none now: Windows 11's Notepad and the
    // browsers give a text service no other key of that kind. A key kept so never reaches the program, taken or not, so
    // none is kept but what the user set.
    fn keep_keys(&self, now: Vec<HeldKey>) {
        let Some((keys, client)) =
            self.on.borrow().as_ref().and_then(|on| Some((on.manager.cast::<ITfKeystrokeMgr>().ok()?, on.client)))
        else {
            return;
        };
        let was = self.kept.take();
        let told = |k: &HeldKey| (kept_id(*k), TF_PRESERVEDKEY { uVKey: k.vk.into(), uModifiers: k.held });
        for (id, key) in was.iter().filter(|k| !now.contains(k)).map(told) {
            // SAFETY: as long as the call.
            let _ = unsafe { keys.UnpreserveKey(&id, &key) };
        }
        // one refused is asked for again at the next field
        let kept = now.into_iter().filter(|k| {
            let (id, key) = told(k);
            // SAFETY: as above.
            was.contains(k) || preserved(|| unsafe { keys.PreserveKey(client, &id, &key, &[]) })
        });
        self.kept.replace(kept.collect());
    }

    // the field TSF has in focus on this thread
    fn focused_context(&self) -> Option<ITfContext> {
        let manager = self.on.borrow().as_ref()?.manager.clone();
        // SAFETY: no document in focus is no field.
        unsafe { manager.GetFocus().and_then(|d| d.GetTop()) }.ok()
    }

    fn turn_off(&self) {
        self.focus(None, false);
        self.keep_keys(Vec::new());
        self.link.take();
        // outside the borrow: its end sends messages
        let window = self.window.take();
        drop(window);
        let Some(on) = self.on.take() else { return };
        on.mode.on_click(None);
        if let Some(open) = &on.open {
            open.close();
        }
        touch::unadvise(&on.manager, on.client);
        // SAFETY: what `turn_on` made.
        unsafe {
            if let Ok(bar) = on.manager.cast::<ITfLangBarItemMgr>() {
                let button: ITfLangBarItemButton = on.mode.to_interface();
                let _ = bar.RemoveItem(&button);
            }
            if let Ok(keys) = on.manager.cast::<ITfKeystrokeMgr>() {
                let _ = keys.UnadviseKeyEventSink(on.client);
            }
            if let Ok(source) = on.manager.cast::<ITfSource>() {
                for sink in on.sinks {
                    let _ = source.UnadviseSink(sink);
                }
            }
        }
    }
}

impl ITfTextInputProcessor_Impl for TextService_Impl {
    fn Activate(&self, manager: Ref<ITfThreadMgr>, client: u32) -> Result<()> {
        self.ActivateEx(manager, client, 0)
    }

    fn Deactivate(&self) -> Result<()> {
        guard(|| {
            // it did nothing here ([secure])
            if self.on.borrow().is_none() {
                return Ok(());
            }
            let began = Instant::now();
            self.turn_off();
            diag::note(|| format!("deactivated in {} us", began.elapsed().as_micros()));
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, manager: Ref<ITfThreadMgr>, client: u32, flags: u32) -> Result<()> {
        guard(|| {
            let manager = manager.ok().map_err(|_| E_INVALIDARG)?;
            // before anything else: active for TSF, and nothing of ours begun
            if secure::passes(&secure::place(manager, flags)) {
                return Ok(());
            }
            crate::log();
            let began = Instant::now();
            let on = self.turn_on(manager, client).and_then(|()| self.take_keys(manager, client));
            if on.is_ok() {
                self.focus(self.focused_context().as_ref(), false);
            }
            diag::note(|| format!("activated in {} us: {on:?}", began.elapsed().as_micros()));
            on.inspect_err(|_| self.turn_off())
        })
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.parted(w);
        self.would_take(context, w, l, false)
    }

    fn OnTestKeyUp(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.would_take(context, w, l, true)
    }

    fn OnKeyDown(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.parted(w);
        self.key(context, w, l, false)
    }

    fn OnKeyUp(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key(context, w, l, true)
    }

    fn OnPreservedKey(&self, context: Ref<ITfContext>, id: *const GUID) -> Result<BOOL> {
        guard(|| {
            // SAFETY: TSF's own, for this call.
            let id = unsafe { id.as_ref() };
            let Some(vk) = id.and_then(|id| self.kept.borrow().iter().find(|k| kept_id(**k) == *id).map(|k| k.vk))
            else {
                return Ok(false.into());
            };
            // SAFETY: a plain question.
            let scan = unsafe { MapVirtualKeyW(vk.into(), MAPVK_VK_TO_VSC) };
            // TSF does not say whether the key is held; its toggle turns over with each press and not with its repeats
            let (press, now) = ((vk, toggled(vk)), Instant::now());
            let before = self.kept_last.replace(Some((press, now)));
            let repeat = before.is_some_and(|(p, at)| p == press && now - at < REPEATS_WITHIN);
            let (w, l) = (WPARAM(vk.into()), LPARAM((scan << 16 | u32::from(repeat) << 30 | 1) as isize));
            let context = context.cloned();
            // Taken or not, as the program has not seen it. Before the key: any press takes the leave to open the settings
            // in front back.
            if !repeat {
                types_nothing();
            }
            let would = self.would_take(context.as_ref().into(), w, l, false)?.as_bool();
            let taken = would && self.key(context.as_ref().into(), w, l, false)?.as_bool();
            self.note(|| format!("a kept shortcut: repeat {repeat}, would {would}, taken {taken}"));
            Ok(taken.into())
        })
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, document: Ref<ITfDocumentMgr>) -> Result<()> {
        guard(|| {
            // SAFETY: a plain question.
            let of = |f: &Field| unsafe { f.text.context.GetDocumentMgr() }.ok();
            if self.field().is_some_and(|f| of(&f).as_ref() == document.as_ref()) {
                self.focus(None, false);
            }
            Ok(())
        })
    }

    fn OnSetFocus(&self, document: Ref<ITfDocumentMgr>, _: Ref<ITfDocumentMgr>) -> Result<()> {
        guard(|| {
            // SAFETY: a document's top context, or none.
            let context = document.as_ref().and_then(|d| unsafe { d.GetTop() }.ok());
            self.focus(context.as_ref(), false);
            // where Windows told nobody, as a program that set the taskbar's mode in the registry alone
            let mode = self.on.borrow().as_ref().map(|on| on.mode.clone());
            mode.inspect(|m| {
                m.recoloured();
            });
            Ok(())
        })
    }

    // a program may put a field of its own over another in the one document
    fn OnPushContext(&self, _: Ref<ITfContext>) -> Result<()> {
        guard(|| {
            self.focus(self.focused_context().as_ref(), false);
            Ok(())
        })
    }

    fn OnPopContext(&self, gone: Ref<ITfContext>) -> Result<()> {
        guard(|| {
            // it may be the top one still
            let top = self.focused_context().filter(|top| Some(top) != gone.as_ref());
            self.focus(top.as_ref(), false);
            Ok(())
        })
    }
}

impl ITfThreadFocusSink_Impl for TextService_Impl {
    // the mode may have changed in another program, and the engine gone and come back
    fn OnSetThreadFocus(&self) -> Result<()> {
        guard(|| {
            if let Some(context) = self.focused_context() {
                self.focus(Some(&context), true);
            }
            Ok(())
        })
    }

    // the engine has one field at a time, and another program's is next
    fn OnKillThreadFocus(&self) -> Result<()> {
        guard(|| {
            self.focus(None, false);
            Ok(())
        })
    }
}

impl ITfDisplayAttributeProvider_Impl for TextService_Impl {
    fn EnumDisplayAttributeInfo(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        guard(|| Ok(attribute::all()))
    }

    fn GetDisplayAttributeInfo(&self, id: *const GUID) -> Result<ITfDisplayAttributeInfo> {
        // SAFETY: null is refused.
        guard(|| attribute::info(unsafe { id.as_ref() }.ok_or(E_INVALIDARG)?))
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    // the program's doing: the letters stay
    fn OnCompositionTerminated(&self, cookie: u32, composition: Ref<ITfComposition>) -> Result<()> {
        guard(|| {
            let _putting = Putting::new(&self.to_object());
            diag::note(|| format!("words ended by the program: {:?}", self.field().map(|f| f.text.state())));
            // what was said or chosen would take their place
            if let Some(field) = self.field().filter(|f| !f.text.settled())
                // SAFETY: in the session the cookie is of.
                && unsafe { scope::is_secret(&field.text.context, cookie) }
            {
                field.text.only_typed();
            }
            // another's is a field left, whose end was put off
            if let Some(field) = self.field().filter(|f| f.text.ended(composition.as_ref(), cookie)) {
                let spoken = self.spoken();
                self.talk.borrow_mut().tail_left();
                self.unsaid();
                self.landed(&field.text);
                if spoken {
                    self.shown.take();
                    self.hide();
                } else {
                    self.abandon(&field);
                }
            }
            Ok(())
        })
    }
}

impl ITfTextLayoutSink_Impl for TextService_Impl {
    fn OnLayoutChange(&self, context: Ref<ITfContext>, _: TfLayoutCode, _: Ref<ITfContextView>) -> Result<()> {
        guard(|| {
            if let Some(field) = self.field().filter(|f| Some(&f.text.context) == context.as_ref())
                && on_show(&self.shown.borrow())
            {
                self.place(&field.text);
            }
            Ok(())
        })
    }
}
