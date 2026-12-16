//! youmo-winprobe: the test agent inside the Windows desktop session (design 080 §7.2). An ssh session has no
//! desktop, so input and screenshots go through this process, started at logon by a scheduled task. Listens on
//! 127.0.0.1 only; the Mac reaches it through `ssh -fN youmo-win-ports`.
//!
//!   GET  /ping                 session, input desktop, foreground window
//!   GET  /screenshot           the whole virtual screen as PNG
//!   POST /run                  body: program, then one argument per line; answers the pid
//!   POST /keys                 body: UTF-8 text typed with SendInput (`\n` is Enter)
//!   GET  /text                 WM_GETTEXT of the focused control of the foreground window
//!   POST /activate?title=<s>   bring the first visible top-level window whose title contains <s> to the front
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(windows)]
mod win {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::process::Command;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC,
        DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::StationsAndDesktops::{
        CloseDesktop, DESKTOP_READOBJECTS, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, SendInput, VK_MENU, VK_RETURN,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GUITHREADINFO, GetForegroundWindow, GetGUIThreadInfo, GetSystemMetrics, GetWindowTextW,
        GetWindowThreadProcessId, IsWindowVisible, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetForegroundWindow, WM_GETTEXT, WM_GETTEXTLENGTH,
    };

    const ADDR: &str = "127.0.0.1:47800";

    fn log(msg: &str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let line = format!("{}.{:03} {msg}\n", now.as_secs(), now.subsec_millis());
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(r"C:\youmo\winprobe.log") {
            let _ = f.write_all(line.as_bytes());
        }
    }

    pub fn main() {
        // SAFETY: called once before any window or DC exists; physical pixels make screenshots whole at any scale.
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let listener = match TcpListener::bind(ADDR) {
            Ok(l) => l,
            Err(e) => {
                log(&format!("bind {ADDR}: {e}"));
                std::process::exit(1);
            }
        };
        log(&format!("listening on {ADDR}, {}", ping()));
        for stream in listener.incoming().flatten() {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
            if let Err(e) = serve(stream) {
                log(&format!("request failed: {e}"));
            }
        }
    }

    struct Request {
        method: String,
        path: String,
        query: String,
        body: Vec<u8>,
    }

    fn read_request(stream: &TcpStream) -> std::io::Result<Request> {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let target = parts.next().unwrap_or("/");
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut length = 0usize;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header)? == 0 || header.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = header.split_once(':')
                && k.trim().eq_ignore_ascii_case("content-length")
            {
                length = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        Ok(Request { method, path: path.to_string(), query: query.to_string(), body })
    }

    fn respond(mut stream: TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        stream.write_all(body)
    }

    fn serve(stream: TcpStream) -> std::io::Result<()> {
        let req = read_request(&stream)?;
        let text = |s: String| (if s.starts_with("ERR") { "500 Internal Server Error" } else { "200 OK" }, s);
        let (status, body) = match (req.method.as_str(), req.path.as_str()) {
            ("GET", "/ping") => text(ping()),
            ("GET", "/screenshot") => {
                return match screenshot() {
                    Ok(png) => respond(stream, "200 OK", "image/png", &png),
                    Err(e) => respond(stream, "500 Internal Server Error", "text/plain", e.as_bytes()),
                };
            }
            ("POST", "/run") => text(run(&String::from_utf8_lossy(&req.body))),
            ("POST", "/keys") => text(keys(&String::from_utf8_lossy(&req.body))),
            ("GET", "/text") => text(focused_text()),
            ("POST", "/activate") => text(activate(&query_value(&req.query, "title"))),
            _ => ("404 Not Found", "no such endpoint".to_string()),
        };
        log(&format!("{} {} -> {status}", req.method, req.path));
        respond(stream, status, "text/plain; charset=utf-8", body.as_bytes())
    }

    fn query_value(query: &str, key: &str) -> String {
        let raw = query.split('&').find_map(|kv| kv.strip_prefix(key)?.strip_prefix('=')).unwrap_or("");
        let bytes = raw.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'%' if i + 2 < bytes.len() => {
                    out.push(u8::from_str_radix(&raw[i + 1..i + 3], 16).unwrap_or(b'?'));
                    i += 3;
                }
                b'+' => {
                    out.push(b' ');
                    i += 1;
                }
                b => {
                    out.push(b);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    fn window_title(hwnd: HWND) -> String {
        let mut buf = [0u16; 512];
        // SAFETY: buf's length is passed along.
        let n = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn ping() -> String {
        let mut session = u32::MAX;
        // SAFETY: plain out parameter.
        unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
        // SAFETY: the desktop handle is closed below; the name buffer's size is passed along.
        let desktop = unsafe {
            let d = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
            if d.is_null() {
                format!("ERR OpenInputDesktop {}", std::io::Error::last_os_error())
            } else {
                let mut buf = [0u16; 256];
                let mut needed = 0u32;
                GetUserObjectInformationW(d, UOI_NAME, buf.as_mut_ptr().cast(), 512, &mut needed);
                CloseDesktop(d);
                String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(0)])
            }
        };
        // SAFETY: no arguments.
        let fg = unsafe { GetForegroundWindow() };
        format!("pong session={session} input_desktop={desktop} foreground={:?}", window_title(fg))
    }

    fn screenshot() -> Result<Vec<u8>, String> {
        // SAFETY: every GDI object made here is released before returning; GetDIBits writes into a buffer sized
        // for the bitmap it describes.
        let (w, h, bgra) = unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if w <= 0 || h <= 0 {
                return Err("ERR no screen (not in a desktop session?)".into());
            }
            let screen = GetDC(std::ptr::null_mut());
            let mem = CreateCompatibleDC(screen);
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp);
            let blit = BitBlt(mem, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bgra = vec![0u8; (w * h * 4) as usize];
            SelectObject(mem, old);
            let rows = GetDIBits(mem, bmp, 0, h as u32, bgra.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
            DeleteObject(bmp);
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            if blit == 0 || rows != h {
                return Err(format!("ERR BitBlt/GetDIBits failed: {}", std::io::Error::last_os_error()));
            }
            (w as u32, h as u32, bgra)
        };
        let rgb: Vec<u8> = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().and_then(|mut wr| wr.write_image_data(&rgb)).map_err(|e| format!("ERR png: {e}"))?;
        Ok(out)
    }

    fn run(body: &str) -> String {
        let mut lines = body.lines().filter(|l| !l.is_empty());
        let Some(program) = lines.next() else { return "ERR empty body".into() };
        match Command::new(program).args(lines).spawn() {
            Ok(child) => format!("pid={}", child.id()),
            Err(e) => format!("ERR {program}: {e}"),
        }
    }

    fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }
    }

    fn send(inputs: &[INPUT]) -> u32 {
        // SAFETY: the slice's length and element size are passed along.
        unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) }
    }

    fn keys(text: &str) -> String {
        let mut inputs = Vec::new();
        for unit in text.encode_utf16() {
            if unit == u16::from(b'\n') {
                inputs.push(key(VK_RETURN, 0, 0));
                inputs.push(key(VK_RETURN, 0, KEYEVENTF_KEYUP));
            } else if unit != u16::from(b'\r') {
                inputs.push(key(0, unit, KEYEVENTF_UNICODE));
                inputs.push(key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
            }
        }
        let sent = send(&inputs);
        if sent as usize == inputs.len() {
            format!("sent={sent}")
        } else {
            format!("ERR sent {sent} of {} events: {}", inputs.len(), std::io::Error::last_os_error())
        }
    }

    fn focused_text() -> String {
        // SAFETY: GUITHREADINFO carries its own size; the text buffer's length is passed along.
        unsafe {
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return "ERR no foreground window".into();
            }
            let thread = GetWindowThreadProcessId(fg, std::ptr::null_mut());
            let mut gui: GUITHREADINFO = std::mem::zeroed();
            gui.cbSize = size_of::<GUITHREADINFO>() as u32;
            let target =
                if GetGUIThreadInfo(thread, &mut gui) != 0 && !gui.hwndFocus.is_null() { gui.hwndFocus } else { fg };
            let mut len = 0usize;
            SendMessageTimeoutW(target, WM_GETTEXTLENGTH, 0, 0, SMTO_ABORTIFHUNG, 2000, &mut len);
            let mut buf = vec![0u16; len + 1];
            let mut got = 0usize;
            SendMessageTimeoutW(
                target,
                WM_GETTEXT,
                buf.len() as WPARAM,
                buf.as_mut_ptr() as LPARAM,
                SMTO_ABORTIFHUNG,
                2000,
                &mut got,
            );
            String::from_utf16_lossy(&buf[..got.min(len)])
        }
    }

    fn activate(title: &str) -> String {
        struct Find {
            needle: String,
            found: HWND,
        }
        unsafe extern "system" fn each(hwnd: HWND, data: LPARAM) -> i32 {
            // SAFETY: data is the &mut Find passed to EnumWindows below.
            let find = unsafe { &mut *(data as *mut Find) };
            // SAFETY: hwnd comes from EnumWindows.
            if unsafe { IsWindowVisible(hwnd) } != 0 && window_title(hwnd).contains(&find.needle) {
                find.found = hwnd;
                return 0;
            }
            1
        }
        if title.is_empty() {
            return "ERR ?title= is empty".into();
        }
        let mut find = Find { needle: title.to_string(), found: std::ptr::null_mut() };
        // SAFETY: find outlives the enumeration.
        unsafe { EnumWindows(Some(each), &mut find as *mut Find as LPARAM) };
        if find.found.is_null() {
            return format!("ERR no visible window titled *{title}*");
        }
        let front = || {
            std::thread::sleep(Duration::from_millis(300));
            // SAFETY: no arguments.
            unsafe { GetForegroundWindow() == find.found }
        };
        // SAFETY: a window handle from EnumWindows.
        let plain = unsafe { SetForegroundWindow(find.found) } != 0 && front();
        if plain {
            return "foreground=plain".into();
        }
        // The foreground lock lets the process that sent the last input change the foreground.
        send(&[key(VK_MENU, 0, 0), key(VK_MENU, 0, KEYEVENTF_KEYUP)]);
        // SAFETY: as above.
        let alt = unsafe { SetForegroundWindow(find.found) } != 0 && front();
        // SAFETY: no arguments.
        let now = unsafe { GetForegroundWindow() };
        if alt { "foreground=after-alt".into() } else { format!("ERR foreground stays {:?}", window_title(now)) }
    }
}
