//! In which order the machine is changed. Whatever step it ends at, the text service is let into the sign-in screen only
//! while every kind of program loads one that does nothing there, under a floor that keeps out the installers which would
//! put another in its place.

use crate::version;
use std::path::{Path, PathBuf};

/// The lowest version that may be installed after this one: raised where an older one would not read what this one
/// leaves, or would bring back a fault this one fixed. An older one's text service would work in the sign-in screen, as its
/// installer leaves the category it is let in by.
pub const FLOOR: &str = SECURE_SINCE;
// the first whose text service does nothing in the sign-in screen
const SECURE_SINCE: &str = "0.8.1-test.11";

/// A build in its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub folder: PathBuf,
    pub version: String,
}

impl Build {
    /// Its version by the folder's own name, `<version>-<16 hex digits>` as the installer makes it: the system's list may
    /// name another build, where an installation was cut off.
    pub fn of(folder: &Path) -> Option<Build> {
        let (version, made) = folder.file_name()?.to_str()?.rsplit_once('-')?;
        let named =
            made.len() == 16 && made.bytes().all(|b| b.is_ascii_hexdigit()) && version::numbers(version).is_some();
        named.then(|| Build { folder: folder.to_owned(), version: version.to_owned() })
    }

    // Whether its text service may be let into the sign-in screen.
    fn is_secure(&self) -> bool {
        is_secure(&self.version)
    }
}

fn is_secure(version: &str) -> bool {
    version::numbers(version).is_some_and(|v| version::numbers(SECURE_SINCE).is_some_and(|since| v >= since))
}

/// Of the builds written down, those to be taken away; `keeps`: the installed one, None where all go.
pub fn others(written: &[String], keeps: Option<&str>) -> Vec<String> {
    written.iter().filter(|b| !keeps.is_some_and(|k| k.eq_ignore_ascii_case(b))).cloned().collect()
}

/// What a text pack is called, by the digest of what is in it: the name desktops give one.
pub fn pack_name(digest: &str) -> String {
    format!("text-{}.youmopack", &digest[..12])
}

/// The text pack `build` has, where no other of the builds written down (`packs`: theirs) has it too.
pub fn own_pack<'a>(packs: &'a [(PathBuf, String)], build: &str) -> Option<&'a Path> {
    let same = |a: &Path, b: &Path| a.as_os_str().eq_ignore_ascii_case(b.as_os_str());
    let (pack, _) = packs.iter().find(|(p, b)| b.eq_ignore_ascii_case(build) && is_pack(p))?;
    let shared = packs.iter().any(|(p, b)| !b.eq_ignore_ascii_case(build) && same(p, pack));
    (!shared).then_some(pack)
}

/// Whether one of the `folders` is a build that is not written down: another Windows of the computer may have it, and use a
/// text pack beside it that has the same name for both.
pub fn has_unknown(folders: &[PathBuf], written: &[String]) -> bool {
    let known = |f: &Path| f.file_name().is_some_and(|n| written.iter().any(|b| n.eq_ignore_ascii_case(b)));
    folders.iter().any(|f| Build::of(f).is_some() && !known(f))
}

pub fn is_pack(file: &Path) -> bool {
    let digest = file.file_name().and_then(|n| n.to_str()?.strip_prefix("text-")?.strip_suffix(".youmopack"));
    digest.is_some_and(|d| d.len() == 12 && d.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What is changed, a step at a time.
pub trait Machine {
    type Error;
    /// Programs load its text service.
    fn point(&mut self, to: &Build) -> Result<(), Self::Error>;
    /// The system's list of programs.
    fn list(&mut self, build: &Build) -> Result<(), Self::Error>;
    fn unlist(&mut self) -> Result<(), Self::Error>;
    /// What starts its engine.
    fn tasks(&mut self, of: &Build) -> Result<(), Self::Error>;
    /// The engines and settings windows of another build end.
    fn tell(&mut self, build: &Build) -> Result<(), Self::Error>;
    /// Those of all builds end; the floor stays.
    fn leave(&mut self) -> Result<(), Self::Error>;
    fn floor(&mut self) -> Option<[u32; 4]>;
    /// To [FLOOR], never lowered.
    fn raise_floor(&mut self) -> Result<(), Self::Error>;
    /// What [Machine::leave] does, and the floor goes.
    fn forget(&mut self) -> Result<(), Self::Error>;
    /// Into the sign-in screen.
    fn let_in(&mut self) -> Result<(), Self::Error>;
    /// An error where it is let in still, or that is not known.
    fn keep_out(&mut self) -> Result<(), Self::Error>;
    /// Whether it is known to be let in still; false too where nothing tells.
    fn is_let_in(&mut self) -> bool;
    /// All that programs know of it.
    fn unregister(&mut self) -> Result<(), Self::Error>;
}

/// `before`: what was in use, and is again where `own` cannot be.
pub fn install<M: Machine>(m: &mut M, own: &Build, before: Option<&Build>) -> Result<(), M::Error> {
    if let Err(e) = put_in(m, own) {
        put_back(m, before);
        return Err(e);
    }
    // Once it is in use: a build put back after a failure keeps the floor it was installed under. It is installed whether
    // these can be done or not: what is missing without them is the sign-in screen's.
    if m.raise_floor().is_ok() {
        let _ = m.let_in();
    }
    Ok(())
}

fn put_in<M: Machine>(m: &mut M, build: &Build) -> Result<(), M::Error> {
    m.point(build)?;
    m.list(build)?;
    m.tasks(build)?;
    // last: the engines of the build before end now, and what starts them next has to start this one
    m.tell(build)
}

// What was in use is again, or nothing points into the folder the installer then deletes.
fn put_back<M: Machine>(m: &mut M, before: Option<&Build>) {
    match before {
        // under a lower floor none was ever let in, and nothing need tell
        Some(b) if b.is_secure() || m.keep_out().is_ok() || m.floor() < version::numbers(SECURE_SINCE) => {
            drop(put_in(m, b));
        }
        _ => {
            let unregistered = m.unregister();
            let _ = m.unlist();
            let _ = if unregistered.is_ok() { forget(m) } else { m.leave() };
        }
    }
}

// The floor stays with one let in: an older installer would put its own in the place.
fn forget<M: Machine>(m: &mut M) -> Result<(), M::Error> {
    if m.is_let_in() { m.leave() } else { m.forget() }
}

/// `users`: the users' own part, once no engine runs; `files`: what is on the disk, once no program is told of it.
pub fn remove<M: Machine>(m: &mut M, users: impl FnOnce(), files: impl FnOnce()) -> Result<(), M::Error> {
    // looked at again below
    let _ = m.keep_out();
    m.leave()?;
    users();
    m.unregister()?;
    files();
    forget(m)?;
    // last: while it is there, all of this can be done again
    m.unlist()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const OLD: &str = "0.8.1-test.10";
    const NEW: [&str; 2] = [SECURE_SINCE, "0.8.1"];

    // no more in one run
    const STEPS: usize = 14;

    #[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
    struct State {
        // the 64-bit programs' and the 32-bit ones'
        loaded: [Option<String>; 2],
        let_in: bool,
        floor: Option<[u32; 4]>,
        folder: Option<String>,
        listed: Option<String>,
    }

    impl State {
        fn is_safe(&self) -> bool {
            let floor = self.floor.is_some_and(|f| f >= version::numbers(SECURE_SINCE).unwrap());
            !self.let_in || floor && self.loaded.iter().flatten().all(|v| is_secure(v))
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Goes {
        Well,
        // nothing after that many steps, as with the power
        CutAfter(usize),
        // those two steps alone do not work
        FailsAt(usize, usize),
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Category {
        Goes,
        // whatever is done
        Stays,
        // Windows neither takes it out nor lists it: it goes with the registry's key alone
        Unknown,
    }

    struct Fake {
        state: State,
        goes: Goes,
        category: Category,
        steps: usize,
        seen: Vec<State>,
    }

    impl Fake {
        fn new(state: &State, goes: Goes, category: Category) -> Fake {
            Fake { state: state.clone(), goes, category, steps: 0, seen: Vec::new() }
        }

        fn step(&mut self, change: impl FnOnce(&mut State)) -> Result<(), ()> {
            let n = self.steps;
            self.steps += 1;
            match self.goes {
                Goes::CutAfter(after) if n >= after => return Err(()),
                Goes::FailsAt(a, b) if n == a || n == b => return Err(()),
                _ => change(&mut self.state),
            }
            self.seen.push(self.state.clone());
            Ok(())
        }
    }

    impl Machine for Fake {
        type Error = ();

        fn point(&mut self, to: &Build) -> Result<(), ()> {
            (0..2).try_for_each(|kind| self.step(|s| s.loaded[kind] = Some(to.version.clone())))
        }

        fn list(&mut self, build: &Build) -> Result<(), ()> {
            self.step(|s| s.listed = Some(build.version.clone()))
        }

        fn unlist(&mut self) -> Result<(), ()> {
            self.step(|s| s.listed = None)
        }

        fn tasks(&mut self, _: &Build) -> Result<(), ()> {
            self.step(|_| {})
        }

        fn tell(&mut self, build: &Build) -> Result<(), ()> {
            self.step(|s| s.folder = Some(build.version.clone()))
        }

        fn leave(&mut self) -> Result<(), ()> {
            self.step(|s| s.folder = None)
        }

        fn floor(&mut self) -> Option<[u32; 4]> {
            self.state.floor
        }

        fn raise_floor(&mut self) -> Result<(), ()> {
            self.step(|s| s.floor = s.floor.max(version::numbers(FLOOR)))
        }

        fn forget(&mut self) -> Result<(), ()> {
            self.step(|s| (s.folder, s.floor) = (None, None))
        }

        fn let_in(&mut self) -> Result<(), ()> {
            self.step(|s| s.let_in = true)
        }

        fn keep_out(&mut self) -> Result<(), ()> {
            let goes = self.category == Category::Goes;
            self.step(|s| s.let_in &= !goes)?;
            if self.state.let_in || self.category == Category::Unknown { Err(()) } else { Ok(()) }
        }

        fn is_let_in(&mut self) -> bool {
            self.state.let_in && self.category != Category::Unknown
        }

        fn unregister(&mut self) -> Result<(), ()> {
            let _ = self.keep_out();
            (0..2).try_for_each(|kind| self.step(|s| s.loaded[kind] = None))?;
            let stays = self.category == Category::Stays;
            self.step(|s| s.let_in &= stays)
        }
    }

    fn build(version: &str) -> Build {
        Build::of(&Path::new("Youmo").join(format!("{version}-01dc0a1b2c3d4e5f"))).unwrap()
    }

    // test.10's own, which knows no category; None: the floor keeps it out
    fn old_installer(m: &mut Fake) -> Option<()> {
        (m.state.floor <= version::numbers(OLD)).then(|| {
            let _ = put_in(m, &build(OLD));
        })
    }

    // each thing that can be done, and what it leaves
    fn does(what: usize, m: &mut Fake) {
        let before = m.state.folder.as_deref().map(build);
        let _ = match what {
            0 => old_installer(m).ok_or(()),
            1 | 2 => install(m, &build(NEW[what - 1]), before.as_ref()),
            _ => remove(m, || (), || ()),
        };
    }

    #[test]
    fn wherever_it_is_cut_off_no_text_service_that_types_there_is_let_into_the_sign_in_screen() {
        let mut reached = HashSet::from([State::default()]);
        let mut from = vec![State::default()];
        while let Some(state) = from.pop() {
            for (what, category) in
                (0..4).flat_map(|w| [Category::Goes, Category::Stays, Category::Unknown].map(|c| (w, c)))
            {
                let failing = (0..STEPS).flat_map(|a| (a..STEPS).map(move |b| Goes::FailsAt(a, b)));
                let ends = (0..STEPS).map(Goes::CutAfter).chain(failing);
                for goes in ends.chain([Goes::Well]) {
                    let mut m = Fake::new(&state, goes, category);
                    does(what, &mut m);
                    assert!(m.steps <= STEPS);
                    for s in m.seen {
                        assert!(s.is_safe(), "{what} {goes:?} {category:?}: {state:?} to {s:?}");
                        if reached.insert(s.clone()) {
                            from.push(s);
                        }
                    }
                }
            }
        }
        assert!(reached.iter().any(|s| s.let_in) && reached.iter().any(|s| s.loaded[0] != s.loaded[1]));
    }

    #[test]
    fn installed_it_is_let_in_and_removed_nothing_is_left() {
        for before in [None, Some(OLD), Some(NEW[0])] {
            let mut m = Fake::new(&State::default(), Goes::Well, Category::Goes);
            if let Some(before) = before {
                if is_secure(before) { does(1, &mut m) } else { does(0, &mut m) }
            }
            does(2, &mut m);
            let new = Some(NEW[1].to_owned());
            assert!(m.state.let_in && m.state.loaded == [new.clone(), new.clone()] && m.state.folder == new);
            assert_eq!(old_installer(&mut m), None);
            does(3, &mut m);
            assert_eq!(m.state, State::default());
        }
    }

    #[test]
    fn an_older_build_is_put_back_only_once_it_is_kept_out() {
        let old = Some(OLD.to_owned());
        let let_in = State { let_in: true, floor: version::numbers(FLOOR), ..State::default() };
        for (category, loaded, stays, floor) in [
            (Category::Goes, [old.clone(), old.clone()], false, let_in.floor),
            // it stays let in, and so does the floor
            (Category::Stays, [None, None], true, let_in.floor),
            // it went with its key
            (Category::Unknown, [None, None], false, None),
        ] {
            let mut m = Fake::new(&let_in, Goes::Well, category);
            put_back(&mut m, Some(&build(OLD)));
            assert_eq!((m.state.let_in, &m.state.loaded, m.state.floor), (stays, &loaded, floor), "{category:?}");
        }
        // under a lower floor it was never let in
        for floor in [None, version::numbers("0.8.0")] {
            let mut m = Fake::new(&State { floor, ..State::default() }, Goes::Well, Category::Unknown);
            put_back(&mut m, Some(&build(OLD)));
            assert_eq!((&m.state.loaded, &m.state.folder), (&[old.clone(), old.clone()], &old));
        }
    }

    #[test]
    fn it_is_installed_though_the_floor_or_the_category_cannot_be_written() {
        // after the two kinds of program, the list, the tasks and the folder
        for (fails, floor) in [(5, None), (6, version::numbers(FLOOR))] {
            let mut m = Fake::new(&State::default(), Goes::FailsAt(fails, fails), Category::Goes);
            assert_eq!(install(&mut m, &build(NEW[1]), None), Ok(()));
            assert_eq!((m.state.folder.as_deref(), m.state.floor, m.state.let_in), (Some(NEW[1]), floor, false));
        }
    }

    #[test]
    fn only_what_has_a_name_of_ours_is_taken_away() {
        let written = ["0.8.2-01dc0a1b2c3d4e5f", "0.8.3-01DC0A1B2C3D4E60"].map(str::to_owned);
        assert_eq!(others(&written, Some("0.8.3-01dc0a1b2c3d4e60")), written[..1]);
        assert_eq!(others(&written, None), written);
        let digest = "fa2ccdcc14f8aa";
        assert_eq!(pack_name(digest), "text-fa2ccdcc14f8.youmopack");
        for (name, ours) in [
            (pack_name(digest).as_str(), true),
            ("text-.youmopack", false),
            ("text-fa2ccdcc14fx.youmopack", false),
            ("text-fa2ccdcc14f8.zip", false),
            ("photo.jpg", false),
        ] {
            assert_eq!(is_pack(&Path::new("Youmo").join(name)), ours, "{name}");
        }
    }

    #[test]
    fn a_text_pack_goes_with_the_last_build_that_has_it() {
        let pack = |digit: char| Path::new("Youmo").join(pack_name(&digit.to_string().repeat(12)));
        let mut packs = vec![(pack('a'), "1".to_owned()), (pack('A'), "2".to_owned()), (pack('b'), "3".to_owned())];
        assert_eq!((own_pack(&packs, "1"), own_pack(&packs, "2")), (None, None));
        assert_eq!(own_pack(&packs, "3"), Some(pack('b').as_path()));
        assert_eq!(own_pack(&packs, "4"), None, "it has none");
        packs.remove(0);
        assert_eq!(own_pack(&packs, "2"), Some(pack('A').as_path()));
        packs[0].0 = Path::new("Youmo").join("photo.jpg");
        assert_eq!(own_pack(&packs, "2"), None);
    }

    #[test]
    fn a_build_that_is_not_written_down_is_another_windows() {
        let (ours, theirs) = ("0.8.2-01dc0a1b2c3d4e5f", "0.8.2-01dc0a1b2c3d4e60");
        let folders = |names: &[&str]| names.iter().map(|n| Path::new("Youmo").join(n)).collect::<Vec<_>>();
        let written = [ours.to_uppercase()];
        assert!(!has_unknown(&folders(&[ours, "photos", "text-fa2ccdcc14f8.youmopack"]), &written));
        assert!(has_unknown(&folders(&[ours, theirs]), &written));
        assert!(has_unknown(&folders(&[ours]), &[]));
    }

    #[test]
    fn a_builds_version_is_its_folders() {
        for (name, version) in [
            ("0.8.1-test.10-01dc0a1b2c3d4e5f", Some("0.8.1-test.10")),
            ("0.8.1-beta.1-01dc0a1b2c3d4e5f", Some("0.8.1-beta.1")),
            ("0.8.1-01DC0A1B2C3D4E5F", Some("0.8.1")),
            ("0.8.1-test.10", None),
            ("dev-01dc0a1b2c3d4e5f", None),
            ("logs", None),
        ] {
            assert_eq!(Build::of(&Path::new("Youmo").join(name)).map(|b| b.version).as_deref(), version, "{name}");
        }
    }

    // what it installs, whatever its number, it lets in: numbered below, it would refuse itself the second time
    #[test]
    fn this_versions_own_number_is_not_below_the_first_that_is_let_in() {
        assert!(is_secure(env!("CARGO_PKG_VERSION")), "win/Cargo.toml: {}", env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn a_build_is_let_into_the_sign_in_screen_only_where_it_does_nothing_there() {
        for (version, secure) in [
            ("0.8.0", false),
            ("0.8.1-test.10", false),
            ("0.8.1-test.11", true),
            ("0.8.1-beta.1", true),
            ("0.8.1", true),
            ("?", false),
        ] {
            assert_eq!(is_secure(version), secure, "{version}");
        }
    }
}
