//! What the device is decided to be (Kotlin: ime-core `device.DeviceProfile`, `Midr`, `CpuFacts`): the automatic
//! performance level and the int8 kernel, from the CPU's facts alone.

/// `ModelLevel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    High,
}

/// `Kernel`: it changes speed only, never a sum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kernel {
    Portable,
    Mlal,
    Sdot,
}

/// `Dotprod`: the kernel's word, cpuinfo's MIDR list (to be tried on each core first), or nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dotprod {
    Hwcap,
    Midr,
    None,
}

/// `SdotTrial`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdotTrial {
    None,
    Passed,
    Pending,
    Failed,
}

/// `LevelReason`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelReason {
    I8mm,
    NewBigCore,
    LittleOnly,
    Offline,
    Unread,
    NoDotprod,
    Dotprod,
}

/// `CoreFacts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreFacts {
    pub id: u32,
    pub midr: Option<u64>,
    pub capacity: Option<u64>,
    pub max_freq: Option<u64>,
}

/// `CpuFacts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpuFacts {
    pub arm64: bool,
    pub hwcap: u64,
    pub hwcap2: u64,
    pub cores: Vec<CoreFacts>,
}

/// `DeviceProfile`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub auto_level: Level,
    pub kernel: Kernel,
    pub dotprod: Dotprod,
    /// The big cores to pin typing's computation to; 0 for none (all alike).
    pub big_mask: u64,
    pub complete: bool,
    pub reason: LevelReason,
    pub midrs: Vec<(u32, Option<u64>)>,
    pub trial: SdotTrial,
    pub untested: u32,
}

pub const HWCAP_ASIMDDP: u64 = 1 << 20;
pub const HWCAP2_I8MM: u64 = 1 << 13;

impl Profile {
    /// `DeviceProfile.of`: a MIDR-only SDOT runs MLAL until it has been tried on each core.
    pub fn of(facts: &CpuFacts) -> Profile {
        let hwcap = if facts.arm64 { facts.hwcap } else { 0 };
        let hwcap2 = if facts.arm64 { facts.hwcap2 } else { 0 };
        let cores = &facts.cores;
        let complete = !cores.is_empty() && cores.iter().all(|c| c.midr.is_some());
        let read: Vec<u64> = cores.iter().filter_map(|c| c.midr).collect();
        let dotprod = if !facts.arm64 {
            Dotprod::None
        } else if hwcap & HWCAP_ASIMDDP != 0 {
            Dotprod::Hwcap
        } else if complete && read.iter().all(|m| midr::dotprod(*m)) {
            Dotprod::Midr
        } else {
            Dotprod::None
        };
        let big_mask = big_mask(cores);
        let big: Vec<u64> = cores
            .iter()
            .filter(|c| big_mask == 0 || c.id < 64 && big_mask & (1 << c.id) != 0)
            .filter_map(|c| c.midr)
            .collect();
        let (auto_level, reason) = level(hwcap2 & HWCAP2_I8MM != 0, &big, &read, complete, dotprod);
        let kernel = match (facts.arm64, dotprod) {
            (false, _) => Kernel::Portable,
            (true, Dotprod::Hwcap) => Kernel::Sdot,
            _ => Kernel::Mlal,
        };
        Profile {
            auto_level,
            kernel,
            dotprod,
            big_mask,
            complete,
            reason,
            midrs: cores.iter().map(|c| (c.id, c.midr)).collect(),
            trial: if dotprod == Dotprod::Midr { SdotTrial::Pending } else { SdotTrial::None },
            untested: 0,
        }
    }
}

impl Profile {
    /// `DeviceProfile.encode`: how a profile is stored, `key=value` lines.
    pub fn encode(&self) -> String {
        let level = match self.auto_level {
            Level::Low => "LOW",
            Level::Medium => "MEDIUM",
            Level::High => "HIGH",
        };
        let kernel = match self.kernel {
            Kernel::Portable => "PORTABLE",
            Kernel::Mlal => "MLAL",
            Kernel::Sdot => "SDOT",
        };
        let dotprod = match self.dotprod {
            Dotprod::Hwcap => "HWCAP",
            Dotprod::Midr => "MIDR",
            Dotprod::None => "NONE",
        };
        let reason = match self.reason {
            LevelReason::I8mm => "I8MM",
            LevelReason::NewBigCore => "NEW_BIG_CORE",
            LevelReason::LittleOnly => "LITTLE_ONLY",
            LevelReason::Offline => "OFFLINE",
            LevelReason::Unread => "UNREAD",
            LevelReason::NoDotprod => "NO_DOTPROD",
            LevelReason::Dotprod => "DOTPROD",
        };
        let trial = match self.trial {
            SdotTrial::None => "NONE",
            SdotTrial::Passed => "PASSED",
            SdotTrial::Pending => "PENDING",
            SdotTrial::Failed => "FAILED",
        };
        let midr: Vec<String> = self
            .midrs
            .iter()
            .map(|(cpu, m)| format!("{cpu}:{}", m.map(|m| m.to_string()).unwrap_or_default()))
            .collect();
        format!(
            "version=1\nauto={level}\nkernel={kernel}\ndotprod={dotprod}\nbig={}\ncomplete={}\nreason={reason}\nmidr={}\ntrial={trial}\nuntested={}",
            // Kotlin's Long: a big core 63 is a negative mask
            self.big_mask as i64,
            self.complete,
            midr.join(","),
            self.untested
        )
    }
}

fn level(i8mm: bool, big: &[u64], read: &[u64], complete: bool, dotprod: Dotprod) -> (Level, LevelReason) {
    if complete && read.iter().all(|m| midr::little(*m)) {
        // before i8mm: A510 and A520 have it, and are in-order little cores
        (Level::Low, LevelReason::LittleOnly)
    } else if i8mm {
        (Level::High, LevelReason::I8mm)
    } else if big.iter().any(|m| midr::new_big(*m)) {
        (Level::High, LevelReason::NewBigCore)
    } else if read.is_empty() {
        // never low on part of the cores: the unread may be the big ones
        (Level::Medium, LevelReason::Unread)
    } else if !complete {
        (Level::Medium, LevelReason::Offline)
    } else if dotprod == Dotprod::None {
        (Level::Medium, LevelReason::NoDotprod)
    } else {
        (Level::Medium, LevelReason::Dotprod)
    }
}

/// `DeviceProfile.bigMask`: cores above the midpoint of `cpu_capacity`, or of the top frequency where capacities are
/// all alike; 0 where both are.
pub fn big_mask(cores: &[CoreFacts]) -> u64 {
    let sources: [fn(&CoreFacts) -> Option<u64>; 2] = [|c| c.capacity, |c| c.max_freq];
    for source in sources {
        let known: Vec<(u32, u64)> =
            cores.iter().filter(|c| c.id < 64).filter_map(|c| source(c).map(|v| (c.id, v))).collect();
        let (Some(low), Some(high)) = (known.iter().map(|k| k.1).min(), known.iter().map(|k| k.1).max()) else {
            continue;
        };
        if low != high {
            // Kotlin's Long sum; capacities and frequencies are far below an overflow
            return known
                .iter()
                .filter(|(_, v)| 2 * (*v as u128) > low as u128 + high as u128)
                .fold(0, |m, (id, _)| m | 1 << id);
        }
    }
    0
}

/// `Midr`: MIDR_EL1's fields and the cores the profile knows by them (pytorch/cpuinfo's `src/arm/uarch.c`).
pub mod midr {
    pub fn of(implementer: u64, variant: u64, part: u64, revision: u64) -> u64 {
        (implementer & 0xff) << 24 | (variant & 0xf) << 20 | 0xf << 16 | (part & 0xfff) << 4 | (revision & 0xf)
    }

    pub fn variant(midr: u64) -> u64 {
        midr >> 20 & 0xf
    }

    /// Implementer and part, the rest masked off.
    pub fn core(midr: u64) -> u64 {
        midr & 0xff00fff0
    }

    const ARM: u64 = 0x41;
    const HISILICON: u64 = 0x48;
    const QUALCOMM: u64 = 0x51;
    const SAMSUNG: u64 = 0x53;

    const fn id(implementer: u64, part: u64) -> u64 {
        implementer << 24 | part << 4
    }

    const A55: u64 = id(ARM, 0xd05);
    const A75: u64 = id(ARM, 0xd0a);
    // cpuinfo's MIDR list for kernels that do not report ASIMDDP, aarch64-isa.c at fd8b9121, but the server cores
    const DOTPROD: &[u64] = &[
        id(ARM, 0xd0b),
        id(ARM, 0xd0d),
        id(ARM, 0xd0e),
        id(HISILICON, 0xd40),
        id(QUALCOMM, 0x804),
        id(QUALCOMM, 0x805),
        id(SAMSUNG, 0x003),
        id(SAMSUNG, 0x004),
    ];
    // A77 and newer, and Qualcomm's Oryon
    const NEW_BIG: &[u64] = &[
        id(ARM, 0xd0d),
        id(ARM, 0xd41),
        id(ARM, 0xd4b),
        id(ARM, 0xd44),
        id(ARM, 0xd4c),
        id(ARM, 0xd47),
        id(ARM, 0xd48),
        id(ARM, 0xd4d),
        id(ARM, 0xd4e),
        id(ARM, 0xd81),
        id(ARM, 0xd82),
        id(ARM, 0xd85),
        id(ARM, 0xd87),
        id(ARM, 0xd8b),
        id(ARM, 0xd8c),
        id(ARM, 0xd90),
        id(ARM, 0xd96),
        id(QUALCOMM, 0x001),
        id(QUALCOMM, 0x002),
        id(QUALCOMM, 0x003),
    ];
    // in-order little cores
    const LITTLE: &[u64] = &[
        id(ARM, 0xd04),
        id(ARM, 0xd03),
        id(ARM, 0xd05),
        id(ARM, 0xd46),
        id(ARM, 0xd80),
        id(QUALCOMM, 0x801),
        id(QUALCOMM, 0x803),
        id(QUALCOMM, 0x805),
    ];

    /// Whether cpuinfo counts this core as having SDOT where the kernel does not say: A55 from r1, A75 from r2.
    pub fn dotprod(midr: u64) -> bool {
        match core(midr) {
            A55 => variant(midr) >= 1,
            A75 => variant(midr) >= 2,
            c => DOTPROD.contains(&c),
        }
    }

    pub fn new_big(midr: u64) -> bool {
        NEW_BIG.contains(&core(midr))
    }

    pub fn little(midr: u64) -> bool {
        LITTLE.contains(&core(midr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(id: u32, part: u64, variant: u64, capacity: u64) -> CoreFacts {
        CoreFacts { id, midr: Some(midr::of(0x41, variant, part, 0)), capacity: Some(capacity), max_freq: None }
    }

    #[test]
    fn a_phone_of_little_cores_is_low_a_new_big_core_high() {
        let little =
            CpuFacts { arm64: true, hwcap: 0, hwcap2: 0, cores: (0..4).map(|i| core(i, 0xd05, 1, 400)).collect() };
        let p = Profile::of(&little);
        assert_eq!(
            (p.auto_level, p.reason, p.dotprod, p.kernel, p.trial),
            (Level::Low, LevelReason::LittleOnly, Dotprod::Midr, Kernel::Mlal, SdotTrial::Pending)
        );
        let mut cores: Vec<CoreFacts> = (0..4).map(|i| core(i, 0xd05, 1, 400)).collect();
        cores.extend((4..8).map(|i| core(i, 0xd41, 0, 1024)));
        let p = Profile::of(&CpuFacts { arm64: true, hwcap: HWCAP_ASIMDDP, hwcap2: 0, cores });
        assert_eq!(
            (p.auto_level, p.reason, p.kernel, p.big_mask),
            (Level::High, LevelReason::NewBigCore, Kernel::Sdot, 0xf0)
        );
    }

    #[test]
    fn unread_and_offline_cores_are_medium_never_low() {
        let mut cores: Vec<CoreFacts> = (0..4).map(|i| core(i, 0xd05, 1, 400)).collect();
        cores[3].midr = None;
        let p = Profile::of(&CpuFacts { arm64: true, hwcap: 0, hwcap2: 0, cores: cores.clone() });
        assert_eq!((p.auto_level, p.reason, p.dotprod), (Level::Medium, LevelReason::Offline, Dotprod::None));
        cores.iter_mut().for_each(|c| c.midr = None);
        assert_eq!(
            Profile::of(&CpuFacts { arm64: true, hwcap: 0, hwcap2: HWCAP2_I8MM, cores }).reason,
            LevelReason::I8mm
        );
        let x86 = Profile::of(&CpuFacts { arm64: false, hwcap: HWCAP_ASIMDDP, hwcap2: HWCAP2_I8MM, cores: vec![] });
        assert_eq!((x86.auto_level, x86.reason, x86.kernel), (Level::Medium, LevelReason::Unread, Kernel::Portable));
    }

    #[test]
    fn big_mask_falls_back_to_frequency_and_is_zero_where_all_alike() {
        let mut cores: Vec<CoreFacts> = (0..4).map(|i| core(i, 0xd05, 1, 1024)).collect();
        assert_eq!(big_mask(&cores), 0);
        cores[2].max_freq = Some(2000);
        cores[3].max_freq = Some(3000);
        cores[0].max_freq = Some(1000);
        assert_eq!(big_mask(&cores), 0b1000);
        assert!(midr::dotprod(midr::of(0x41, 2, 0xd0a, 3)) && !midr::dotprod(midr::of(0x41, 1, 0xd0a, 0)));
    }
}

impl Profile {
    /// `DeviceProfile.decode`: what a stored [Profile::encode] says; None for anything else, which is decided anew.
    /// Numbers are Kotlin's: a cpu or count fits a non-negative Int, a MIDR a non-negative Long.
    pub fn decode(text: &str) -> Option<Profile> {
        let map: std::collections::HashMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).collect();
        if map.get("version") != Some(&"1") {
            return None;
        }
        let pick = |key: &str, names: &[&str]| names.iter().position(|n| map.get(key) == Some(n));
        let midrs = map
            .get("midr")?
            .split(',')
            .filter(|c| !c.is_empty())
            .map(|core| {
                let (cpu, midr) = core.split_once(':')?;
                let midr = if midr.is_empty() { None } else { Some(u64::try_from(midr.parse::<i64>().ok()?).ok()?) };
                Some((u32::try_from(cpu.parse::<i32>().ok()?).ok()?, midr))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Profile {
            auto_level: [Level::Low, Level::Medium, Level::High][pick("auto", &["LOW", "MEDIUM", "HIGH"])?],
            kernel: [Kernel::Portable, Kernel::Mlal, Kernel::Sdot][pick("kernel", &["PORTABLE", "MLAL", "SDOT"])?],
            dotprod: [Dotprod::Hwcap, Dotprod::Midr, Dotprod::None][pick("dotprod", &["HWCAP", "MIDR", "NONE"])?],
            big_mask: map.get("big")?.parse::<i64>().ok()? as u64,
            complete: match *map.get("complete")? {
                "true" => true,
                "false" => false,
                _ => return None,
            },
            reason: [
                LevelReason::I8mm,
                LevelReason::NewBigCore,
                LevelReason::LittleOnly,
                LevelReason::Offline,
                LevelReason::Unread,
                LevelReason::NoDotprod,
                LevelReason::Dotprod,
            ][pick("reason", &["I8MM", "NEW_BIG_CORE", "LITTLE_ONLY", "OFFLINE", "UNREAD", "NO_DOTPROD", "DOTPROD"])?],
            midrs,
            trial: [SdotTrial::None, SdotTrial::Passed, SdotTrial::Pending, SdotTrial::Failed]
                [pick("trial", &["NONE", "PASSED", "PENDING", "FAILED"])?],
            untested: u32::try_from(map.get("untested")?.parse::<i32>().ok()?).ok()?,
        })
    }

    /// Every possible core, what a pinned thread is put back on.
    pub fn possible_mask(&self) -> u64 {
        self.midrs.iter().filter(|(cpu, _)| *cpu < 64).fold(0, |m, (cpu, _)| m | 1 << cpu)
    }
}

/// `ProfileStore`: [ProfileStore::write] is synchronous (a process may die right after it); a None value removes its key.
pub trait ProfileStore {
    fn read(&self) -> std::collections::HashMap<String, String>;
    /// False where it did not reach the disk.
    fn write(&mut self, values: &[(&str, Option<String>)]) -> bool;
}

/// `SdotResult`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SdotResult {
    Passed,
    Elsewhere,
    Failed,
}

/// `SdotChecks`: what only native code does of the self-trial.
pub trait SdotChecks {
    /// Pins the calling thread to [mask]; negative where it could not.
    fn set(&mut self, mask: u64) -> i32;
    fn release(&mut self, mask: u64);
    /// One SDOT dot product on the calling thread, already pinned to [cpu] alone.
    fn sdot_self_test(&mut self, cpu: u32) -> SdotResult;
}

pub const KEY: &str = "key";
pub const PROFILE: &str = "profile";
pub const TRIAL: &str = "sdot_trial";
pub const DIED: &str = "sdot_died";
/// Processes in a row a trial may miss a core before MLAL is the verdict.
pub const UNTESTED_RUNS: u32 = 3;

/// Values written together, synchronously; a None value removes its key.
pub type Writes = Vec<(&'static str, Option<String>)>;

/// [load] up to its trial, from values alone: what a platform that takes no callbacks runs, trying the cores itself.
pub struct Open {
    /// Written in order before anything else.
    pub writes: Vec<Writes>,
    /// The decision, unless [Open::mark] is there and reaches the disk: then the trial's, by [tried].
    pub profile: Profile,
    /// The trial's mark, written after [Open::writes]; no mark on disk, no trial.
    pub mark: Option<Writes>,
}

/// [load]'s decision on [saved]; None where no profile is stored for [key] and no [facts] are given: ask again with them.
pub fn open(
    saved: &std::collections::HashMap<String, String>,
    key: &str,
    trial_key: &str,
    facts: Option<&CpuFacts>,
    can_try: bool,
) -> Option<Open> {
    let stored =
        saved.get(PROFILE).filter(|_| saved.get(KEY).map(String::as_str) == Some(key)).and_then(|p| Profile::decode(p));
    let fresh = stored.is_none();
    let p = match stored {
        Some(p) => p,
        None => Profile::of(facts?),
    };
    let mut writes = Vec::new();
    // a trial left over: its process died in it, SIGILL on some core; kept past the key, which an app update changes
    let left = saved.contains_key(TRIAL);
    if left {
        writes.push(vec![(DIED, Some(trial_key.to_string())), (TRIAL, None)]);
    }
    let died = left || saved.get(DIED).map(String::as_str) == Some(trial_key);
    let failed = |p: Profile| Profile { kernel: Kernel::Mlal, trial: SdotTrial::Failed, ..p };
    let decided = |mut writes: Vec<Writes>, p: Profile| {
        writes.push(saved_values(key, &p));
        Some(Open { writes, profile: p, mark: None })
    };
    if !fresh && left {
        return decided(writes, failed(p));
    }
    if !fresh && p.trial != SdotTrial::Pending {
        return Some(Open { writes, profile: p, mark: None });
    }
    // the level is stored before the trial: a process dying in it keeps it
    if !can_try || p.trial != SdotTrial::Pending {
        return decided(writes, p);
    }
    if died {
        return decided(writes, failed(p));
    }
    let mark = vec![(KEY, Some(key.to_string())), (PROFILE, Some(p.encode())), (TRIAL, Some(key.to_string()))];
    Some(Open { writes, profile: p, mark: Some(mark) })
}

/// The pending [p] after its trial came to [result], and what to write of it.
pub fn tried(key: &str, p: Profile, result: SdotResult) -> (Profile, Writes) {
    let done = match result {
        SdotResult::Passed => Profile { kernel: Kernel::Sdot, trial: SdotTrial::Passed, ..p },
        SdotResult::Failed => Profile { kernel: Kernel::Mlal, trial: SdotTrial::Failed, ..p },
        SdotResult::Elsewhere => {
            let runs = p.untested + 1;
            let trial = if runs >= UNTESTED_RUNS { SdotTrial::Failed } else { SdotTrial::Pending };
            Profile { kernel: Kernel::Mlal, untested: runs, trial, ..p }
        }
    };
    let writes = saved_values(key, &done);
    (done, writes)
}

/// `DeviceProfiles.load`: the profile stored per [key] (app and system version), decided and tried only when the key
/// changed; a trial that died is not tried again while [trial_key] (the system alone) holds.
pub fn load(
    store: &mut dyn ProfileStore,
    key: &str,
    trial_key: &str,
    facts: &dyn Fn() -> CpuFacts,
    checks: Option<&mut dyn SdotChecks>,
) -> Profile {
    let saved = store.read();
    let can_try = checks.is_some();
    let o = open(&saved, key, trial_key, None, can_try)
        .or_else(|| open(&saved, key, trial_key, Some(&facts()), can_try))
        .expect("decided from the facts");
    for w in &o.writes {
        store.write(w);
    }
    match (o.mark, checks) {
        (Some(mark), Some(checks)) if store.write(&mark) => {
            let cpus: Vec<u32> = o.profile.midrs.iter().map(|(c, _)| *c).collect();
            let result = trial(checks, &cpus, o.profile.possible_mask());
            let (done, writes) = tried(key, o.profile, result);
            store.write(&writes);
            done
        }
        _ => o.profile,
    }
}

fn saved_values(key: &str, p: &Profile) -> Writes {
    vec![(KEY, Some(key.to_string())), (PROFILE, Some(p.encode())), (TRIAL, None)]
}

// Elsewhere where a core cannot be reached: out of this process's cpuset, offline, or isolated
fn trial(checks: &mut dyn SdotChecks, cpus: &[u32], possible: u64) -> SdotResult {
    let mut result = SdotResult::Passed;
    for &cpu in cpus {
        if cpu >= 64 || checks.set(1 << cpu) < 0 {
            result = SdotResult::Elsewhere;
            break;
        }
        let r = checks.sdot_self_test(cpu);
        if r != SdotResult::Passed {
            result = r;
            break;
        }
    }
    checks.release(possible);
    result
}

#[cfg(test)]
mod profiles_tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Store(HashMap<String, String>, bool);

    impl ProfileStore for Store {
        fn read(&self) -> HashMap<String, String> {
            self.0.clone()
        }
        fn write(&mut self, values: &[(&str, Option<String>)]) -> bool {
            if self.1 {
                return false;
            }
            for (k, v) in values {
                match v {
                    Some(v) => self.0.insert(k.to_string(), v.clone()),
                    None => self.0.remove(*k),
                };
            }
            true
        }
    }

    struct Checks(SdotResult, Vec<u64>);

    impl SdotChecks for Checks {
        fn set(&mut self, mask: u64) -> i32 {
            self.1.push(mask);
            0
        }
        fn release(&mut self, mask: u64) {
            self.1.push(mask);
        }
        fn sdot_self_test(&mut self, _cpu: u32) -> SdotResult {
            self.0
        }
    }

    fn midr_only() -> CpuFacts {
        let cores = (0..2)
            .map(|id| CoreFacts { id, midr: Some(midr::of(0x41, 0, 0xd0b, 0)), capacity: None, max_freq: None })
            .collect();
        CpuFacts { arm64: true, hwcap: 0, hwcap2: 0, cores }
    }

    #[test]
    fn a_midr_only_sdot_is_tried_once_and_kept() {
        let mut store = Store::default();
        let mut checks = Checks(SdotResult::Passed, vec![]);
        let p = load(&mut store, "k", "k", &midr_only, Some(&mut checks));
        assert_eq!((p.kernel, p.trial), (Kernel::Sdot, SdotTrial::Passed));
        assert_eq!(checks.1, [1, 2, 3]);
        assert!(!store.0.contains_key(TRIAL));
        assert_eq!(Profile::decode(&store.0[PROFILE]), Some(p.clone()));
        let again = load(&mut store, "k", "k", &|| panic!("decided anew"), None);
        assert_eq!(again, p);
    }

    #[test]
    fn a_trial_that_died_is_not_tried_again_and_one_out_of_reach_waits() {
        let mut store = Store::default();
        store.0.insert(TRIAL.into(), "k".into());
        let p = load(&mut store, "k", "sys", &midr_only, Some(&mut Checks(SdotResult::Passed, vec![])));
        assert_eq!((p.kernel, p.trial), (Kernel::Mlal, SdotTrial::Failed));
        assert_eq!(store.0[DIED], "sys");
        let mut store = Store::default();
        let mut p = load(&mut store, "k", "k", &midr_only, Some(&mut Checks(SdotResult::Elsewhere, vec![])));
        for _ in 1..UNTESTED_RUNS {
            p = load(&mut store, "k", "k", &midr_only, Some(&mut Checks(SdotResult::Elsewhere, vec![])));
        }
        assert_eq!((p.untested, p.trial), (UNTESTED_RUNS, SdotTrial::Failed));
        let mut unwritable = Store(HashMap::new(), true);
        let p = load(&mut unwritable, "k", "k", &midr_only, Some(&mut Checks(SdotResult::Passed, vec![])));
        assert_eq!(p.trial, SdotTrial::Pending);
    }
}
