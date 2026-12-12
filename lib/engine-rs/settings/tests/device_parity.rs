//! The device's level and kernel as Kotlin's `DeviceProfile.of`, `decode` and `DeviceProfiles.load` decide them
//! (parity/settings/device-*, written by ime-eval's DeviceProfileParityTest).
// contract: parity/settings/device-*, Kotlin DeviceProfile's answers as ime-eval wrote them

use std::collections::{BTreeMap, HashMap};
use youmo_settings::device::{self, CoreFacts, CpuFacts, Profile, ProfileStore, SdotChecks, SdotResult};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/settings");

fn golden(input: &str, output: &str, each: impl Fn(&str) -> String) {
    let input = std::fs::read_to_string(format!("{DIR}/{input}")).unwrap();
    let expected = std::fs::read_to_string(format!("{DIR}/{output}")).unwrap();
    let made: Vec<String> = input.lines().map(each).collect();
    let expected: Vec<&str> = expected.lines().collect();
    assert_eq!(made.len(), expected.len());
    for (i, (m, e)) in made.iter().zip(&expected).enumerate() {
        assert_eq!(m, e, "{output} line {}", i + 1);
    }
}

/// `arm64 hwcap hwcap2` then each core `id:midr:capacity:maxFreq`, an unknown one empty; `-` for no core.
fn facts(line: &str) -> CpuFacts {
    let f: Vec<&str> = line.split(' ').collect();
    let cores = f[3]
        .split(',')
        .filter(|_| f[3] != "-")
        .map(|c| {
            let p: Vec<&str> = c.split(':').collect();
            CoreFacts {
                id: p[0].parse().unwrap(),
                midr: p[1].parse().ok(),
                capacity: p[2].parse().ok(),
                max_freq: p[3].parse().ok(),
            }
        })
        .collect();
    CpuFacts { arm64: f[0] == "true", hwcap: f[1].parse().unwrap(), hwcap2: f[2].parse().unwrap(), cores }
}

#[test]
fn rust_decides_the_devices_as_kotlin_does() {
    golden("device-in.txt", "device.tsv", |line| {
        let profile = Profile::of(&facts(line));
        assert_eq!(Profile::decode(&profile.encode()).as_ref(), Some(&profile), "{line}");
        profile.encode().replace('\n', " ")
    });
}

#[test]
fn rust_reads_stored_profiles_as_kotlin_does() {
    golden("device-stored-in.txt", "device-stored.tsv", |line| {
        Profile::decode(&line.replace(' ', "\n")).map_or("null".into(), |p| p.encode().replace('\n', " "))
    });
}

struct Disk<'a>(&'a mut BTreeMap<String, String>, bool);

impl ProfileStore for Disk<'_> {
    fn read(&self) -> HashMap<String, String> {
        self.0.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }
    fn write(&mut self, values: &[(&str, Option<String>)]) -> bool {
        if !self.1 {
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

/// Per core id, cycled: `P`/`E`/`F` its self-test, `X` pinning to it refused, `D` the process dying in it.
struct Checks<'a>(&'a [u8], Vec<i64>);

impl Checks<'_> {
    fn at(&self, cpu: u32) -> u8 {
        self.0[cpu as usize % self.0.len()]
    }
}

impl SdotChecks for Checks<'_> {
    fn set(&mut self, mask: u64) -> i32 {
        self.1.push(mask as i64);
        if mask.count_ones() == 1 && self.at(mask.trailing_zeros()) == b'X' { -1 } else { 0 }
    }
    // Kotlin's `Affinity.release`
    fn release(&mut self, mask: u64) {
        if self.set(mask) < 0 {
            self.set(u64::MAX);
        }
    }
    fn sdot_self_test(&mut self, cpu: u32) -> SdotResult {
        match self.at(cpu) {
            b'P' => SdotResult::Passed,
            b'E' => SdotResult::Elsewhere,
            b'D' => std::panic::panic_any("died"),
            _ => SdotResult::Failed,
        }
    }
}

// scene/tests/common's quiet, copied here and in host/tests/key_router.rs (other crates, with no test crate in common):
// a change to one goes to the others.
thread_local!(static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

// One hook for the whole binary, silent only on a thread inside `quiet`: a global silent hook would hide the other
// tests' failures, and tests swapping it in parallel could put another's silent one back as "the original".
fn quiet<T>(f: impl FnOnce() -> T) -> T {
    static HOOK: std::sync::Once = std::sync::Once::new();
    HOOK.call_once(|| {
        let loud = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                loud(info)
            }
        }));
    });
    let was = QUIET.replace(true);
    let r = f();
    QUIET.set(was);
    r
}

fn dump(disk: &BTreeMap<String, String>) -> String {
    disk.iter().map(|(k, v)| format!("{k}={}", v.replace('\n', " "))).collect::<Vec<_>>().join(";")
}

#[test]
fn rust_loads_and_tries_as_kotlin_does() {
    golden("device-load-in.txt", "device-load.tsv", |line| {
        let (cpu, steps) = line.split_once('\t').unwrap();
        let mut disk = BTreeMap::new();
        let out: Vec<String> = steps
            .split(' ')
            .map(|step| {
                match step {
                    "!bad" => {
                        disk.insert(device::PROFILE.to_string(), "version=1".to_string());
                        return dump(&disk);
                    }
                    "!nokey" => {
                        disk.remove(device::KEY);
                        return dump(&disk);
                    }
                    _ => {}
                }
                let p: Vec<&str> = step.split(':').collect();
                let mut checks = Checks(p[3].as_bytes(), vec![]);
                // the checks' deliberate "died" alone is silent
                let profile = quiet(|| {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let mut store = Disk(&mut disk, p[2] == "w");
                        let checks = if p[3] == "-" { None } else { Some(&mut checks as &mut dyn SdotChecks) };
                        device::load(&mut store, p[0], p[1], &|| facts(cpu), checks).encode().replace('\n', " ")
                    }))
                })
                .unwrap_or_else(|_| "died".into());
                // a real death runs no `finally`: no release to compare
                let masks: Vec<String> =
                    if profile == "died" { vec![] } else { checks.1.iter().map(i64::to_string).collect() };
                format!("{profile}|{}|{}", masks.join(","), dump(&disk))
            })
            .collect();
        out.join("\t")
    });
}
