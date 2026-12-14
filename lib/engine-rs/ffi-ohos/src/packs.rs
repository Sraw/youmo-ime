//! The text pack in the app data group: imported by the app, checked by the keyboard before it opens it. The wording
//! is iOS's (`ffi-ios`).

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use youmo_engine::learn::backup::restore_stash;
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_pack::shelf::{self, Checker, Refusal, Status};

pub const PACK: &str = "text.youmopack";
/// An import not finished yet, beside the pack.
pub const PART: &str = "text.youmopack.part";
// room past the pack itself for the zip's headers and the file system
const SPACE_MARGIN: u64 = 16 << 20;

/// An import as the page watches it from another thread.
#[derive(Default)]
pub struct Watch {
    copied: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
    /// The user's cancel coming once all was read.
    #[cfg(test)]
    pub cancel_when_read: bool,
}

impl Watch {
    /// Copied so far, of the whole, from 0 to 1.
    pub fn progress(&self) -> f64 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 { 0.0 } else { self.copied.load(Ordering::Relaxed) as f64 / total as f64 }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// [copied] of [total] bytes so far.
    pub fn told(&self, copied: u64, total: u64) {
        self.total.store(total, Ordering::Relaxed);
        self.copied.store(copied, Ordering::Relaxed);
        #[cfg(test)]
        if self.cancel_when_read && total > 0 && copied >= total {
            self.cancel();
        }
    }

    fn check(&self) -> Result<(), Stopped> {
        if self.cancelled.load(Ordering::Relaxed) { Err(Stopped::Cancelled) } else { Ok(()) }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    Cancelled,
    /// What the user is told.
    Refused(String),
}

/// The pack read from [file] into [dir]: every byte checked as Android's import does into [PART], opened once by
/// [probe], then renamed over the old one, which a keyboard that has it open keeps reading. Refused before a byte is
/// written: not a text pack, one that does not fit in [free] bytes, or older than one there that works. Until the rename the
/// old pack is as it was, whatever stops this.
pub fn import(
    checker: &Checker,
    file: File,
    dir: &Path,
    free: u64,
    watch: &Watch,
    probe: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Manifest, Stopped> {
    let (pack, part) = (dir.join(PACK), dir.join(PART));
    let said = |r: Refusal| Stopped::Refused(refused(checker, r));
    let checking = checker.begin_file(file).map_err(said)?;
    let m = checking.manifest();
    if m.kind != PackKind::Text {
        return Err(Stopped::Refused("这是语音包，不是文字包".into()));
    }
    let need = m.size().saturating_add(SPACE_MARGIN);
    if need > free {
        return Err(said(Refusal::NoSpace { need, free }));
    }
    if let Some(installed) = installed(checker, &pack).ok().filter(|i| m.version < i.version) {
        return Err(Stopped::Refused(format!("这个包（{}）比已导入的（{}）旧", m.version, installed.version)));
    }
    let made = (|| {
        let written = checking.write_watched(&part, &mut |copied, total| {
            watch.total.store(total, Ordering::Relaxed);
            watch.copied.store(copied, Ordering::Relaxed);
            watch.check().is_ok()
        });
        watch.check()?;
        let m = written.map_err(said)?;
        probe(&part).map_err(|e| Stopped::Refused(format!("文字包打不开（{}）", shelf::shown(&e))))?;
        watch.check()?;
        fs::rename(&part, &pack).map_err(|e| said(Refusal::Unreadable(e.to_string())))?;
        shelf::sync_directory(dir);
        Ok(m)
    })();
    if made.is_err() {
        let _ = fs::remove_file(&part);
    }
    made
}

/// The pack at [path], its signature checked again by this build's keys and its format by what this build reads.
pub fn installed(checker: &Checker, path: &Path) -> Result<Manifest, Refusal> {
    match checker.judge(&checker.installed(path)?) {
        Status::Ready(m) if m.kind == PackKind::Text => Ok(m),
        Status::Ready(_) | Status::Missing => Err(Refusal::NotAPack(String::new())),
        Status::NeedsUpdate(m) | Status::NeedsNewerApp(m) | Status::Damaged(m) => Err(Refusal::Incompatible(m)),
    }
}

/// The pack at [path] as the keyboard takes it, or its gate and what is told of it.
pub fn state(checker: &Checker, path: &Path) -> Result<Manifest, (Gate, String)> {
    let said = |r: &Refusal| refused(checker, r.clone());
    let first = match installed(checker, path) {
        Ok(m) => return Ok(m),
        Err(r) => r,
    };
    if !matches!(first, Refusal::Unreadable(_) | Refusal::NotAPack(_)) {
        return Err((gate_of(checker, first.clone()), said(&first)));
    }
    // a zip that is wrong and a read that failed are refused alike: only a file that reads is judged
    if let Err(e) = reads(path) {
        return Err((Gate::Later, said(&Refusal::Unreadable(e.to_string()))));
    }
    installed(checker, path).map_err(|r| (gate_of(checker, r.clone()), said(&r)))
}

// its start and its end, where a pack's manifest and directory are
fn reads(path: &Path) -> std::io::Result<()> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let len = size.min(1 << 16);
    let mut part = vec![0u8; len as usize];
    file.read_exact_at(&mut part, 0)?;
    file.read_exact_at(&mut part, size - len)
}

/// Whether the lock `youmo-typist` holds beside a learning directory in use is free. Not one that does not open: an
/// engine would not get it either, and one closed to try loses what it has in memory.
pub fn learning_free(dir: &Path) -> bool {
    let mut name = OsString::from(dir.as_os_str());
    name.push(".lock");
    match OpenOptions::new().read(true).write(true).open(name) {
        Ok(f) => f.try_lock().is_ok(),
        Err(e) => e.kind() == ErrorKind::NotFound,
    }
}

/// That lock taken and held by the file, none where an engine has it.
pub fn hold_learning(dir: &Path) -> Option<File> {
    let mut name = OsString::from(dir.as_os_str());
    name.push(".lock");
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(name).ok()?;
    file.try_lock().ok().map(|()| file)
}

/// Whether a restored backup's learning was set aside as it did not read, and no one told of it yet: true once. The mark
/// goes with what was set aside, which the next takes the place of.
pub fn restore_unread(dir: &Path) -> bool {
    let aside = dir.join(restore_stash::UNREADABLE);
    let any = std::fs::read_dir(&aside).is_ok_and(|mut d| d.next().is_some());
    any && File::create_new(aside.join("told")).is_ok()
}

/// Why the keyboard cannot use a pack, as Android's gate (PackGateView) says it.
#[derive(Debug, PartialEq, Eq)]
pub enum Gate {
    /// Not a pack this build trusts.
    Unsigned,
    /// The oldest version this build takes.
    NeedsUpdate(i32),
    /// The pack's version.
    NeedsNewerApp(i32),
    Damaged,
    /// Not the pack's fault: the file does not read now.
    Later,
}

fn gate_of(checker: &Checker, r: Refusal) -> Gate {
    match r {
        Refusal::NotAPack(_) | Refusal::BadSignature(_) => Gate::Unsigned,
        Refusal::Incompatible(m) => {
            let needed = checker.requirement(m.kind);
            if needed.needs_newer_app(&m) {
                Gate::NeedsNewerApp(m.version)
            } else {
                Gate::NeedsUpdate(needed.min_version.get(&m.engine).copied().unwrap_or(m.version))
            }
        }
        _ => Gate::Damaged,
    }
}

/// What is told of a refused pack; an unlisted file's name is never in it (the sender chose it).
pub fn refused(checker: &Checker, r: Refusal) -> String {
    match r {
        Refusal::NotAPack(_) => "不是幽默输入法的资源包".into(),
        Refusal::BadSignature(_) => "签名不对：不是幽默输入法发布的包".into(),
        Refusal::BadFile(f) if f == shelf::UNLISTED => "包里有不该有的文件，请重新下载".into(),
        Refusal::BadFile(f) => format!("包里的文件坏了（{f}），请重新下载"),
        Refusal::Incompatible(m) if checker.requirement(m.kind).needs_newer_app(&m) => {
            "这个包比 App 新，请先更新 App".into()
        }
        Refusal::Incompatible(_) => "这个包太旧，请下载新版".into(),
        Refusal::NoSpace { .. } => "空间不够".into(),
        Refusal::Unreadable(e) => format!("读不了：{}", shelf::shown(&e)),
        Refusal::Unsupported(..) => "这台设备用不了这个包".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    use std::path::PathBuf;
    use youmo_pack::built::{TEXT_FORMAT, TEXT_MIN_FORMAT, TEXT_MIN_VERSION, requirements};
    use youmo_pack::manifest::hex;
    use youmo_pack::testing::{scratch, stored_zip, test_seed};

    const VERSION: i32 = TEXT_MIN_VERSION + 1;

    fn checker() -> Checker {
        let key = SigningKey::from_bytes(&test_seed()).verifying_key().to_bytes();
        Checker::new(vec![key], requirements()).unwrap()
    }

    fn pack(kind: &str, version: i32, format: i32, data: &[u8]) -> Vec<u8> {
        signed(test_seed(), kind, version, format, data)
    }

    fn signed(seed: [u8; 32], kind: &str, version: i32, format: i32, data: &[u8]) -> Vec<u8> {
        let name = if kind == "text" { "engine/pinyin.data" } else { "voice/model.bin" };
        let manifest = format!(
            r#"{{"pack":"{kind}","version":{version},"format":{format},"key":"test","files":[{{"path":"{name}","size":{},"sha256":"{}"}}]}}"#,
            data.len(),
            hex(&Sha256::digest(data))
        );
        let sig = SigningKey::from_bytes(&seed).sign(manifest.as_bytes()).to_bytes();
        stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), (name, data)])
    }

    fn text(version: i32, fill: u8) -> Vec<u8> {
        pack("text", version, TEXT_FORMAT, &vec![fill; 300_000])
    }

    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Place {
            Place(scratch(&format!("ohos-{name}")))
        }

        fn take(&self, bytes: &[u8], free: u64, watch: &Watch) -> Result<i32, Stopped> {
            self.probed(bytes, free, watch, |p| if p.ends_with(PART) { Ok(()) } else { Err("not the part".into()) })
        }

        fn probed(
            &self,
            bytes: &[u8],
            free: u64,
            watch: &Watch,
            probe: impl FnOnce(&Path) -> Result<(), String>,
        ) -> Result<i32, Stopped> {
            let picked = self.0.join("picked");
            fs::write(&picked, bytes).unwrap();
            import(&checker(), File::open(&picked).unwrap(), &self.0, free, watch, probe).map(|m| m.version)
        }

        fn version(&self) -> Option<i32> {
            installed(&checker(), &self.0.join(PACK)).ok().map(|m| m.version)
        }
    }

    fn said(r: Result<i32, Stopped>) -> String {
        match r {
            Err(Stopped::Refused(s)) => s,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_pack_is_taken_and_replaced_while_the_old_one_is_still_read() {
        use std::io::Read;
        let p = Place::new("replace");
        let watch = Watch::default();
        assert_eq!(p.take(&text(VERSION, 1), u64::MAX, &watch), Ok(VERSION));
        assert!((watch.progress() - 1.0).abs() < 1e-9);
        let mut open = File::open(p.0.join(PACK)).unwrap();
        assert_eq!(p.take(&text(VERSION + 1, 2), u64::MAX, &Watch::default()), Ok(VERSION + 1));
        assert_eq!(p.version(), Some(VERSION + 1));
        let mut old = Vec::new();
        open.read_to_end(&mut old).unwrap();
        assert!(old.windows(1000).any(|w| w == [1u8; 1000]));
        assert!(!p.0.join(PART).exists());
    }

    #[test]
    fn whatever_stops_an_import_the_old_pack_stays_and_nothing_is_left() {
        let p = Place::new("stopped");
        p.take(&text(VERSION + 1, 1), u64::MAX, &Watch::default()).unwrap();
        let before = fs::read(p.0.join(PACK)).unwrap();
        let all = u64::MAX;
        let w = Watch::default;
        let next = text(VERSION + 2, 2);
        let mut damaged = next.clone();
        damaged[150_000] ^= 1;
        assert_eq!(said(p.take(&damaged, all, &w())), "包里的文件坏了（engine/pinyin.data），请重新下载");
        // cut short, as a download that did not finish
        assert_eq!(said(p.take(&next[..150_000], all, &w())), "包里的文件坏了（engine/pinyin.data），请重新下载");
        let anothers = signed([7; 32], "text", 9, TEXT_FORMAT, b"x");
        assert_eq!(said(p.take(&anothers, all, &w())), "签名不对：不是幽默输入法发布的包");
        let voice = pack("voice", 9, youmo_pack::built::VOICE_FORMAT, b"x");
        assert_eq!(said(p.take(&voice, all, &w())), "这是语音包，不是文字包");
        assert_eq!(said(p.take(b"a photo", all, &w())), "不是幽默输入法的资源包");
        assert_eq!(said(p.take(&next, 1 << 20, &w())), "空间不够");
        assert_eq!(
            said(p.take(&text(VERSION, 2), all, &w())),
            format!("这个包（{VERSION}）比已导入的（{}）旧", VERSION + 1)
        );
        assert_eq!(said(p.take(&pack("text", 9, TEXT_FORMAT + 1, b"x"), all, &w())), "这个包比 App 新，请先更新 App");
        assert_eq!(said(p.probed(&next, all, &w(), |_| Err("no pinyin".into()))), "文字包打不开（no pinyin）");
        let cancelled = w();
        cancelled.cancel();
        assert_eq!(p.take(&next, all, &cancelled), Err(Stopped::Cancelled));
        // cancelled while the engine tried it: not put in place any more
        let late = w();
        let probe = |_: &Path| {
            late.cancel();
            Ok(())
        };
        assert_eq!(p.probed(&next, all, &late, probe), Err(Stopped::Cancelled));
        assert_eq!(fs::read(p.0.join(PACK)).unwrap(), before);
        assert!(!p.0.join(PART).exists());
    }

    #[test]
    fn a_part_left_by_a_kill_is_written_over() {
        let p = Place::new("killed");
        fs::write(p.0.join(PART), vec![9u8; 900_000]).unwrap();
        assert_eq!(p.version(), None);
        assert_eq!(p.take(&text(VERSION, 1), u64::MAX, &Watch::default()), Ok(VERSION));
        assert_eq!(p.version(), Some(VERSION));
    }

    #[test]
    fn the_gate_tells_a_pack_to_update_from_an_app_to_update_and_a_damaged_one() {
        let c = checker();
        let p = Place::new("gate");
        let gate = |bytes: &[u8]| {
            fs::write(p.0.join(PACK), bytes).unwrap();
            state(&c, &p.0.join(PACK)).err().map(|(gate, _)| gate)
        };
        assert_eq!(gate(&text(VERSION, 1)), None);
        assert_eq!(gate(&pack("text", 9, TEXT_FORMAT + 1, b"x")), Some(Gate::NeedsNewerApp(9)));
        assert_eq!(gate(&pack("text", 9, TEXT_MIN_FORMAT - 1, b"x")), Some(Gate::NeedsUpdate(TEXT_MIN_VERSION)));
        assert_eq!(gate(&stored_zip(&[("a", b"b")])), Some(Gate::Unsigned));
        assert_eq!(gate(b"cut"), Some(Gate::Damaged));
        assert_eq!(gate(b""), Some(Gate::Damaged));
        // there, but its bytes do not come
        fs::remove_file(p.0.join(PACK)).unwrap();
        fs::create_dir(p.0.join(PACK)).unwrap();
        assert!(matches!(state(&c, &p.0.join(PACK)), Err((Gate::Later, _))));
        fs::remove_dir(p.0.join(PACK)).unwrap();
        assert!(matches!(state(&c, &p.0.join(PACK)), Err((Gate::Later, _))));
    }

    #[test]
    fn an_older_pack_replaces_one_that_does_not_work() {
        let p = Place::new("older");
        let newer = || pack("text", VERSION + 1, TEXT_FORMAT + 1, b"x");
        fs::write(p.0.join(PACK), newer()).unwrap();
        assert_eq!(p.take(&text(VERSION, 1), u64::MAX, &Watch::default()), Ok(VERSION));
    }

    #[test]
    fn the_learning_is_free_once_the_engine_on_it_has_closed() {
        use std::time::Duration;
        use youmo_typist::typist::Typist;
        let root = scratch("ohos-free");
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        let pack = root.join(PACK);
        fs::write(&pack, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &fs::read(data).unwrap())]))
            .unwrap();
        let dir = root.join("engine");
        assert!(learning_free(&dir));
        let mut on = Typist::open(&pack, Some(&dir), 0, Duration::ZERO).unwrap();
        assert!(on.keeps() && !learning_free(&dir));
        on.close(5000).unwrap();
        drop(on);
        assert!(learning_free(&dir));
        let held = hold_learning(&dir).unwrap();
        assert!(!learning_free(&dir) && hold_learning(&dir).is_none());
        drop(held);
        assert!(learning_free(&dir));
        let lock = root.join("engine.lock");
        fs::remove_file(&lock).unwrap();
        fs::create_dir(&lock).unwrap();
        assert!(!learning_free(&dir), "one that does not open");
    }

    #[test]
    fn a_restores_learning_set_aside_is_told_once() {
        let dir = tempfile::TempDir::new().unwrap();
        let aside = dir.path().join(restore_stash::UNREADABLE);
        assert!(!restore_unread(dir.path()));
        for _ in 0..2 {
            let _ = std::fs::remove_dir_all(&aside);
            std::fs::create_dir(&aside).unwrap();
            assert!(!restore_unread(dir.path()));
            std::fs::write(aside.join(restore_stash::BACKUP), [1]).unwrap();
            assert!(restore_unread(dir.path()) && !restore_unread(dir.path()));
        }
    }
}
