//! What this build trusts and reads, as the Android build's `BuildConfig.PACK_*` says it (AssetPacksPlugin).

use crate::manifest::{PackKind, Requirement};
use crate::shelf::{Checker, Reason};
use std::collections::BTreeMap;

include!(concat!(env!("OUT_DIR"), "/built.rs"));

/// The voice slot's second engine (`EngineSupport.FUN`).
pub const FUN: &str = "fun";
/// Whether a computer takes it; where not, this is told. The one place that decides it.
pub const FUN_REFUSED: Option<&str> =
    if cfg!(windows) { Some("Windows 版用的是基础语音包，请导入基础语音包") } else { None };

/// A 6 GB phone reports 5.5 to 5.8 GiB.
pub const FUN_MEMORY: u64 = 5 << 30;

/// Why this phone cannot run a pack's [engine], none if it can: [cpu_missing] are fa.h's FA_CPU_* bits, none where the
/// engine's library is not in this build or does not load, whose fault is not the CPU's; [memory] the phone's bytes.
pub fn engine_refusal(engine: &str, cpu_missing: Option<u32>, memory: u64) -> Option<Reason> {
    if engine != FUN {
        return None;
    }
    match cpu_missing {
        None => Some(Reason::Runtime),
        Some(0) if memory < FUN_MEMORY => Some(Reason::Memory),
        Some(0) => None,
        Some(_) => Some(Reason::Cpu),
    }
}

/// Each slot's requirement (`PackStore.requirements`): the voice slot takes two engines, each its own format.
pub fn requirements() -> BTreeMap<PackKind, Requirement> {
    let voice = PackKind::Voice.engine().to_string();
    BTreeMap::from([
        // the older text format still read: raising it must not make users fetch the pack anew
        (
            PackKind::Text,
            Requirement {
                formats: TEXT_MIN_FORMAT..=TEXT_FORMAT,
                ..Requirement::of(PackKind::Text, TEXT_FORMAT, TEXT_MIN_VERSION)
            },
        ),
        (
            PackKind::Voice,
            Requirement {
                formats: VOICE_FORMAT.min(VOICE_FUN_FORMAT)..=VOICE_FORMAT.max(VOICE_FUN_FORMAT),
                min_version: BTreeMap::from([
                    (voice.clone(), VOICE_MIN_VERSION),
                    (FUN.to_string(), VOICE_FUN_MIN_VERSION),
                ]),
                engine_formats: BTreeMap::from([
                    (voice, VOICE_FORMAT..=VOICE_FORMAT),
                    (FUN.to_string(), VOICE_FUN_FORMAT..=VOICE_FUN_FORMAT),
                ]),
            },
        ),
    ])
}

/// The release key, and the test key in a build with the `test-key` feature (an iOS simulator's): decided when the
/// library is built, so no caller can make a release library trust a key whose private half is public.
pub fn checker() -> Checker {
    #[allow(unused_mut)]
    let mut keys = RELEASE_KEYS.to_vec();
    #[cfg(any(test, feature = "test-key"))]
    keys.extend_from_slice(TEST_KEYS);
    Checker::new(keys, requirements())
        .expect("a release key (build.rs refuses a build without) and every slot's requirement")
}
