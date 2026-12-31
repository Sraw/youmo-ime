//! The text packs: the app's own, lying in its package, and one imported into the app data group, used where it is newer.
//! The keyboard checks either before it opens it. The wording is iOS's (`ffi-ios`).

use crate::voice::pack::{shown_free, shown_size};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Seek, SeekFrom};
#[cfg(unix)]
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use youmo_engine::learn::backup::restore_stash;
use youmo_pack::DataSource;
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_pack::shelf::{self, Checker, Reason, Refusal, Status, VerifyDue, verify_due};

pub const PACK: &str = "text.youmopack";
/// An import not finished yet, beside the pack.
pub const PART: &str = "text.youmopack.part";
// beside the pack, each with [stamp] of the file it is of: when it was last read through whole, and that it was found damaged
const VERIFIED: &str = "verified";
const DAMAGED: &str = "damaged";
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

/// A pack put in place.
#[derive(Debug, PartialEq, Eq)]
pub struct Imported {
    pub version: i32,
    /// The newer one it took the place of, which the user agreed to ([replacing]).
    pub newer: Option<i32>,
}

/// The newer pack that works in [dir] the one in [file] would replace, as its version and [file]'s: asked about before the
/// import. None where there is none, or [import] would refuse [file] and say why ([own] as its).
pub fn replacing(checker: &Checker, file: File, dir: &Path, own: i32) -> Option<(i32, i32)> {
    // the import reads the same open file on from where it stands
    let mut kept = file.try_clone().ok()?;
    let at = kept.stream_position().ok()?;
    let head = checker.begin_file(file).map(|c| c.manifest().clone());
    kept.seek(SeekFrom::Start(at)).ok()?;
    let new = head.ok()?;
    let old = state(checker, &dir.join(PACK)).ok()?;
    (new.kind == PackKind::Text && new.version > own && new.version < old.version).then_some((old.version, new.version))
}

/// The pack read from [file] into [dir]: every byte checked as Android's import does into [PART], opened once by
/// [probe], then renamed over the old one, which a keyboard that has it open keeps reading. Refused before a byte is
/// written: not a text pack, one no newer than the app's [own] (its version, 0 for none), or one that does not fit in [free]
/// bytes. Until the rename the old pack is as it was, whatever stops this.
pub fn import(
    checker: &Checker,
    file: File,
    dir: &Path,
    free: u64,
    own: i32,
    watch: &Watch,
    probe: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<Imported, Stopped> {
    let (pack, part) = (dir.join(PACK), dir.join(PART));
    let said = |r: Refusal| Stopped::Refused(refused(checker, r));
    let checking = checker.begin_file(file).map_err(said)?;
    let m = checking.manifest();
    if m.kind != PackKind::Text {
        return Err(Stopped::Refused("这是语音包，不是文字包".into()));
    }
    if m.version <= own {
        return Err(Stopped::Refused(format!("应用自带的文字包（v{own}）不比这个（v{}）旧，不用导入", m.version)));
    }
    let need = m.size().saturating_add(SPACE_MARGIN);
    if need > free {
        return Err(said(Refusal::NoSpace { need, free }));
    }
    let newer = state(checker, &pack).ok().map(|i| i.version).filter(|v| m.version < *v);
    let made = (|| {
        // [sweep] takes one no import holds
        let _writing = claimed(&part).map_err(|e| said(Refusal::Unreadable(e.to_string())))?;
        let written = checking.write_watched(&part, &mut |copied, total| {
            watch.total.store(total, Ordering::Relaxed);
            watch.copied.store(copied, Ordering::Relaxed);
            watch.check().is_ok()
        });
        watch.check()?;
        let m = written.map_err(said)?;
        probe(&part).map_err(|e| Stopped::Refused(format!("文字包打不开（{}）", shelf::shown(&e))))?;
        watch.check()?;
        // not between [sweep]'s look and its delete, which are the keyboard's and short
        let _held = held(&pack);
        fs::rename(&part, &pack).map_err(|e| said(Refusal::Unreadable(e.to_string())))?;
        shelf::sync_directory(dir);
        Ok(Imported { version: m.version, newer })
    })();
    if made.is_err() {
        let _ = fs::remove_file(&part);
    }
    made
}

fn judged(checker: &Checker, manifest: Manifest) -> Result<Manifest, Refusal> {
    match checker.judge(&manifest) {
        Status::Ready(m) if m.kind == PackKind::Text => Ok(m),
        Status::Ready(_) | Status::Missing => Err(Refusal::NotAPack(String::new())),
        Status::NeedsUpdate(m) | Status::NeedsNewerApp(m) | Status::Damaged(m) => Err(Refusal::Incompatible(m)),
    }
}

/// The pack at [path], its signature checked again by this build's keys and its format by what this build reads.
pub fn installed(checker: &Checker, path: &Path) -> Result<Manifest, Refusal> {
    judged(checker, checker.installed_in(&DataSource::open(path).map_err(unopened)?)?)
}

// a zip that is wrong, which is damaged, told from a read that failed, which says nothing of the pack
fn unopened(e: std::io::Error) -> Refusal {
    match e.kind() {
        ErrorKind::InvalidData | ErrorKind::InvalidInput | ErrorKind::UnexpectedEof => Refusal::BadFile(PACK.into()),
        _ => Refusal::Unreadable(e.to_string()),
    }
}

fn mark(pack: &Path, name: &str) -> PathBuf {
    let mut to = OsString::from(pack.as_os_str());
    to.push(".");
    to.push(name);
    PathBuf::from(to)
}

// which file is at a path: an import puts another there
#[cfg(unix)]
fn stamp(file: &File) -> std::io::Result<String> {
    let m = file.metadata()?;
    Ok(format!("{}:{}:{}.{}", m.ino(), m.len(), m.mtime(), m.mtime_nsec()))
}

/// Whether [verify] found the pack at [path] damaged.
pub fn damaged(path: &Path) -> bool {
    fs::read_to_string(mark(path, DAMAGED))
        .is_ok_and(|m| File::open(path).and_then(|f| stamp(&f)).is_ok_and(|s| s == m))
}

/// The imported pack in [dir] read through where it is due ([verify_due]), as Android does: once after its import (the copy
/// was checked as written, not as kept), then where 30 days have passed and it is [charging]. Whether it turned out damaged, which [state]
/// says from then on; a read that failed says nothing, and is tried again.
pub fn verify(checker: &Checker, dir: &Path, now_ms: i64, charging: bool) -> bool {
    let path = dir.join(PACK);
    let Ok(file) = File::open(&path) else { return false };
    let Ok(stamp) = stamp(&file) else { return false };
    let verified =
        fs::read_to_string(mark(&path, VERIFIED)).ok().and_then(|t| t.strip_prefix(&stamp)?.trim().parse::<i64>().ok());
    let due = match verify_due(verified, now_ms) {
        VerifyDue::None => false,
        VerifyDue::Unverified => true,
        VerifyDue::Stale => charging,
    };
    if !due || state(checker, &path).is_err() {
        return false;
    }
    // not written: the next look reads it through again
    match checker.check_file(&path) {
        Ok(_) => {
            let _ = fs::write(mark(&path, VERIFIED), format!("{stamp} {now_ms}"));
            false
        }
        Err(Refusal::Unreadable(_)) => false,
        Err(_) => fs::write(mark(&path, DAMAGED), stamp).is_ok(),
    }
}

/// The pack at [path] as the keyboard takes it, or its gate and what is told of it.
pub fn state(checker: &Checker, path: &Path) -> Result<Manifest, (Gate, String)> {
    if damaged(path) {
        return Err((Gate::Damaged, "已损坏，请重新导入".into()));
    }
    stated(checker, || installed(checker, path), || File::open(path).and_then(|f| reads(&f, 0, f.metadata()?.len())))
}

/// The same of the pack lying in [file] from [offset] for [length] bytes, as the app's own does in its package.
pub fn state_within(checker: &Checker, file: &File, offset: u64, length: u64) -> Result<Manifest, (Gate, String)> {
    let look = || {
        let source =
            file.try_clone().and_then(|f| DataSource::open_within(f, offset, length, PACK)).map_err(unopened)?;
        judged(checker, checker.installed_in(&source)?)
    };
    stated(checker, look, || reads(file, offset, length))
}

fn stated(
    checker: &Checker,
    look: impl Fn() -> Result<Manifest, Refusal>,
    reads: impl Fn() -> std::io::Result<()>,
) -> Result<Manifest, (Gate, String)> {
    let said = |r: &Refusal| refused(checker, r.clone());
    let first = match look() {
        Ok(m) => return Ok(m),
        Err(r) => r,
    };
    if !matches!(first, Refusal::Unreadable(_) | Refusal::NotAPack(_) | Refusal::BadFile(_)) {
        return Err((gate_of(checker, first.clone()), said(&first)));
    }
    // a zip that is wrong and a read that failed are refused alike: only a file that reads is judged
    if let Err(e) = reads() {
        return Err((Gate::Later, said(&Refusal::Unreadable(e.to_string()))));
    }
    look().map_err(|r| match r {
        Refusal::Unreadable(_) => (Gate::Later, said(&r)),
        r => (gate_of(checker, r.clone()), said(&r)),
    })
}

// a pack's start and its end, where its manifest and directory are
#[cfg(unix)]
fn reads(file: &File, offset: u64, length: u64) -> std::io::Result<()> {
    let len = length.min(1 << 16);
    let mut part = vec![0u8; len as usize];
    file.read_exact_at(&mut part, offset)?;
    file.read_exact_at(&mut part, offset + length - len)
}

/// An imported pack beside the app's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Used in the app's own place.
    Newer,
    /// Of no use beside it: deleted once the app's own is open.
    Spare,
    /// Not used and left: a newer app's, or it does not read now.
    Kept,
}

/// Where the imported pack of [state] stands beside the app's [own] version, one that works.
pub fn standing(own: i32, state: &Result<Manifest, (Gate, String)>) -> Standing {
    match state {
        Ok(m) if m.version > own => Standing::Newer,
        Err((Gate::NeedsNewerApp(_) | Gate::Later, _)) => Standing::Kept,
        _ => Standing::Spare,
    }
}

/// What [sweep] deleted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub pack: bool,
    pub part: bool,
    /// An import holds one of them.
    pub held: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Look {
    Deleted,
    Held,
    // of use, or none there
    Left,
}

/// What is of no use in [dir] beside the app's [own] pack, deleted: the imported one that is [Standing::Spare], and what an
/// import killed left. What an import holds is left for the next time, never waited for.
pub fn sweep(checker: &Checker, dir: &Path, own: i32) -> std::io::Result<Swept> {
    if own <= 0 {
        return Ok(Swept::default());
    }
    let spare = |p: &Path| standing(own, &state(checker, p)) == Standing::Spare;
    let (part, pack) = (drop_free(&dir.join(PART), |_| true)?, drop_free(&dir.join(PACK), spare)?);
    let swept =
        Swept { pack: pack == Look::Deleted, part: part == Look::Deleted, held: [part, pack].contains(&Look::Held) };
    if swept.pack || swept.part {
        shelf::sync_directory(dir);
    }
    Ok(swept)
}

// [path] deleted if no one holds it and it is [useless]
fn drop_free(path: &Path, useless: impl Fn(&Path) -> bool) -> std::io::Result<Look> {
    drop_opened(path, useless, |_| ())
}

// [opened]: a test's, which another process comes in at
fn drop_opened(path: &Path, useless: impl Fn(&Path) -> bool, opened: impl Fn(&File)) -> std::io::Result<Look> {
    let file = match File::open(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Look::Left),
        file => file?,
    };
    opened(&file);
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => return Ok(Look::Held),
        locked => locked?,
    }
    // an import put another in its place meanwhile
    if !lies_at(&file, path)? || !useless(path) {
        return Ok(Look::Left);
    }
    fs::remove_file(path)?;
    Ok(Look::Deleted)
}

#[cfg(unix)]
fn lies_at(file: &File, path: &Path) -> std::io::Result<bool> {
    let ino = file.metadata()?.ino();
    Ok(fs::metadata(path).is_ok_and(|now| now.ino() == ino))
}

// built for Windows with the voice alone (desk-voice), whose packs lie on the shelf and not as these do
#[cfg(windows)]
fn stamp(_: &File) -> std::io::Result<String> {
    Err(ErrorKind::Unsupported.into())
}

#[cfg(windows)]
fn reads(_: &File, _: u64, _: u64) -> std::io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

#[cfg(windows)]
fn lies_at(_: &File, _: &Path) -> std::io::Result<bool> {
    Err(ErrorKind::Unsupported.into())
}

// the imported pack locked against the app's and the keyboard's processes: itself, as HarmonyOS lets an app lock no
// directory, and a full disk takes no file for one
fn held(pack: &Path) -> std::io::Result<File> {
    let f = File::open(pack)?;
    f.lock()?;
    Ok(f)
}

// [part] there and locked, for its writer, who truncates it and leaves it the file it is
fn claimed(part: &Path) -> std::io::Result<File> {
    loop {
        let f = OpenOptions::new().write(true).create(true).truncate(false).open(part)?;
        f.lock()?;
        // [sweep] deleted it between the two
        if lies_at(&f, part)? {
            return Ok(f);
        }
    }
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
        Refusal::NoSpace { need, free } => {
            format!("空间不够，导入这个包需要 {} 可用空间，现在只有 {}", shown_size(need), shown_free(free))
        }
        Refusal::Unreadable(e) => format!("读不了：{}", shelf::shown(&e)),
        Refusal::Unsupported(_, Reason::Cpu) => {
            "增强语音包用不了：这台手机的处理器缺少它要的指令（ARMv8.2 点积和半精度）。没有改动任何包".into()
        }
        Refusal::Unsupported(_, Reason::Memory) => "增强语音包要 6 GB 或更大内存的手机才能用。没有改动任何包".into(),
        Refusal::Unsupported(_, Reason::Runtime) => "增强语音包用不了：载入不了它的运行库。没有改动任何包".into(),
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
    use youmo_pack::testing::{any_zip, scratch, stored_zip, test_seed};

    const VERSION: i32 = TEXT_MIN_VERSION + 1;

    fn checker() -> Checker {
        let key = SigningKey::from_bytes(&test_seed()).verifying_key().to_bytes();
        Checker::new(vec![key], requirements()).unwrap()
    }

    fn pack(kind: &str, version: i32, format: i32, data: &[u8]) -> Vec<u8> {
        signed(test_seed(), kind, version, format, data)
    }

    fn signed(seed: [u8; 32], kind: &str, version: i32, format: i32, data: &[u8]) -> Vec<u8> {
        zipped(seed, kind, version, format, data, stored_zip)
    }

    fn zipped(
        seed: [u8; 32],
        kind: &str,
        version: i32,
        format: i32,
        data: &[u8],
        zip: impl Fn(&[(&str, &[u8])]) -> Vec<u8>,
    ) -> Vec<u8> {
        let name = if kind == "text" { "engine/pinyin.data" } else { "voice/model.bin" };
        let manifest = format!(
            r#"{{"pack":"{kind}","version":{version},"format":{format},"key":"test","files":[{{"path":"{name}","size":{},"sha256":"{}"}}]}}"#,
            data.len(),
            hex(&Sha256::digest(data))
        );
        let sig = SigningKey::from_bytes(&seed).sign(manifest.as_bytes()).to_bytes();
        zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), (name, data)])
    }

    // as another tool zips one again
    fn compressed(version: i32) -> Vec<u8> {
        zipped(test_seed(), "text", version, TEXT_FORMAT, &vec![1; 300_000], |files| any_zip(files, true, true))
    }

    fn text(version: i32, fill: u8) -> Vec<u8> {
        pack("text", version, TEXT_FORMAT, &vec![fill; 300_000])
    }

    // the directory, and the app's own pack's version
    struct Place(PathBuf, i32);

    impl Place {
        fn new(name: &str) -> Place {
            Place(scratch(&format!("ohos-{name}")), 0)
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
            import(&checker(), File::open(&picked).unwrap(), &self.0, free, self.1, watch, probe).map(|m| m.version)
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
    fn a_pack_in_a_package_is_judged_as_one_of_its_own() {
        let dir = scratch("ohos-within");
        let of = |bytes: &[u8]| {
            let file = dir.join("app.hsp");
            fs::write(&file, [&[9; 93_944], bytes, &[9; 5000]].concat()).unwrap();
            state_within(&checker(), &File::open(&file).unwrap(), 93_944, bytes.len() as u64).map(|m| m.version)
        };
        assert_eq!(of(&text(VERSION, 1)), Ok(VERSION));
        let gate = |r: Result<i32, (Gate, String)>| r.unwrap_err().0;
        assert_eq!(gate(of(&signed([7; 32], "text", VERSION, TEXT_FORMAT, b"x"))), Gate::Unsigned);
        assert_eq!(gate(of(&pack("text", VERSION, TEXT_FORMAT + 1, b"x"))), Gate::NeedsNewerApp(VERSION));
        assert_eq!(gate(of(b"")), Gate::Damaged);
        // past the file's end: nothing to be said of the pack
        let file = File::open(dir.join("app.hsp")).unwrap();
        assert_eq!(state_within(&checker(), &file, 1 << 20, 10).unwrap_err().0, Gate::Later);
    }

    // else a good import would be spare, and deleted
    #[test]
    fn a_read_that_fails_at_either_look_is_not_the_packs_fault() {
        let gate = |second: Refusal| {
            let looks = std::cell::Cell::new(0);
            let look = || {
                looks.set(looks.get() + 1);
                Err(if looks.get() == 1 { Refusal::Unreadable("no descriptor".into()) } else { second.clone() })
            };
            stated(&checker(), look, || Ok(())).unwrap_err().0
        };
        assert_eq!(gate(Refusal::Unreadable("no descriptor".into())), Gate::Later);
        assert_eq!(gate(Refusal::BadFile("cut".into())), Gate::Damaged);
    }

    // @Uat("SET-42", "SET-43")
    #[test]
    fn only_a_newer_import_is_used_and_only_one_of_no_use_goes() {
        let p = Place::new("spare");
        let at = p.0.join(PACK);
        let other_key = signed([7; 32], "text", VERSION + 1, TEXT_FORMAT, b"x");
        let rows = [
            ("newer: used", text(VERSION + 1, 1), Standing::Newer),
            ("the same: the app's own does", text(VERSION, 1), Standing::Spare),
            ("older than this build reads", text(TEXT_MIN_VERSION - 1, 1), Standing::Spare),
            ("cut short: never of use", b"cut short".to_vec(), Standing::Spare),
            ("a key this build does not trust", other_key, Standing::Spare),
            ("a newer app's, kept for it", pack("text", VERSION + 1, TEXT_FORMAT + 1, b"x"), Standing::Kept),
        ];
        let mut misses = Vec::new();
        for (why, bytes, stands) in rows {
            fs::write(&at, bytes).unwrap();
            let is = standing(VERSION, &state(&checker(), &at));
            let swept = sweep(&checker(), &p.0, VERSION).unwrap().pack;
            if is != stands || swept != (stands == Standing::Spare) || swept == at.exists() {
                misses.push(format!("{why}: {is:?}, deleted: {swept}"));
            }
        }
        // no pack of the app's own that works
        fs::write(&at, text(VERSION, 1)).unwrap();
        if sweep(&checker(), &p.0, 0).unwrap() != Swept::default() || !at.exists() {
            misses.push("the only pack there is deleted".into());
        }
        // it does not read now: a directory reads as nothing
        fs::remove_file(&at).unwrap();
        fs::create_dir(&at).unwrap();
        let is = standing(VERSION, &state(&checker(), &at));
        if is != Standing::Kept || sweep(&checker(), &p.0, VERSION).is_ok_and(|s| s.pack) || !at.exists() {
            misses.push(format!("one that does not read now: {is:?}"));
        }
        fs::remove_dir(&at).unwrap();
        if sweep(&checker(), &p.0, VERSION).unwrap() != Swept::default() {
            misses.push("none there".into());
        }
        assert!(misses.is_empty(), "{misses:#?}");
    }

    #[test]
    fn what_an_import_holds_is_neither_waited_for_nor_deleted() {
        let p = Place::new("held");
        let (at, part) = (p.0.join(PACK), p.0.join(PART));
        fs::write(&at, text(VERSION, 1)).unwrap();
        let left = Swept { held: true, ..Swept::default() };
        // at the import's rename: a sweep that waited would never end here
        let rename = held(&at).unwrap();
        assert_eq!(sweep(&checker(), &p.0, VERSION).unwrap(), left);
        assert!(at.exists());
        fs::write(p.0.join("new"), text(VERSION + 1, 1)).unwrap();
        fs::rename(p.0.join("new"), &at).unwrap();
        drop(rename);
        // half written, by an import running and by one killed
        let writing = claimed(&part).unwrap();
        assert_eq!(sweep(&checker(), &p.0, VERSION).unwrap(), left);
        assert!(part.exists());
        drop(writing);
        assert_eq!(sweep(&checker(), &p.0, VERSION).unwrap(), Swept { part: true, ..Swept::default() });
        assert!(!part.exists() && at.exists());
    }

    #[test]
    fn a_pack_put_in_place_as_the_old_one_is_judged_stays() {
        let p = Place::new("race");
        let at = p.0.join(PACK);
        fs::write(&at, text(VERSION, 1)).unwrap();
        fs::write(p.0.join("new"), text(VERSION + 1, 1)).unwrap();
        // the import's rename between the sweep's open and its look
        let swap = |_: &File| fs::rename(p.0.join("new"), &at).unwrap();
        assert_eq!(drop_opened(&at, |_| true, swap).unwrap(), Look::Left);
        assert_eq!(p.version(), Some(VERSION + 1));
    }

    #[test]
    fn an_import_locks_its_part_and_waits_for_a_sweep_at_its_rename() {
        let p = Place::new("waits");
        let (at, part) = (p.0.join(PACK), p.0.join(PART));
        fs::write(&at, text(VERSION, 1)).unwrap();
        let sweeping = held(&at).unwrap();
        let (at_probe, probed) = std::sync::mpsc::channel();
        std::thread::scope(|s| {
            let import = s.spawn(|| {
                p.probed(&text(VERSION + 1, 1), u64::MAX, &Watch::default(), |part| {
                    let free = File::open(part).unwrap().try_lock().is_ok();
                    at_probe.send(free).unwrap();
                    Ok(())
                })
            });
            assert!(!probed.recv().unwrap(), "a sweep would take the part being written");
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!import.is_finished() && part.exists());
            assert_eq!(p.version(), Some(VERSION));
            drop(sweeping);
            assert_eq!(import.join().unwrap(), Ok(VERSION + 1));
        });
        assert_eq!(p.version(), Some(VERSION + 1));
    }

    // @Uat("SET-44")
    #[test]
    fn an_import_no_newer_than_the_apps_own_is_refused_before_a_byte_is_written() {
        let mut p = Place::new("own");
        p.1 = VERSION;
        let all = u64::MAX;
        let told = format!("应用自带的文字包（v{VERSION}）不比这个（v{VERSION}）旧，不用导入");
        assert_eq!(said(p.take(&text(VERSION, 1), all, &Watch::default())), told);
        assert_eq!(p.version(), None);
        assert_eq!(p.take(&text(VERSION + 1, 1), all, &Watch::default()), Ok(VERSION + 1));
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
        let whole = compressed(VERSION + 2);
        assert_eq!(
            said(p.take(&whole[..whole.len() - 100], all, &w())),
            "包里的文件坏了（engine/pinyin.data），请重新下载"
        );
        let anothers = signed([7; 32], "text", 9, TEXT_FORMAT, b"x");
        assert_eq!(said(p.take(&anothers, all, &w())), "签名不对：不是幽默输入法发布的包");
        let voice = pack("voice", 9, youmo_pack::built::VOICE_FORMAT, b"x");
        assert_eq!(said(p.take(&voice, all, &w())), "这是语音包，不是文字包");
        assert_eq!(said(p.take(b"a photo", all, &w())), "不是幽默输入法的资源包");
        assert_eq!(said(p.take(&next, 1 << 20, &w())), "空间不够，导入这个包需要 18 MB 可用空间，现在只有 1 MB");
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

    // @Uat("SET-48")
    #[test]
    fn an_older_pack_is_asked_about_and_then_replaces_the_newer() {
        let mut p = Place::new("ask");
        let asks = |p: &Place, bytes: &[u8]| {
            fs::write(p.0.join("picked"), bytes).unwrap();
            replacing(&checker(), File::open(p.0.join("picked")).unwrap(), &p.0, p.1)
        };
        let older = text(VERSION, 2);
        assert_eq!(asks(&p, &older), None);
        p.take(&text(VERSION + 1, 1), u64::MAX, &Watch::default()).unwrap();
        assert_eq!(asks(&p, &older), Some((VERSION + 1, VERSION)));
        assert_eq!(asks(&p, &text(VERSION + 1, 2)), None);
        assert_eq!(asks(&p, &pack("voice", 1, youmo_pack::built::VOICE_FORMAT, b"x")), None);
        // what the import refuses it says itself
        p.1 = VERSION;
        assert_eq!(asks(&p, &older), None);
        p.1 = 0;
        fs::write(p.0.join("picked"), &older).unwrap();
        let picked = File::open(p.0.join("picked")).unwrap();
        // as the page does: asked about, then imported through the one open file
        assert!(replacing(&checker(), picked.try_clone().unwrap(), &p.0, 0).is_some());
        let made = import(&checker(), picked, &p.0, u64::MAX, 0, &Watch::default(), |_| Ok(()));
        assert_eq!(made, Ok(Imported { version: VERSION, newer: Some(VERSION + 1) }));
        assert_eq!(p.version(), Some(VERSION));
    }

    // @Uat("SET-48")
    #[test]
    fn an_import_is_read_through_once_then_every_30_days_on_the_charger() {
        const DAY: i64 = 24 * 60 * 60 * 1000;
        let p = Place::new("verify");
        let at = p.0.join(PACK);
        let looks = |days: i64, charging: bool| verify(&checker(), &p.0, days * DAY, charging);
        assert!(!looks(0, true), "none there");
        let harm = || {
            let mut bytes = fs::read(&at).unwrap();
            let middle = bytes.len() / 2;
            bytes[middle] ^= 1;
            let times = fs::metadata(&at).unwrap().modified().unwrap();
            let file = OpenOptions::new().write(true).open(&at).unwrap();
            file.write_all_at(&bytes, 0).unwrap();
            // the storage's own fault leaves the file's time as it was
            file.set_modified(times).unwrap();
        };
        p.take(&text(VERSION + 1, 1), u64::MAX, &Watch::default()).unwrap();
        assert!(!looks(100, false));
        harm();
        assert!(!looks(130, true) && !looks(131, false), "not due, or not charging");
        assert!(state(&checker(), &at).is_ok());
        assert!(looks(131, true));
        assert_eq!(state(&checker(), &at).unwrap_err().0, Gate::Damaged);
        assert_eq!(standing(VERSION, &state(&checker(), &at)), Standing::Spare);
        // an older one takes a damaged one's place unasked, and is told apart from it
        fs::write(p.0.join("picked"), text(VERSION, 2)).unwrap();
        assert_eq!(replacing(&checker(), File::open(p.0.join("picked")).unwrap(), &p.0, 0), None);
        assert_eq!(p.take(&text(VERSION, 2), u64::MAX, &Watch::default()), Ok(VERSION));
        assert!(state(&checker(), &at).is_ok());
        harm();
        assert!(looks(131, false), "the copy as it was kept");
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
