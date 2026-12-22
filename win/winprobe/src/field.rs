//! youmo-field: a program of few means to type in, built for whichever kind of process is to be tried.
//!
//!   youmo-field edit          two of Windows' own edit controls, the second for a password
//!   youmo-field game          fills the screen and draws the text, the code and the candidates itself, as a game does
//!   youmo-field book          the same, reading the candidates only when told of a change, as the UI-less documentation has it
//!   youmo-field source2       fills the screen, says it draws the candidates but does not, and leaves the code to Windows
//!   youmo-field imelog <file> [ms|ours] [uiless] [clear]   writes down all a program is told of typing; see imelog.rs
//!   youmo-field load <dll>    loads a text service, asks it for its object and lets it go, twice; says which file it was in
//!   youmo-field made          the same of the one that is registered, made by COM
//!
//! What is in it is in the window's title, where the test agent's /ping shows it: `youmo-field <bits> <text>|<code>|…`.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    field::main();
}

#[cfg(windows)]
mod imelog;

#[cfg(windows)]
mod field {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use windows::Win32::Foundation::{FreeLibrary, HMODULE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BLACK_BRUSH, BeginPaint, DT_NOPREFIX, DrawTextW, EndPaint, GetStockObject, HBRUSH, InvalidateRect, PAINTSTRUCT,
        SetBkMode, SetTextColor, TRANSPARENT,
    };
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IClassFactory,
    };
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW,
    };
    use windows::Win32::UI::Input::Ime::{
        GCS_COMPSTR, GCS_RESULTSTR, IME_COMPOSITION_STRING, ISC_SHOWUIALL, ImmGetCompositionStringW, ImmGetContext,
        ImmReleaseContext,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::TextServices::{
        CLSID_TF_ThreadMgr, ITfCandidateListUIElement, ITfSource, ITfTextInputProcessor, ITfThreadMgrEx,
        ITfUIElementMgr, ITfUIElementSink, ITfUIElementSink_Impl, TF_TMAE_UIELEMENTENABLEDONLY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, EN_CHANGE, ES_PASSWORD, GetDlgItem, GetMessageW,
        GetSystemMetrics, GetWindowTextW, HMENU, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN,
        SetWindowTextW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CHAR, WM_COMMAND, WM_DESTROY,
        WM_IME_COMPOSITION, WM_IME_ENDCOMPOSITION, WM_IME_SETCONTEXT, WM_IME_STARTCOMPOSITION, WM_PAINT, WNDCLASSW,
        WS_BORDER, WS_CHILD, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
    };
    use windows::core::{BOOL, GUID, HRESULT, Interface, PCWSTR, Result, implement, s, w};
    use youmo_win_common::wide;

    const SERVICE: GUID = GUID::from_u128(0xdeca756f_3ffd_487c_a899_ae4c713ec80e);

    #[derive(Default)]
    struct Game {
        text: String,
        code: String,
        candidates: Vec<String>,
        chosen: u32,
    }

    thread_local! {
        static GAME: RefCell<Option<Game>> = const { RefCell::new(None) };
        // the game leaves the code and the system's own windows to Windows
        static BLIND: Cell<bool> = const { Cell::new(false) };
    }

    // what the game does with the candidates it is told of
    #[derive(Clone, Copy, PartialEq)]
    enum Reads {
        Always,
        OnUpdate,
        Never,
    }

    pub fn main() {
        let words: Vec<String> = std::env::args().skip(1).collect();
        match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
            ["edit"] => edit().unwrap(),
            ["game"] => game(Reads::Always).unwrap(),
            ["book"] => game(Reads::OnUpdate).unwrap(),
            ["source2"] => {
                BLIND.set(true);
                game(Reads::Never).unwrap();
            }
            ["imelog", ref rest @ ..] if !rest.is_empty() => crate::imelog::main(rest).unwrap(),
            [how @ ("load" | "made"), ref dll @ ..] if dll.len() == usize::from(how == "load") => {
                let once = || dll.first().map_or_else(made, |dll| load(dll));
                let said = [once(), once()];
                let well = said.iter().all(std::result::Result::is_ok);
                println!("{} {said:?}", kind());
                std::process::exit(i32::from(!well));
            }
            _ => std::process::exit(2),
        }
    }

    fn kind() -> String {
        format!("{} {}", std::env::consts::ARCH, usize::BITS)
    }

    fn window(title: &str, full: bool) -> Result<HWND> {
        // SAFETY: plain calls with strings that outlive them.
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                lpszClassName: w!("YoumoField"),
                hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                ..Default::default()
            };
            RegisterClassW(&class);
            let (style, above) =
                if full { (WS_POPUP, WS_EX_TOPMOST) } else { (WS_OVERLAPPEDWINDOW, WINDOW_EX_STYLE(0)) };
            let (width, height) =
                if full { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) } else { (700, 300) };
            let title = wide(title);
            let title = PCWSTR(title.as_ptr());
            let (style, at) = (style | WS_VISIBLE, if full { 0 } else { 100 });
            CreateWindowExW(
                above,
                class.lpszClassName,
                title,
                style,
                at,
                at,
                width,
                height,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }
    }

    fn run() {
        let mut message = MSG::default();
        // SAFETY: the thread's own messages.
        unsafe {
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    fn edit() -> Result<()> {
        let parent = window("youmo-field", false)?;
        // SAFETY: plain calls; the controls are the window's, by the numbers 1 and 2.
        unsafe {
            for (number, style) in [(1, 0), (2, ES_PASSWORD)] {
                let style = WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(style as u32);
                let (y, id) = (number * 50, HMENU(number as *mut c_void));
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("EDIT"),
                    None,
                    style,
                    20,
                    y,
                    500,
                    30,
                    Some(parent),
                    Some(id),
                    None,
                    None,
                )?;
            }
            SetFocus(Some(GetDlgItem(Some(parent), 1)?))?;
        }
        say(parent);
        run();
        Ok(())
    }

    fn say(window: HWND) {
        let parts = GAME.with_borrow(|game| {
            game.as_ref().map(|g| format!("{}|{}|{}|{}", g.text, g.code, g.chosen, g.candidates.join(",")))
        });
        let parts = parts.unwrap_or_else(|| {
            let text = |number| {
                let mut buffer = [0; 256];
                // SAFETY: the buffer's length goes with it.
                let length = unsafe { GetDlgItem(Some(window), number).map(|c| GetWindowTextW(c, &mut buffer)) };
                String::from_utf16_lossy(&buffer[..length.unwrap_or(0) as usize])
            };
            format!("{}|{}", text(1), text(2))
        });
        let title = wide(&format!("youmo-field {} {parts}", kind()));
        // SAFETY: our own window, a string that outlives the calls.
        unsafe {
            let _ = SetWindowTextW(window, PCWSTR(title.as_ptr()));
            let _ = InvalidateRect(Some(window), None, true);
        }
    }

    // What DirectX's samples do: the candidates from the text framework, the code and the text from the older messages.
    fn game(reads: Reads) -> Result<()> {
        GAME.set(Some(Game::default()));
        // SAFETY: plain calls on the thread all of it is used on.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let manager: ITfThreadMgrEx = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
            let mut client = 0;
            manager.ActivateEx(&mut client, TF_TMAE_UIELEMENTENABLEDONLY)?;
            let window = window("youmo-field", true)?;
            let sink: ITfUIElementSink = Draws { elements: manager.cast()?, window, reads }.into();
            manager.cast::<ITfSource>()?.AdviseSink(&ITfUIElementSink::IID, &sink)?;
            say(window);
            run();
        }
        Ok(())
    }

    #[implement(ITfUIElementSink, Agile = false)]
    struct Draws {
        elements: ITfUIElementMgr,
        window: HWND,
        reads: Reads,
    }

    // SAFETY: made, called and let go on the one thread this program has.
    unsafe impl Send for Draws {}
    // SAFETY: as above.
    unsafe impl Sync for Draws {}

    impl Draws_Impl {
        fn takes(&self, id: u32) -> Result<()> {
            // SAFETY: on the manager's thread.
            let (candidates, chosen) = unsafe {
                let list: ITfCandidateListUIElement = self.elements.GetUIElement(id)?.cast()?;
                let text = |i| Ok(String::from_utf16_lossy(&list.GetString(i)?));
                ((0..list.GetCount()?).map(text).collect::<Result<Vec<_>>>()?, list.GetSelection()?)
            };
            change(self.window, |g| (g.candidates, g.chosen) = (candidates, chosen));
            Ok(())
        }
    }

    impl ITfUIElementSink_Impl for Draws_Impl {
        fn BeginUIElement(&self, id: u32, show: *mut BOOL) -> Result<()> {
            // SAFETY: the caller's own.
            unsafe { *show = false.into() };
            if self.reads == Reads::Always { self.takes(id) } else { Ok(()) }
        }
        fn UpdateUIElement(&self, id: u32) -> Result<()> {
            if self.reads == Reads::Never { Ok(()) } else { self.takes(id) }
        }
        fn EndUIElement(&self, _: u32) -> Result<()> {
            change(self.window, |g| g.candidates.clear());
            Ok(())
        }
    }

    fn change(window: HWND, f: impl FnOnce(&mut Game)) {
        GAME.with_borrow_mut(|game| {
            if let Some(game) = game {
                f(game);
            }
        });
        say(window);
    }

    fn typed(window: HWND, what: IME_COMPOSITION_STRING) -> String {
        // SAFETY: the window's own context; the length is in bytes.
        unsafe {
            let context = ImmGetContext(window);
            let length = ImmGetCompositionStringW(context, what, None, 0).max(0) as usize;
            let mut buffer = vec![0_u16; length / 2];
            ImmGetCompositionStringW(context, what, Some(buffer.as_mut_ptr().cast()), length as u32);
            let _ = ImmReleaseContext(window, context);
            String::from_utf16_lossy(&buffer)
        }
    }

    unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        let game = GAME.with_borrow(Option::is_some);
        let ime = game && !BLIND.get();
        match message {
            WM_DESTROY => {
                // SAFETY: no arguments that could be wrong.
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            WM_COMMAND if (w.0 >> 16) as u32 == EN_CHANGE => say(window),
            WM_IME_STARTCOMPOSITION if ime => return LRESULT(0),
            WM_IME_ENDCOMPOSITION if ime => {
                change(window, |g| g.code.clear());
                return LRESULT(0);
            }
            WM_IME_COMPOSITION if ime => {
                let has = |what: IME_COMPOSITION_STRING| l.0 as u32 & what.0 != 0;
                if has(GCS_RESULTSTR) {
                    let text = typed(window, GCS_RESULTSTR);
                    change(window, |g| g.text.push_str(&text));
                }
                let code = if has(GCS_COMPSTR) { typed(window, GCS_COMPSTR) } else { String::new() };
                change(window, |g| g.code = code);
                return LRESULT(0);
            }
            WM_CHAR if game => {
                if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control()) {
                    change(window, |g| g.text.push(c));
                }
                return LRESULT(0);
            }
            // nothing of the system's own over the game
            WM_IME_SETCONTEXT if ime => {
                let l = LPARAM(l.0 & !(ISC_SHOWUIALL as isize));
                // SAFETY: the message's own arguments.
                return unsafe { DefWindowProcW(window, message, w, l) };
            }
            WM_PAINT if game => {
                let lines = GAME.with_borrow(|g| {
                    let g = g.as_ref()?;
                    let list =
                        g.candidates.iter().enumerate().map(|(i, c)| {
                            format!("{} {}. {c}", if i == g.chosen as usize { ">" } else { "  " }, i + 1)
                        });
                    Some(format!("{}[{}]\n\n{}", g.text, g.code, list.collect::<Vec<_>>().join("\n")))
                });
                let mut text: Vec<u16> = lines.unwrap_or_default().encode_utf16().collect();
                // SAFETY: between BeginPaint and EndPaint of our own window.
                unsafe {
                    let mut paint = PAINTSTRUCT::default();
                    let into = BeginPaint(window, &mut paint);
                    SetBkMode(into, TRANSPARENT);
                    SetTextColor(into, windows::Win32::Foundation::COLORREF(0x0000_ff00));
                    let mut area = RECT { left: 100, top: 100, right: 1200, bottom: 700 };
                    DrawTextW(into, &mut text, &mut area, DT_NOPREFIX);
                    let _ = EndPaint(window, &paint);
                }
                return LRESULT(0);
            }
            _ => {}
        }
        // SAFETY: the message's own arguments.
        unsafe { DefWindowProcW(window, message, w, l) }
    }

    fn made() -> Result<String> {
        // SAFETY: plain calls; an object's first field is the address of its table, which is in the DLL that made it.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let service: ITfTextInputProcessor = CoCreateInstance(&SERVICE, None, CLSCTX_INPROC_SERVER)?;
            Ok(file_at(*service.as_raw().cast::<*const c_void>()))
        }
    }

    // The file that was loaded by the name `dll`, which may have passed on to another.
    fn load(dll: &str) -> Result<String> {
        type GetClassObject = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
        type CanUnload = unsafe extern "system" fn() -> HRESULT;
        let name = wide(dll);
        // SAFETY: the DLL's two functions as COM has them, called before it is let go; its objects are gone by then.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            // as COM does: what it needs is looked for beside it
            let module = LoadLibraryExW(PCWSTR(name.as_ptr()), None, LOAD_WITH_ALTERED_SEARCH_PATH)?;
            let missing = windows::core::Error::from_thread;
            let get = GetProcAddress(module, s!("DllGetClassObject")).ok_or_else(missing)?;
            let idle = GetProcAddress(module, s!("DllCanUnloadNow")).ok_or_else(missing)?;
            let (get, idle) = (
                std::mem::transmute::<*const (), GetClassObject>(get as *const ()),
                std::mem::transmute::<*const (), CanUnload>(idle as *const ()),
            );
            {
                let mut made = std::ptr::null_mut();
                get(&SERVICE, &IClassFactory::IID, &mut made).ok()?;
                let factory = IClassFactory::from_raw(made);
                let _service: ITfTextInputProcessor = factory.CreateInstance(None)?;
            }
            let file = file_at(get as *const c_void);
            let said = format!("{file} idle={}", idle() == HRESULT(0));
            FreeLibrary(module)?;
            Ok(said)
        }
    }

    fn file_at(address: *const c_void) -> String {
        use windows::Win32::System::LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleHandleExW,
        };
        let (mut module, mut buffer) = (HMODULE::default(), [0; 1024]);
        let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        // SAFETY: an address in a module that is loaded; the buffer's length goes with it.
        let length = unsafe {
            let _ = GetModuleHandleExW(how, PCWSTR(address.cast()), &mut module);
            GetModuleFileNameW(Some(module), &mut buffer)
        };
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        path.rsplit('\\').next().unwrap_or_default().to_owned()
    }
}
