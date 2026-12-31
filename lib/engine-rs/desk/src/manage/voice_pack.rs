//! The voice pack: the phones' shelf in the packs' folder, a folder beside the text pack's file. `youmo-voice` reads it
//! from there at each talk and takes away what an import replaced, so that no talk loses the files it has open.

use super::{Answered, Fail, Here, Manager, ROOM_MARGIN, What, fail, now_ms, refused};
use serde_json::{Value as Json, json};
use std::fs::File;
use std::io::Seek;
use std::path::Path;
use youmo_pack::built::{FUN, engine_refusal};
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_pack::shelf::{Checker, ImportResult, Ports, Reason, Refusal, Shelf, Status};

struct Computer {
    free: Option<u64>,
}

impl Ports for Computer {
    fn now_ms(&self) -> i64 {
        now_ms().cast_signed()
    }

    fn free_space(&self, _: &Path) -> u64 {
        self.free.unwrap_or(u64::MAX)
    }

    // whether there is memory is asked at each talk: a computer's is mostly other programs'
    fn refusal(&self, engine: &str) -> Option<Reason> {
        engine_refusal(engine, Some(cpu_missing()), u64::MAX)
    }
}

/// Not 0: this processor lacks what the enhanced voice is compiled for (lib/funasr's CMakeLists.txt, `fa_cpu_missing`).
fn cpu_missing() -> u32 {
    #[cfg(target_arch = "x86_64")]
    let has = is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi2");
    #[cfg(target_arch = "aarch64")]
    let has = std::arch::is_aarch64_feature_detected!("dotprod") && std::arch::is_aarch64_feature_detected!("fp16");
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    let has = false;
    u32::from(!has)
}

fn shelf(checker: &Checker, dir: &Path, free: Option<u64>) -> Shelf {
    let shelf = Shelf::new(dir.to_path_buf(), checker.clone(), ROOM_MARGIN, Box::new(Computer { free }));
    shelf.load(false);
    shelf
}

fn of(m: &Manifest) -> Json {
    json!({"version": m.version, "enhanced": m.engine == FUN, "bytes": m.size()})
}

/// Whether there is one a talk can use.
pub(crate) fn ready(checker: &Checker, dir: &Path) -> bool {
    matches!(shelf(checker, dir, None).status(PackKind::Voice), Status::Ready(_))
}

/// The voice pack in use, as a page tells of it.
pub(super) fn state(checker: &Checker, dir: &Path) -> Json {
    let (is, m) = match shelf(checker, dir, None).status(PackKind::Voice) {
        Status::Missing => return json!({"is": "missing"}),
        Status::Ready(m) => ("ready", m),
        Status::NeedsUpdate(m) => ("old", m),
        Status::NeedsNewerApp(m) => ("new", m),
        Status::Damaged(m) => ("damaged", m),
    };
    let mut said = of(&m);
    said["is"] = json!(is);
    said
}

/// The voice pack in `path`, its signature checked, and what the user is to be asked before it takes the place of another.
pub(super) fn read(checker: &Checker, dir: &Path, path: &Path, new: &Manifest) -> Result<(What, Json), Fail> {
    if engine_refusal(&new.engine, Some(cpu_missing()), u64::MAX).is_some() {
        return Err(fail("pack.cpu"));
    }
    let replacing = shelf(checker, dir, None).replacing(new).filter(|r| r.cross_engine || r.older);
    let mut said = of(new);
    said["voice"] = json!(true);
    said["now"] = replacing.map_or(Json::Null, |r| of(&r.installed));
    Ok((What::Voice(Some(File::open(path)?)), said))
}

impl Manager {
    /// The pack read before is checked through and in use at the next talk.
    pub(super) fn voice_use(&mut self, at: &Here, ask: &Json) -> Answered {
        let mut file = match self.take(ask) {
            Ok(What::Voice(Some(file))) => file,
            Ok(other) => {
                other.give_up();
                return Answered::Now(fail("gone").json());
            }
            Err(f) => return Answered::Now(f.json()),
        };
        let (checker, dir, free) = (at.home.checker().clone(), at.home.packs(), self.about.free);
        self.stage(move || {
            file.rewind()?;
            let shelf = shelf(&checker, &dir, free(&dir));
            let (m, same) = match shelf.import(file, &mut |_, _| {}) {
                ImportResult::Imported { manifest, .. } => (manifest, false),
                ImportResult::AlreadyThere(m) => (m, true),
                ImportResult::Refused(Refusal::Unsupported(..)) => return Err(fail("pack.cpu")),
                ImportResult::Refused(why) => return Err(refused(&checker, why, true)),
            };
            let mut said = of(&m);
            said["same"] = json!(same);
            Ok((What::Voice(None), said))
        })
    }
}
