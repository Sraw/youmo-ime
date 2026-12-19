//! What a screen reader gets of the candidate window, as Windows has it for input methods: a list of the candidates and
//! which one is highlighted. The providers have all they say with them, so they answer on any thread.

// the names are Windows'
#![allow(non_upper_case_globals)]

use crate::module::Alive;
use crate::{guard, page, window};
use std::cell::{Cell, OnceCell};
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use windows::Win32::Foundation::{E_NOTIMPL, HMODULE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::LibraryLoader::{
    GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4, VT_UNKNOWN};
use windows::Win32::UI::Accessibility::{
    IInvokeProvider, IInvokeProvider_Impl, IRawElementProviderFragment, IRawElementProviderFragment_Impl,
    IRawElementProviderFragmentRoot, IRawElementProviderFragmentRoot_Impl, IRawElementProviderSimple,
    IRawElementProviderSimple_Impl, ISelectionItemProvider, ISelectionItemProvider_Impl, ISelectionProvider,
    ISelectionProvider_Impl, NavigateDirection, NavigateDirection_FirstChild, NavigateDirection_LastChild,
    NavigateDirection_NextSibling, NavigateDirection_Parent, NavigateDirection_PreviousSibling, NotifyWinEvent,
    ProviderOptions, ProviderOptions_ServerSideProvider, UIA_AutomationIdPropertyId, UIA_ControlTypePropertyId,
    UIA_E_ELEMENTNOTAVAILABLE, UIA_EVENT_ID, UIA_HelpTextPropertyId, UIA_InvokePatternId,
    UIA_IsContentElementPropertyId, UIA_IsControlElementPropertyId, UIA_IsEnabledPropertyId, UIA_ListControlTypeId,
    UIA_ListItemControlTypeId, UIA_MenuClosedEventId, UIA_MenuOpenedEventId, UIA_NamePropertyId, UIA_PATTERN_ID,
    UIA_PROPERTY_ID, UIA_PositionInSetPropertyId, UIA_SelectionItem_ElementSelectedEventId, UIA_SelectionItemPatternId,
    UIA_SelectionPatternId, UIA_SizeOfSetPropertyId, UiaAppendRuntimeId, UiaRect, UiaRootObjectId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, EVENT_OBJECT_IME_CHANGE, EVENT_OBJECT_IME_HIDE, EVENT_OBJECT_IME_SHOW, OBJID_WINDOW, PostMessageW,
};
use windows::core::{BOOL, BSTR, Error, HRESULT, IUnknown, IUnknownImpl, Interface, PCSTR, Result, implement, s, w};
use youmo_board::candidate_window::{Page, Target, Window};
use youmo_wire::message::Shown;

// Windows' own names for the two kinds of list
const CANDIDATES: &str = "IME_Candidate_Window";
const PREDICTIONS: &str = "IME_Prediction_Window";

#[derive(Default)]
struct View {
    window: isize,
    // [Shown::page]
    page: u32,
    kind: &'static str,
    name: String,
    bounds: UiaRect,
    items: Vec<Item>,
    chosen: Option<usize>,
}

#[derive(Clone, Default, PartialEq)]
struct Item {
    name: String,
    help: String,
    bounds: UiaRect,
    enabled: bool,
}

type Shared = Arc<Mutex<View>>;

fn look(view: &Shared) -> MutexGuard<'_, View> {
    view.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tells a screen reader, where there is one, what the window shows.
pub struct Narrator {
    view: Shared,
    // one for as long as the window is there, as Windows knows it again by it
    root: OnceCell<IRawElementProviderSimple>,
    opened: Cell<bool>,
    // a reader heard of that
    told: Cell<bool>,
    chose: Cell<bool>,
    // it was asked for, so something may hold a provider of it
    asked: Cell<bool>,
}

// Windows' library for screen readers, in the program only once one asks or the program has it itself.
struct Library {
    answer: unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT,
    host: unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT,
    raise: unsafe extern "system" fn(*mut c_void, UIA_EVENT_ID) -> HRESULT,
    listening: unsafe extern "system" fn() -> BOOL,
    disconnect: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

impl Library {
    fn get() -> Option<&'static Library> {
        static LIBRARY: OnceLock<Option<Library>> = OnceLock::new();
        LIBRARY.get_or_init(Library::load).as_ref()
    }

    fn there() -> bool {
        // SAFETY: a name of Windows' own.
        unsafe { GetModuleHandleW(w!("uiautomationcore.dll")) }.is_ok()
    }

    #[allow(clippy::missing_transmute_annotations)] // the fields have the types
    fn load() -> Option<Library> {
        // SAFETY: Windows' own library, which stays; each function has the type its documentation gives.
        unsafe {
            let library: HMODULE =
                LoadLibraryExW(w!("uiautomationcore.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let find = |name: PCSTR| GetProcAddress(library, name);
            Some(Library {
                answer: std::mem::transmute(find(s!("UiaReturnRawElementProvider"))?),
                host: std::mem::transmute(find(s!("UiaHostProviderFromHwnd"))?),
                raise: std::mem::transmute(find(s!("UiaRaiseAutomationEvent"))?),
                listening: std::mem::transmute(find(s!("UiaClientsAreListening"))?),
                disconnect: std::mem::transmute(find(s!("UiaDisconnectProvider"))?),
            })
        }
    }

    fn tell(&self, of: &IRawElementProviderSimple, event: UIA_EVENT_ID) {
        // SAFETY: a provider of ours.
        let _ = unsafe { (self.raise)(of.as_raw(), event) };
    }
}

impl Narrator {
    pub fn new() -> Narrator {
        Narrator {
            view: Shared::default(),
            root: OnceCell::new(),
            opened: Cell::new(false),
            told: Cell::new(false),
            chose: Cell::new(false),
            asked: Cell::new(false),
        }
    }

    pub fn of(&self, window: HWND) {
        look(&self.view).window = window.0 as isize;
    }

    /// From now on it says `page`, whose window's own corner is at `at` on the screen.
    pub fn shows(&self, shown: &Shown, page: &Page, window: &Window, at: (i32, i32)) {
        let bounds = |left: f64, top: f64, width: f64, height: f64| UiaRect {
            left: left + f64::from(at.0),
            top: top + f64::from(at.1),
            width,
            height,
        };
        let items = page.items.iter().enumerate().map(|(i, item)| {
            let place = window.targets.iter().find(|t| t.1 == Target::Item(i)).map(|t| t.0);
            let read = item.readings.iter().filter(|r| !r.is_empty()).cloned().collect::<Vec<_>>().join(" ");
            Item {
                name: item.text.clone(),
                help: if item.comment.is_empty() { read } else { item.comment.clone() },
                bounds: place.map(|r| bounds(r.left, r.top, r.width(), r.height())).unwrap_or_default(),
                enabled: !item.faint,
            }
        });
        let items: Vec<Item> = items.collect();
        let title = (!page.title.is_empty()).then_some(&page.title);
        let name = title.into_iter().chain(&page.lines).cloned().collect::<Vec<_>>().join(" ");
        let mut view = look(&self.view);
        let chose = |v: &View| v.chosen.and_then(|c| v.items.get(c)).map(|i| i.name.clone());
        let before = (chose(&view), view.chosen);
        (view.page, view.items, view.chosen) = (shown.page, items, page.highlighted);
        view.kind = if page::predicts(shown) { PREDICTIONS } else { CANDIDATES };
        view.name = if name.is_empty() { "候选".to_owned() } else { name };
        view.bounds = bounds(0.0, 0.0, window.width, window.height);
        self.chose.set(self.chose.get() || before != (chose(&view), view.chosen));
    }

    /// What was told is on the screen now.
    pub fn drawn(&self) {
        let opened = self.opened.replace(true);
        self.event(if opened { EVENT_OBJECT_IME_CHANGE } else { EVENT_OBJECT_IME_SHOW });
        let chose = self.chose.replace(false);
        let Some(library) = self.listened() else { return self.told.set(false) };
        let opens = !self.told.replace(true);
        if opens {
            library.tell(self.root(), UIA_MenuOpenedEventId);
        }
        let chosen = look(&self.view).chosen;
        if let Some(index) = chosen.filter(|_| opens || chose) {
            let entry: IRawElementProviderSimple = Entry::new(&self.view, index).into();
            library.tell(&entry, UIA_SelectionItem_ElementSelectedEventId);
        }
    }

    pub fn hides(&self) {
        if self.opened.replace(false) {
            self.event(EVENT_OBJECT_IME_HIDE);
            self.chose.set(false);
            if self.told.replace(false)
                && let Some(library) = self.listened()
            {
                library.tell(self.root(), UIA_MenuClosedEventId);
            }
            // a window that is hidden can be asked still
            let mut view = look(&self.view);
            *view = View { window: view.window, ..View::default() };
        }
    }

    /// WM_GETOBJECT; None: not a question to this.
    pub fn object(&self, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        // the number is 32 bits long, whatever else is there
        let library = (l.0 as i32 == UiaRootObjectId).then(Library::get)??;
        self.asked.set(true);
        if self.opened.get() && !self.told.get() {
            // a reader that came as the window did has not heard of it
            // SAFETY: our own window.
            let _ = unsafe { PostMessageW(Some(self.window()), window::posted().draw, WPARAM(0), LPARAM(0)) };
        }
        // SAFETY: the message's own arguments; it counts the provider for itself.
        Some(unsafe { (library.answer)(self.window(), w, l, self.root().as_raw()) })
    }

    /// Before the window goes.
    pub fn ends(&self) {
        self.hides();
        if self.asked.replace(false)
            && let Some(library) = Library::get()
        {
            // SAFETY: our own window's, let go as Windows asks for it.
            unsafe {
                (library.answer)(self.window(), WPARAM(0), LPARAM(0), std::ptr::null_mut());
                let _ = (library.disconnect)(self.root().as_raw());
            }
        }
    }

    fn root(&self) -> &IRawElementProviderSimple {
        self.root.get_or_init(|| root(&self.view))
    }

    fn window(&self) -> HWND {
        HWND(look(&self.view).window as *mut c_void)
    }

    fn event(&self, event: u32) {
        // SAFETY: our own window.
        unsafe { NotifyWinEvent(event, self.window(), OBJID_WINDOW.0, CHILDID_SELF as i32) };
    }

    fn listened(&self) -> Option<&'static Library> {
        let library = if Library::there() { Library::get() } else { None };
        // SAFETY: no arguments.
        library.filter(|l| unsafe { (l.listening)() }.as_bool())
    }
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot,
    ISelectionProvider
)]
struct Root {
    view: Shared,
    _alive: Alive,
}

fn root(view: &Shared) -> IRawElementProviderSimple {
    Root { view: view.clone(), _alive: Alive::new() }.into()
}

#[implement(IRawElementProviderSimple, IRawElementProviderFragment, ISelectionItemProvider, IInvokeProvider)]
struct Entry {
    view: Shared,
    page: u32,
    index: usize,
    _alive: Alive,
}

impl Entry {
    fn new(view: &Shared, index: usize) -> Entry {
        let page = look(view).page;
        Entry { view: view.clone(), page, index, _alive: Alive::new() }
    }

    // what is at its place on another page is not it
    fn item(&self) -> Result<Item> {
        let view = look(&self.view);
        let item = view.items.get(self.index).filter(|_| view.page == self.page);
        item.cloned().ok_or(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into())
    }

    fn of(view: &Shared, index: usize) -> Result<IRawElementProviderFragment> {
        if index < look(view).items.len() { Ok(Entry::new(view, index).into()) } else { Err(Error::empty()) }
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        guard(|| if pattern == UIA_SelectionPatternId { Ok(self.to_interface()) } else { Err(Error::empty()) })
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        guard(|| {
            let view = look(&self.view);
            let text = |t: &str| VARIANT::from(BSTR::from(t));
            Ok(match property {
                UIA_AutomationIdPropertyId => text(view.kind),
                UIA_NamePropertyId => text(&view.name),
                UIA_ControlTypePropertyId => UIA_ListControlTypeId.0.into(),
                UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
                _ => VARIANT::default(),
            })
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        guard(|| {
            let window = HWND(look(&self.view).window as *mut c_void);
            let library = Library::get().ok_or(Error::empty())?;
            let mut host = std::ptr::null_mut();
            // SAFETY: an out parameter, which it fills with a counted provider.
            unsafe {
                (library.host)(window, &mut host).ok()?;
                if host.is_null() { Err(Error::empty()) } else { Ok(IRawElementProviderSimple::from_raw(host)) }
            }
        })
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        guard(|| match to {
            NavigateDirection_FirstChild => Entry::of(&self.view, 0),
            NavigateDirection_LastChild => {
                let last = look(&self.view).items.len().checked_sub(1);
                Entry::of(&self.view, last.ok_or(Error::empty())?)
            }
            _ => Err(Error::empty()),
        })
    }

    // the window's own
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        guard(|| Ok(look(&self.view).bounds))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    // it never has the focus
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        guard(|| Ok(self.to_interface()))
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        guard(|| {
            let hit = |b: &UiaRect| (b.left..b.left + b.width).contains(&x) && (b.top..b.top + b.height).contains(&y);
            let at = look(&self.view).items.iter().position(|i| hit(&i.bounds));
            Entry::of(&self.view, at.ok_or(Error::empty())?)
        })
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        Err(Error::empty())
    }
}

impl ISelectionProvider_Impl for Root_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        guard(|| {
            let chosen = look(&self.view).chosen;
            let entry = chosen.and_then(|i| Entry::of(&self.view, i).ok());
            // SAFETY: an array of as many as are put in, which counts each for itself.
            unsafe {
                let all = SafeArrayCreateVector(VT_UNKNOWN, 0, entry.is_some().into());
                if let Some(entry) = entry.filter(|_| !all.is_null()) {
                    SafeArrayPutElement(all, &0, entry.as_raw())?;
                }
                Ok(all)
            }
        })
    }

    fn CanSelectMultiple(&self) -> Result<BOOL> {
        Ok(false.into())
    }

    fn IsSelectionRequired(&self) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl IRawElementProviderSimple_Impl for Entry_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        guard(|| match pattern {
            UIA_SelectionItemPatternId | UIA_InvokePatternId if self.item()?.enabled => Ok(self.to_interface()),
            _ => Err(Error::empty()),
        })
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        guard(|| {
            let item = self.item()?;
            Ok(match property {
                UIA_NamePropertyId => VARIANT::from(BSTR::from(item.name)),
                UIA_HelpTextPropertyId if !item.help.is_empty() => VARIANT::from(BSTR::from(item.help)),
                UIA_ControlTypePropertyId => UIA_ListItemControlTypeId.0.into(),
                UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
                UIA_IsEnabledPropertyId => item.enabled.into(),
                UIA_PositionInSetPropertyId => (self.index as i32 + 1).into(),
                UIA_SizeOfSetPropertyId => (look(&self.view).items.len() as i32).into(),
                _ => VARIANT::default(),
            })
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        Err(Error::empty())
    }
}

impl IRawElementProviderFragment_Impl for Entry_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        guard(|| match to {
            NavigateDirection_Parent => root(&self.view).cast(),
            NavigateDirection_NextSibling => Entry::of(&self.view, self.index + 1),
            NavigateDirection_PreviousSibling => {
                Entry::of(&self.view, self.index.checked_sub(1).ok_or(Error::empty())?)
            }
            _ => Err(Error::empty()),
        })
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        guard(|| {
            // SAFETY: an array of the three that are put in.
            unsafe {
                let id = SafeArrayCreateVector(VT_I4, 0, 3);
                for (i, part) in [UiaAppendRuntimeId as i32, self.page as i32, self.index as i32].iter().enumerate() {
                    SafeArrayPutElement(id, &(i as i32), std::ptr::from_ref(part).cast())?;
                }
                Ok(id)
            }
        })
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        guard(|| Ok(self.item()?.bounds))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        guard(|| root(&self.view).cast())
    }
}

impl ISelectionItemProvider_Impl for Entry_Impl {
    // a list of one choice, made as it is clicked
    fn Select(&self) -> Result<()> {
        self.Invoke()
    }

    fn AddToSelection(&self) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn IsSelected(&self) -> Result<BOOL> {
        guard(|| self.item().map(|_| (look(&self.view).chosen == Some(self.index)).into()))
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        guard(|| Ok(root(&self.view)))
    }
}

impl IInvokeProvider_Impl for Entry_Impl {
    fn Invoke(&self) -> Result<()> {
        guard(|| {
            let window = HWND(look(&self.view).window as *mut c_void);
            // SAFETY: our own window's message; one that is gone refuses it.
            unsafe {
                PostMessageW(Some(window), window::posted().press, WPARAM(self.index), LPARAM(self.page as isize))
            }
        })
    }
}
