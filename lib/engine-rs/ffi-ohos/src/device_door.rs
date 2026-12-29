//! The automatic performance level (性能档位 自动) from the CPU's facts, read here as Android's `CpuProbe` reads them; the
//! decision is youmo-settings' (`device::Profile`), Android's `DeviceProfile`.
use std::path::Path;
use youmo_settings::device::{CoreFacts, CpuFacts, Dotprod, Kernel, Level, LevelReason, Profile, midr};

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

/// The phone's memory in bytes as `/proc/meminfo` under [root] has it; none where it does not read.
pub fn memory(root: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(root.join("proc/meminfo")).ok()?;
    let total = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    total.trim().strip_suffix("kB")?.trim().parse::<u64>().ok().map(|kb| kb << 10)
}

/// 本机处理器's line, as Android's `deviceSummary`: 「中档 · 8 核（4 大）· 无 dotprod · 内核 MLAL」, and why it is medium
/// where cores were offline or unread.
pub fn summary(p: &Profile) -> String {
    let level = match p.auto_level {
        Level::Low => "低",
        Level::Medium => "中",
        Level::High => "高",
    };
    let dotprod = if p.dotprod == Dotprod::None { "无 dotprod" } else { "有 dotprod" };
    let kernel = match p.kernel {
        Kernel::Portable => "PORTABLE",
        Kernel::Mlal => "MLAL",
        Kernel::Sdot => "SDOT",
    };
    let cores = match (p.midrs.len(), p.big_mask.count_ones()) {
        (0, _) => " ".into(),
        (n, 0) => format!(" · {n} 核 "),
        (n, big) => format!(" · {n} 核（{big} 大）"),
    };
    let reason = match p.reason {
        LevelReason::Offline => {
            format!(" · 检测时 {} 核离线", p.midrs.iter().filter(|m| m.1.is_none()).count())
        }
        LevelReason::Unread => " · 读不到处理器信息".to_string(),
        _ => String::new(),
    };
    format!("{level}档{cores}· {dotprod} · 内核 {kernel}{reason}")
}

#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi(catch_unwind)]
pub fn device_summary() -> String {
    summary(&Profile::of(&facts(Path::new("/"))))
}

/// [youmo_settings::data_age::stale] of this build's data [releases].
#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi(catch_unwind)]
pub fn data_stale(releases: Vec<String>, built_at: f64, now: f64) -> bool {
    youmo_settings::data_age::stale(releases.iter().map(String::as_str), built_at as i64, now as i64)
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
    fn the_memory_is_meminfos_total() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(memory(dir.path()), None);
        put(dir.path(), "proc/meminfo", "MemTotal:        5876544 kB\nMemFree:          100 kB\n");
        assert_eq!(memory(dir.path()), Some(5_876_544 << 10));
        put(dir.path(), "proc/meminfo", "MemFree:          100 kB\n");
        assert_eq!(memory(dir.path()), None);
    }

    // the words are Android's, each case MainActivity's DeviceSummaryTest has
    // @Uat("ST-199")
    #[test]
    fn the_processors_line_reads_as_androids() {
        let core = |id: u32, midr: Option<u64>, capacity: u64| CoreFacts {
            id,
            midr,
            capacity: Some(capacity),
            max_freq: None,
        };
        let (big, little) = (midr::of(0x41, 1, 0xd0d, 0), midr::of(0x41, 1, 0xd05, 0));
        let of = |hwcap: u64, cores: Vec<CoreFacts>| {
            summary(&Profile::of(&CpuFacts { arm64: true, hwcap, hwcap2: 0, cores }))
        };
        let eight = |midr: &dyn Fn(u32) -> Option<u64>| -> Vec<CoreFacts> {
            (0..8).map(|i| core(i, midr(i), if i < 4 { 400 } else { 1024 })).collect()
        };
        let read = |i: u32| Some(if i < 4 { little } else { big });
        assert_eq!(of(1 << 20, eight(&read)), "高档 · 8 核（4 大）· 有 dotprod · 内核 SDOT");
        assert_eq!(
            of(1 << 20, eight(&|i| read(i).filter(|_| i < 4))),
            "中档 · 8 核（4 大）· 有 dotprod · 内核 SDOT · 检测时 4 核离线"
        );
        assert_eq!(of(0, Vec::new()), "中档 · 无 dotprod · 内核 MLAL · 读不到处理器信息");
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
