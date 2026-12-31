//! The text service in this machine's own TSF, typing into a field of a program made here, which can refuse or put off
//! what a program may, with an engine made here at the other end of the pipe.

use super::*;
use crate::list::CANDIDATES_OPEN;
use crate::window::posted;
use std::collections::VecDeque;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, POINT, S_OK};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemAlloc, FORMATETC, IDataObject,
};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern,
    TreeScope_Children, UIA_InvokePatternId, UIA_SelectionItemPatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{SetKeyboardState, VK_CONTROL, VK_MENU, VK_SHIFT, VK_SPACE};
use windows::Win32::UI::TextServices::*;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, EnumThreadWindows, GetWindowRect, HTCLIENT, HTTRANSPARENT,
    IsWindow, IsWindowVisible, KillTimer, MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, SendMessageW, WINDOW_EX_STYLE,
    WM_DPICHANGED, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_TIMER, WM_USER, WS_POPUP,
};
use windows::core::{BSTR, HRESULT, IUnknown, PCWSTR, PWSTR, w};
use youmo_board::candidate_window::Target;
use youmo_win_common::descriptor;
use youmo_win_common::pipe::{self, End, FOREVER};
use youmo_wire::link::Pipe;
use youmo_wire::message::{BEFORE_MOST, Candidate, Card, Envelope, Look, Row, Voice};

mod voice;

// the pipe of the engine made here
static ENGINE: Mutex<Option<String>> = Mutex::new(None);
pub static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
static MADE: AtomicU32 = AtomicU32::new(0);
// the keys of no keyboard sent, so that a program does not take an Alt for one alone
pub static NOTHINGS: AtomicU32 = AtomicU32::new(0);

thread_local! {
    static OVER: Cell<bool> = const { Cell::new(true) };
    pub static REFUSED: Cell<bool> = const { Cell::new(false) };
    pub static TOGGLED: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    pub static AWAY: Cell<bool> = const { Cell::new(false) };
    // when the message being handled was sent; None: just now
    pub static SENT: Cell<Option<u32>> = const { Cell::new(None) };
    // held at this moment, as the system has it
    pub static DOWN: RefCell<Vec<VIRTUAL_KEY>> = const { RefCell::new(Vec::new()) };
    static HELD_KEYS: RefCell<Vec<HeldKey>> = const { RefCell::new(Vec::new()) };
}

pub fn held_keys() -> Option<Vec<HeldKey>> {
    Some(HELD_KEYS.with_borrow(Vec::clone))
}

// whether the mouse is over the program: no window of a test's is under it
pub fn over() -> Option<bool> {
    Some(OVER.get())
}

pub fn engine() -> Option<String> {
    ENGINE.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

fn is_shortcut(key: &Key) -> bool {
    const ALL: i32 = 1 | 1 << 2 | 1 << 3;
    !key.up && key.states & ALL == ALL
}

// Letters make a code, its syllables two letters each; a space commits it in capitals, Escape drops it.
#[derive(Default)]
struct Model {
    // the shortcuts heard, whether each press was a repeat, and the NOTHINGS sent by then
    shortcuts: Vec<(u16, bool, u32)>,
    // none of them is taken
    deaf: bool,
    code: String,
    cursor: usize,
    english: bool,
    // how long it takes over a question
    thinks: Duration,
    // and that long over a key it is given
    slow: Duration,
    tip: String,
    // offers words with nothing typed
    follows: bool,
    // a key it says yes to and then leaves to the program
    leaves: Option<i32>,
    // has a card up, and pages either side
    card: bool,
    // so many pages turned, on each the same words
    turned: u32,
    heard: Vec<Request>,
    // how a talk goes, and its words underlined
    talk: Option<Voice>,
    // once the sentence it has is known to be in the field
    then: VecDeque<Voice>,
    tail: String,
    // what is underlined after each asking that says a key waits, and the last sentence, known after those
    last: Option<(VecDeque<&'static str>, Voice)>,
    over: bool,
    // what is shown of it has no look
    bare: bool,
    // answers so many more requests, then is gone
    ends_after: Option<usize>,
}

impl Model {
    fn shown(&self) -> Shown {
        let shown = self.typed();
        let Some(talk) = &self.talk else { return shown };
        let voice = Voice { spoken: !self.tail.is_empty(), ..talk.clone() };
        Shown {
            // a letter ends the talk, whose last sentence may still be owed
            preedit: if self.tail.is_empty() { shown.preedit } else { self.tail.clone() },
            preedit_cursor: match self.tail.encode_utf16().count() {
                0 => shown.preedit_cursor,
                said => said as u32,
            },
            aux: "正在听".into(),
            voice: Some(Box::new(voice)),
            look: shown.look.filter(|_| !self.bare),
            ..shown
        }
    }

    fn typed(&self) -> Shown {
        let spaced = |n: usize| n + n.saturating_sub(1) / 2;
        let letters = self.code.chars().enumerate();
        let preedit = letters.flat_map(|(i, c)| [(i > 0 && i % 2 == 0).then_some(' '), Some(c)]).flatten();
        let words = if self.code.is_empty() && !self.follows { &[][..] } else { &WORDS };
        Shown {
            preedit: preedit.collect(),
            preedit_cursor: spaced(self.cursor) as u32,
            candidates: words.iter().map(|w| Candidate { text: w.to_string(), ..Candidate::default() }).collect(),
            chinese: !self.english,
            tip: self.tip.clone(),
            highlighted: (!self.code.is_empty()).then_some(0),
            has_previous: true,
            has_next: true,
            card: self.card.then(|| Box::new(card())),
            look: Some(Box::new(Look {
                paper: 0xffff_ffff,
                size: 14,
                shadow: 0x4000_0000,
                shadow_blur: 8,
                ..Look::default()
            })),
            page: if words.is_empty() && !self.card { 0 } else { self.page() },
            ..Shown::default()
        }
    }

    // another number for each code, each page of it, and its card
    fn page(&self) -> u32 {
        100 * self.turned + 2 * self.code.len() as u32 + 2 + u32::from(self.card)
    }

    fn clear(&mut self) {
        (self.code, self.cursor) = (String::new(), 0);
    }

    fn would(&self, key: &Key) -> bool {
        let letter = (0x61..=0x7a).contains(&key.sym) && key.states == 0;
        !key.up && !self.english && (letter || !self.code.is_empty() && key.states == 0 && key.sym < 0xffe0)
    }

    fn answer(&mut self, request: &Request) -> Option<Answer> {
        Some(match request {
            Request::Hello { .. } => {
                self.clear();
                Answer::Welcome { proto: 1, version: "t".into(), chinese: !self.english, notes: false }
            }
            Request::WouldTake { key, .. } if is_shortcut(key) => Answer::Would(!self.deaf),
            Request::WouldTake { key, .. } => Answer::Would(self.would(key) || Some(key.sym) == self.leaves),
            Request::Key { key, .. } if is_shortcut(key) => {
                self.shortcuts.push((key.vk, key.repeat, NOTHINGS.load(Ordering::Relaxed)));
                Answer::Shown(Shown { taken: true, ..self.shown() })
            }
            Request::Key { key, .. } => {
                let mut commit = String::new();
                let taken = self.would(key) && Some(key.sym) != self.leaves;
                match key.sym {
                    _ if !taken => {}
                    0x20 => {
                        commit = self.code.to_uppercase();
                        self.clear();
                    }
                    0xff1b => self.clear(),
                    0xff51 => self.cursor = self.cursor.saturating_sub(1),
                    sym => {
                        self.code.insert(self.cursor, sym as u8 as char);
                        self.cursor += 1;
                    }
                }
                Answer::Shown(Shown { taken, commit, ..self.shown() })
            }
            Request::Pick { page, index, .. } if *page == self.page() => {
                self.clear();
                let word = WORDS[*index as usize].to_owned();
                Answer::Shown(Shown { taken: true, commit: word, ..self.shown() })
            }
            Request::Pick { .. } => Answer::Shown(self.shown()),
            Request::Turn { .. } => {
                self.turned += 1;
                Answer::Shown(self.shown())
            }
            Request::Focus { .. } | Request::Reset { .. } => {
                self.clear();
                Answer::Shown(self.shown())
            }
            Request::Mode { chinese, .. } => {
                let commit = if *chinese == self.english { std::mem::take(&mut self.code) } else { String::new() };
                self.english = !chinese;
                if !commit.is_empty() {
                    self.clear();
                }
                Answer::Shown(Shown { commit, ..self.shown() })
            }
            Request::Seen { .. } | Request::Before { .. } | Request::Note(_) => return None,
            Request::Hold { .. } | Request::Choose { .. } => {
                self.card = matches!(request, Request::Hold { .. });
                Answer::Shown(self.shown())
            }
            Request::Menu => Answer::Menu(Vec::new()),
            Request::Voice(ask) => {
                let piece = self.talk.as_ref().and_then(|t| t.piece.as_ref()).map(|p| (p.talk, p.number));
                if piece.is_some() && ask.put == piece && (self.over || !self.then.is_empty()) {
                    self.talk = self.then.pop_front();
                }
                if ask.end
                    && let Some((tails, _)) = &mut self.last
                {
                    if let Some(tail) = tails.pop_front() {
                        self.tail = tail.into();
                    } else if let Some((_, voice)) = self.last.take() {
                        (self.talk, self.over) = (Some(voice), true);
                        self.tail.clear();
                    }
                }
                Answer::Shown(self.shown())
            }
            Request::MenuPick { .. } => Answer::Shown(self.shown()),
        })
    }
}

const WORDS: [&str; 2] = ["一", "二"];

fn card() -> Card {
    let row = |id, text: &str| Row { id, text: text.into(), comment: String::new() };
    Card { title: "一".into(), lines: vec!["yī".into()], rows: vec![row(None, "yi"), row(Some(7), "忘掉")] }
}

// Serves one connection after another until it is to end; dropped, it ends at its next request.
struct Engine(Arc<Mutex<Model>>);

impl Engine {
    fn start() -> Engine {
        let name = format!(r"\\.\pipe\youmo-test-tip-{}-{}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
        let model = Arc::new(Mutex::new(Model::default()));
        let mut end = pipe::make(&name, descriptor("D:(A;;GA;;;WD)").unwrap(), 1, true).unwrap();
        *ENGINE.lock().unwrap_or_else(PoisonError::into_inner) = Some(name);
        let serves = model.clone();
        std::thread::spawn(move || Engine::serve(&mut end, &serves));
        Engine(model)
    }

    // a caller may come at any time before the first read, which fails until one has
    fn serve(end: &mut End, model: &Mutex<Model>) -> Option<()> {
        let mut first = None;
        while first.is_none() {
            std::thread::sleep(Duration::from_millis(2));
            first = end.receive(FOREVER);
        }
        loop {
            let frame = first.take().or_else(|| end.receive(FOREVER))?;
            let e = Envelope::read(&frame)?;
            let mut model = model.lock().unwrap();
            if let Some(left) = &mut model.ends_after {
                *left = left.checked_sub(1)?;
            }
            model.heard.push(e.request.clone());
            if matches!(e.request, Request::WouldTake { .. }) {
                std::thread::sleep(model.thinks);
            }
            if matches!(e.request, Request::Key { .. }) {
                std::thread::sleep(model.slow);
            }
            if let Some(answer) = model.answer(&e.request) {
                end.send(&Reply { seq: e.seq, engine_us: 0, answer }.frame(), FOREVER)?;
            }
        }
    }

    fn model(&self) -> MutexGuard<'_, Model> {
        self.0.lock().unwrap()
    }

    fn fields(&self) -> Vec<(Option<u32>, message::Field)> {
        let told =
            |r: &Request| if let Request::Focus { context, field } = r { Some((*context, *field)) } else { None };
        self.model().heard.iter().filter_map(told).collect()
    }

    // what was told since the last look of the text before the cursor, and whether each just before a letter's question
    fn told_before(&self) -> Vec<String> {
        let heard = std::mem::take(&mut self.model().heard);
        let told = |(i, r): (usize, &Request)| match r {
            Request::Before { text, .. } => {
                assert!(matches!(heard[i + 1], Request::WouldTake { .. }), "{:?}", heard[i + 1]);
                Some(text.to_string())
            }
            _ => None,
        };
        heard.iter().enumerate().filter_map(told).collect()
    }

    // the keys of no name told of since this was last asked: clicks
    fn told_clicks(&self) -> usize {
        let mut model = self.model();
        let (clicks, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut model.heard)
            .into_iter()
            .partition(|r| matches!(r, Request::Seen { key, .. } if key.sym == keys::NAMELESS.sym));
        model.heard = rest;
        clicks.len()
    }

    // whether what was offered had been given up before the last key was asked about
    fn gave_up_first(&self) -> bool {
        let model = self.model();
        let asked = model.heard.iter().rposition(|r| matches!(r, Request::WouldTake { key, .. } if !key.up)).unwrap();
        model.heard[..asked].iter().any(|r| matches!(r, Request::Reset { .. }))
    }

    fn resets(&self) -> usize {
        self.model().heard.iter().filter(|r| matches!(r, Request::Reset { .. })).count()
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Layout {
    #[default]
    At,
    None,
    OutOfSight,
    // the program does not say at all
    Untold,
}

#[derive(Default)]
struct Page {
    text: RefCell<Vec<u16>>,
    selection: Cell<(i32, i32)>,
    sink: RefCell<Option<ITextStoreACPSink>>,
    locked: Cell<bool>,
    puts_off: Cell<bool>,
    // lets nothing be read or written, now or later
    refuses: Cell<bool>,
    // so many texts put in place of others next
    fails: Cell<u32>,
    waiting: RefCell<VecDeque<u32>>,
    read_only: Cell<bool>,
    says_read_only: Cell<bool>,
    no_composition: Cell<bool>,
    layout: Cell<Layout>,
    window: Cell<HWND>,
    // how far it is scrolled
    down: Cell<i32>,
    scopes: RefCell<Vec<InputScope>>,
    scopes_fail: Cell<bool>,
    // how long it takes to give its text, and whether it gives none; how often it was asked
    slow: Cell<Duration>,
    mute: Cell<bool>,
    stands_in: Cell<bool>,
    // run at the next text put in, as a program does what it likes then
    on_text: RefCell<Option<Box<dyn FnOnce()>>>,
    // and as the next composition begins
    on_start: RefCell<Option<Box<dyn FnOnce()>>>,
}

#[implement(ITextStoreACP, ITfContextOwnerCompositionSink, Agile = false)]
struct Store(Here<Rc<Page>>);

#[implement(ITfInputScope, Agile = false)]
struct Scopes(Vec<InputScope>, bool);

impl ITfInputScope_Impl for Scopes_Impl {
    fn GetInputScopes(&self, list: *mut *mut InputScope, length: *mut u32) -> Result<()> {
        if self.1 {
            return Err(E_NOTIMPL.into());
        }
        // SAFETY: room for as many as are written; the caller frees it.
        unsafe {
            *list = CoTaskMemAlloc(size_of_val(&self.0[..])).cast();
            (*list).copy_from_nonoverlapping(self.0.as_ptr(), self.0.len());
            *length = self.0.len() as u32;
        }
        Ok(())
    }
    fn GetPhrase(&self, _: *mut *mut BSTR, _: *mut u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn GetRegularExpression(&self) -> Result<BSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetSRGS(&self) -> Result<BSTR> {
        Err(E_NOTIMPL.into())
    }
    fn GetXML(&self) -> Result<BSTR> {
        Err(E_NOTIMPL.into())
    }
}

impl Page {
    fn put(&self, start: i32, end: i32, text: &[u16]) -> TS_TEXTCHANGE {
        self.text.borrow_mut().splice(start as usize..end as usize, text.iter().copied());
        let new = start + text.len() as i32;
        self.selection.set((new, new));
        TS_TEXTCHANGE { acpStart: start, acpOldEnd: end, acpNewEnd: new }
    }

    // the program's own typing
    fn types(&self, text: &str) {
        let (start, end) = self.selection.get();
        let change = self.put(start, end, &text.encode_utf16().collect::<Vec<_>>());
        let sink = self.sink.borrow().clone().unwrap();
        // SAFETY: not in a lock.
        unsafe {
            sink.OnTextChange(TS_ST_NONE, &change).unwrap();
            sink.OnSelectionChange().unwrap();
        }
    }

    fn grant(&self, flags: u32) -> HRESULT {
        let sink = self.sink.borrow().clone().unwrap();
        self.locked.set(true);
        // SAFETY: the lock is as asked for.
        let done = unsafe { sink.OnLockGranted(TEXT_STORE_LOCK_FLAGS(flags & !TS_LF_SYNC)) };
        self.locked.set(false);
        done.map_or_else(|e| e.code(), |()| S_OK)
    }

    // the edits put off come now
    fn lets_in(&self) {
        self.puts_off.set(false);
        while let Some(flags) = { self.waiting.borrow_mut().pop_front() } {
            let _ = self.grant(flags);
        }
    }

    fn text(&self) -> String {
        String::from_utf16(&self.text.borrow()).unwrap()
    }
}

impl ITextStoreACP_Impl for Store_Impl {
    fn AdviseSink(&self, _: *const GUID, sink: Ref<IUnknown>, _: u32) -> Result<()> {
        self.0.sink.replace(Some(sink.ok()?.cast()?));
        Ok(())
    }
    fn UnadviseSink(&self, _: Ref<IUnknown>) -> Result<()> {
        self.0.sink.take();
        Ok(())
    }
    fn RequestLock(&self, flags: u32) -> Result<HRESULT> {
        let sync = flags & TS_LF_SYNC != 0;
        if self.0.read_only.get() && flags & TS_LF_READWRITE.0 == TS_LF_READWRITE.0 {
            return Ok(TS_E_READONLY);
        }
        if self.0.refuses.get() {
            return Ok(E_NOTIMPL);
        }
        if self.0.puts_off.get() || self.0.locked.get() {
            if sync {
                return Ok(TS_E_SYNCHRONOUS);
            }
            self.0.waiting.borrow_mut().push_back(flags);
            return Ok(TS_S_ASYNC);
        }
        Ok(self.0.grant(flags))
    }
    fn GetStatus(&self) -> Result<TS_STATUS> {
        let dynamic = if self.0.says_read_only.get() { TS_SD_READONLY } else { 0 };
        let fixed = if self.0.stands_in.get() { TS_SS_TRANSITORY } else { 0 };
        Ok(TS_STATUS { dwDynamicFlags: dynamic, dwStaticFlags: fixed })
    }
    fn QueryInsert(&self, start: i32, end: i32, _: u32, to_start: *mut i32, to_end: *mut i32) -> Result<()> {
        // SAFETY: TSF's out parameters.
        unsafe { (*to_start, *to_end) = (start, end) };
        Ok(())
    }
    fn GetSelection(&self, _: u32, _: u32, to: *mut TS_SELECTION_ACP, fetched: *mut u32) -> Result<()> {
        let (start, end) = self.0.selection.get();
        let style = TS_SELECTIONSTYLE { ase: TS_AE_END, fInterimChar: false.into() };
        // SAFETY: TSF's out parameters.
        unsafe {
            *to = TS_SELECTION_ACP { acpStart: start, acpEnd: end, style };
            *fetched = 1;
        }
        Ok(())
    }
    fn SetSelection(&self, _: u32, to: *const TS_SELECTION_ACP) -> Result<()> {
        // SAFETY: one selection.
        let to = unsafe { &*to };
        self.0.selection.set((to.acpStart, to.acpEnd));
        Ok(())
    }
    fn GetText(
        &self,
        start: i32,
        end: i32,
        to: PWSTR,
        room: u32,
        length: *mut u32,
        runs: *mut TS_RUNINFO,
        runs_room: u32,
        runs_length: *mut u32,
        next: *mut i32,
    ) -> Result<()> {
        std::thread::sleep(self.0.slow.get());
        if self.0.mute.get() {
            return Err(E_NOTIMPL.into());
        }
        let text = self.0.text.borrow();
        let end = if end < 0 { text.len() } else { end as usize };
        let mut part = &text[start as usize..end];
        if room > 0 {
            part = &part[..part.len().min(room as usize)];
        }
        // SAFETY: TSF's buffers, of the lengths it says.
        unsafe {
            if room > 0 {
                to.0.copy_from_nonoverlapping(part.as_ptr(), part.len());
            }
            *length = if room > 0 { part.len() as u32 } else { 0 };
            let has_run = runs_room > 0 && !part.is_empty();
            if has_run {
                *runs = TS_RUNINFO { uCount: part.len() as u32, r#type: TS_RT_PLAIN };
            }
            *runs_length = has_run.into();
            *next = start + part.len() as i32;
        }
        Ok(())
    }
    fn SetText(&self, _: u32, start: i32, end: i32, text: &PCWSTR, length: u32) -> Result<TS_TEXTCHANGE> {
        if let Some(left) = self.0.fails.get().checked_sub(1) {
            self.0.fails.set(left);
            return Err(E_FAIL.into());
        }
        let text = given(text, length);
        let change = self.0.put(start, end, &text);
        if let Some(f) = self.0.on_text.take() {
            f();
        }
        Ok(change)
    }
    fn GetFormattedText(&self, _: i32, _: i32) -> Result<IDataObject> {
        Err(E_NOTIMPL.into())
    }
    fn GetEmbedded(&self, _: i32, _: *const GUID, _: *const GUID) -> Result<IUnknown> {
        Err(E_NOTIMPL.into())
    }
    fn QueryInsertEmbedded(&self, _: *const GUID, _: *const FORMATETC) -> Result<BOOL> {
        Ok(false.into())
    }
    fn InsertEmbedded(&self, _: u32, _: i32, _: i32, _: Ref<IDataObject>) -> Result<TS_TEXTCHANGE> {
        Err(E_NOTIMPL.into())
    }
    fn InsertTextAtSelection(
        &self,
        flags: u32,
        text: &PCWSTR,
        length: u32,
        to_start: *mut i32,
        to_end: *mut i32,
        to_change: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        let (start, end) = self.0.selection.get();
        let query = flags & TS_IAS_QUERYONLY != 0;
        let change = if query { None } else { Some(self.0.put(start, end, &given(text, length))) };
        let runs = if query { None } else { self.0.on_text.take() };
        if let Some(f) = runs {
            f();
        }
        // SAFETY: TSF's out parameters, null where it wants none.
        unsafe {
            if let (Some(a), Some(b)) = (to_start.as_mut(), to_end.as_mut()) {
                (*a, *b) = (start, change.map_or(end, |c| c.acpNewEnd));
            }
            if let (Some(to), Some(change)) = (to_change.as_mut(), change) {
                *to = change;
            }
        }
        Ok(())
    }
    fn InsertEmbeddedAtSelection(
        &self,
        _: u32,
        _: Ref<IDataObject>,
        _: *mut i32,
        _: *mut i32,
        _: *mut TS_TEXTCHANGE,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn RequestSupportedAttrs(&self, _: u32, _: u32, _: *const GUID) -> Result<()> {
        Ok(())
    }
    fn RequestAttrsAtPosition(&self, _: i32, _: u32, _: *const GUID, _: u32) -> Result<()> {
        Ok(())
    }
    fn RequestAttrsTransitioningAtPosition(&self, _: i32, _: u32, _: *const GUID, _: u32) -> Result<()> {
        Ok(())
    }
    fn FindNextAttrTransition(
        &self,
        _: i32,
        halt: i32,
        _: u32,
        _: *const GUID,
        _: u32,
        next: *mut i32,
        found: *mut BOOL,
        offset: *mut i32,
    ) -> Result<()> {
        // SAFETY: TSF's out parameters.
        unsafe { (*next, *found, *offset) = (halt, false.into(), 0) };
        Ok(())
    }
    fn RetrieveRequestedAttrs(&self, _: u32, to: *mut TS_ATTRVAL, fetched: *mut u32) -> Result<()> {
        let scopes = self.0.scopes.borrow().clone();
        // SAFETY: as above, with room for one.
        unsafe {
            *fetched = (!scopes.is_empty()).into();
            if !scopes.is_empty() {
                let scope: ITfInputScope = Scopes(scopes, self.0.scopes_fail.get()).into();
                let value = VARIANT::from(scope.cast::<IUnknown>()?);
                to.write(TS_ATTRVAL { idAttr: GUID_PROP_INPUTSCOPE, dwOverlapId: 0, varValue: value });
            }
        }
        Ok(())
    }
    fn GetEndACP(&self) -> Result<i32> {
        Ok(self.0.text.borrow().len() as i32)
    }
    fn GetActiveView(&self) -> Result<u32> {
        Ok(1)
    }
    fn GetACPFromPoint(&self, _: u32, _: *const POINT, _: u32) -> Result<i32> {
        Err(E_NOTIMPL.into())
    }
    fn GetTextExt(&self, _: u32, start: i32, end: i32, to: *mut RECT, clipped: *mut BOOL) -> Result<()> {
        let at = match self.0.layout.get() {
            Layout::None => return Err(TS_E_NOLAYOUT.into()),
            Layout::OutOfSight => RECT::default(),
            Layout::Untold => return Err(E_NOTIMPL.into()),
            Layout::At => {
                let top = 100 + self.0.down.get();
                RECT { left: 100 + start * 10, top, right: 100 + end * 10, bottom: top + 20 }
            }
        };
        // SAFETY: as above.
        unsafe { (*to, *clipped) = (at, false.into()) };
        Ok(())
    }
    fn GetScreenExt(&self, _: u32) -> Result<RECT> {
        Ok(RECT { left: 0, top: 0, right: 1_000, bottom: 1_000 })
    }
    fn GetWnd(&self, _: u32) -> Result<HWND> {
        Ok(self.0.window.get())
    }
}

fn given(text: &PCWSTR, length: u32) -> Vec<u16> {
    if text.is_null() {
        return Vec::new();
    }
    // SAFETY: TSF's text, of the length it says.
    unsafe { std::slice::from_raw_parts(text.0, length as usize) }.to_vec()
}

impl ITfContextOwnerCompositionSink_Impl for Store_Impl {
    fn OnStartComposition(&self, _: Ref<ITfCompositionView>) -> Result<BOOL> {
        if let Some(f) = self.0.on_start.take() {
            f();
        }
        Ok((!self.0.no_composition.get()).into())
    }
    fn OnUpdateComposition(&self, _: Ref<ITfCompositionView>, _: Ref<ITfRange>) -> Result<()> {
        Ok(())
    }
    fn OnEndComposition(&self, _: Ref<ITfCompositionView>) -> Result<()> {
        Ok(())
    }
}

struct Program {
    field: Rc<Page>,
    context: ITfContext,
    document: ITfDocumentMgr,
    client: u32,
    manager: ITfThreadMgr,
    service: ComObject<TextService>,
    engine: Engine,
    _one: MutexGuard<'static, ()>,
}

const LEFT: usize = 0x25;

fn key(c: char) -> usize {
    c.to_ascii_uppercase() as usize
}

fn reads() -> u32 {
    scope::READS.get()
}

impl Program {
    fn new() -> Program {
        scope::READS.set(0);
        let one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        HELD.store(0, Ordering::Relaxed);
        let engine = Engine::start();
        let field = Rc::new(Page::default());
        // SAFETY: this test's own thread, and objects used on it alone.
        let (context, document, manager, client) = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            // no key of whoever used the machine last is down
            SetKeyboardState(&[0; 256]).unwrap();
            let window =
                CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, 9, 9, None, None, None, None);
            field.window.set(window.unwrap());
            let manager: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).unwrap();
            // without the machine's own text services, of which this one may be the one in use
            let mut program = 0;
            manager.cast::<ITfThreadMgrEx>().unwrap().ActivateEx(&mut program, TF_TMAE_NOACTIVATETIP).unwrap();
            let document = manager.CreateDocumentMgr().unwrap();
            let context = Program::push(&document, program, &field);
            manager.SetFocus(&document).unwrap();
            (context, document, manager, program)
        };
        let service = ComObject::new(TextService::new());
        service.to_interface::<ITfTextInputProcessorEx>();
        service.turn_on(&manager, client).unwrap();
        service.raised.set(false);
        let program = Program { field, context, document, client, manager, service, engine, _one: one };
        program.connect();
        program
    }

    // another field over those of the document
    fn push(document: &ITfDocumentMgr, client: u32, field: &Rc<Page>) -> ITfContext {
        let (mut context, mut cookie) = (None, 0);
        let store: ITextStoreACP = Store(Here::new(field.clone())).into();
        // SAFETY: on the document's thread; out parameters.
        unsafe { document.CreateContext(client, 0, &store, &mut context, &mut cookie).unwrap() };
        let context = context.unwrap();
        // SAFETY: as above.
        unsafe { document.Push(&context).unwrap() };
        context
    }

    fn connect(&self) {
        let up = (0..500).any(|_| {
            self.service.focus(Some(&self.context), true);
            std::thread::sleep(Duration::from_millis(10));
            self.service.link.borrow().as_ref().is_some_and(Link::is_up)
        });
        assert!(up, "no connection");
    }

    // A key as a program gives it: asked about first, and the program's own where it is not taken.
    fn press(&self, key: usize) -> bool {
        let keys: ITfKeyEventSink = self.service.to_interface();
        let (w, l) = (WPARAM(key), LPARAM(1));
        // SAFETY: on the service's thread.
        unsafe {
            let taken = keys.OnTestKeyDown(&self.context, w, l).unwrap().as_bool()
                && keys.OnKeyDown(&self.context, w, l).unwrap().as_bool();
            if !taken && matches!(key, 0x41..=0x5a | 0x20) {
                self.field.types(&char::from(key as u8).to_ascii_lowercase().to_string());
            }
            let _ = keys.OnTestKeyUp(&self.context, w, LPARAM(0xc000_0001_u32 as isize));
            taken
        }
    }

    fn types(&self, letters: &str) {
        letters.chars().for_each(|c| {
            self.press(key(c));
        });
    }

    // as the program does for a click elsewhere
    fn ends_the_code(&self) {
        let ends: ITfContextOwnerCompositionServices = self.context.cast().unwrap();
        // SAFETY: all of them.
        unsafe { ends.TerminateComposition(None).unwrap() };
    }

    fn window(&self) -> Option<Rc<Window>> {
        self.service.window().filter(|w| w.visible())
    }

    fn mode(&self) -> String {
        let mode = self.service.on.borrow().as_ref().unwrap().mode.clone();
        // SAFETY: on its own thread.
        let text = unsafe { mode.to_interface::<ITfLangBarItemButton>().GetText() }.unwrap();
        String::from_utf16(&text).unwrap()
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.service.turn_off();
        // SAFETY: what `new` made.
        unsafe {
            let _ = self.manager.Deactivate();
            let _ = DestroyWindow(self.field.window.get());
        }
    }
}

#[test]
fn letters_compose_and_a_space_commits() {
    let p = Program::new();
    p.types("nih");
    assert_eq!(p.field.text(), "ni h");
    assert!(p.window().is_some());
    p.types(" ");
    assert_eq!((p.field.text().as_str(), p.field.selection.get()), ("NIH", (3, 3)));
    assert!(p.window().is_none());
    p.types("ab");
    p.press(0x1b);
    assert_eq!(p.field.text(), "NIH");
    assert!(p.service.field().is_some_and(|f| !f.text.composing()));
}

const ADD: u16 = 0x41;

fn held(down: &[VIRTUAL_KEY]) {
    let mut keys = [0; 256];
    for key in down {
        keys[usize::from(key.0)] = 0x80;
    }
    // SAFETY: this thread's own state.
    unsafe { SetKeyboardState(&keys).unwrap() };
}

impl Program {
    // the user's shortcuts with Alt, read again as the field is come to again
    fn keeps(&self, keys: &[HeldKey]) {
        HELD_KEYS.set(keys.to_vec());
        self.service.focus(Some(&self.context), true);
    }

    // Ctrl+Alt+Shift+A, its toggle so after it
    fn adds(&self, toggled: bool) -> bool {
        TOGGLED.set(toggled.then_some(ADD).into_iter().collect());
        held(&[VK_SHIFT, VK_CONTROL, VK_MENU]);
        let keys: ITfKeyEventSink = self.service.to_interface();
        let id = kept_id(HeldKey::new(true, true, ADD));
        // SAFETY: on the service's thread.
        let taken = unsafe { keys.OnPreservedKey(&self.context, &id) }.unwrap().as_bool();
        // what was sent comes while they are held or after
        self.press(NOTHING.0.into());
        held(&[]);
        self.press(NOTHING.0.into());
        taken
    }
}

fn adding() -> Program {
    let p = Program::new();
    REFUSED.set(false);
    p.keeps(&[HeldKey::new(true, true, ADD)]);
    NOTHINGS.store(0, Ordering::Relaxed);
    p
}

#[test]
fn a_shortcut_with_alt_is_heard_from_a_program_that_tells_of_no_such_key() {
    let p = adding();
    // pressed and held, and pressed again: a key held would take the leave to the front back each time
    assert!([true, true, false].map(|on| p.adds(on)).iter().all(|&taken| taken));
    assert_eq!(p.engine.model().shortcuts, [(ADD, false, 1), (ADD, true, 1), (ADD, false, 2)]);
    assert!(p.engine.model().heard.iter().all(|r| !matches!(r, Request::Seen { key, .. } if key.vk == NOTHING.0)));
    let n = HeldKey::new(true, false, 0x4e);
    p.keeps(&[n]);
    assert!(!p.adds(true), "the user set another");
    assert_eq!(*p.service.kept.borrow(), [n]);
    HELD_KEYS.take();
}

#[test]
fn a_shortcut_with_alt_that_is_not_taken_opens_no_menu_either() {
    let p = adding();
    p.engine.model().deaf = true;
    assert!(!p.adds(true));
    assert_eq!(NOTHINGS.load(Ordering::Relaxed), 1);
    HELD_KEYS.take();
}

#[test]
fn a_shortcut_with_alt_after_its_letter_was_typed_is_no_repeat() {
    let p = adding();
    assert!(p.adds(true));
    p.press(ADD.into());
    assert!(p.adds(true));
    assert_eq!(p.engine.model().shortcuts.iter().map(|s| s.1).collect::<Vec<_>>(), [false, false]);
    HELD_KEYS.take();
}

#[test]
fn a_shortcut_with_alt_that_was_refused_is_asked_for_again() {
    let p = Program::new();
    let add = HeldKey::new(true, true, ADD);
    REFUSED.set(true);
    p.keeps(&[add]);
    assert!(p.service.kept.borrow().is_empty());
    REFUSED.set(false);
    p.keeps(&[add]);
    assert_eq!(*p.service.kept.borrow(), [add]);
    HELD_KEYS.take();
}

#[test]
fn an_alt_with_ctrl_held_leaves_the_words_that_may_follow() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("nih ");
    assert!(p.service.window_visible());
    held(&[VK_CONTROL]);
    p.press(VK_MENU.0.into());
    held(&[]);
    assert!(p.service.window_visible());
    assert!(!p.engine.model().heard.iter().any(|r| matches!(r, Request::Reset { .. })));
}

// the shortcut to add a word, given up half way or pressed: what it is asked for with stays till then
#[test]
fn an_alt_that_ctrl_or_shift_joins_leaves_the_words_that_may_follow() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("nih ");
    let keys: ITfKeyEventSink = p.service.to_interface();
    let alt = WPARAM(VK_MENU.0.into());
    // SAFETY: on the service's thread.
    let down = |w: WPARAM| assert!(!unsafe { keys.OnTestKeyDown(&p.context, w, LPARAM(1)) }.unwrap().as_bool());
    // SAFETY: as above.
    let up = |w: WPARAM| {
        let let_go = LPARAM(0xc000_0001_u32 as isize);
        // SAFETY: as above.
        assert!(!unsafe { keys.OnTestKeyUp(&p.context, w, let_go) }.unwrap().as_bool());
    };
    for joins in [VK_CONTROL, VK_SHIFT] {
        down(alt);
        assert!(p.service.window_visible());
        held(&[VK_MENU]);
        down(WPARAM(joins.0.into()));
        up(WPARAM(joins.0.into()));
        held(&[]);
        up(alt);
        assert!(p.service.window_visible(), "{joins:?}");
    }
    down(alt);
    up(alt);
    assert!(!p.service.window_visible());
}

#[test]
fn a_cursor_moved_in_the_code_moves_in_the_field() {
    let p = Program::new();
    p.types("niha");
    p.press(LEFT);
    assert_eq!(p.field.selection.get(), (4, 4));
    p.types("x");
    assert_eq!((p.field.text().as_str(), p.field.selection.get()), ("ni hx a", (5, 5)));
}

#[test]
fn a_program_that_lets_nothing_in_at_once_gets_it_all_later_in_order() {
    let p = Program::new();
    p.types("ni");
    p.field.puts_off.set(true);
    p.types("h ab ");
    assert!(p.press(key('c')));
    assert_eq!(p.field.text(), "ni");
    p.field.lets_in();
    assert_eq!(p.field.text(), "NIHABc");
    p.types(" ");
    assert_eq!(p.field.text(), "NIHABC");
}

#[test]
fn an_edit_put_off_does_not_undo_a_later_one() {
    let p = Program::new();
    p.types("ni");
    p.field.puts_off.set(true);
    p.service.pick(0);
    p.field.puts_off.set(false);
    p.types("h");
    assert_eq!(p.field.text(), "一h");
    p.field.lets_in();
    assert_eq!(p.field.text(), "一h");
}

#[test]
fn a_read_only_field_gets_no_key_taken() {
    let p = Program::new();
    p.field.says_read_only.set(true);
    let before = p.engine.model().heard.len();
    assert!(!p.press(key('n')));
    assert_eq!(p.engine.model().heard.len(), before, "not even asked");
    p.field.says_read_only.set(false);
    p.field.read_only.set(true);
    let resets = p.engine.resets();
    assert!(!p.press(key('n')));
    assert_eq!(p.engine.resets(), resets + 1);
    p.field.read_only.set(false);
    p.types("a ");
    assert!(p.field.text().ends_with('A') && !p.field.text().contains('N'), "{}", p.field.text());
}

#[test]
fn the_text_before_the_cursor_is_told_once_a_word_with_its_first_letter() {
    let p = Program::new();
    assert_eq!(p.engine.told_before(), [""; 0]);
    p.types("ni ");
    assert_eq!(p.engine.told_before(), [""], "nothing there is told too");
    p.field.types("😀，你好");
    p.types("hao ");
    assert_eq!(p.engine.told_before(), ["NI😀，你好"]);
    // no other key asks, nor a letter let go
    let were = reads();
    p.press(LEFT);
    p.types(" 1");
    assert_eq!((p.engine.told_before().len(), reads()), (0, were));
}

#[test]
fn no_more_than_the_end_of_a_long_text_is_read_and_no_half_of_a_character() {
    let p = Program::new();
    p.field.types(&"字".repeat(100));
    p.types("a ");
    assert_eq!(p.engine.told_before(), ["字".repeat(BEFORE_MOST)]);
    p.field.types(&("😀".repeat(100) + "a"));
    p.types("a ");
    assert_eq!(p.engine.told_before(), ["😀".repeat(BEFORE_MOST / 2 - 1) + "a"]);
}

#[test]
fn what_is_selected_is_not_before_the_cursor() {
    let p = Program::new();
    p.field.types("今天天气");
    p.field.selection.set((2, 4));
    p.types("a");
    assert_eq!(p.engine.told_before(), ["今天"]);
}

#[test]
fn no_text_is_read_in_a_password_private_field_or_terminal() {
    for scope in [IS_PASSWORD, IS_PRIVATE, IS_DEFAULT] {
        let p = Program::new();
        *p.field.scopes.borrow_mut() = vec![scope];
        p.service.terminal.set(scope == IS_DEFAULT);
        p.field.types("hunter");
        p.types("ab ");
        assert_eq!((p.engine.told_before().len(), reads()), (0, 0), "{scope:?}");
    }
}

#[test]
fn a_program_that_tells_no_text_has_none_told_and_types_all_the_same() {
    let p = Program::new();
    p.field.types("x");
    p.field.mute.set(true);
    p.types("a ");
    assert_eq!((p.engine.told_before().len(), p.field.text().as_str()), (0, "xA"));
    p.field.mute.set(false);
    // it lets nothing be read at once: later is too late
    p.field.puts_off.set(true);
    p.types("a");
    p.field.lets_in();
    p.types(" ");
    assert_eq!((p.engine.told_before().len(), p.field.text().as_str()), (0, "xAA"));
}

#[test]
fn a_field_tsf_stands_in_for_is_not_an_empty_one() {
    let p = Program::new();
    p.field.stands_in.set(true);
    p.service.focus(None, false);
    p.service.focus(Some(&p.context), false);
    p.types("a ");
    assert_eq!(p.engine.told_before(), [""; 0]);
}

#[test]
fn a_program_slow_to_tell_its_text_is_asked_once_and_then_left_alone_for_a_while() {
    let p = Program::new();
    p.field.types("今天");
    p.field.slow.set(SLOW);
    p.types("a ");
    assert_eq!(p.engine.told_before(), ["今天"]);
    let were = reads();
    assert_eq!(were, 1);
    p.types("b ");
    p.field.slow.set(Duration::ZERO);
    p.types("a ");
    assert_eq!((p.engine.told_before().len(), reads()), (0, were));
    p.service.rests.set(0);
    p.types("a ");
    assert_eq!(p.engine.told_before(), ["今天ABA"]);
}

#[test]
fn a_program_that_held_the_user_up_to_tell_its_text_is_not_asked_again_for_an_hour() {
    let p = Program::new();
    p.field.types("今天");
    p.field.slow.set(HOLDS);
    p.types("a ");
    p.field.slow.set(Duration::ZERO);
    assert_eq!((p.engine.told_before(), p.service.rests.get()), (vec!["今天".to_owned()], 0));
    p.types("b ");
    assert_eq!((p.engine.told_before().len(), reads()), (0, 1));
    HELD.store(now_ms() as i64, Ordering::Relaxed);
    p.types("a ");
    assert_eq!(reads(), 2);
}

#[test]
fn a_key_the_engine_took_long_to_be_asked_about_is_one_key() {
    let p = Program::new();
    p.engine.model().thinks = Duration::from_millis(SAME_KEY_MS as u64 + 50);
    p.types("a");
    let of = |r: &Request| match r {
        Request::WouldTake { key, .. } | Request::Key { key, .. } if !key.up => Some(key.time_ms),
        _ => None,
    };
    let times: Vec<i64> = p.engine.model().heard.iter().filter_map(of).collect();
    assert!(times.len() == 2 && times[0] == times[1], "{times:?}");
    assert_eq!(reads(), 1);
}

#[test]
fn a_program_run_as_administrator_is_typed_in_and_its_text_not_read() {
    let p = Program::new();
    p.service.raised.set(true);
    p.field.types("今天");
    p.types("a ");
    assert_eq!((p.engine.told_before().len(), reads(), p.field.text().as_str()), (0, 0, "今天A"));
}

#[test]
fn english_that_goes_to_the_program_has_the_text_read_at_a_words_first_letter() {
    let p = Program::new();
    p.engine.model().english = true;
    p.types("abc de");
    assert_eq!(p.engine.told_before(), ["", "abc "]);
    // the cursor may be elsewhere after a click
    let mut state = [0; 256];
    state[usize::from(VK_LBUTTON.0)] = 1;
    // SAFETY: this thread's own state of the keys.
    unsafe { SetKeyboardState(&state).unwrap() };
    p.types("fg");
    assert_eq!(p.engine.told_before(), ["abc de"]);
    p.service.turn(true);
    p.types("a");
    assert_eq!(p.engine.told_before(), ["abc defg"]);
    // SAFETY: as above.
    unsafe { SetKeyboardState(&[0; 256]).unwrap() };
}

// the left button pressed and let go, as this thread's keys have it
fn click(times: u8) {
    let mut state = [0; 256];
    state[usize::from(VK_LBUTTON.0)] = times % 2;
    // SAFETY: this thread's own state of the keys.
    unsafe { SetKeyboardState(&state).unwrap() };
}

#[test]
fn a_click_between_two_words_is_told_once_where_no_text_is_read_too() {
    for raised in [false, true] {
        let p = Program::new();
        p.service.raised.set(raised);
        p.types("ni ");
        p.engine.told_clicks();
        p.types("hao ");
        assert_eq!(p.engine.told_clicks(), 0, "nothing was clicked");
        click(1);
        p.types("hao ");
        assert_eq!((p.engine.told_clicks(), p.engine.resets()), (1, 0), "{raised}");
        // the words offered after one go with the place they were offered at
        p.engine.model().follows = true;
        p.types("ni ");
        click(2);
        p.press(0x31);
        assert!(p.engine.gave_up_first() && p.engine.told_clicks() == 0, "{raised}");
    }
}

#[test]
fn a_press_on_our_window_or_a_keyboard_on_the_screen_leaves_what_is_offered() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("ni ");
    pump();
    let window = p.window().unwrap();
    let (item, corner) = (window.middle(Target::Item(1)).unwrap(), LPARAM(0));
    // on no candidate; down on one and up beside it; and the second of a double click
    for (n, (message, down, up)) in
        [(WM_LBUTTONDOWN, corner, corner), (WM_LBUTTONDOWN, item, corner), (WM_LBUTTONDBLCLK, item, item)]
            .into_iter()
            .enumerate()
    {
        click(n as u8 + 1);
        mouse(&window, message, 0, down);
        mouse(&window, WM_LBUTTONUP, 0, up);
        p.engine.model().heard.clear();
        p.press(0x31);
        assert!(!p.engine.gave_up_first(), "{n}");
        p.types("ni ");
        pump();
    }
    OVER.set(false);
    click(0);
    p.engine.model().heard.clear();
    p.press(0x31);
    OVER.set(true);
    assert!(!p.engine.gave_up_first());
}

#[test]
fn a_click_in_the_middle_of_a_code_leaves_it_to_the_program() {
    let p = Program::new();
    p.types("ni");
    p.engine.told_clicks();
    click(1);
    p.types("hao ");
    assert_eq!((p.engine.told_clicks(), p.engine.resets(), p.field.text().as_str()), (0, 0, "NIHAO"));
    click(0);
}

#[test]
fn a_notice_alone_goes_by_itself_and_words_stay() {
    let p = Program::new();
    // SAFETY: the window's own.
    let time = |p: &Program| unsafe {
        SendMessageW(p.window().unwrap().hwnd(), WM_TIMER, Some(WPARAM(1)), None);
    };
    p.engine.model().tip = "全角".into();
    p.types("ni ");
    // SAFETY: its own window's timer, set again as it was.
    assert!(unsafe { KillTimer(Some(p.window().unwrap().hwnd()), 1) }.is_ok());
    time(&p);
    assert!(p.window().is_none() && p.service.shown.borrow().tip.is_empty());
    p.engine.model().follows = true;
    p.types("ni ");
    pump();
    assert!(p.window().is_some());
    // SAFETY: its own window's timer, of which there is none.
    assert!(unsafe { KillTimer(Some(p.window().unwrap().hwnd()), 1) }.is_err());
    time(&p);
    assert!(p.window().is_some(), "a message on its way as they came");
}

#[test]
fn a_passwords_keys_are_the_programs_and_the_engine_hears_none() {
    for scope in [IS_PASSWORD, IS_NUMERIC_PIN] {
        let p = Program::new();
        *p.field.scopes.borrow_mut() = vec![IS_DEFAULT, scope];
        p.types("ni ");
        let heard = std::mem::take(&mut p.engine.model().heard);
        assert!(
            !heard.iter().any(|r| matches!(r, Request::WouldTake { .. } | Request::Key { .. } | Request::Seen { .. }))
        );
        assert!(matches!(heard.last(), Some(Request::Focus { field: message::Field { secret: true, .. }, .. })));
        p.field.scopes.borrow_mut().clear();
        p.types("a ");
        assert_eq!(p.field.text(), "ni A");
    }
}

// what is due on this thread is done
fn pump() {
    let mut message = MSG::default();
    // SAFETY: this thread's own messages.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
    }
}

// with its shadow, once it is drawn
fn on_screen(window: &Window) -> RECT {
    pump();
    let mut at = RECT::default();
    // SAFETY: the window's own, an out parameter.
    unsafe {
        assert!(IsWindowVisible(window.hwnd()).as_bool());
        GetWindowRect(window.hwnd(), &mut at).unwrap();
    }
    at
}

fn heard_a_key(p: &Program) -> bool {
    let of_a_key = |r: &Request| matches!(r, Request::WouldTake { .. } | Request::Key { .. } | Request::Seen { .. });
    p.engine.model().heard.iter().any(of_a_key)
}

#[test]
fn nothing_stays_on_show_over_a_field_whose_keys_are_its_own() {
    let offers = |p: &Program| {
        p.engine.model().follows = true;
        p.types("ni ");
        assert!(p.window().is_some());
        // a window there after this is one that stayed
        p.engine.model().follows = false;
    };
    let p = Program::new();
    offers(&p);
    *p.field.scopes.borrow_mut() = vec![IS_PASSWORD];
    p.types("x");
    assert!(p.window().is_none() && p.service.shown.borrow().candidates.is_empty());
    p.field.scopes.borrow_mut().clear();
    offers(&p);
    p.field.says_read_only.set(true);
    p.types("x");
    assert!(p.window().is_none());
    p.field.says_read_only.set(false);
    offers(&p);
    *p.field.scopes.borrow_mut() = vec![IS_PRIVATE];
    p.types("x");
    p.press(0x1b);
    assert!(p.window().is_none());
}

#[test]
fn what_is_no_longer_offered_goes_before_the_program_lets_anything_in() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("ni ");
    p.engine.model().follows = false;
    p.field.puts_off.set(true);
    p.service.toggle();
    assert!(p.window().is_none());
}

#[test]
fn a_field_not_read_yet_has_its_keys_itself_as_it_may_be_a_passwords() {
    for scope in [IS_PASSWORD, IS_DEFAULT] {
        let p = Program::new();
        p.service.focus(None, false);
        p.engine.model().heard.clear();
        p.field.puts_off.set(true);
        *p.field.scopes.borrow_mut() = vec![scope];
        p.service.focus(Some(&p.context), false);
        p.types("ni");
        assert!(!heard_a_key(&p) && p.window().is_none());
        p.field.lets_in();
        // the rest of the word goes where its beginning went
        p.types("h ");
        assert_eq!(p.field.text(), "nih ");
        p.types("a ");
        let up = p.service.link.borrow().as_ref().is_some_and(Link::is_up);
        assert!(up, "the engine was given up: {:?}", p.engine.model().heard);
        let secret = scope == IS_PASSWORD;
        assert_eq!(p.engine.fields().last().unwrap().1, message::Field { secret, ..message::Field::default() });
        assert_eq!((heard_a_key(&p), p.field.text().as_str()), (!secret, if secret { "nih a " } else { "nih A" }));
    }
}

#[test]
fn only_the_word_begun_in_a_field_not_read_yet_goes_on_as_letters() {
    let p = Program::new();
    p.service.focus(None, false);
    p.field.puts_off.set(true);
    p.service.focus(Some(&p.context), false);
    p.types("ni ");
    p.field.lets_in();
    p.types("hao ");
    assert_eq!(p.field.text(), "ni HAO");
}

#[test]
fn a_window_is_not_lost_to_a_layout_in_which_nothing_can_be_read() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("ni ");
    p.field.refuses.set(true);
    // TSF itself asks for a lock before it tells of one
    let sink: ITfTextLayoutSink = p.service.to_interface();
    // SAFETY: as TSF calls it, with no view.
    unsafe { sink.OnLayoutChange(&p.context, TF_LC_CHANGE, None).unwrap() };
    assert!(p.window().is_some());
    // what it has is old after an answer
    p.service.toggle();
    assert!(p.window().is_none());
}

#[test]
fn a_field_found_to_be_another_while_a_code_is_typed_keeps_its_letters() {
    for scope in [IS_PRIVATE, IS_PASSWORD] {
        let p = Program::new();
        p.types("a ");
        p.field.puts_off.set(true);
        *p.field.scopes.borrow_mut() = vec![scope];
        p.types("n");
        assert_eq!(p.engine.model().code, "n", "as it was known");
        p.field.lets_in();
        assert_eq!((p.field.text().as_str(), p.engine.model().code.as_str()), ("An", ""));
        assert!(p.window().is_none());
        assert_ne!(p.engine.fields().last().unwrap().1, message::Field::default());
        p.types("i b ");
        assert_eq!(p.field.text(), if scope == IS_PASSWORD { "Ani b " } else { "Ani B" });
    }
}

#[test]
fn a_kind_that_does_not_read_is_what_it_was_and_teaches_nothing_where_none_was() {
    let p = Program::new();
    *p.field.scopes.borrow_mut() = vec![IS_PRIVATE];
    p.types("a ");
    let told = p.engine.fields().len();
    p.field.scopes_fail.set(true);
    p.types("a ");
    assert_eq!(p.engine.fields().len(), told);
    p.service.focus(None, false);
    p.service.focus(Some(&p.context), false);
    assert_eq!(p.engine.fields().last().unwrap().1, UNTOLD);
    p.types("a ");
    assert_eq!(p.field.text(), "AAA");
}

#[test]
fn words_offered_with_nothing_typed_follow_the_text() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("ni ");
    let top = || on_screen(&p.window().unwrap()).top;
    let before = top();
    p.field.down.set(50);
    let sink = p.field.sink.borrow().clone().unwrap();
    // SAFETY: not in a lock.
    unsafe { sink.OnLayoutChange(TS_LC_CHANGE, 1).unwrap() };
    assert_eq!(top(), before + 50);
}

#[test]
fn the_engine_is_told_what_a_field_is_and_when_it_turns_into_another() {
    let p = Program::new();
    let kind = |p: &Program| p.engine.fields().last().unwrap().1;
    assert_eq!(kind(&p), message::Field::default());
    *p.field.scopes.borrow_mut() = vec![IS_PRIVATE];
    p.types("ni");
    assert_eq!(
        (kind(&p), p.field.text().as_str()),
        (message::Field { private: true, ..message::Field::default() }, "ni")
    );
    // a code begun in it ends in it
    p.field.scopes.borrow_mut().clear();
    let told = p.engine.fields().len();
    p.types("h ");
    assert_eq!(p.engine.fields().len(), told);
    p.types("a ");
    assert_eq!((kind(&p), p.engine.fields().len()), (message::Field::default(), told + 1));
    assert_eq!(p.field.text(), "NIHA");
}

#[test]
fn only_what_was_typed_goes_into_a_field_that_turned_into_a_password_and_once() {
    // `there` let in, then `late` put off till the field has turned
    let types = |there: &str, late: &str| {
        let p = Program::new();
        p.types(there);
        p.field.puts_off.set(true);
        p.types(late);
        p.field.scopes.borrow_mut().push(IS_PASSWORD);
        p.field.lets_in();
        (p.field.text(), p.service.composing())
    };
    let left = |text: &str| (text.to_owned(), false);
    assert_eq!(types("nihao", " "), left("nihao"), "the word chosen for it does not");
    assert_eq!(types("nihao", " a"), left("nihaoa"));
    assert_eq!(types("", "ni "), left("ni"), "nothing of it was there yet");
    assert_eq!(types("ni", "h"), left("nih"));
    // a talk begun on a code, whose letters the engine gives back
    let p = Program::new();
    p.types("ni");
    p.field.puts_off.set(true);
    let text = p.service.field().unwrap().text;
    text.add(&Shown { commit: "ni".into(), ..Shown::default() }, false);
    text.add(&Shown { preedit: "a b".into(), preedit_cursor: 3, ..Shown::default() }, true);
    p.service.put(&text);
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.lets_in();
    assert_eq!((p.field.text(), p.service.composing()), left("ni"));
    drop((text, p));
    // the user has left it: a browser's context answers for the field they are in now
    let p = Program::new();
    p.types("ni");
    p.field.puts_off.set(true);
    p.types("h");
    p.service.focus(None, false);
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.lets_in();
    assert_eq!(p.field.text(), "ni");
}

#[test]
fn what_a_field_is_is_not_learned_while_the_program_keeps_it() {
    let p = Program::new();
    p.service.focus(None, false);
    p.field.puts_off.set(true);
    p.service.focus(Some(&p.context), false);
    assert_eq!(p.engine.fields().last().unwrap().1, UNTOLD);
    p.field.lets_in();
    p.types("a ");
    assert_eq!(p.engine.fields().last().unwrap().1, message::Field::default());
}

#[test]
fn a_field_put_over_another_is_its_own_and_the_one_under_it_comes_back() {
    let p = Program::new();
    p.types("nih");
    let over = Rc::new(Page::default());
    over.window.set(p.field.window.get());
    let context = Program::push(&p.document, p.client, &over);
    assert_eq!(p.field.text(), "nih");
    assert!(p.window().is_none());
    let first = p.engine.fields()[0].0;
    let second = p.engine.fields().last().unwrap().0;
    assert!(second.is_some() && second != first);
    assert!(p.service.field().is_some_and(|f| f.text.context == context));
    // SAFETY: on the document's thread.
    unsafe { p.document.Pop(0).unwrap() };
    p.types("a ");
    assert_eq!((p.field.text().as_str(), over.text().as_str()), ("nihA", ""));
}

#[test]
fn a_program_that_allows_no_composition_gets_the_letters() {
    let p = Program::new();
    p.field.no_composition.set(true);
    p.types("ni");
    assert_eq!(p.field.text(), "ni");
    assert_eq!(p.engine.model().code, "");
}

#[test]
fn what_the_program_puts_in_itself_is_not_overwritten() {
    let p = Program::new();
    for key in [usize::from(VK_PACKET.0), 0x56] {
        p.types("nih");
        let mut held = [0_u8; 256];
        held[usize::from(VK_CONTROL.0)] = if key == 0x56 { 0x80 } else { 0 };
        // SAFETY: this thread's own state of the keys.
        unsafe { SetKeyboardState(&held).unwrap() };
        let keys: ITfKeyEventSink = p.service.to_interface();
        // SAFETY: on the service's thread.
        assert!(!unsafe { keys.OnTestKeyDown(&p.context, WPARAM(key), LPARAM(1)) }.unwrap().as_bool());
        p.field.types("[X]");
        // SAFETY: as above.
        unsafe { SetKeyboardState(&[0; 256]).unwrap() };
    }
    p.types("a ");
    assert_eq!(p.field.text(), "nih[X]nih[X]A");
}

#[test]
fn a_key_left_to_the_program_after_all_ends_the_code() {
    let p = Program::new();
    p.engine.model().leaves = Some(b'v'.into());
    p.types("nih");
    assert!(!p.press(key('v')));
    assert_eq!(p.engine.model().code, "");
    p.types("a ");
    assert_eq!(p.field.text(), "nihvA");
}

#[test]
fn what_the_program_puts_in_keeps_its_own_spaces() {
    let p = Program::new();
    // the program puts the end of the code off, and its own text goes into it first
    p.types("niha");
    p.field.puts_off.set(true);
    p.service.give_up();
    p.field.types("a b c");
    assert_eq!(p.field.text(), "ni haa b c");
    p.field.lets_in();
    assert_eq!(p.field.text(), "nihaa b c");
    assert_eq!(p.field.selection.get(), (9, 9));
    // what was still to come is the code's as well
    p.types("ni");
    p.field.puts_off.set(true);
    p.types("h");
    p.service.give_up();
    p.field.types("d e");
    p.field.lets_in();
    assert_eq!(p.field.text(), "nihaa b cnihd e");
    // in the middle of it
    p.types("niha");
    p.press(LEFT);
    p.field.types("f g");
    p.ends_the_code();
    assert_eq!(p.field.text(), "nihaa b cnihd enihf ga");
}

#[test]
fn a_letter_alone_is_written_again_as_its_field_turns_into_a_password() {
    // the last begins with a word chosen
    let codes = [("n", 0, true, true), ("n", 0, false, false), ("n", 1, true, false), ("ni", 0, true, false)];
    for (typed, back, secret, again) in codes.into_iter().chain([("iPhonehao", 0, true, false)]) {
        let p = Program::new();
        p.field.types("x");
        p.types("n");
        let (text, cursor) = (p.service.field().unwrap().text, typed.len() as u32 - back);
        text.add(&Shown { preedit: typed.into(), preedit_cursor: cursor, ..Shown::default() }, false);
        p.service.put(&text);
        if secret {
            p.field.scopes.borrow_mut().push(IS_PASSWORD);
        }
        *p.field.on_text.borrow_mut() = Some(Box::new(|| ()));
        p.ends_the_code();
        assert_eq!(p.field.on_text.borrow().is_none(), again, "{typed:?} {back} {secret}");
        let at = 1 + cursor as i32;
        assert_eq!((p.field.text(), p.field.selection.get()), (format!("x{typed}"), (at, at)));
    }
}

#[test]
fn what_is_still_to_go_in_when_the_program_ends_the_code_goes_in_once() {
    for (due, text) in [(" ", "NI"), ("h", "nih"), (" a", "NIa"), ("\u{1b}", "")] {
        let p = Program::new();
        p.types("ni");
        p.field.puts_off.set(true);
        due.chars().for_each(|c| {
            p.press(key(c));
        });
        assert_eq!(p.field.text(), "ni");
        p.field.puts_off.set(false);
        p.ends_the_code();
        assert_eq!(p.field.text(), text, "{due:?}");
        p.field.lets_in();
        assert_eq!(p.field.text(), text, "{due:?}");
        p.types("a ");
        assert_eq!(p.field.text(), format!("{text}A"));
    }
}

#[test]
fn letters_put_off_by_a_program_that_then_allows_no_composition_are_not_lost() {
    let p = Program::new();
    p.field.no_composition.set(true);
    p.field.puts_off.set(true);
    p.types("nih");
    assert_eq!(p.field.text(), "");
    p.field.lets_in();
    assert_eq!(p.field.text(), "nih");
    assert_eq!(p.engine.model().code, "");
}

#[test]
fn a_shift_alone_does_not_end_the_code() {
    let p = Program::new();
    p.types("ni");
    p.press(VK_SHIFT.0.into());
    p.types("h ");
    assert_eq!(p.field.text(), "NIH");
}

#[test]
fn an_alt_alone_takes_the_words_that_may_follow_away_and_not_a_code() {
    let p = Program::new();
    p.types("ni");
    assert!(!p.press(VK_MENU.0.into()));
    assert!(p.service.window_visible());
    p.engine.model().follows = true;
    p.types("h ");
    assert_eq!(p.field.text(), "NIH");
    assert!(p.service.window_visible());
    p.press(VK_SHIFT.0.into());
    assert!(p.service.window_visible());
    // all that Edge gives of it
    let keys: ITfKeyEventSink = p.service.to_interface();
    // SAFETY: on the service's thread.
    let up = unsafe { keys.OnTestKeyUp(&p.context, WPARAM(VK_MENU.0.into()), LPARAM(0xc000_0001_u32 as isize)) };
    assert!(!up.unwrap().as_bool());
    assert!(!p.service.window_visible());
}

#[test]
fn the_mode_is_the_engines_whenever_the_program_comes_back() {
    let p = Program::new();
    assert_eq!(p.mode(), "中");
    let focus: ITfThreadFocusSink = p.service.to_interface();
    // SAFETY: on the service's thread.
    unsafe { focus.OnKillThreadFocus().unwrap() };
    p.engine.model().english = true;
    // SAFETY: as above.
    unsafe { focus.OnSetThreadFocus().unwrap() };
    assert_eq!(p.mode(), "英");
    p.engine.model().english = false;
    // SAFETY: as above.
    unsafe { focus.OnSetThreadFocus().unwrap() };
    assert_eq!(p.mode(), "中", "even where it was not told it left");
}

#[test]
fn the_taskbar_turned_light_or_dark_is_heard_before_the_first_letter_and_with_the_focus_where_it_was() {
    unsafe extern "system" fn tell(window: HWND, of: LPARAM) -> BOOL {
        // SAFETY: a window of this thread; the name outlives the call.
        unsafe { SendMessageW(window, of.0 as u32, None, Some(LPARAM(w!("ImmersiveColorSet").as_ptr() as isize))) };
        true.into()
    }
    let p = Program::new();
    let mode = p.service.on.borrow().as_ref().unwrap().mode.clone();
    for message in [WM_SETTINGCHANGE, WM_SYSCOLORCHANGE] {
        mode.drawn_in_another_colour();
        // SAFETY: as Windows tells them, this thread's alone.
        let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(tell), LPARAM(message as isize)) };
        assert!(!mode.recoloured(), "{message:#x} was not heard");
    }
}

#[test]
fn the_window_that_hears_the_taskbar_goes_with_the_text_service() {
    let p = Program::new();
    let window = p.service.on.borrow().as_ref().unwrap().ear.as_ref().unwrap().window();
    // SAFETY: a plain question.
    let there = || unsafe { IsWindow(Some(window)) }.as_bool();
    assert!(there());
    p.service.turn_off();
    assert!(!there());
}

#[test]
fn a_click_on_the_mode_and_the_systems_switch_turn_it_once_each() {
    let p = Program::new();
    let mode = p.service.on.borrow().as_ref().unwrap().mode.to_interface::<ITfLangBarItemButton>();
    // SAFETY: on the service's thread.
    let open = unsafe {
        let all: ITfCompartmentMgr = p.manager.cast().unwrap();
        all.GetCompartment(&GUID_COMPARTMENT_KEYBOARD_OPENCLOSE).unwrap()
    };
    // SAFETY: as above.
    let is = || unsafe { i32::try_from(&open.GetValue().unwrap()).unwrap() };
    let turns = || p.engine.model().heard.iter().filter(|r| matches!(r, Request::Mode { .. })).count();
    let state = || (p.service.link.borrow().as_ref().map(|l| l.is_up()), p.engine.model().heard.clone());
    assert_eq!((is(), turns()), (1, 0), "{:?}", state());
    p.types("ni");
    assert_eq!(p.field.text(), "ni", "{:?}", state());
    let at = POINT::default();
    // SAFETY: as above.
    unsafe { mode.OnClick(TF_LBI_CLK_LEFT, at, std::ptr::null()).unwrap() };
    // left open: gVim gives no key on while it is closed
    assert_eq!((p.mode().as_str(), is(), turns(), p.field.text().as_str()), ("英", 1, 1, "ni"), "{:?}", state());
    // SAFETY: as above.
    unsafe { mode.OnClick(TF_LBI_CLK_LEFT, at, std::ptr::null()).unwrap() };
    assert_eq!((p.mode().as_str(), is(), turns()), ("中", 1, 2), "{:?}", state());
    p.types("ha");
    // SAFETY: as above.
    unsafe { open.SetValue(p.client, &VARIANT::from(0)).unwrap() };
    assert_eq!((p.mode().as_str(), is(), turns(), p.field.text().as_str()), ("英", 0, 3, "niha"));
    let before = p.engine.model().heard.len();
    // SAFETY: as above.
    unsafe { mode.OnClick(TF_LBI_CLK_RIGHT, at, std::ptr::null()).unwrap() };
    // what comes after is Windows' own: at the thread's first window, the menu's, it may turn the switch on
    assert_eq!(p.engine.model().heard[before], Request::Menu);
}

// gVim closes it at Esc and opens it again where text goes in; Ctrl+Space closes it too, in 英 that is open as well
#[test]
fn a_program_closes_the_switch_and_opens_it_again_as_it_was_and_ctrl_space_turns_it_over() {
    let p = Program::new();
    // SAFETY: on the service's thread.
    let (open, conversion) = unsafe {
        let all: ITfCompartmentMgr = p.manager.cast().unwrap();
        let of = |id| all.GetCompartment(id).unwrap();
        (of(&GUID_COMPARTMENT_KEYBOARD_OPENCLOSE), of(&GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION))
    };
    // SAFETY: as above.
    let set = |v: i32| unsafe { open.SetValue(p.client, &VARIANT::from(v)).unwrap() };
    // SAFETY: as above.
    let of = |c: &ITfCompartment| unsafe { i32::try_from(&c.GetValue().unwrap()).unwrap() };
    let now = || (p.mode(), of(&open), of(&conversion) & TF_CONVERSIONMODE_NATIVE as i32);
    let is = |mode: &str, open: i32, native: i32| (mode.to_string(), open, native);
    // nothing can be set while a change is told of: it is a little after
    let settles = |expected: (String, i32, i32), why: &str| {
        for _ in 0..100 {
            pump();
            if now() == expected {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(now(), expected, "{why}");
    };
    held(&[]);
    for (chinese, mode) in [(true, "中"), (false, "英")] {
        p.service.turn(chinese);
        settles(is(mode, 1, chinese.into()), "ours");
        set(0);
        settles(is("英", 0, 0), &format!("closed as the program has it, from {mode}"));
        p.service.focus(Some(&p.context), true);
        settles(is("英", 0, 0), "and left closed");
        set(1);
        settles(is(mode, 1, chinese.into()), &format!("opened again in {mode}"));
    }
    held(&[VK_CONTROL, VK_SPACE]);
    set(0);
    assert_eq!(p.mode(), "中");
    settles(is("中", 1, 1), "over from 英");
    set(0);
    settles(is("英", 0, 0), "closed by the user");
    set(1);
    settles(is("中", 1, 1), "opened by the user");
    held(&[]);
}

// Windows turns a new thread's switch off by itself, as a file dialog's, before anything is typed in there
#[test]
fn the_systems_switch_says_nothing_of_the_user_where_nothing_is_typed_in() {
    let p = Program::new();
    // SAFETY: on the service's thread.
    let open = unsafe {
        let all: ITfCompartmentMgr = p.manager.cast().unwrap();
        all.GetCompartment(&GUID_COMPARTMENT_KEYBOARD_OPENCLOSE).unwrap()
    };
    // SAFETY: as above.
    let set = |v: i32| unsafe { open.SetValue(p.client, &VARIANT::from(v)).unwrap() };
    let turns = || p.engine.model().heard.iter().filter(|r| matches!(r, Request::Mode { .. })).count();
    p.service.focus(None, false);
    set(0);
    assert_eq!(turns(), 0, "left the field");
    p.service.focus(Some(&p.context), true);
    // SAFETY: as above.
    let is = || unsafe { i32::try_from(&open.GetValue().unwrap()).unwrap() };
    assert_eq!((p.mode().as_str(), is()), ("中", 1), "put right");
    p.service.greeted.set(false);
    set(0);
    assert_eq!(turns(), 0, "before the engine told its mode");
    p.service.greeted.set(true);
    p.service.focus(Some(&p.context), true);
    assert_eq!((p.mode().as_str(), is()), ("中", 1), "put right");
    set(0);
    assert_eq!((p.mode().as_str(), turns()), ("英", 1), "the user's, in a field");
}

// which is chosen and all of them, at each change; None: no more of them
type Seen = Rc<RefCell<Vec<(Option<u32>, Vec<String>)>>>;

// a program that draws the candidates itself
#[implement(ITfUIElementSink, Agile = false)]
struct Game {
    manager: Here<ITfUIElementMgr>,
    seen: Here<Seen>,
}

impl Game_Impl {
    fn list(&self, id: u32) -> Result<()> {
        // SAFETY: on the manager's thread.
        unsafe {
            let list: ITfCandidateListUIElement = self.manager.GetUIElement(id)?.cast()?;
            let texts = (0..list.GetCount()?)
                .map(|i| Ok(String::from_utf16_lossy(&list.GetString(i)?)))
                .collect::<Result<Vec<_>>>()?;
            self.seen.borrow_mut().push((list.GetSelection().ok(), texts));
        }
        Ok(())
    }
}

impl ITfUIElementSink_Impl for Game_Impl {
    fn BeginUIElement(&self, id: u32, show: *mut BOOL) -> Result<()> {
        // SAFETY: the caller's own.
        unsafe { *show = false.into() };
        self.list(id)
    }
    fn UpdateUIElement(&self, id: u32) -> Result<()> {
        self.list(id)
    }
    fn EndUIElement(&self, _: u32) -> Result<()> {
        self.seen.borrow_mut().push((None, Vec::new()));
        Ok(())
    }
}

#[test]
fn a_program_that_shows_the_candidates_itself_gets_them_and_there_is_no_window() {
    let p = Program::new();
    let (manager, seen) = (p.manager.cast::<ITfUIElementMgr>().unwrap(), Rc::new(RefCell::new(Vec::new())));
    let game: ITfUIElementSink = Game { manager: Here::new(manager.clone()), seen: Here::new(seen.clone()) }.into();
    let source: ITfSource = p.manager.cast().unwrap();
    // SAFETY: the cookie this source gave is given back below.
    let cookie = unsafe { source.AdviseSink(&ITfUIElementSink::IID, &game).unwrap() };
    p.types("ni");
    assert!(p.window().is_none());
    let texts = p.service.shown.borrow().candidates.iter().map(|c| c.text.clone()).collect::<Vec<_>>();
    assert_eq!(seen.borrow().last().unwrap(), &(Some(0), texts.clone()));
    let told = seen.borrow().len();
    p.service.place_again();
    assert_eq!(seen.borrow().len(), told, "nothing new is not told");
    let list = p.service.list.borrow().clone().unwrap();
    let element = list.element().cast::<ITfCandidateListUIElementBehavior>().unwrap();
    // SAFETY: on its thread.
    unsafe {
        element.Show(true).unwrap();
        assert!(p.window().is_some() && element.IsShown().unwrap().as_bool());
        element.Show(false).unwrap();
        assert!(p.window().is_none() && !element.IsShown().unwrap().as_bool());
        assert!(element.SetSelection(texts.len() as u32).is_err());
        element.SetSelection(1).unwrap();
        element.Finalize().unwrap();
    }
    assert_eq!(p.field.text(), texts[1]);
    assert_eq!(seen.borrow().last().unwrap(), &(None, Vec::new()));
    p.types("ha");
    // SAFETY: as above.
    unsafe {
        let list = p.service.list.borrow().clone().unwrap();
        list.element().cast::<ITfCandidateListUIElementBehavior>().unwrap().Abort().unwrap();
        source.UnadviseSink(cookie).unwrap();
    }
    assert_eq!(p.field.text(), format!("{}ha", texts[1]));
    assert_eq!(p.engine.resets(), 1);
    p.types("ni");
    assert!(p.window().is_some());
}

// a program written as the UI-less documentation has it: nothing read in Begin, all of it in Update
#[implement(ITfUIElementSink, Agile = false)]
struct ByTheBook {
    game: Here<ITfUIElementSink>,
}

impl ITfUIElementSink_Impl for ByTheBook_Impl {
    fn BeginUIElement(&self, _: u32, show: *mut BOOL) -> Result<()> {
        // SAFETY: the caller's own.
        unsafe { *show = false.into() };
        Ok(())
    }
    fn UpdateUIElement(&self, id: u32) -> Result<()> {
        // SAFETY: on this thread, the number it was told.
        unsafe { self.game.UpdateUIElement(id) }
    }
    fn EndUIElement(&self, _: u32) -> Result<()> {
        Ok(())
    }
}

#[test]
fn a_program_that_reads_the_candidates_only_when_told_of_a_change_gets_the_first_key_s() {
    let p = Program::new();
    let (manager, seen) = (p.manager.cast::<ITfUIElementMgr>().unwrap(), Rc::new(RefCell::new(Vec::new())));
    let game = Game { manager: Here::new(manager), seen: Here::new(seen.clone()) }.into();
    let sink: ITfUIElementSink = ByTheBook { game: Here::new(game) }.into();
    let source: ITfSource = p.manager.cast().unwrap();
    // SAFETY: the cookie this source gave is given back below.
    let cookie = unsafe { source.AdviseSink(&ITfUIElementSink::IID, &sink).unwrap() };
    p.types("n");
    let texts = p.service.shown.borrow().candidates.iter().map(|c| c.text.clone()).collect::<Vec<_>>();
    assert!(!texts.is_empty());
    assert_eq!(seen.borrow().last(), Some(&(Some(0), texts)));
    assert!(p.window().is_none());
    // SAFETY: as above.
    unsafe { source.UnadviseSink(cookie).unwrap() };
}

#[test]
fn an_older_program_is_told_the_candidates_open_and_close() {
    let p = Program::new();
    // SAFETY: plain reads of the field's compartment.
    let open = || unsafe {
        let value = p.context.cast::<ITfCompartmentMgr>().unwrap().GetCompartment(&CANDIDATES_OPEN).unwrap().GetValue();
        i32::try_from(&value.unwrap()).unwrap_or(0)
    };
    assert_eq!(open(), 0);
    p.types("ni");
    assert_eq!(open(), 1);
    p.service.give_up();
    assert_eq!(open(), 0);
}

// what an IMM32 program is told, in order: CUAS says IMN_OPENCANDIDATE at the compartment and IMN_CHANGECANDIDATE at the element
#[implement(ITfUIElementSink, ITfCompartmentEventSink, Agile = false)]
struct Order {
    told: Here<Rc<RefCell<Vec<&'static str>>>>,
}

impl ITfUIElementSink_Impl for Order_Impl {
    fn BeginUIElement(&self, _: u32, _: *mut BOOL) -> Result<()> {
        self.told.borrow_mut().push("begin");
        Ok(())
    }
    fn UpdateUIElement(&self, _: u32) -> Result<()> {
        self.told.borrow_mut().push("update");
        Ok(())
    }
    fn EndUIElement(&self, _: u32) -> Result<()> {
        self.told.borrow_mut().push("end");
        Ok(())
    }
}

impl ITfCompartmentEventSink_Impl for Order_Impl {
    fn OnChange(&self, _: *const GUID) -> Result<()> {
        self.told.borrow_mut().push("compartment");
        Ok(())
    }
}

#[test]
fn the_candidates_are_said_open_before_there_are_any_as_microsoft_pinyin_says_it() {
    let p = Program::new();
    let told = Rc::new(RefCell::new(Vec::new()));
    let order: IUnknown = Order { told: Here::new(told.clone()) }.into();
    // SAFETY: the cookies these sources gave are given back below.
    unsafe {
        let elements: ITfSource = p.manager.cast().unwrap();
        let compartment: ITfSource =
            p.context.cast::<ITfCompartmentMgr>().unwrap().GetCompartment(&CANDIDATES_OPEN).unwrap().cast().unwrap();
        let a = elements.AdviseSink(&ITfUIElementSink::IID, &order).unwrap();
        let b = compartment.AdviseSink(&ITfCompartmentEventSink::IID, &order).unwrap();
        p.types("n");
        p.service.give_up();
        elements.UnadviseSink(a).unwrap();
        compartment.UnadviseSink(b).unwrap();
    }
    let told = told.borrow();
    assert_eq!(told[..2], ["compartment", "begin"]);
    assert_eq!(told[told.len() - 2..], ["compartment", "end"]);
}

#[test]
fn a_code_is_underlined_while_it_is_typed() {
    let p = Program::new();
    let marked = |p: &Program| {
        let found = Rc::new(Cell::new(None));
        let (context, into) = (p.context.clone(), found.clone());
        edit(&p.context, p.client, TF_ES_READ | TF_ES_SYNC, move |cookie| {
            // SAFETY: in the session.
            unsafe {
                let start = context.GetStart(cookie)?;
                let mut moved = 0;
                start.ShiftEnd(cookie, 1, &mut moved, std::ptr::null())?;
                let value = context.GetProperty(&GUID_PROP_ATTRIBUTE)?.GetValue(cookie, &start)?;
                into.set(i32::try_from(&value).ok().filter(|_| !value.is_empty()));
            }
            Ok(())
        });
        found.get()
    };
    p.types("ni");
    let number = marked(&p).expect("marked");
    // SAFETY: on this thread; the number is one registered.
    let info = unsafe {
        let names: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER).unwrap();
        let id = names.GetGUID(number as u32).unwrap();
        let all: ITfDisplayAttributeProvider = p.service.to_interface();
        let mut look = TF_DISPLAYATTRIBUTE::default();
        all.GetDisplayAttributeInfo(&id).unwrap().GetAttributeInfo(&mut look).unwrap();
        look
    };
    assert_eq!(info.lsStyle, TF_LS_SOLID);
    p.types(" ");
    assert_eq!((marked(&p), p.field.text().as_str()), (None, "NI"));
}

#[test]
fn a_notice_with_nothing_typed_shows_where_typing_goes_on() {
    let p = Program::new();
    p.types("ni");
    p.engine.model().tip = "全角".into();
    p.types(" ");
    assert_eq!(p.field.text(), "NI");
    assert!(p.window().is_some());
    p.engine.model().tip.clear();
    p.types("ni ");
    assert_eq!(p.field.text(), "NINI");
    assert!(p.window().is_none());
    // gone too with a key that is the program's, of which nothing is answered
    p.engine.model().tip = "全角".into();
    p.types("ni ");
    assert!(p.window().is_some());
    p.types("1");
    assert!(p.window().is_none());
}

#[test]
fn an_engine_gone_leaves_the_letters_and_the_next_one_starts_anew() {
    let mut p = Program::new();
    p.types("nih");
    p.engine.model().ends_after = Some(0);
    let next = Engine::start();
    p.press(key('a'));
    assert!(p.window().is_none());
    assert_eq!(p.field.text(), "niha");
    p.engine = next;
    p.connect();
    // the word it went in stays letters to its end
    p.types("o");
    assert!(p.window().is_none());
    p.types(" b ");
    assert_eq!(p.field.text(), "nihao B");
}

#[test]
fn an_engine_gone_after_its_answer_does_not_take_the_letters_with_it() {
    let mut p = Program::new();
    p.types("ni");
    // the key is answered, and what is only told of after it finds nobody
    let next = Engine::start();
    p.engine.model().ends_after = Some(0);
    p.service.tell(Request::Note(String::new()));
    p.engine = next;
    p.connect();
    assert_eq!(p.field.text(), "ni");
    p.types("h b ");
    assert_eq!(p.field.text(), "nih B");
}

#[test]
fn a_field_left_keeps_its_letters_and_the_next_is_its_own() {
    let p = Program::new();
    p.types("nih");
    p.service.focus(None, false);
    assert_eq!(p.field.text(), "nih");
    assert!(p.window().is_none());
    p.service.focus(Some(&p.context), false);
    p.types("a ");
    assert_eq!(p.field.text(), "nihA");
}

#[test]
fn the_program_may_end_the_code_itself() {
    let p = Program::new();
    p.types(&"ni".repeat(200));
    assert!(p.field.text().len() > 512);
    let resets = p.engine.resets();
    p.ends_the_code();
    assert_eq!(p.field.text(), "ni".repeat(200));
    assert_eq!(p.engine.resets(), resets + 1);
    assert!(p.window().is_none());
}

#[test]
fn a_field_left_as_a_letter_goes_in_has_it_once() {
    for before in ["", "n", "nih"] {
        let p = Program::new();
        p.types(before);
        let service = p.service.clone();
        *p.field.on_text.borrow_mut() = Some(Box::new(move || service.focus(None, false)));
        p.types("a");
        assert!(p.field.on_text.borrow().is_none());
        assert_eq!((p.field.text(), p.service.composing()), (format!("{before}a"), false));
    }
    // the space between two syllables goes, as it does where the field is left later
    let p = Program::new();
    p.types("ni");
    let service = p.service.clone();
    *p.field.on_text.borrow_mut() = Some(Box::new(move || service.focus(None, false)));
    let text = p.service.field().unwrap().text;
    text.add(&Shown { preedit: "ni h".into(), preedit_cursor: 4, ..Shown::default() }, false);
    p.service.put(&text);
    assert!(p.field.on_text.borrow().is_none());
    assert_eq!((p.field.text().as_str(), p.service.composing()), ("nih", false));
    // there is one at a time
    drop(p);
    let p = Program::new();
    let service = p.service.clone();
    *p.field.on_start.borrow_mut() = Some(Box::new(move || service.focus(None, false)));
    p.types("a");
    assert!(p.field.on_start.borrow().is_none());
    assert_eq!((p.field.text().as_str(), p.service.composing()), ("a", false));
}

#[test]
fn a_key_that_comes_in_as_another_is_written_goes_after_it_once() {
    for as_it_begins in [false, true] {
        let p = Program::new();
        let (service, context) = (p.service.clone(), p.context.clone());
        let hook = if as_it_begins { &p.field.on_start } else { &p.field.on_text };
        *hook.borrow_mut() = Some(Box::new(move || {
            let keys: ITfKeyEventSink = service.to_interface();
            // SAFETY: on the service's thread.
            unsafe {
                assert!(keys.OnTestKeyDown(&context, WPARAM(key('b')), LPARAM(1)).unwrap().as_bool());
                assert!(keys.OnKeyDown(&context, WPARAM(key('b')), LPARAM(1)).unwrap().as_bool());
            }
        }));
        p.types("a");
        assert!(hook.borrow().is_none());
        assert_eq!((p.field.text().as_str(), p.field.selection.get()), ("ab", (2, 2)), "{as_it_begins}");
        p.types("c");
        assert_eq!((p.field.text().as_str(), p.service.composing()), ("ab c", true), "{as_it_begins}");
        // a composition nobody holds would go on after it
        p.service.focus(None, false);
        p.field.types("d");
        assert_eq!(p.field.text(), "abcd", "{as_it_begins}");
    }
}

#[test]
fn a_click_may_end_the_window_it_is_on() {
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    let (hwnd, at) = (window.hwnd(), window.middle(Target::Item(0)).unwrap());
    drop(window);
    let service = p.service.clone();
    *p.field.on_text.borrow_mut() = Some(Box::new(move || service.turn_off()));
    // SAFETY: the window's own messages.
    unsafe {
        SendMessageW(hwnd, WM_LBUTTONDOWN, Some(WPARAM(0)), Some(at));
        SendMessageW(hwnd, WM_LBUTTONUP, Some(WPARAM(0)), Some(at));
    }
    assert_eq!(p.field.text(), "一");
    assert!(p.service.window().is_none());
}

#[test]
fn the_window_stays_while_the_field_is_laid_out_and_goes_with_it_out_of_sight() {
    let p = Program::new();
    p.field.layout.set(Layout::None);
    p.types("n");
    assert!(p.window().is_none());
    p.field.layout.set(Layout::At);
    p.types("i");
    assert!(p.window().is_some());
    p.field.layout.set(Layout::None);
    p.types("h");
    assert!(p.window().is_some());
    p.field.layout.set(Layout::OutOfSight);
    p.types("a");
    assert!(p.window().is_none());
}

#[test]
fn a_field_that_does_not_say_where_its_text_is_has_the_window_beside_it() {
    let p = Program::new();
    p.field.layout.set(Layout::Untold);
    p.types("ni");
    assert!(p.window().is_some());
    p.press(0x1b);
    assert!(p.window().is_none());
    // one that never had a place is not scrolled away
    p.field.layout.set(Layout::OutOfSight);
    p.types("ni");
    assert!(p.window().is_some());
}

fn mouse(window: &Window, message: u32, w: usize, at: LPARAM) {
    // SAFETY: the window's own messages.
    unsafe { SendMessageW(window.hwnd(), message, Some(WPARAM(w)), Some(at)) };
}

#[test]
fn a_click_is_on_what_the_window_shows_and_not_on_what_comes_next() {
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    let at = window.middle(Target::Item(1)).unwrap();
    let click = || {
        mouse(&window, WM_LBUTTONDOWN, 0, at);
        mouse(&window, WM_LBUTTONUP, 0, at);
    };
    // the next code is the service's, and the window still has this one's
    p.field.puts_off.set(true);
    p.press(key('h'));
    click();
    let heard = p.engine.model().heard.pop().unwrap();
    assert!(matches!(heard, Request::Pick { page: 6, index: 1, .. }), "{heard:?}");
    p.field.puts_off.set(false);
    p.field.lets_in();
    pump();
    assert_eq!(p.field.text(), "ni h");
    // a screen reader's, of the page before
    let before = p.engine.model().heard.len();
    // SAFETY: the window's own message.
    unsafe { SendMessageW(window.hwnd(), posted().press, Some(WPARAM(1)), Some(LPARAM(6))) };
    assert_eq!(p.engine.model().heard.len(), before);
    click();
    assert_eq!(p.field.text(), "二");
}

#[test]
fn a_page_like_the_one_before_it_is_clicked_by_its_own_number() {
    let p = Program::new();
    p.types("ni");
    // there and back before the window has either
    p.field.puts_off.set(true);
    p.press(0x22);
    p.press(0x21);
    p.field.lets_in();
    let window = p.window().unwrap();
    let at = window.middle(Target::Item(1)).unwrap();
    mouse(&window, WM_LBUTTONDOWN, 0, at);
    mouse(&window, WM_LBUTTONUP, 0, at);
    assert_eq!(p.field.text(), "二");
}

#[test]
fn the_second_click_of_two_is_not_for_what_came_up_under_it() {
    let p = Program::new();
    p.engine.model().follows = true;
    p.types("ni");
    let window = p.window().unwrap();
    let at = |t| window.middle(t).unwrap();
    let first = at(Target::Item(0));
    mouse(&window, WM_LBUTTONDOWN, 0, first);
    mouse(&window, WM_LBUTTONUP, 0, first);
    assert_eq!(p.field.text(), "一");
    assert!(p.window().is_some(), "the words that may follow");
    let first = at(Target::Item(0));
    mouse(&window, WM_LBUTTONDBLCLK, 0, first);
    mouse(&window, WM_LBUTTONUP, 0, first);
    assert_eq!(p.field.text(), "一");
    let heard = || p.engine.model().heard.len();
    let before = heard();
    // pressed elsewhere, on another word, and let go outside with the mouse back later
    mouse(&window, WM_LBUTTONUP, 0, first);
    mouse(&window, WM_LBUTTONDOWN, 0, at(Target::Item(1)));
    mouse(&window, WM_LBUTTONUP, 0, first);
    mouse(&window, WM_LBUTTONDOWN, 0, first);
    mouse(&window, WM_MOUSEMOVE, 0, first);
    mouse(&window, WM_LBUTTONUP, 0, first);
    mouse(&window, WM_RBUTTONUP, 0, first);
    assert_eq!(heard(), before);
    // two clicks on an arrow are two pages
    let next = at(Target::Next);
    for down in [WM_LBUTTONDOWN, WM_LBUTTONDBLCLK] {
        mouse(&window, down, 0, next);
        mouse(&window, WM_LBUTTONUP, 0, next);
    }
    assert_eq!(heard(), before + 2);
}

#[test]
fn the_shadow_is_not_the_windows_to_click() {
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    pump();
    let place = on_screen(&window);
    let hit = |x: i32, y: i32| {
        let at = LPARAM((x as u16 as isize) | (y as u16 as isize) << 16);
        // SAFETY: the window's own message.
        unsafe { SendMessageW(window.hwnd(), WM_NCHITTEST, None, Some(at)) }.0 as i32
    };
    let middle = window.middle(Target::Item(0)).unwrap().0;
    let (x, y) = (middle as i16 as i32, (middle >> 16) as i32);
    assert_eq!(hit(place.left + x, place.top + y), HTCLIENT as i32);
    // the bar is under the line, so this is the line's own
    assert!(window.margin() > 1);
    assert_eq!(hit(place.left + x, place.top + 1), HTTRANSPARENT);
}

#[test]
fn another_scale_told_while_it_is_drawn_lays_it_out_after() {
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    pump();
    // SAFETY: the window's own message.
    unsafe { SendMessageW(window.hwnd(), WM_DPICHANGED, Some(WPARAM(0)), None) };
    let mut message = MSG::default();
    // SAFETY: an out parameter; left where it is.
    let posted =
        unsafe { PeekMessageW(&mut message, Some(window.hwnd()), posted().moved, posted().moved, PM_NOREMOVE) };
    assert!(posted.as_bool());
}

#[test]
fn nothing_posted_on_the_programs_thread_is_a_number_it_may_have_for_itself() {
    // Windows Terminal leaves its window's loop, and closes, on a WM_APP of any window on its thread: what the
    // candidate window posts itself goes through that loop first
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    // SAFETY: the window's own message.
    unsafe { SendMessageW(window.hwnd(), WM_DPICHANGED, Some(WPARAM(0)), None) };
    let mut message = MSG::default();
    let mut seen = Vec::new();
    // SAFETY: this thread's own messages.
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        assert!(!(WM_USER..0xC000).contains(&message.message), "{:#x} posted", message.message);
        seen.push(message.message);
        // SAFETY: as taken.
        unsafe { DispatchMessageW(&message) };
    }
    assert!(
        seen.contains(&posted().draw) && seen.contains(&posted().moved),
        "the drawing and the move are posted: {seen:x?}"
    );
}

#[test]
fn the_mouse_picks_turns_pages_and_has_a_words_card() {
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    let does = |message, w: usize, on: Target| {
        let at = window.middle(on).unwrap();
        mouse(&window, if message == WM_RBUTTONUP { WM_RBUTTONDOWN } else { WM_LBUTTONDOWN }, 0, at);
        mouse(&window, message, w, at);
        p.engine.model().heard.pop().unwrap()
    };
    let turned = |r: Request| if let Request::Turn { page, next, .. } = r { (page, next) } else { panic!("{r:?}") };
    assert_eq!(turned(does(WM_LBUTTONUP, 0, Target::Next)), (6, true));
    assert_eq!(turned(does(WM_LBUTTONUP, 0, Target::Previous)), (106, false));
    assert_eq!(turned(does(WM_MOUSEWHEEL, usize::from(-120_i16 as u16) << 16, Target::Item(0))), (206, true));
    let held = does(WM_RBUTTONUP, 0, Target::Item(1));
    assert!(matches!(held, Request::Hold { index: 1, page: 306, .. }), "{held:?}");
    assert!(p.service.shown.borrow().card.is_some());
    assert_eq!(window.middle(Target::Item(0)), None, "a row that does nothing");
    assert!(matches!(does(WM_LBUTTONUP, 0, Target::Item(1)), Request::Choose { row: 7, page: 307, .. }));
    assert!(p.service.shown.borrow().card.is_none());
    does(WM_RBUTTONUP, 0, Target::Item(0));
    assert!(matches!(does(WM_RBUTTONUP, 0, Target::Item(1)), Request::Choose { row: u32::MAX, .. }));
    assert_eq!(p.field.text(), "ni");
}

#[test]
fn a_screen_reader_finds_the_candidates_and_the_chosen_one() {
    let p = Program::new();
    p.types("ni");
    let window = p.window().unwrap();
    let place = on_screen(&window);
    let (hwnd, at) = (window.hwnd().0 as usize, window.middle(Target::Item(1)).unwrap().0);
    let to = POINT { x: place.left + at as i16 as i32, y: place.top + (at >> 16) as i32 };
    let reader = std::thread::spawn(move || {
        // SAFETY: Windows' own client, on a thread of its own as it asks for.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let list = client.ElementFromHandle(HWND(hwnd as _)).unwrap();
            assert_eq!(list.CurrentAutomationId().unwrap(), "IME_Candidate_Window");
            let items = list.FindAll(TreeScope_Children, &client.CreateTrueCondition().unwrap()).unwrap();
            let items: Vec<_> = (0..items.Length().unwrap()).map(|i| items.GetElement(i).unwrap()).collect();
            let chosen = |e: &IUIAutomationElement| {
                let item: IUIAutomationSelectionItemPattern =
                    e.GetCurrentPatternAs(UIA_SelectionItemPatternId).unwrap();
                item.CurrentIsSelected().unwrap().as_bool()
            };
            let said: Vec<_> =
                items.iter().map(|e| (String::from_utf16_lossy(&e.CurrentName().unwrap()), chosen(e))).collect();
            assert_eq!(said, [("一".to_owned(), true), ("二".to_owned(), false)]);
            assert!(client.CompareElements(&client.ElementFromPoint(to).unwrap(), &items[1]).unwrap().as_bool());
            let press: IUIAutomationInvokePattern = items[1].GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
            press.Invoke().unwrap();
        }
    });
    while !reader.is_finished() {
        pump();
        std::thread::sleep(Duration::from_millis(1));
    }
    reader.join().unwrap();
    pump();
    assert_eq!(p.field.text(), "二");
    // hidden, it has nothing of what was typed left to read
    assert!(p.window().is_none());
    let reader = std::thread::spawn(move || {
        // SAFETY: as above.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let client: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
            let Ok(list) = client.ElementFromHandle(HWND(hwnd as _)) else { return };
            let all = list.FindAll(TreeScope_Children, &client.CreateTrueCondition().unwrap()).unwrap();
            assert_eq!(all.Length().unwrap(), 0);
        }
    });
    while !reader.is_finished() {
        pump();
        std::thread::sleep(Duration::from_millis(1));
    }
    reader.join().unwrap();
}

#[test]
fn the_keyboard_on_the_screen_is_asked_to_be_the_chinese_one() {
    let p = Program::new();
    // SAFETY: on the manager's thread.
    let told = unsafe { p.manager.GetFunctionProvider(&crate::register::SERVICE) };
    // the manager has it only while this input method is the user's
    assert!(told.as_ref().map_or_else(|e| e.code() == TF_E_NOPROVIDER, |_| true), "{told:?}");
    for source in [Some(crate::touch::provider()), told.ok()].into_iter().flatten() {
        // SAFETY: as above; out parameters.
        let (kind, layout) = unsafe {
            let asked = source.GetFunction(&GUID::zeroed(), &ITfFnGetPreferredTouchKeyboardLayout::IID).unwrap();
            let (mut kind, layout) = (TKBLayoutType::default(), 0_u16);
            asked.cast::<ITfFnGetPreferredTouchKeyboardLayout>().unwrap().GetLayout(&mut kind, &layout).unwrap();
            (kind, std::ptr::read_volatile(&layout))
        };
        assert_eq!((kind, u32::from(layout)), (TKBLT_OPTIMIZED, TKBL_OPT_SIMPLIFIED_CHINESE_PINYIN));
    }
}

#[test]
fn nothing_made_here_is_an_invalid_argument() {
    let service = ComObject::new(TextService::new());
    let tip: ITfTextInputProcessorEx = service.to_interface();
    // SAFETY: refused.
    let refused = unsafe { tip.Activate(None, 0) };
    assert_eq!(refused.unwrap_err().code(), E_INVALIDARG);
}

#[test]
fn a_search_box_is_told_as_an_address_field() {
    // Edge's address bar, where the input method is Chinese: IS_SEARCH, and English's digits typed there must go in
    for (scope, address) in [(IS_SEARCH, true), (IS_URL, true), (IS_DEFAULT, false)] {
        let p = Program::new();
        *p.field.scopes.borrow_mut() = vec![scope];
        p.service.focus(Some(&p.context), true);
        assert_eq!(p.engine.fields().last().unwrap().1.address, address, "{}", scope.0);
    }
}

// a thread's text framework, told on its start what `flags` say
fn framework(flags: u32) -> (ITfThreadMgr, u32) {
    // SAFETY: this test's own thread, and an out parameter.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let manager: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER).unwrap();
        let mut client = 0;
        let started = manager.cast::<ITfThreadMgrEx>().unwrap();
        started.ActivateEx(&mut client, TF_TMAE_NOACTIVATETIP | flags).unwrap();
        (manager, client)
    }
}

#[test]
fn in_the_sign_in_screen_nothing_of_the_text_service_begins_however_it_is_activated() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    // the flag to the text service, or the framework's own with the way to activate that has no flags
    for (thread, flags) in [(0, Some(TF_TMAE_SECUREMODE)), (TF_TMAE_SECUREMODE, None)] {
        let engine = Engine::start();
        let (manager, client) = framework(thread);
        let service = ComObject::new(TextService::new());
        let tip: ITfTextInputProcessorEx = service.to_interface();
        // SAFETY: on this thread; the other way fails here, as TSF gives keys to no text service it did not start.
        let activated = unsafe {
            match flags {
                Some(flags) => tip.ActivateEx(&manager, client, flags),
                None => tip.Activate(&manager, client),
            }
        };
        assert_eq!(activated, Ok(()), "{thread} {flags:?}");
        // the sinks, the button by the clock and the switch are all kept in the first
        assert!(service.on.borrow().is_none() && service.link.borrow().is_none());
        assert!(service.field().is_none() && service.window().is_none() && service.kept.borrow().is_empty());
        // long enough for a connection made in the background
        std::thread::sleep(Duration::from_millis(200));
        assert!(engine.model().heard.is_empty());
        // SAFETY: as above.
        unsafe {
            tip.Deactivate().unwrap();
            manager.Deactivate().unwrap();
        }
    }
}

#[test]
fn activated_in_an_ordinary_program_the_text_service_begins() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let _engine = Engine::start();
    let (manager, client) = framework(0);
    let service = ComObject::new(TextService::new());
    let place = secure::place(&manager, 0);
    assert!(!secure::passes(&place), "{place:?}");
    // one that is not known is no sign, and would go unseen
    assert_eq!(place.desktop.as_deref(), Some("Default"));
    service.to_interface::<ITfTextInputProcessorEx>();
    service.turn_on(&manager, client).unwrap();
    assert!(service.on.borrow().is_some() && service.link.borrow().is_some());
    service.turn_off();
    // SAFETY: what `framework` made.
    unsafe { manager.Deactivate().unwrap() };
}
