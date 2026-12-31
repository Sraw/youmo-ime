//! Whether a pack's models have room: asked before loading, as most allocations in the libraries end the process where
//! there is none.

const MB: u64 = 1 << 20;

/// What a talk with the pack takes at most, its mapped files too, in MB as measured on an M6 and rounded up.
fn takes_mb(enhanced: bool) -> u64 {
    if enhanced { 1_000 } else { 350 }
}

/// The sentence to say where `free` bytes are too few; None: there is room, or it cannot be told.
pub fn short(enhanced: bool, free: Option<u64>) -> Option<String> {
    let (free, takes) = (free? / MB, takes_mb(enhanced));
    let other = if enhanced { "，或者换用基础语音包" } else { "" };
    (free < takes)
        .then(|| format!("内存不够：这个语音包要空着 {takes} MB，现在空着 {free} MB。关掉几个程序再试{other}"))
}

/// Memory the system has to give, that it could take back from file caches included.
#[cfg(windows)]
pub fn free() -> Option<u64> {
    #[repr(C)]
    struct Status {
        length: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_commit: u64,
        avail_commit: u64,
        rest: [u64; 3],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(to: *mut Status) -> i32;
    }
    let mut s =
        Status { length: 64, load: 0, total_phys: 0, avail_phys: 0, total_commit: 0, avail_commit: 0, rest: [0; 3] };
    // an allocation fails by the commit, a talk is slow by the memory
    (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then(|| s.avail_phys.min(s.avail_commit))
}

#[cfg(target_os = "macos")]
pub fn free() -> Option<u64> {
    unsafe extern "C" {
        fn sysctlbyname(
            n: *const std::ffi::c_char,
            to: *mut u64,
            len: *mut usize,
            new: *const u8,
            new_len: usize,
        ) -> i32;
    }
    let read = |name: &std::ffi::CStr| {
        let (mut v, mut len) = (0u64, 8usize);
        (unsafe { sysctlbyname(name.as_ptr(), &mut v, &mut len, std::ptr::null(), 0) } == 0).then_some(v)
    };
    // a percentage, as memory_pressure(1) tells it
    Some(read(c"hw.memsize")? / 100 * read(c"kern.memorystatus_level")?)
}

#[cfg(target_os = "linux")]
pub fn free() -> Option<u64> {
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = all.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?;
    Some(line.trim().strip_suffix(" kB")?.parse::<u64>().ok()? * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_little_is_said_with_both_numbers() {
        assert_eq!(short(true, Some(1_000 * MB)), None);
        assert_eq!(short(true, None), None);
        let said = short(true, Some(1_000 * MB - 1)).unwrap();
        assert!(said.contains("1000 MB") && said.contains("999 MB") && said.contains("基础"), "{said}");
        assert!(!short(false, Some(0)).unwrap().contains("基础"));
    }

    #[test]
    fn this_machine_tells_what_it_has() {
        assert!(free().is_some_and(|f| f > 100 * MB && f < 1 << 45));
    }
}
