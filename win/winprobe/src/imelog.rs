//! `youmo-field imelog <file> [ms|ours] [uiless] [clear]`: a window that writes down everything a program can be told of
//! typing, so that what a game sees of one input method can be set beside what it sees of another.
//!
//!   ms | ours   that input method is made the process's own first (by its profile's name), else the one already on
//!   uiless      the text framework in UI-less mode (`TF_TMAE_UIELEMENTENABLEDONLY`), every UI element answered "not shown"
//!   clear       the system's own composition and candidate windows turned off in WM_IME_SETCONTEXT, as a game drawing them does
//!
//! Every message goes on to DefWindowProc after it is written down.

use std::cell::RefCell;
use std::fmt::Write as _;
use std::io::Write as _;
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::SystemServices::{
    IGP_CONVERSION, IGP_PROPERTY, IGP_SELECT, IGP_SENTENCE, IGP_SETCOMPSTR, IGP_UI,
};
use windows::Win32::UI::Input::Ime::{
    CANDIDATELIST, GCS_COMPATTR, GCS_COMPCLAUSE, GCS_COMPREADSTR, GCS_COMPSTR, GCS_CURSORPOS, GCS_RESULTSTR,
    IME_COMPOSITION_STRING, ISC_SHOWUIALL, ImmGetCandidateListCountW, ImmGetCandidateListW, ImmGetCompositionStringW,
    ImmGetContext, ImmGetConversionStatus, ImmGetDescriptionW, ImmGetIMEFileNameW, ImmGetOpenStatus, ImmGetProperty,
    ImmIsIME, ImmReleaseContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, HKL};
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, CLSID_TF_ThreadMgr, GUID_TFCAT_TIP_KEYBOARD,
    ITfCandidateListUIElement, ITfCandidateListUIElementBehavior, ITfCategoryMgr, ITfInputProcessorProfileMgr,
    ITfInputProcessorProfiles, ITfIntegratableCandidateListUIElement, ITfReadingInformationUIElement, ITfSource,
    ITfThreadMgrEx, ITfToolTipUIElement, ITfTransitoryExtensionUIElement, ITfUIElement, ITfUIElementMgr,
    ITfUIElementSink, ITfUIElementSink_Impl, TF_INPUTPROCESSORPROFILE, TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE,
    TF_IPPMF_FORPROCESS, TF_PROFILETYPE_INPUTPROCESSOR, TF_TMAE_UIELEMENTENABLEDONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG, PostQuitMessage, RegisterClassW,
    TranslateMessage, WINDOW_EX_STYLE, WM_CHAR, WM_DESTROY, WM_IME_CHAR, WM_IME_COMPOSITION, WM_IME_CONTROL,
    WM_IME_ENDCOMPOSITION, WM_IME_NOTIFY, WM_IME_REQUEST, WM_IME_SELECT, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION,
    WM_INPUTLANGCHANGE, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{BOOL, GUID, Interface, Result, implement, w};

struct Log {
    file: std::fs::File,
    started: Instant,
    clear: bool,
}

thread_local! {
    static LOG: RefCell<Option<Log>> = const { RefCell::new(None) };
}

fn note(line: impl AsRef<str>) {
    LOG.with_borrow_mut(|log| {
        if let Some(log) = log {
            let _ = writeln!(log.file, "{:>7} {}", log.started.elapsed().as_millis(), line.as_ref());
            let _ = log.file.flush();
        }
    });
}

pub fn main(words: &[&str]) -> Result<()> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(words[0])
        .map_err(|e| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, e.to_string()))?;
    let has = |w: &str| words[1..].contains(&w);
    LOG.set(Some(Log { file, started: Instant::now(), clear: has("clear") }));
    note(format!("imelog {:?}", &words[1..]));
    // SAFETY: plain calls on the one thread all of it is used on; out parameters.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let manager: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
        let mut client = 0;
        if has("uiless") {
            manager.ActivateEx(&mut client, TF_TMAE_UIELEMENTENABLEDONLY)?;
        } else {
            manager.Activate()?;
        }
        profiles(if has("ms") {
            Some("微软")
        } else if has("ours") {
            Some("幽默")
        } else {
            None
        });
        let class = WNDCLASSW { lpfnWndProc: Some(procedure), lpszClassName: w!("YoumoImeLog"), ..Default::default() };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class.lpszClassName,
            w!("youmo-field imelog"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            100,
            100,
            700,
            300,
            None,
            None,
            None,
            None,
        )?;
        let sink: ITfUIElementSink = Elements { elements: manager.cast()?, uiless: has("uiless") }.into();
        manager.cast::<ITfSource>()?.AdviseSink(&ITfUIElementSink::IID, &sink)?;
        layout(window);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

// Every keyboard profile of Chinese, and the one wanted made this process's own.
unsafe fn profiles(wanted: Option<&str>) {
    // SAFETY: the caller's thread, which has COM; out parameters.
    unsafe {
        let Ok(manager) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return note("no profile manager");
        };
        let names: ITfInputProcessorProfiles = manager.cast().unwrap();
        let Ok(all) = manager.EnumProfiles(0x804) else { return note("no profiles") };
        let mut chosen = None;
        loop {
            let (mut one, mut got) = ([TF_INPUTPROCESSORPROFILE::default()], 0);
            if all.Next(&mut one, &mut got).is_err() || got == 0 {
                break;
            }
            let p = one[0];
            let name = name_of(&names, &p);
            note(format!("profile {} {}", describe(&p), name));
            if p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR && wanted.is_some_and(|w| name.contains(w)) {
                chosen = Some(p);
            }
        }
        if let Some(p) = chosen {
            let how = TF_IPPMF_FORPROCESS | TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE;
            let done = manager.ActivateProfile(p.dwProfileType, p.langid, &p.clsid, &p.guidProfile, p.hkl, how);
            note(format!("activate {:?} {done:?}", p.clsid));
        }
    }
}

fn name_of(names: &ITfInputProcessorProfiles, p: &TF_INPUTPROCESSORPROFILE) -> String {
    // SAFETY: a plain question.
    unsafe { names.GetLanguageProfileDescription(&p.clsid, p.langid, &p.guidProfile) }
        .map(|b| String::from_utf16_lossy(&b))
        .unwrap_or_default()
}

fn describe(p: &TF_INPUTPROCESSORPROFILE) -> String {
    format!(
        "type={} lang={:04x} clsid={:?} profile={:?} catid={:?} sub={:?} caps={:x} hkl={:?} flags={:x}",
        p.dwProfileType, p.langid, p.clsid, p.guidProfile, p.catid, p.hklSubstitute.0, p.dwCaps, p.hkl.0, p.dwFlags
    )
}

// What the program can learn of the input method that is on: the old way and the text framework's.
fn layout(window: HWND) {
    // SAFETY: plain questions with buffers whose lengths go with them.
    unsafe {
        let hkl: HKL = GetKeyboardLayout(0);
        let mut buffer = [0u16; 260];
        let n = ImmGetDescriptionW(hkl, Some(&mut buffer)) as usize;
        let description = String::from_utf16_lossy(&buffer[..n.min(buffer.len())]);
        let n = ImmGetIMEFileNameW(hkl, Some(&mut buffer)) as usize;
        let file = String::from_utf16_lossy(&buffer[..n.min(buffer.len())]);
        let property = |what| ImmGetProperty(hkl, what);
        note(format!(
            "hkl={:?} ime={} description={description:?} file={file:?} property={:x} conversion={:x} sentence={:x} ui={:x} setcompstr={:x} select={:x}",
            hkl.0,
            ImmIsIME(hkl).as_bool(),
            property(IGP_PROPERTY.0),
            property(IGP_CONVERSION.0),
            property(IGP_SENTENCE.0),
            property(IGP_UI.0),
            property(IGP_SETCOMPSTR.0),
            property(IGP_SELECT.0),
        ));
        if let Ok(manager) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let mut p = TF_INPUTPROCESSORPROFILE::default();
            if manager.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p).is_ok() {
                let names: ITfInputProcessorProfiles = manager.cast().unwrap();
                note(format!("active {} {}", describe(&p), name_of(&names, &p)));
                categories(&p.clsid);
            }
        }
        state(window);
    }
}

fn categories(clsid: &GUID) {
    // SAFETY: plain questions.
    unsafe {
        let Ok(names) = CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) else {
            return;
        };
        let Ok(all) = names.EnumCategoriesInItem(clsid) else { return };
        let mut line = String::from("categories");
        loop {
            let (mut one, mut got) = ([GUID::zeroed()], 0);
            if all.Next(&mut one, Some(&mut got)).is_err() || got == 0 {
                break;
            }
            let _ = write!(line, " {:?}", one[0]);
        }
        note(line);
    }
}

fn state(window: HWND) {
    // SAFETY: the window's own context, let go below; out parameters.
    unsafe {
        let context = ImmGetContext(window);
        let (mut conversion, mut sentence) = Default::default();
        let _ = ImmGetConversionStatus(context, Some(&mut conversion), Some(&mut sentence));
        note(format!(
            "himc={:?} open={} conversion={:x} sentence={:x}",
            context.0,
            ImmGetOpenStatus(context).as_bool(),
            conversion.0,
            sentence.0
        ));
        let _ = ImmReleaseContext(window, context);
    }
}

fn composition(window: HWND, flags: u32) {
    // SAFETY: the window's own context; lengths in bytes.
    unsafe {
        let context = ImmGetContext(window);
        let bytes = |what: IME_COMPOSITION_STRING| {
            let length = ImmGetCompositionStringW(context, what, None, 0);
            let mut buffer = vec![0u8; length.max(0) as usize];
            ImmGetCompositionStringW(context, what, Some(buffer.as_mut_ptr().cast()), buffer.len() as u32);
            (length, buffer)
        };
        let text = |what| {
            let (_, b) = bytes(what);
            String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())
        };
        let cursor = ImmGetCompositionStringW(context, GCS_CURSORPOS, None, 0);
        note(format!(
            "  flags={flags:x} comp={:?} read={:?} attr={:?} clause={:?} cursor={cursor} result={:?}",
            text(GCS_COMPSTR),
            text(GCS_COMPREADSTR),
            bytes(GCS_COMPATTR).1,
            bytes(GCS_COMPCLAUSE).1,
            text(GCS_RESULTSTR)
        ));
        let _ = ImmReleaseContext(window, context);
    }
}

fn candidates(window: HWND) {
    // SAFETY: the window's own context; the buffer is as long as it says; offsets are from the list's start.
    unsafe {
        let context = ImmGetContext(window);
        let mut lists = 0;
        let size = ImmGetCandidateListCountW(context, &mut lists);
        note(format!("  candidate lists={lists} bytes={size}"));
        for index in 0..lists.max(1) {
            let size = ImmGetCandidateListW(context, index, None, 0);
            if size == 0 {
                note(format!("  list {index}: none"));
                continue;
            }
            let mut buffer = vec![0u64; size as usize / 8 + 1];
            ImmGetCandidateListW(context, index, Some(buffer.as_mut_ptr().cast()), size);
            let list = &*buffer.as_ptr().cast::<CANDIDATELIST>();
            let offsets = std::slice::from_raw_parts(list.dwOffset.as_ptr(), list.dwCount as usize);
            let base = buffer.as_ptr().cast::<u8>();
            let words = offsets.iter().take(10).map(|&at| {
                let start = base.add(at as usize).cast::<u16>();
                let length = (0..).take_while(|&i| *start.add(i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(start, length))
            });
            note(format!(
                "  list {index}: style={} count={} selection={} page_start={} page_size={} flags={:x} {:?}",
                list.dwStyle,
                list.dwCount,
                list.dwSelection,
                list.dwPageStart,
                list.dwPageSize,
                list.dwSize,
                words.collect::<Vec<_>>()
            ));
        }
        let _ = ImmReleaseContext(window, context);
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, mut l: LPARAM) -> LRESULT {
    match message {
        WM_DESTROY => {
            // SAFETY: no arguments that could be wrong.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        WM_INPUTLANGCHANGE => {
            note(format!("WM_INPUTLANGCHANGE {:x} {:x}", w.0, l.0));
            layout(window);
        }
        WM_IME_SETCONTEXT => {
            note(format!("WM_IME_SETCONTEXT active={} {:x}", w.0, l.0));
            if LOG.with_borrow(|log| log.as_ref().is_some_and(|l| l.clear)) {
                l = LPARAM(l.0 & !(ISC_SHOWUIALL as isize));
            }
        }
        WM_IME_STARTCOMPOSITION => {
            note("WM_IME_STARTCOMPOSITION");
            state(window);
        }
        WM_IME_COMPOSITION => {
            note(format!("WM_IME_COMPOSITION {:x} {:x}", w.0, l.0));
            composition(window, l.0 as u32);
        }
        WM_IME_ENDCOMPOSITION => note("WM_IME_ENDCOMPOSITION"),
        WM_IME_NOTIFY => {
            const NAMES: [&str; 16] = [
                "0",
                "CLOSESTATUSWINDOW",
                "OPENSTATUSWINDOW",
                "CHANGECANDIDATE",
                "CLOSECANDIDATE",
                "OPENCANDIDATE",
                "SETCONVERSIONMODE",
                "SETSENTENCEMODE",
                "SETOPENSTATUS",
                "SETCANDIDATEPOS",
                "SETCOMPOSITIONFONT",
                "SETCOMPOSITIONWINDOW",
                "SETSTATUSWINDOWPOS",
                "GUIDELINE",
                "PRIVATE",
                "?",
            ];
            note(format!("WM_IME_NOTIFY {} {:x}", NAMES.get(w.0).unwrap_or(&"?"), l.0));
            if matches!(w.0, 3 | 5) {
                candidates(window);
            }
        }
        WM_IME_REQUEST => note(format!("WM_IME_REQUEST {:x} {:x}", w.0, l.0)),
        WM_IME_SELECT => note(format!("WM_IME_SELECT {:x} {:x}", w.0, l.0)),
        WM_IME_CONTROL => note(format!("WM_IME_CONTROL {:x} {:x}", w.0, l.0)),
        WM_IME_CHAR => note(format!("WM_IME_CHAR {:?}", char::from_u32(w.0 as u32))),
        WM_CHAR => note(format!("WM_CHAR {:?}", char::from_u32(w.0 as u32))),
        _ => {}
    }
    // SAFETY: the message's own arguments.
    let answer = unsafe { DefWindowProcW(window, message, w, l) };
    if message == WM_IME_REQUEST {
        note(format!("  -> {:x}", answer.0));
    }
    answer
}

#[implement(ITfUIElementSink, Agile = false)]
struct Elements {
    elements: ITfUIElementMgr,
    uiless: bool,
}

impl Elements_Impl {
    fn tell(&self, said: &str, id: u32) {
        // SAFETY: on the manager's thread.
        let line = unsafe {
            match self.elements.GetUIElement(id) {
                Ok(e) => element(&e),
                Err(e) => format!("none {e:?}"),
            }
        };
        note(format!("{said} {id} {line}"));
    }
}

unsafe fn element(e: &ITfUIElement) -> String {
    // SAFETY: the caller's thread; plain questions.
    unsafe {
        let mut line = format!(
            "guid={:?} description={:?} shown={:?}",
            e.GetGUID().unwrap_or_default(),
            e.GetDescription().map(|b| String::from_utf16_lossy(&b)).unwrap_or_default(),
            e.IsShown().map(|b| b.as_bool()).ok()
        );
        let kinds = [
            ("candidates", e.cast::<ITfCandidateListUIElement>().is_ok()),
            ("behavior", e.cast::<ITfCandidateListUIElementBehavior>().is_ok()),
            ("integratable", e.cast::<ITfIntegratableCandidateListUIElement>().is_ok()),
            ("reading", e.cast::<ITfReadingInformationUIElement>().is_ok()),
            ("transitory", e.cast::<ITfTransitoryExtensionUIElement>().is_ok()),
            ("tooltip", e.cast::<ITfToolTipUIElement>().is_ok()),
        ];
        for (name, is) in kinds {
            if is {
                let _ = write!(line, " +{name}");
            }
        }
        if let Ok(list) = e.cast::<ITfCandidateListUIElement>() {
            let count = list.GetCount().unwrap_or(0);
            let words =
                (0..count.min(10)).map(|i| list.GetString(i).map(|b| String::from_utf16_lossy(&b)).unwrap_or_default());
            let mut pages = 0;
            let _ = list.GetPageIndex(&mut [], &mut pages);
            let _ = write!(
                line,
                " flags={:x} count={count} selection={:?} page={:?} pages={pages} document={} {:?}",
                list.GetUpdatedFlags().unwrap_or(0),
                list.GetSelection().ok(),
                list.GetCurrentPage().ok(),
                list.GetDocumentMgr().is_ok(),
                words.collect::<Vec<_>>()
            );
        }
        if let Ok(reading) = e.cast::<ITfReadingInformationUIElement>() {
            let _ = write!(
                line,
                " reading={:?}",
                reading.GetString().map(|b| String::from_utf16_lossy(&b)).unwrap_or_default()
            );
        }
        line
    }
}

impl ITfUIElementSink_Impl for Elements_Impl {
    fn BeginUIElement(&self, id: u32, show: *mut BOOL) -> Result<()> {
        if self.uiless {
            // SAFETY: the caller's own.
            unsafe { *show = false.into() };
        }
        self.tell("Begin", id);
        Ok(())
    }
    fn UpdateUIElement(&self, id: u32) -> Result<()> {
        self.tell("Update", id);
        Ok(())
    }
    fn EndUIElement(&self, id: u32) -> Result<()> {
        note(format!("End {id}"));
        Ok(())
    }
}

// SAFETY: made, called and let go on the one thread this program has.
unsafe impl Send for Elements {}
// SAFETY: as above.
unsafe impl Sync for Elements {}
