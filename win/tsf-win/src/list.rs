//! The candidates as the program may show them itself: a game or a program that fills the screen draws them where our window
//! would not be seen.

use crate::guard;
use crate::module::{Alive, Here};
use crate::register::SERVICE;
use crate::service::TextService;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, E_POINTER, S_FALSE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::TextServices::{
    ITfCandidateListUIElement, ITfCandidateListUIElement_Impl, ITfCandidateListUIElementBehavior,
    ITfCandidateListUIElementBehavior_Impl, ITfCompartmentMgr, ITfContext, ITfDocumentMgr, ITfThreadMgr, ITfUIElement,
    ITfUIElement_Impl, ITfUIElementMgr, TF_CLUIE_COUNT, TF_CLUIE_CURRENTPAGE, TF_CLUIE_DOCUMENTMGR, TF_CLUIE_PAGEINDEX,
    TF_CLUIE_SELECTION, TF_CLUIE_STRING,
};
use windows::core::{BOOL, BSTR, ComObject, GUID, Interface, Result, implement};
use youmo_wire::message::Shown;

/// The field's compartment by which Windows tells an IMM32 program that candidates opened and closed
/// (IMN_OPENCANDIDATE, IMN_CLOSECANDIDATE), which Microsoft's own input methods set and games wait for.
pub const CANDIDATES_OPEN: GUID = GUID::from_u128(0xb7a578d2_9332_438a_a403_4057d05c3958);

/// Told to the program from `begin` to `end`.
#[derive(Clone)]
pub struct List {
    manager: ITfUIElementMgr,
    id: u32,
    page: ComObject<Page>,
    // the field and this service's number there
    field: (ITfContext, u32),
}

// The page of them that is there; the engine has the others.
#[implement(ITfCandidateListUIElementBehavior, ITfCandidateListUIElement, ITfUIElement, Agile = false)]
struct Page {
    here: Here<Held>,
    _alive: Alive,
}

struct Held {
    service: ComObject<TextService>,
    document: ITfDocumentMgr,
    shown: RefCell<Shown>,
    // our window is to show them
    ours: Cell<bool>,
}

impl List {
    pub fn begin(
        manager: &ITfThreadMgr,
        service: ComObject<TextService>,
        (context, client): (&ITfContext, u32),
        shown: Shown,
    ) -> Result<List> {
        // SAFETY: a plain question.
        let document = unsafe { context.GetDocumentMgr()? };
        let held = Held { service, document, shown: RefCell::new(shown), ours: Cell::new(true) };
        let page = ComObject::new(Page { here: Here::new(held), _alive: Alive::new() });
        let (manager, mut ours, mut id) = (manager.cast::<ITfUIElementMgr>()?, BOOL::from(true), 0);
        let field = (context.clone(), client);
        // before the element, as Microsoft Pinyin: IMN_OPENCANDIDATE with no list yet, then IMN_CHANGECANDIDATE with it
        tell_open(&field, true);
        // SAFETY: out parameters.
        if let Err(e) = unsafe { manager.BeginUIElement(&page.to_interface::<ITfUIElement>(), &mut ours, &mut id) } {
            tell_open(&field, false);
            return Err(e);
        }
        page.here.ours.set(ours.into());
        if !ours.as_bool() {
            // a program that draws them reads them only when told of a change, so the first page is told at once
            // SAFETY: the number it gave.
            let _ = unsafe { manager.UpdateUIElement(id) };
        }
        Ok(List { manager, id, page, field })
    }

    pub fn update(&self, shown: Shown) {
        if *self.page.here.shown.borrow() == shown {
            return;
        }
        self.page.here.shown.replace(shown);
        // SAFETY: the number it gave.
        let _ = unsafe { self.manager.UpdateUIElement(self.id) };
    }

    pub fn ours(&self) -> bool {
        self.page.here.ours.get()
    }

    #[cfg(test)]
    pub fn element(&self) -> ITfUIElement {
        self.page.to_interface()
    }

    pub fn end(&self) {
        tell_open(&self.field, false);
        // SAFETY: as above.
        let _ = unsafe { self.manager.EndUIElement(self.id) };
    }
}

fn tell_open((context, client): &(ITfContext, u32), open: bool) {
    // SAFETY: the field's own compartment, set as this service.
    let _ = unsafe {
        context
            .cast::<ITfCompartmentMgr>()
            .and_then(|all| all.GetCompartment(&CANDIDATES_OPEN))
            .and_then(|c| c.SetValue(*client, &VARIANT::from(i32::from(open))))
    };
}

impl ITfUIElement_Impl for Page_Impl {
    fn GetDescription(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from("幽默输入法候选")))
    }

    fn GetGUID(&self) -> Result<GUID> {
        Ok(SERVICE)
    }

    fn Show(&self, show: BOOL) -> Result<()> {
        guard(|| {
            self.here.ours.set(show.into());
            self.here.service.place_again();
            Ok(())
        })
    }

    fn IsShown(&self) -> Result<BOOL> {
        guard(|| Ok(self.here.service.window_visible().into()))
    }
}

impl ITfCandidateListUIElement_Impl for Page_Impl {
    fn GetUpdatedFlags(&self) -> Result<u32> {
        Ok(TF_CLUIE_DOCUMENTMGR
            | TF_CLUIE_COUNT
            | TF_CLUIE_SELECTION
            | TF_CLUIE_STRING
            | TF_CLUIE_PAGEINDEX
            | TF_CLUIE_CURRENTPAGE)
    }

    fn GetDocumentMgr(&self) -> Result<ITfDocumentMgr> {
        guard(|| Ok(self.here.document.clone()))
    }

    fn GetCount(&self) -> Result<u32> {
        guard(|| Ok(self.here.shown.borrow().candidates.len() as u32))
    }

    fn GetSelection(&self) -> Result<u32> {
        guard(|| Ok(self.here.shown.borrow().highlighted.unwrap_or(0)))
    }

    fn GetString(&self, index: u32) -> Result<BSTR> {
        guard(|| {
            let shown = self.here.shown.borrow();
            shown.candidates.get(index as usize).map(|c| BSTR::from(&c.text)).ok_or(E_INVALIDARG.into())
        })
    }

    fn GetPageIndex(&self, first: *mut u32, size: u32, count: *mut u32) -> Result<()> {
        // SAFETY: room for `size`, which is asked for first with none; the count's own place.
        unsafe {
            *count.as_mut().ok_or(E_POINTER)? = 1;
            match first.as_mut() {
                Some(first) if size > 0 => *first = 0,
                Some(_) => return Err(S_FALSE.into()),
                None => {}
            }
        }
        Ok(())
    }

    fn SetPageIndex(&self, _: *const u32, _: u32) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetCurrentPage(&self) -> Result<u32> {
        Ok(0)
    }
}

impl ITfCandidateListUIElementBehavior_Impl for Page_Impl {
    fn SetSelection(&self, index: u32) -> Result<()> {
        guard(|| {
            let mut shown = self.here.shown.borrow_mut();
            if index as usize >= shown.candidates.len() {
                return Err(E_INVALIDARG.into());
            }
            shown.highlighted = Some(index);
            Ok(())
        })
    }

    fn Finalize(&self) -> Result<()> {
        guard(|| {
            let chosen = self.here.shown.borrow().highlighted.unwrap_or(0);
            self.here.service.pick(chosen);
            Ok(())
        })
    }

    fn Abort(&self) -> Result<()> {
        guard(|| {
            self.here.service.give_up();
            Ok(())
        })
    }
}
