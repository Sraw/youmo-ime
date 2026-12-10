//! The automatic performance level (性能档位 自动) from the CPU's facts, read here as Android's `CpuProbe` reads them; the
//! decision is youmo-settings' (`device::Profile`), Android's `DeviceProfile`.
use std::path::Path;
use youmo_settings::device::{CoreFacts, CpuFacts, Level, Profile, midr};

// auxv's keys of the two capability words
const AT_HWCAP: u64 = 16;
const AT_HWCAP2: u64 = 26;

/// The facts under [root] (`/` on a device); what does not read is unknown, as SELinux may deny some.
pub fn facts(root: &Path) -> CpuFacts {
    let read = |p: &str| std::fs::read_to_string(root.join(p)).ok();
    let cpuinfo = midrs_of_cpuinfo(&read("proc/cpuinfo").unwrap_or_default());
    let cores = cpu_list(&read("sys/devices/system/cpu/possible").unwrap_or_default())
        .into_iter()
        .map(|id| {
            let dir = format!("sys/devices/system/cpu/cpu{id}");
            let number = |f: &str| read(&format!("{dir}/{f}")).as_deref().and_then(number);
            CoreFacts {
                id,
                midr: number("regs/identification/midr_el1")
                    .or_else(|| cpuinfo.iter().find(|m| m.0 == id).map(|m| m.1)),
                capacity: number("cpu_capacity"),
                max_freq: number("cpufreq/cpuinfo_max_freq"),
            }
        })
        .collect();
    let auxv = std::fs::read(root.join("proc/self/auxv")).unwrap_or_default();
    let cap = |key: u64| {
        let (pairs, _) = auxv.as_chunks::<16>();
        let word = |b: &[u8]| u64::from_ne_bytes(b.try_into().unwrap_or_default());
        pairs.iter().find(|p| word(&p[..8]) == key).map_or(0, |p| word(&p[8..]))
    };
    CpuFacts { arm64: cfg!(target_arch = "aarch64"), hwcap: cap(AT_HWCAP), hwcap2: cap(AT_HWCAP2), cores }
}

/// `LOW`, `MEDIUM` or `HIGH`: which sentence models run where the setting is 自动.
pub fn auto_level(facts: &CpuFacts) -> &'static str {
    match Profile::of(facts).auto_level {
        Level::Low => "LOW",
        Level::Medium => "MEDIUM",
        Level::High => "HIGH",
    }
}

#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi(catch_unwind)]
pub fn auto_model_level() -> String {
    static LEVEL: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    LEVEL.get_or_init(|| auto_level(&facts(Path::new("/")))).to_string()
}

// CpuFacts.cpuList: `0-3,6`; nothing where any part does not read
fn cpu_list(text: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in text.trim().split(',').filter(|p| !p.trim().is_empty()) {
        let range: Option<Vec<u32>> = part.trim().split('-').map(|n| n.parse().ok()).collect();
        match range.as_deref() {
            Some([one]) => out.push(*one),
            Some([a, b]) => out.extend(*a..=*b),
            _ => return Vec::new(),
        }
    }
    out
}

// CpuFacts.midrsOfCpuinfo: the online cores' MIDRs by `processor`
fn midrs_of_cpuinfo(text: &str) -> Vec<(u32, u64)> {
    let mut midrs = Vec::new();
    let mut cpu: Option<u32> = None;
    let mut fields: Vec<(String, u64)> = Vec::new();
    let mut flush = |cpu: Option<u32>, fields: &[(String, u64)]| {
        let get = |n: &str| fields.iter().find(|f| f.0 == n).map(|f| f.1);
        if let (Some(id), Some(implementer), Some(part)) = (cpu, get("CPU implementer"), get("CPU part")) {
            midrs.push((
                id,
                midr::of(implementer, get("CPU variant").unwrap_or(0), part, get("CPU revision").unwrap_or(0)),
            ));
        }
    };
    for line in text.lines() {
        let (name, value) = line.split_once(':').map_or((line.trim(), ""), |(n, v)| (n.trim(), v.trim()));
        if name == "processor" {
            flush(cpu, &fields);
            fields.clear();
            cpu = value.parse().ok();
        } else if let Some(n) = number(value) {
            fields.push((name.to_string(), n));
        }
    }
    flush(cpu, &fields);
    midrs
}

// CpuFacts.number: `0x51`, `12`
fn number(text: &str) -> Option<u64> {
    let t = text.trim();
    match t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok(),
        None => t.parse().ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(root: &Path, path: &str, text: &str) {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn facts_read_as_androids_probe() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        put(root, "sys/devices/system/cpu/possible", "0-1,3\n");
        put(root, "sys/devices/system/cpu/cpu0/regs/identification/midr_el1", "0x00000000410fd050\n");
        put(root, "sys/devices/system/cpu/cpu0/cpu_capacity", "400\n");
        put(root, "sys/devices/system/cpu/cpu3/cpufreq/cpuinfo_max_freq", "3000000\n");
        put(
            root,
            "proc/cpuinfo",
            "processor\t: 1\nCPU implementer\t: 0x41\nCPU variant\t: 0x1\nCPU part\t: 0xd41\nCPU revision\t: 0\n\nprocessor\t: 3\nCPU implementer\t: 0x41\n",
        );
        let mut auxv = Vec::new();
        for (k, v) in [(AT_HWCAP, 1u64 << 20), (AT_HWCAP2, 0), (0, 0)] {
            auxv.extend(k.to_ne_bytes());
            auxv.extend(v.to_ne_bytes());
        }
        put(root, "proc/self/auxv", "");
        std::fs::write(root.join("proc/self/auxv"), auxv).unwrap();
        let f = facts(root);
        assert_eq!(f.hwcap, 1 << 20);
        let cores: Vec<_> = f.cores.iter().map(|c| (c.id, c.midr, c.capacity, c.max_freq)).collect();
        assert_eq!(
            cores,
            [
                (0, Some(0x410fd050), Some(400), None),
                (1, Some(midr::of(0x41, 1, 0xd41, 0)), None, None),
                (3, None, None, Some(3000000))
            ]
        );
    }

    #[test]
    fn nothing_read_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let f = facts(dir.path());
        assert!(f.cores.is_empty() && f.hwcap == 0);
        assert_eq!(auto_level(&f), auto_level(&CpuFacts { arm64: f.arm64, hwcap: 0, hwcap2: 0, cores: Vec::new() }));
        assert_eq!(cpu_list("0-x"), Vec::<u32>::new());
    }
}
