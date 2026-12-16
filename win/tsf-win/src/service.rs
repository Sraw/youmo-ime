//! The text service on one of a program's threads: its keys to the engine, the engine's answers into the field.
//!
//! TSF calls back in while one of its own calls is out, so nothing here is held borrowed over one.

use crate::edit::{edit, put_cursor};
use crate::engine::Dialer;
use crate::guard;
use crate::keys::{self, Held};
use crate::mode::Mode;
use crate::module::{Alive, Here};
use crate::window::Window;
use std::cell::{Cell, RefCell};
use std::ops::Deref;
use std::time::Instant;
use windows::Win32::Foundation::{E_INVALIDARG, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, VK_CAPITAL, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_EMPTYCONTEXT, GUID_COMPARTMENT_KEYBOARD_DISABLED, INSERT_TEXT_AT_SELECTION_FLAGS,
    ITfCompartmentMgr, ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfContextComposition,
    ITfContextView, ITfDocumentMgr, ITfInsertAtSelection, ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr,
    ITfLangBarItemButton, ITfLangBarItemMgr, ITfRange, ITfSource, ITfTextInputProcessor_Impl, ITfTextInputProcessorEx,
    ITfTextInputProcessorEx_Impl, ITfTextLayoutSink, ITfTextLayoutSink_Impl, ITfThreadFocusSink,
    ITfThreadFocusSink_Impl, ITfThreadMgr, ITfThreadMgrEventSink, ITfThreadMgrEventSink_Impl,
    TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_READWRITE, TF_ES_SYNC, TF_IAS_QUERYONLY,
    TfLayoutCode,
};
use windows::core::{BOOL, ComObject, GUID, IUnknownImpl, Interface, Ref, Result, implement};
use youmo_win_common::now_ms;
use youmo_wire::link::{Link, Welcome};
use youmo_wire::message::{Answer, Key, Reply, Request, Shown};

// a key message, and whether of its release
type Pressed = (WPARAM, LPARAM, bool);

const SAME_KEY_MS: i64 = 100;

#[implement(
    ITfTextInputProcessorEx,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink,
    ITfKeyEventSink,
    ITfCompositionSink,
    ITfTextLayoutSink,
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
    field: RefCell<Option<Field>>,
    // goes up with each field entered, and is its name to the engine
    entered: Cell<u32>,
    composition: RefCell<Option<ITfComposition>>,
    // the last key, and when
    asked: Cell<Option<(Pressed, i64)>>,
    shown: RefCell<Shown>,
    window: RefCell<Option<Window>>,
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
    sinks: [u32; 2],
    mode: ComObject<Mode>,
}

#[derive(Clone)]
struct Field {
    context: ITfContext,
    number: u32,
    // hears where its text went on the screen
    layout: Option<u32>,
}

impl TextService {
    pub fn new() -> TextService {
        let state = State {
            on: RefCell::default(),
            link: RefCell::default(),
            notes: Cell::new(false),
            field: RefCell::default(),
            entered: Cell::new(0),
            composition: RefCell::default(),
            asked: Cell::new(None),
            shown: RefCell::default(),
            window: RefCell::default(),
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

    // the mode by the clock
    fn mode(&self, chinese: bool) {
        let mode = self.on.borrow().as_ref().map(|on| on.mode.clone());
        if let Some(mode) = mode {
            mode.set(chinese);
        }
    }

    fn note(&self, text: impl FnOnce() -> String) {
        if self.notes.get()
            && let Some(link) = self.link.borrow_mut().as_mut()
        {
            link.tell(Request::Note(text()));
        }
    }

    // Asks the engine; None: it did not answer, and the key is the program's.
    fn ask(&self, request: Request) -> Option<Reply> {
        let what = match request {
            Request::WouldTake { .. } => "would_take",
            Request::Key { .. } => "key",
            _ => "other",
        };
        let start = Instant::now();
        let (reply, welcome) = {
            let mut link = self.link.borrow_mut();
            let link = link.as_mut()?;
            let welcome = link.settle();
            (link.is_up().then(|| link.call(request)), welcome)
        };
        let took = start.elapsed().as_micros();
        if let Some(Welcome { chinese, notes, .. }) = welcome {
            self.notes.set(notes);
            self.mode(chinese);
            self.note(|| format!("hello from {}", program()));
        }
        match &reply {
            // it was there until now
            Some(None) => self.finish(None),
            Some(Some(r)) => self.note(|| format!("{what} {took} us, engine {}", r.engine_us)),
            None => {}
        }
        reply.flatten()
    }

    // When a key was pressed or let go. Not its message's time, which in programs that read keys another way is an
    // earlier message's; asked about and then given, it is one key.
    fn time_of(&self, key: Pressed) -> i64 {
        let now = now_ms() as i64;
        let time = self.asked.get().filter(|(k, at)| *k == key && now - at < SAME_KEY_MS).map_or(now, |(_, at)| at);
        self.asked.set(Some((key, time)));
        time
    }

    // Ends the composition as the letters typed; `context` where it is not the field's own.
    fn finish(&self, context: Option<ITfContext>) {
        self.shown.take();
        if let Some(w) = self.window.borrow().as_ref() {
            w.hide();
        }
        let composition = self.composition.take();
        let context = context.or_else(|| self.field().map(|f| f.context));
        let (Some(composition), Some(context)) = (composition, context) else { return };
        let end = || {
            let composition = composition.clone();
            move |cookie| {
                // SAFETY: in the edit session.
                unsafe {
                    unspace(&composition, cookie)?;
                    composition.EndComposition(cookie)
                }
            }
        };
        // at once where the program allows it, so that it is over before the key goes in
        let client = self.client();
        if edit(&context, client, TF_ES_READWRITE | TF_ES_SYNC, end()).is_err() {
            let _ = edit(&context, client, TF_ES_READWRITE | TF_ES_ASYNCDONTCARE, end());
        }
    }
}

// Whether the field takes text from a keyboard at all. Not asked whether the keyboard is open: Windows
// 11's Notepad has it closed once its field gets the focus, with no one having closed it.
fn takes_keys(context: &ITfContext) -> bool {
    // SAFETY: plain reads of the field's compartments.
    let set = |id: &GUID| unsafe {
        let value = || context.cast::<ITfCompartmentMgr>()?.GetCompartment(id)?.GetValue();
        value().is_ok_and(|v| i32::try_from(&v).unwrap_or(0) != 0)
    };
    !set(&GUID_COMPARTMENT_KEYBOARD_DISABLED) && !set(&GUID_COMPARTMENT_EMPTYCONTEXT)
}

// What is typed, without the spaces the engine puts between syllables. Read from the field, as the program may have put
// the key that found the engine gone in already.
//
// SAFETY: for the caller: in the write session `cookie` is of.
unsafe fn unspace(composition: &ITfComposition, cookie: u32) -> Result<()> {
    let (mut text, mut length) = ([0_u16; 256], 0);
    // SAFETY: the caller's session; a buffer with its length.
    unsafe {
        let range = composition.GetRange()?;
        range.GetText(cookie, 0, &mut text, &mut length)?;
        let text = &text[..length as usize];
        let letters: Vec<u16> = text.iter().copied().filter(|c| *c != u16::from(b' ')).collect();
        if letters.len() < text.len() && text.len() < 256 {
            range.SetText(cookie, 0, &letters)?;
            put_cursor(&range.GetContext()?, cookie, &range, letters.len() as i32)?;
        }
    }
    Ok(())
}

fn program() -> String {
    let exe = std::env::current_exe().ok();
    exe.and_then(|e| Some(e.file_name()?.to_string_lossy().into_owned())).unwrap_or_default()
}

fn key_of(w: WPARAM, l: LPARAM, up: bool, time_ms: i64) -> Option<Key> {
    // SAFETY: the thread's own keyboard state, as of the message it is handling.
    let held = |key: u16| unsafe { GetKeyState(key.into()) } < 0;
    let state = Held {
        shift: held(VK_SHIFT.0),
        ctrl: held(VK_CONTROL.0),
        alt: held(VK_MENU.0),
        windows: held(VK_LWIN.0) || held(VK_RWIN.0),
        // SAFETY: as above; the lock is the lowest bit.
        caps_lock: unsafe { GetKeyState(VK_CAPITAL.0.into()) } & 1 != 0,
    };
    let (sym, states) = keys::read(w.0 as u16, l.0 & 1 << 24 != 0, up, state)?;
    Some(Key { sym, states, up, repeat: !up && l.0 & 1 << 30 != 0, time_ms })
}

impl TextService_Impl {
    // The field's number for the engine, entered if it was another's.
    fn enter(&self, context: Option<&ITfContext>) -> Option<u32> {
        let before = self.field();
        if let Some(f) = &before
            && Some(&f.context) == context
        {
            return Some(f.number);
        }
        if let Some(f) = before {
            self.finish(Some(f.context.clone()));
            if let (Some(cookie), Ok(source)) = (f.layout, f.context.cast::<ITfSource>()) {
                // SAFETY: the cookie this source gave.
                let _ = unsafe { source.UnadviseSink(cookie) };
            }
        }
        let number = self.entered.get().wrapping_add(1);
        self.entered.set(number);
        let field = context.map(|context| {
            let sink: ITfTextLayoutSink = self.to_interface();
            // SAFETY: the sink is let go when the field is left.
            let layout =
                context.cast::<ITfSource>().and_then(|s| unsafe { s.AdviseSink(&ITfTextLayoutSink::IID, &sink) }).ok();
            Field { context: context.clone(), number, layout }
        });
        let entered = field.is_some();
        self.field.replace(field);
        entered.then_some(number)
    }

    fn focus(&self, context: Option<&ITfContext>) {
        let before = self.field().map(|f| f.number);
        let context = self.enter(context);
        if context != before {
            self.ask(Request::Focus { context });
        }
    }

    // An answer put into the field, and the window under it.
    fn apply(&self, shown: Shown, how: TF_CONTEXT_EDIT_CONTEXT_FLAGS) {
        self.mode(shown.chinese);
        let Some(field) = self.field() else { return };
        let before = self.shown.replace(shown.clone());
        let composing = self.composition.borrow().is_some();
        if shown.commit.is_empty() && shown.preedit == before.preedit && composing != shown.preedit.is_empty() {
            self.place(&field);
            return;
        }
        let service = self.to_object();
        let context = field.context.clone();
        let done = edit(&field.context, self.client(), TF_ES_READWRITE | how, move |cookie| {
            // SAFETY: in the edit session.
            unsafe { service.write(&context, cookie, &shown)? };
            service.show(&context, cookie)
        });
        if done.is_err() {
            self.hide();
        }
    }

    /// # Safety
    /// In the write session `cookie` is of.
    unsafe fn write(&self, context: &ITfContext, cookie: u32, shown: &Shown) -> Result<()> {
        // SAFETY: the caller's edit session.
        unsafe {
            let insert: ITfInsertAtSelection = context.cast()?;
            if !shown.commit.is_empty() {
                let text: Vec<u16> = shown.commit.encode_utf16().collect();
                let composition = self.composition.take();
                let range = match &composition {
                    Some(c) => {
                        let range = c.GetRange()?;
                        range.SetText(cookie, 0, &text)?;
                        range
                    }
                    None => insert.InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?,
                };
                let back =
                    shown.commit.chars().rev().take(shown.cursor_back as usize).map(char::len_utf16).sum::<usize>();
                put_cursor(context, cookie, &range, (text.len() - back) as i32)?;
                if let Some(c) = composition {
                    c.EndComposition(cookie)?;
                }
            }
            let composition = self.composition.borrow().clone();
            if shown.preedit.is_empty() {
                if let Some(c) = composition {
                    self.composition.take();
                    c.GetRange()?.SetText(cookie, 0, &[])?;
                    c.EndComposition(cookie)?;
                }
                return Ok(());
            }
            let range: ITfRange = match composition {
                Some(c) => c.GetRange()?,
                None => {
                    let range = insert.InsertTextAtSelection(cookie, TF_IAS_QUERYONLY, &[])?;
                    let sink: ITfCompositionSink = self.to_interface();
                    let c = context.cast::<ITfContextComposition>()?.StartComposition(cookie, &range, &sink)?;
                    self.composition.replace(Some(c));
                    range
                }
            };
            let text: Vec<u16> = shown.preedit.encode_utf16().collect();
            range.SetText(cookie, 0, &text)?;
            put_cursor(context, cookie, &range, shown.preedit_cursor as i32)
        }
    }

    // The window moved to where the composition is now.
    fn place(&self, field: &Field) {
        let service = self.to_object();
        let context = field.context.clone();
        let how = TF_ES_READ | TF_ES_ASYNCDONTCARE;
        let _ = edit(&field.context, self.client(), how, move |cookie| service.show(&context, cookie));
    }

    fn hide(&self) {
        if let Some(w) = self.window.borrow().as_ref() {
            w.hide();
        }
    }

    // in an edit session
    fn show(&self, context: &ITfContext, cookie: u32) -> Result<()> {
        // the composition stays typed where the window cannot be
        if let Err(e) = self.show_window(context, cookie) {
            self.hide();
            self.note(|| format!("no window in {}: {:08x}", program(), e.code().0));
        }
        Ok(())
    }

    fn show_window(&self, context: &ITfContext, cookie: u32) -> Result<()> {
        let shown = self.shown.borrow().clone();
        let composition = self.composition.borrow().clone();
        let (false, Some(composition)) = (shown.candidates.is_empty() && shown.aux.is_empty(), composition) else {
            self.hide();
            return Ok(());
        };
        let mut at = RECT::default();
        // SAFETY: in the caller's edit session; out parameters.
        let owner = unsafe {
            let view = context.GetActiveView()?;
            let mut clipped = BOOL::default();
            // not laid out yet: OnLayoutChange comes once it is
            view.GetTextExt(cookie, &composition.GetRange()?, &mut at, &mut clipped)?;
            view.GetWnd().ok().filter(|w| !w.is_invalid()).or_else(|| Some(GetFocus()).filter(|w| !w.is_invalid()))
        };
        let stale = self.window.borrow().as_ref().is_none_or(|w| w.owner() != owner);
        if stale {
            let window = self.make_window(owner)?;
            self.window.replace(Some(window));
        }
        let first = {
            let window = self.window.borrow();
            let Some(window) = window.as_ref() else { return Ok(()) };
            window.show(&shown, &at)?;
            window.first_use()
        };
        if let Some(f) = first {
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
        Window::new(owner, move |index| service.pick(index))
    }

    fn pick(&self, index: u32) {
        let text = self.shown.borrow().candidates.get(index as usize).map(|c| c.text.clone());
        let (Some(text), Some(field)) = (text, self.field()) else { return };
        if let Some(Reply { answer: Answer::Shown(shown), .. }) =
            self.ask(Request::Pick { context: field.number, index, text })
        {
            self.apply(shown, TF_ES_ASYNCDONTCARE);
        }
    }

    // TSF's question: no more than a question, as a program may ask it and never give the key.
    fn would_take(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM, up: bool) -> Result<BOOL> {
        let would = || {
            let field = context.ok()?;
            let Some(key) = key_of(w, l, up, self.time_of((w, l, up))).filter(|_| takes_keys(field)) else {
                return Ok(false);
            };
            let Some(context) = self.enter(Some(field)) else { return Ok(false) };
            let would = match self.ask(Request::WouldTake { context, key }) {
                Some(Reply { answer: Answer::Would(would), .. }) => would,
                _ => return Ok(false),
            };
            if !would && let Some(link) = self.link.borrow_mut().as_mut() {
                link.tell(Request::Seen { context, key });
            }
            Ok(would)
        };
        // a failure is a key not taken, which the program then has
        Ok(guard(would).unwrap_or(false).into())
    }

    fn key(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM, up: bool) -> Result<BOOL> {
        let key = || {
            let field = context.ok()?;
            let Some(key) = key_of(w, l, up, self.time_of((w, l, up))).filter(|_| takes_keys(field)) else {
                return Ok(false);
            };
            let Some(context) = self.enter(Some(field)) else { return Ok(false) };
            let was_up = self.link.borrow().as_ref().is_some_and(Link::is_up);
            if let Some(Reply { answer: Answer::Shown(shown), .. }) = self.ask(Request::Key { context, key }) {
                let taken = shown.taken;
                self.apply(shown, TF_ES_SYNC);
                return Ok(taken);
            }
            // The engine went between the question, which said yes, and this. Not every program types a key it was told
            // is taken, so its character goes in here.
            let typed = keys::types(key.sym, key.states).filter(|_| was_up && !up);
            Ok(typed.is_some_and(|c| self.type_in(field, c).is_ok()))
        };
        Ok(guard(key).unwrap_or(false).into())
    }

    fn type_in(&self, field: &ITfContext, c: char) -> Result<()> {
        let context = field.clone();
        edit(field, self.client(), TF_ES_READWRITE | TF_ES_SYNC, move |cookie| {
            let text: Vec<u16> = c.encode_utf16(&mut [0; 2]).to_vec();
            // SAFETY: in the edit session.
            let range = unsafe {
                let insert: ITfInsertAtSelection = context.cast()?;
                insert.InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?
            };
            put_cursor(&context, cookie, &range, text.len() as i32)
        })
    }

    fn turn_on(&self, manager: &ITfThreadMgr, client: u32) -> Result<()> {
        // SAFETY: the sinks are let go in `turn_off`.
        unsafe {
            let source: ITfSource = manager.cast()?;
            let (events, focus): (ITfThreadMgrEventSink, ITfThreadFocusSink) =
                (self.to_interface(), self.to_interface());
            let keys: ITfKeyEventSink = self.to_interface();
            let sinks = [
                source.AdviseSink(&ITfThreadMgrEventSink::IID, &events)?,
                source.AdviseSink(&ITfThreadFocusSink::IID, &focus)?,
            ];
            let mode = ComObject::new(Mode::new());
            self.on.replace(Some(On { manager: manager.clone(), client, sinks, mode: mode.clone() }));
            manager.cast::<ITfKeystrokeMgr>()?.AdviseKeyEventSink(client, &keys, true)?;
            let button: ITfLangBarItemButton = mode.to_interface();
            if let Ok(bar) = manager.cast::<ITfLangBarItemMgr>() {
                let _ = bar.AddItem(&button);
            }
        }
        self.link.replace(Some(Link::new(Dialer::new())));
        // SAFETY: no document in focus is no field.
        let context = unsafe { manager.GetFocus().and_then(|d| d.GetTop()) }.ok();
        self.enter(context.as_ref());
        Ok(())
    }

    fn turn_off(&self) {
        self.focus(None);
        self.link.take();
        // outside the borrow: its end sends messages
        let window = self.window.take();
        drop(window);
        let Some(on) = self.on.take() else { return };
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
            self.turn_off();
            Ok(())
        })
    }
}

impl ITfTextInputProcessorEx_Impl for TextService_Impl {
    fn ActivateEx(&self, manager: Ref<ITfThreadMgr>, client: u32, _: u32) -> Result<()> {
        guard(|| {
            let on = self.turn_on(manager.ok().map_err(|_| E_INVALIDARG)?, client);
            on.inspect_err(|_| self.turn_off())
        })
    }
}

impl ITfKeyEventSink_Impl for TextService_Impl {
    fn OnSetFocus(&self, _: BOOL) -> Result<()> {
        Ok(())
    }

    fn OnTestKeyDown(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.would_take(context, w, l, false)
    }

    fn OnTestKeyUp(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.would_take(context, w, l, true)
    }

    fn OnKeyDown(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key(context, w, l, false)
    }

    fn OnKeyUp(&self, context: Ref<ITfContext>, w: WPARAM, l: LPARAM) -> Result<BOOL> {
        self.key(context, w, l, true)
    }

    fn OnPreservedKey(&self, _: Ref<ITfContext>, _: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl ITfThreadMgrEventSink_Impl for TextService_Impl {
    fn OnInitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnUninitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }

    fn OnSetFocus(&self, document: Ref<ITfDocumentMgr>, _: Ref<ITfDocumentMgr>) -> Result<()> {
        guard(|| {
            // SAFETY: a document's top context, or none.
            let context = document.as_ref().and_then(|d| unsafe { d.GetTop() }.ok());
            self.focus(context.as_ref());
            Ok(())
        })
    }

    fn OnPushContext(&self, _: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }

    fn OnPopContext(&self, _: Ref<ITfContext>) -> Result<()> {
        Ok(())
    }
}

impl ITfThreadFocusSink_Impl for TextService_Impl {
    fn OnSetThreadFocus(&self) -> Result<()> {
        Ok(())
    }

    // the engine has one field at a time, and another program's is next
    fn OnKillThreadFocus(&self) -> Result<()> {
        guard(|| {
            self.focus(None);
            Ok(())
        })
    }
}

impl ITfCompositionSink_Impl for TextService_Impl {
    // the program's doing: the letters stay
    fn OnCompositionTerminated(&self, cookie: u32, composition: Ref<ITfComposition>) -> Result<()> {
        guard(|| {
            if self.composition.take().is_some() {
                if let Some(c) = composition.as_ref() {
                    // SAFETY: the cookie is for this.
                    let _ = unsafe { unspace(c, cookie) };
                }
                self.shown.take();
                self.hide();
                if let Some(field) = self.field() {
                    self.ask(Request::Reset { context: field.number });
                }
            }
            Ok(())
        })
    }
}

impl ITfTextLayoutSink_Impl for TextService_Impl {
    fn OnLayoutChange(&self, context: Ref<ITfContext>, _: TfLayoutCode, _: Ref<ITfContextView>) -> Result<()> {
        guard(|| {
            if let Some(field) = self.field().filter(|f| Some(&f.context) == context.as_ref())
                && self.composition.borrow().is_some()
            {
                self.place(&field);
            }
            Ok(())
        })
    }
}
