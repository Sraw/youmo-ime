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
    /// To [FLOOR], never lowered.
    fn raise_floor(&mut self) -> Result<(), Self::Error>;
    /// What [Machine::leave] does, and the floor goes.
    fn forget(&mut self) -> Result<(), Self::Error>;
    /// Into the sign-in screen.
    fn let_in(&mut self) -> Result<(), Self::Error>;
    /// An error where it is let in still, or that is not known.
    fn keep_out(&mut self) -> Result<(), Self::Error>;
    /// Whether it is known to be let in still.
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
    // once it is in use: a build put back after a failure keeps the floor it was installed under
    m.raise_floor()?;
    m.let_in()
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
        Some(b) if b.is_secure() || m.keep_out().is_ok() => drop(put_in(m, b)),
        _ => {
            let _ = m.unregister();
            let _ = m.unlist();
            let _ = forget(m);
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
        // that step alone does not work
        FailsAt(usize),
    }

    struct Fake {
        state: State,
        goes: Goes,
        // the category stays whatever is done
        stuck: bool,
        steps: usize,
        seen: Vec<State>,
    }

    impl Fake {
        fn new(state: &State, goes: Goes, stuck: bool) -> Fake {
            Fake { state: state.clone(), goes, stuck, steps: 0, seen: Vec::new() }
        }

        fn step(&mut self, change: impl FnOnce(&mut State)) -> Result<(), ()> {
            let n = self.steps;
            self.steps += 1;
            match self.goes {
                Goes::CutAfter(after) if n >= after => return Err(()),
                Goes::FailsAt(at) if n == at => return Err(()),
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
            let stuck = self.stuck;
            self.step(|s| s.let_in &= stuck)?;
            if self.state.let_in { Err(()) } else { Ok(()) }
        }

        fn is_let_in(&mut self) -> bool {
            self.state.let_in
        }

        fn unregister(&mut self) -> Result<(), ()> {
            let _ = self.keep_out();
            (0..2).try_for_each(|kind| self.step(|s| s.loaded[kind] = None))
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
            for (what, stuck) in (0..4).flat_map(|w| [(w, false), (w, true)]) {
                let ends = (0..24).flat_map(|n| [Goes::CutAfter(n), Goes::FailsAt(n)]);
                for goes in ends.chain([Goes::Well]) {
                    let mut m = Fake::new(&state, goes, stuck);
                    does(what, &mut m);
                    assert!(m.steps < 24);
                    for s in m.seen {
                        assert!(s.is_safe(), "{what} {goes:?} stuck {stuck}: {state:?} to {s:?}");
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
            let mut m = Fake::new(&State::default(), Goes::Well, false);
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
        for (stuck, loaded) in [(false, [old.clone(), old]), (true, [None, None])] {
            let mut m = Fake::new(&let_in, Goes::Well, stuck);
            put_back(&mut m, Some(&build(OLD)));
            assert_eq!((m.state.let_in, &m.state.loaded), (stuck, &loaded));
            // it stays let in, and so does the floor
            assert_eq!(m.state.floor, let_in.floor);
        }
    }

    #[test]
    fn a_builds_version_is_its_folders() {
        for (name, version) in [
            ("0.8.1-test.10-01dc0a1b2c3d4e5f", Some("0.8.1-test.10")),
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
        for (version, secure) in
            [("0.8.0", false), ("0.8.1-test.10", false), ("0.8.1-test.11", true), ("0.8.1", true), ("?", false)]
        {
            assert_eq!(is_secure(version), secure, "{version}");
        }
    }
}
