//! What macOS has of the input method: whether it is there, whether the user has it on, and the page to turn it on.

use objc2::rc::Retained;
use objc2::{AnyThread, MainThreadMarker, msg_send};
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_foundation::{
    NSAppleScript, NSAppleScriptErrorMessage, NSAppleScriptErrorNumber, NSBundle, NSDictionary,
    NSFileManager, NSLocale, NSNumber, NSObject, NSSearchPathDirectory, NSSearchPathDomainMask,
    NSString, NSURL, ns_string,
};
use std::ffi::{CStr, CString, OsStr, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::NonNull;
use youmo_scene::APP_VERSION;
use youmo_settings::removal;

const INPUT_METHOD: &str = "io.github.sraw.inputmethod.youmo";
const APP: &str = "Input Methods/幽默输入法.app";
// a user who does not answer the password; the error of AppleScript's, and what this program ends with
const CANCELLED: isize = -128;
const NO: i32 = 3;
/// The argument of [take_out]'s process.
pub const REMOVE: &str = "remove-apps";
// mac/Installer/postinstall's, on an input method that came where there was none: the logins of then
const FIRST: &CStr = c"io.github.sraw.youmo.first";
const KEYBOARD: &str = "x-apple.systempreferences:com.apple.Keyboard-Settings.extension";

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyBundleID: &'static CFString;
    static kTISPropertyInputSourceIsEnabled: &'static CFString;
    fn TISCreateInputSourceList(which: &CFDictionary, all: u8) -> Option<NonNull<CFArray>>;
    fn TISGetInputSourceProperty(source: *const c_void, name: &CFString) -> *const CFBoolean;
    fn TISEnableInputSource(source: *const c_void) -> i32;
    fn TISDisableInputSource(source: *const c_void) -> i32;
    fn TISRegisterInputSource(app: &NSURL) -> i32;
}

#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn LSRegisterURL(app: &NSURL, anew: u8) -> i32;
}

fn folder(domain: NSSearchPathDomainMask, what: NSSearchPathDirectory) -> Option<PathBuf> {
    let all = NSFileManager::defaultManager().URLsForDirectory_inDomains(what, domain);
    all.firstObject()?.to_file_path()
}

/// The user's `Library/Application Support`, asked for as the input method does.
pub fn support() -> Option<PathBuf> {
    folder(
        NSSearchPathDomainMask::UserDomainMask,
        NSSearchPathDirectory::ApplicationSupportDirectory,
    )
}

/// The input method's app, where it is installed.
pub fn input_method() -> Option<PathBuf> {
    [
        NSSearchPathDomainMask::LocalDomainMask,
        NSSearchPathDomainMask::UserDomainMask,
    ]
    .into_iter()
    .filter_map(|domain| folder(domain, NSSearchPathDirectory::LibraryDirectory))
    .map(|library| library.join(APP))
    .find(|app| app.is_dir())
}

/// Whether the user is still in a login the input method first came in: "yes", "maybe" where it cannot be told, None: no.
/// macOS starts none that was not there as the login began, and what is typed with it then is lost, though it can be
/// turned on and chosen.
pub fn relogin() -> Option<&'static str> {
    // SAFETY: it only tells.
    let me = unsafe { libc::getuid() };
    within(&came(&input_method()?)?, &logins(Some(me)))
}

// by which login it is and not by when it was, as a clock may be set right in between
fn within(first: &str, mine: &[String]) -> Option<&'static str> {
    if first == "none" {
        return None;
    }
    let there = |one: &String| first.split(',').any(|other| other == one);
    match mine.iter().filter(|one| there(one)).count() {
        0 if first.contains(':') && !mine.is_empty() => None,
        some if some > 0 && some == mine.len() => Some("yes"),
        _ => Some("maybe"),
    }
}

// what the installer wrote of the logins there were; None: an update, or no installer's
fn came(app: &Path) -> Option<String> {
    let app = CString::new(app.as_os_str().as_bytes()).ok()?;
    let mut at = [0u8; 1024];
    // SAFETY: the call is told the size of what it writes to.
    let long = unsafe {
        libc::getxattr(
            app.as_ptr(),
            FIRST.as_ptr(),
            at.as_mut_ptr().cast(),
            at.len(),
            0,
            0,
        )
    };
    let Ok(long) = usize::try_from(long) else {
        let none = std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOATTR);
        return (!none).then(String::new);
    };
    Some(String::from_utf8_lossy(&at[..long]).trim().to_owned())
}

/// Each login at the screen, those in the background too, of `whose` alone if given: the user's number and when it began.
pub fn logins(whose: Option<libc::uid_t>) -> Vec<String> {
    let mut all = Vec::new();
    // SAFETY: asked by one thread at a time; what is given is read before the next is asked for.
    unsafe {
        libc::setutxent();
        while let Some(one) = libc::getutxent().as_ref() {
            let text = |field: &[libc::c_char]| {
                let field = field.iter().map(|c| *c as u8).take_while(|c| *c != 0);
                CString::new(field.collect::<Vec<_>>()).unwrap_or_default()
            };
            if one.ut_type != libc::USER_PROCESS || text(&one.ut_line).as_bytes() != b"console" {
                continue;
            }
            let Some(user) = libc::getpwnam(text(&one.ut_user).as_ptr()).as_ref() else {
                continue;
            };
            if whose.is_none_or(|whose| whose == user.pw_uid) {
                let at = one.ut_tv;
                all.push(format!("{}:{}.{}", user.pw_uid, at.tv_sec, at.tv_usec));
            }
        }
        libc::endutxent();
    }
    all
}

/// Whether a program in `app` runs, as this user.
pub fn runs(app: &Path) -> bool {
    // libc has no name for it
    const PROC_UID_ONLY: u32 = 4;
    let Ok(app) = app.canonicalize() else {
        return false;
    };
    let mut all = [0 as libc::pid_t; 8192];
    let mut at = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: each call is told the size of what it writes to.
    unsafe {
        let me = libc::getuid();
        let size = size_of_val(&all) as i32;
        let got = libc::proc_listpids(PROC_UID_ONLY, me, all.as_mut_ptr().cast(), size);
        let some = &all[..usize::try_from(got).unwrap_or(0) / size_of::<libc::pid_t>()];
        some.iter().filter(|pid| **pid > 0).any(|pid| {
            let long = libc::proc_pidpath(*pid, at.as_mut_ptr().cast(), at.len() as u32);
            let path = &at[..usize::try_from(long).unwrap_or(0)];
            Path::new(OsStr::from_bytes(path)).starts_with(&app)
        })
    }
}

// whether `holds` for one of what macOS has of the input method, asked of each until then
fn any(_: MainThreadMarker, holds: impl Fn(*const c_void) -> bool) -> bool {
    // SAFETY: the system's own strings, the list is ours to let go, and what is in it lives as long as it does.
    unsafe {
        let name = CFString::from_str(INPUT_METHOD);
        let which =
            CFDictionary::<CFString, CFType>::from_slices(&[kTISPropertyBundleID], &[&name]);
        let Some(list) = TISCreateInputSourceList(which.as_opaque(), 1) else {
            return false;
        };
        let list = CFRetained::from_raw(list);
        (0..list.count()).any(|at| holds(list.value_at_index(at)))
    }
}

/// Whether the user has the input method among the input sources. macOS tells it on the main thread alone.
pub fn enabled(main: MainThreadMarker) -> bool {
    // SAFETY: the source is one of the list's, and the name the system's own.
    any(main, |source| unsafe {
        let on = TISGetInputSourceProperty(source, kTISPropertyInputSourceIsEnabled);
        on.as_ref().is_some_and(CFBoolean::as_bool)
    })
}

/// macOS asks the user whether it may be on, over its own settings, and says nothing of the answer: [enabled] is told of
/// it later. After a no it asks again only once its settings were closed.
pub fn enable(main: MainThreadMarker) {
    // SAFETY: the source is one of the list's.
    any(main, |source| unsafe { TISEnableInputSource(source) == 0 });
}

/// Out of the user's input sources. macOS still has it by name where its app is gone.
pub fn disable(main: MainThreadMarker) {
    // SAFETY: the source is one of the list's.
    any(main, |source| unsafe {
        TISDisableInputSource(source);
        false
    });
}

/// For the installer, after each time the apps took their places: what macOS knows of the input method and of this
/// program is of the new ones. False where it was not to be told.
pub fn register(_: MainThreadMarker, method: &Path, settings: &Path) -> bool {
    let told = |app: &Path, tell: unsafe extern "C" fn(&NSURL) -> i32| {
        // SAFETY: a URL that outlives the call.
        NSURL::from_directory_path(app).is_some_and(|url| unsafe { tell(&url) } == 0)
    };
    unsafe extern "C" fn anew(app: &NSURL) -> i32 {
        // SAFETY: as the caller's.
        unsafe { LSRegisterURL(app, 1) }
    }
    let program = told(settings, anew);
    told(method, TISRegisterInputSource) && program
}

/// The two apps taken out by an administrator's password; false: the user gave none. In a process of its own, which ends
/// with what [take_out] says: macOS's dialog holds up its main thread. That one is told nothing to run, as any program of
/// the user's can start it.
pub fn remove_apps() -> Result<bool, String> {
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let done = Command::new(own).arg(REMOVE).output();
    let done = done.map_err(|e| e.to_string())?;
    match done.status.code() {
        Some(0) => Ok(true),
        Some(NO) => Ok(false),
        _ => Err(String::from_utf8_lossy(&done.stderr).trim().to_owned()),
    }
}

/// [remove_apps]' process: what it is to end with.
pub fn take_out(_: MainThreadMarker) -> i32 {
    let why = if locale().starts_with("zh") {
        "要卸载幽默输入法，请输入管理员密码。"
    } else {
        "An administrator's password is needed to uninstall Youmo IME."
    };
    ran(&as_administrator(&removal::command(""), why))
}

fn ran(script: &str) -> i32 {
    let text = NSString::from_str(script);
    let Some(script) = NSAppleScript::initWithSource(NSAppleScript::alloc(), &text) else {
        return 1;
    };
    let mut wrong: Option<Retained<NSDictionary>> = None;
    // SAFETY: on the main thread, as it has to be. The crate's own has it return something always, and panics at the
    // nothing of an error.
    let _: Option<Retained<NSObject>> =
        unsafe { msg_send![&script, executeAndReturnError: &mut wrong] };
    let Some(wrong) = wrong else { return 0 };
    // SAFETY: the system's own names.
    let (number, text) = unsafe { (NSAppleScriptErrorNumber, NSAppleScriptErrorMessage) };
    let number = wrong
        .objectForKey(number)
        .and_then(|n| n.downcast::<NSNumber>().ok());
    if number.is_some_and(|n| n.as_isize() == CANCELLED) {
        return NO;
    }
    let text = wrong
        .objectForKey(text)
        .and_then(|t| t.downcast::<NSString>().ok());
    eprintln!("{}", text.map(|t| t.to_string()).unwrap_or_default());
    1
}

fn as_administrator(line: &str, why: &str) -> String {
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    format!(
        "do shell script {} with prompt {} with administrator privileges",
        quoted(line),
        quoted(why)
    )
}

/// As a click on it in the Finder would, but for the front.
pub fn open(what: &[&OsStr]) -> Result<(), String> {
    opens(Command::new("/usr/bin/open").arg("-g").args(what))
}

/// As a click on it in the Finder would.
pub fn open_in_front(what: &OsStr) -> Result<(), String> {
    opens(Command::new("/usr/bin/open").arg(what))
}

/// In the user's browser.
pub fn browse(address: &str) -> Result<(), String> {
    let url = NSURL::URLWithString(&NSString::from_str(address)).ok_or("not an address")?;
    let opened = NSWorkspace::sharedWorkspace().openURL(&url);
    opened
        .then_some(())
        .ok_or_else(|| "macOS opened no browser".into())
}

fn opens(what: &mut Command) -> Result<(), String> {
    match what.output() {
        Ok(d) if d.status.success() => Ok(()),
        Ok(d) => Err(String::from_utf8_lossy(&d.stderr).trim().to_owned()),
        Err(e) => Err(e.to_string()),
    }
}

/// The file of what the two apps hold of others'; None: not in a bundle.
pub fn licences() -> Option<PathBuf> {
    let at = NSBundle::mainBundle()
        .pathForResource_ofType(Some(ns_string!("licenses")), Some(ns_string!("txt")))?;
    Some(PathBuf::from(at.to_string()))
}

/// 系统设置 › 键盘, where the input sources are.
pub fn open_keyboard() -> bool {
    Command::new("/usr/bin/open")
        .arg(KEYBOARD)
        .status()
        .is_ok_and(|s| s.success())
}

/// This build's version as its bundle has it, a test's with its number; the engine's where there is no bundle.
pub fn build() -> String {
    let said = NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("YoumoVersion"));
    let said = said.and_then(|v| v.downcast::<NSString>().ok());
    said.map_or_else(|| APP_VERSION.to_owned(), |v| v.to_string())
}

/// The user's first language, as `zh-Hans-CN`.
pub fn locale() -> String {
    NSLocale::preferredLanguages()
        .firstObject()
        .map(|l| l.to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_login_the_installer_saw_is_to_be_left() {
        let mine = |all: &[&str]| all.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let saw = "501:100.5,502:90.1";
        assert_eq!(within(saw, &mine(&["501:100.5"])), Some("yes"));
        // whatever the clock said then and says now
        assert_eq!(within(saw, &mine(&["501:50.5"])), None);
        assert_eq!(within(saw, &mine(&["501:200.5"])), None);
        assert_eq!(within(saw, &mine(&["502:100.5"])), None, "another's");
        assert_eq!(within("none", &mine(&["501:100.5"])), None);
        assert_eq!(within("none", &[]), None);
        // never surely where it is not known
        for first in ["unknown", "", "1798616640"] {
            assert_eq!(
                within(first, &mine(&["501:100.5"])),
                Some("maybe"),
                "{first}"
            );
        }
        assert_eq!(within(saw, &[]), Some("maybe"));
        assert_eq!(
            within(saw, &mine(&["501:100.5", "501:200.5"])),
            Some("maybe")
        );
    }

    #[test]
    fn the_logins_are_read_as_the_installer_wrote_them() {
        let app = std::env::temp_dir().join(format!("youmo-first-{}.app", std::process::id()));
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(came(&app), None);
        let wrote = Command::new("/usr/bin/xattr")
            .args(["-w", FIRST.to_str().unwrap(), "501:100.5"])
            .arg(&app)
            .status();
        assert!(wrote.unwrap().success());
        assert_eq!(came(&app).as_deref(), Some("501:100.5"));
        std::fs::remove_dir(&app).unwrap();
        for one in logins(None) {
            assert_eq!(within(&one, std::slice::from_ref(&one)), Some("yes"));
        }
    }

    #[test]
    fn what_the_password_runs_comes_to_the_shell_as_it_is() {
        // without what asks for the password
        let line = r#"printf '%s' 'a "b" \c 幽默'"#;
        let script = as_administrator(line, "为什么");
        let plain = script.split(" with prompt").next().unwrap();
        let said = Command::new("/usr/bin/osascript")
            .args(["-e", plain])
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&said.stdout).trim_end(),
            r#"a "b" \c 幽默"#
        );
        // all of it is AppleScript; made, not run
        let own = as_administrator(&removal::command(""), "\"为什么\"");
        let to = std::env::temp_dir().join(format!("youmo-script-{}.scpt", std::process::id()));
        let made = Command::new("/usr/bin/osacompile")
            .arg("-o")
            .arg(&to)
            .args(["-e", &own])
            .status();
        assert!(made.unwrap().success());
        std::fs::remove_file(to).unwrap();
    }

    #[test]
    fn a_password_not_given_is_no_error() {
        assert_eq!(ran("return 1"), 0);
        assert_eq!(ran("error number -128"), NO);
        assert_eq!(ran("error \"x\""), 1);
    }

    #[test]
    fn a_program_that_runs_is_found_by_its_folder() {
        let own = std::env::current_exe().unwrap();
        let dir = own.parent().unwrap();
        assert!(runs(dir));
        assert!(!runs(&dir.join("none")) && !runs(Path::new("/System/Library/Fonts")));
    }
}
