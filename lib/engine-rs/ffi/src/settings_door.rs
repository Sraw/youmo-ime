//! `youmo-settings` for the app (engine-binding's `RustSettingsSearch`, `RustDeviceProfiles`): conversions only.

use std::collections::HashMap;
use std::sync::Arc;
use youmo_settings::device::{self, CoreFacts, CpuFacts, Profile, SdotResult};
use youmo_settings::search::{self, Entry, Kind, SettingsSearch};

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsSettingKind {
    Page,
    Setting,
    Value,
    Command,
}

/// `SettingsSearch.Entry` without its target: a result names it by its place in the list given.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSettingEntry {
    pub title: String,
    pub summary: String,
    pub path: Vec<String>,
    pub id: String,
    pub kind: RsSettingKind,
    pub keywords: Vec<String>,
    pub demoted: bool,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsSettingFound {
    pub at: u32,
    pub alias: Option<String>,
}

#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsSettingsSearch {
    search: SettingsSearch<u32>,
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RsSettingsSearch {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new(entries: Vec<RsSettingEntry>) -> Self {
        let entries = entries
            .into_iter()
            .zip(0u32..)
            .map(|(e, at)| Entry {
                title: e.title,
                summary: e.summary,
                path: e.path,
                target: at,
                id: e.id,
                kind: match e.kind {
                    RsSettingKind::Page => Kind::Page,
                    RsSettingKind::Setting => Kind::Setting,
                    RsSettingKind::Value => Kind::Value,
                    RsSettingKind::Command => Kind::Command,
                },
                keywords: e.keywords,
                demoted: e.demoted,
            })
            .collect();
        RsSettingsSearch { search: SettingsSearch::new(entries) }
    }

    pub fn find(&self, query: String, limit: u32) -> Vec<RsSettingFound> {
        self.search
            .find_some(&query, limit as usize)
            .into_iter()
            .map(|f| RsSettingFound { at: f.entry.target, alias: f.alias.map(str::to_owned) })
            .collect()
    }
}

/// [youmo_settings::data_age::stale].
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn data_stale(releases: Vec<String>, built_at: i64, now: i64) -> bool {
    youmo_settings::data_age::stale(releases.iter().map(String::as_str), built_at, now)
}

/// [youmo_settings::data_age::made_at].
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn data_made_at(releases: Vec<String>) -> Option<i64> {
    youmo_settings::data_age::made_at(releases.iter().map(String::as_str))
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn settings_worth_a_value(label: String) -> bool {
    search::is_worth_a_value(&label)
}

/// `CoreFacts`.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCoreFacts {
    pub id: u32,
    pub midr: Option<u64>,
    pub capacity: Option<u64>,
    pub max_freq: Option<u64>,
}

/// `CpuFacts`.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCpuFacts {
    pub arm64: bool,
    pub hwcap: u64,
    pub hwcap2: u64,
    pub cores: Vec<RsCoreFacts>,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsLevel {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsKernel {
    Portable,
    Mlal,
    Sdot,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsDotprod {
    Hwcap,
    Midr,
    None,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsSdotTrial {
    None,
    Passed,
    Pending,
    Failed,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsLevelReason {
    I8mm,
    NewBigCore,
    LittleOnly,
    Offline,
    Unread,
    NoDotprod,
    Dotprod,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsSdotResult {
    Passed,
    Elsewhere,
    Failed,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsCoreMidr {
    pub cpu: u32,
    pub midr: Option<u64>,
}

/// `DeviceProfile`.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsDeviceProfile {
    pub auto_level: RsLevel,
    pub kernel: RsKernel,
    pub dotprod: RsDotprod,
    pub big_mask: u64,
    pub complete: bool,
    pub reason: RsLevelReason,
    pub midrs: Vec<RsCoreMidr>,
    pub trial: RsSdotTrial,
    pub untested: u32,
}

/// `DeviceProfiles.get`'s decision up to its trial: values only, no callback, so a JVM test's sandbox runs it too.
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsDeviceOpen {
    /// Each written synchronously, in order, before anything else.
    pub writes: Vec<HashMap<String, Option<String>>>,
    /// The decision, unless [trial] is there and its mark reaches the disk.
    pub profile: RsDeviceProfile,
    pub trial: Option<Arc<RsDeviceTrial>>,
}

/// A pending profile's self-trial, which the app runs on its native calls: [mark] written first; where that did not
/// reach the disk, no trial and the open's profile stands.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsDeviceTrial {
    key: String,
    pending: Profile,
    mark: device::Writes,
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RsDeviceTrial {
    pub fn mark(&self) -> HashMap<String, Option<String>> {
        values(&self.mark)
    }

    /// Tried in this order, each alone; ELSEWHERE where one cannot be pinned (or is past 63).
    pub fn cpus(&self) -> Vec<u32> {
        self.pending.midrs.iter().map(|(c, _)| *c).collect()
    }

    /// Every possible core, what the thread is put back on after.
    pub fn possible(&self) -> u64 {
        self.pending.possible_mask()
    }

    /// The decision after the trial came to [result], and what to write of it.
    pub fn tried(&self, result: RsSdotResult) -> RsDeviceTried {
        let result = match result {
            RsSdotResult::Passed => SdotResult::Passed,
            RsSdotResult::Elsewhere => SdotResult::Elsewhere,
            RsSdotResult::Failed => SdotResult::Failed,
        };
        let (done, write) = device::tried(&self.key, self.pending.clone(), result);
        RsDeviceTried { write: values(&write), profile: profile(done) }
    }
}

#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsDeviceTried {
    pub write: HashMap<String, Option<String>>,
    pub profile: RsDeviceProfile,
}

/// The decision on [saved], stored per [key]; [can_try] where the native library loaded. None where no profile is
/// stored for [key] and no [facts] are given: ask again with them.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn device_profile_open(
    saved: HashMap<String, String>,
    key: String,
    trial_key: String,
    facts: Option<RsCpuFacts>,
    can_try: bool,
) -> Option<RsDeviceOpen> {
    let facts = facts.map(|f| CpuFacts {
        arm64: f.arm64,
        hwcap: f.hwcap,
        hwcap2: f.hwcap2,
        cores: f
            .cores
            .into_iter()
            .map(|c| CoreFacts { id: c.id, midr: c.midr, capacity: c.capacity, max_freq: c.max_freq })
            .collect(),
    });
    let o = device::open(&saved, &key, &trial_key, facts.as_ref(), can_try)?;
    Some(RsDeviceOpen {
        writes: o.writes.iter().map(|w| values(w)).collect(),
        trial: o.mark.map(|mark| Arc::new(RsDeviceTrial { key, pending: o.profile.clone(), mark })),
        profile: profile(o.profile),
    })
}

fn values(w: &[(&str, Option<String>)]) -> HashMap<String, Option<String>> {
    w.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
}

fn profile(p: Profile) -> RsDeviceProfile {
    RsDeviceProfile {
        auto_level: match p.auto_level {
            device::Level::Low => RsLevel::Low,
            device::Level::Medium => RsLevel::Medium,
            device::Level::High => RsLevel::High,
        },
        kernel: match p.kernel {
            device::Kernel::Portable => RsKernel::Portable,
            device::Kernel::Mlal => RsKernel::Mlal,
            device::Kernel::Sdot => RsKernel::Sdot,
        },
        dotprod: match p.dotprod {
            device::Dotprod::Hwcap => RsDotprod::Hwcap,
            device::Dotprod::Midr => RsDotprod::Midr,
            device::Dotprod::None => RsDotprod::None,
        },
        big_mask: p.big_mask,
        complete: p.complete,
        reason: match p.reason {
            device::LevelReason::I8mm => RsLevelReason::I8mm,
            device::LevelReason::NewBigCore => RsLevelReason::NewBigCore,
            device::LevelReason::LittleOnly => RsLevelReason::LittleOnly,
            device::LevelReason::Offline => RsLevelReason::Offline,
            device::LevelReason::Unread => RsLevelReason::Unread,
            device::LevelReason::NoDotprod => RsLevelReason::NoDotprod,
            device::LevelReason::Dotprod => RsLevelReason::Dotprod,
        },
        midrs: p.midrs.into_iter().map(|(cpu, midr)| RsCoreMidr { cpu, midr }).collect(),
        trial: match p.trial {
            device::SdotTrial::None => RsSdotTrial::None,
            device::SdotTrial::Passed => RsSdotTrial::Passed,
            device::SdotTrial::Pending => RsSdotTrial::Pending,
            device::SdotTrial::Failed => RsSdotTrial::Failed,
        },
        untested: p.untested,
    }
}
