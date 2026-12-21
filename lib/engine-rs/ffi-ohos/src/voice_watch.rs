//! A talk measured for the voice settings page, where a user with a slow phone screenshots it: what the time after the
//! lift went to, each decode's time against what its threads had of the CPU, the cores and clocks it ran at, and what the
//! system says the process may have. Numbers alone. Nothing runs beside a talk: a decode is measured by a few small
//! reads before and after it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::read_to_string;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Instant;

use youmo_voice::run::Engine;

const UNREAD: &str = "读不到";

/// The talks' clock, in ms.
pub fn clock() -> f64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// What the talk's thread computes or waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vad,
    Decode,
    Tagger,
    /// The language's questions, waiting on the keyboard's thread.
    Ask,
}

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub stage: Stage,
    pub from: f64,
    pub to: f64,
}

/// One decode: its wall time, and the CPU its own thread and the process's others had of it.
#[derive(Clone, Debug, Default)]
pub struct Decode {
    pub from: f64,
    pub to: f64,
    pub own: Option<f64>,
    pub others: Option<f64>,
    /// Runnable but given no core: its own thread's time, the helpers' together.
    pub queued: Option<(f64, f64)>,
    pub faults: i64,
    /// The core its own thread ended on and that core's clock then in MHz, 0 unread; the helpers' cores.
    pub core: Option<(usize, i64)>,
    pub helper_cores: Vec<usize>,
}

impl Decode {
    pub fn ms(&self) -> f64 {
        self.to - self.from
    }
}

#[derive(Default)]
struct Notes {
    spans: Vec<Span>,
    decodes: Vec<Decode>,
}

thread_local! {
    static NOTES: RefCell<Notes> = RefCell::default();
}

/// [f] as one of the talk's stages.
pub fn timed<R>(stage: Stage, f: impl FnOnce() -> R) -> R {
    let from = clock();
    let made = f();
    NOTES.with_borrow_mut(|n| n.spans.push(Span { stage, from, to: clock() }));
    made
}

/// [f] as one decode, kept for [take_decodes] on the same thread.
pub fn decoding<R>(f: impl FnOnce() -> R) -> R {
    let helpers = HELPERS.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let before = os::Seen::now(&helpers);
    let from = clock();
    let made = f();
    let to = clock();
    let d = os::Seen::now(&helpers).since(&before, from, to, &helpers);
    NOTES.with_borrow_mut(|n| n.decodes.push(d));
    made
}

/// This thread's decodes since the last take.
pub fn take_decodes() -> Vec<Decode> {
    NOTES.with_borrow_mut(|n| std::mem::take(&mut n.decodes))
}

fn take_spans() -> Vec<Span> {
    NOTES.with_borrow_mut(|n| std::mem::take(&mut n.spans))
}

static HELPERS: Mutex<Vec<i32>> = Mutex::new(Vec::new());

/// [load] makes a recognizer of [threads]: those that appear meanwhile are its helpers.
pub fn loading<R>(threads: i32, load: impl FnOnce() -> R) -> R {
    let before = os::threads();
    let made = load();
    *HELPERS.lock().unwrap_or_else(|p| p.into_inner()) = helpers_of(threads, &before, os::threads());
    made
}

// of the threads there [after], a recognizer's helpers: none for one thread alone, beside which only others' start (the
// microphone's)
fn helpers_of(threads: i32, before: &[i32], mut after: Vec<i32>) -> Vec<i32> {
    after.retain(|t| threads > 1 && !before.contains(t));
    after
}

/// How a talk came by its models.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Models {
    Kept,
    /// Read for this talk, from and to.
    Loading(f64, Option<f64>),
}

/// One talk, noted as it goes by its own thread.
pub struct Watch {
    engine: Engine,
    models: Models,
    lift: Option<f64>,
    mic_closed: Option<f64>,
    text: Option<f64>,
    heard: usize,
    // the samples whose decode was done by then
    fed: Vec<(f64, usize)>,
    heard_at_lift: usize,
    fun: Vec<Decode>,
}

impl Watch {
    pub fn new(engine: Engine, kept: bool) -> Self {
        // left by a talk that panicked on a thread of this one's number
        let _ = (take_spans(), take_decodes());
        Watch {
            engine,
            models: if kept { Models::Kept } else { Models::Loading(clock(), None) },
            lift: None,
            mic_closed: None,
            text: None,
            heard: 0,
            fed: Vec::new(),
            heard_at_lift: 0,
            fun: Vec::new(),
        }
    }

    pub fn loaded(&mut self) {
        if let Models::Loading(_, to @ None) = &mut self.models {
            *to = Some(clock());
        }
    }

    pub fn heard(&mut self, samples: usize) {
        self.heard += samples;
    }

    pub fn fed(&mut self, samples: usize) {
        let all = self.fed.last().map_or(0, |f| f.1) + samples;
        self.fed.push((clock(), all));
    }

    pub fn funs(&mut self, calls: Vec<Decode>) {
        self.fun.extend(calls);
    }

    /// Let go, or tapped to end, at [at]: what the microphone gave before is in already, the talk reading in order.
    pub fn lifted(&mut self, at: f64) {
        if self.lift.is_none() {
            self.lift = Some(at);
            self.heard_at_lift = self.heard;
        }
    }

    pub fn mic_closed(&mut self) {
        self.mic_closed.get_or_insert_with(clock);
    }

    pub fn typed(&mut self) {
        if self.lift.is_some() {
            self.text.get_or_insert_with(clock);
        }
    }

    /// The talk over: what it took, on its own thread.
    pub fn over(self) -> Talked {
        let spans = take_spans();
        let mut decodes = take_decodes();
        decodes.extend(self.fun.iter().cloned());
        let end = self.text.unwrap_or_else(clock);
        let after = self.lift.map(|lift| self.after(lift, end, &spans));
        let asks = spans.iter().filter(|s| s.stage == Stage::Ask && self.lift.is_some_and(|l| s.to > l));
        let asks = asks.fold((0, 0.0), |(n, most): (usize, f64), s| (n + 1, most.max(s.to - s.from)));
        let undecoded = self.lift.filter(|_| self.engine == Engine::Base).map(|l| {
            let done = self.fed.iter().rev().find(|f| f.0 <= l).map_or(0, |f| f.1);
            self.heard_at_lift.saturating_sub(done)
        });
        Talked { engine: self.engine, models: self.models, after, asks, undecoded, decodes, limits: Limits::read() }
    }

    // each moment from the lift to the text given to what the talk's thread did then, and one it stood idle to what it
    // must have been waiting for
    fn after(&self, lift: f64, end: f64, spans: &[Span]) -> After {
        let load = match self.models {
            Models::Loading(from, to) => Some((from, to.unwrap_or(end))),
            Models::Kept => None,
        };
        let mic = self.mic_closed.unwrap_or(end);
        let mut cuts = vec![lift, end, mic];
        cuts.extend(spans.iter().flat_map(|s| [s.from, s.to]));
        cuts.extend(self.fun.iter().flat_map(|d| [d.from, d.to]));
        cuts.extend(load.iter().flat_map(|l| [l.0, l.1]));
        cuts.retain(|c| (lift..=end).contains(c));
        cuts.sort_by(f64::total_cmp);
        let mut a = After { all: (end - lift).max(0.0), ..After::default() };
        for w in cuts.windows(2) {
            let (ms, mid) = (w[1] - w[0], (w[0] + w[1]) / 2.0);
            if ms <= 0.0 {
                continue;
            }
            let within = |from: f64, to: f64| from <= mid && mid < to;
            *match spans.iter().find(|s| within(s.from, s.to)).map(|s| s.stage) {
                Some(Stage::Vad) => &mut a.vad,
                Some(Stage::Decode) => &mut a.decode,
                Some(Stage::Tagger) => &mut a.tagger,
                Some(Stage::Ask) => &mut a.ask,
                None if load.is_some_and(|(from, to)| within(from, to)) => &mut a.load,
                None if self.fun.iter().any(|d| within(d.from, d.to)) => &mut a.decode,
                None if mid < mic => &mut a.tail,
                None => &mut a.other,
            } += ms;
        }
        a
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct After {
    all: f64,
    tail: f64,
    load: f64,
    decode: f64,
    tagger: f64,
    ask: f64,
    vad: f64,
    other: f64,
}

/// What the system says the process may have, empty where it does not.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    pub cgroup: String,
    pub quota: String,
    pub uclamp: String,
}

impl Limits {
    fn read() -> Limits {
        Limits::of(&|path| read_to_string(path).ok())
    }

    fn of(read: &dyn Fn(&str) -> Option<String>) -> Limits {
        let groups = read("/proc/self/cgroup").unwrap_or_default();
        // "4:cpu,cpuacct:/background" under v1, "0::/x" under v2
        let of = |name: &str| {
            groups.lines().find_map(|l| {
                let (_, rest) = l.split_once(':')?;
                let (kinds, path) = rest.split_once(':')?;
                kinds.split(',').any(|k| k == name).then(|| path.trim_end_matches('/').to_string())
            })
        };
        let (cpu, unified) = (of("cpu"), of(""));
        let dirs: Vec<String> = [("/dev/cpuctl", &cpu), ("/sys/fs/cgroup/cpu", &cpu), ("/sys/fs/cgroup", &unified)]
            .into_iter()
            .filter_map(|(root, path)| path.as_ref().map(|p| format!("{root}{p}")))
            .collect();
        let one = |file: &str| dirs.iter().find_map(|d| read(&format!("{d}/{file}"))).map(|s| s.trim().to_string());
        let quota = one("cpu.max").or_else(|| {
            let (quota, period) = (one("cpu.cfs_quota_us")?, one("cpu.cfs_period_us").unwrap_or_default());
            Some(format!("{quota} {period}"))
        });
        let uclamp = one("cpu.uclamp.max").map(|most| format!("{}~{most}", one("cpu.uclamp.min").unwrap_or_default()));
        let shown = |kind: &str| of(kind).map(|p| format!("{kind}:{}", if p.is_empty() { "/" } else { &p }));
        let mut cgroup: Vec<String> = ["cpu", "cpuset"].iter().filter_map(|k| shown(k)).collect();
        if cgroup.is_empty() {
            cgroup.extend(unified.map(|p| if p.is_empty() { "/".into() } else { p }));
        }
        Limits {
            cgroup: cgroup.join(" "),
            quota: quota.map(|q| quota_said(&q)).unwrap_or_default(),
            uclamp: uclamp.unwrap_or_default(),
        }
    }
}

// "50000 100000" as half a core; "max 100000" and "-1 100000" as none
fn quota_said(q: &str) -> String {
    let mut words = q.split_whitespace().map(|w| w.parse::<f64>().ok());
    match (words.next().flatten(), words.next().flatten()) {
        (Some(most), Some(period)) if most >= 0.0 && period > 0.0 => format!("{:.1} 个核", most / period),
        _ => "不限".into(),
    }
}

/// A talk's numbers, for [Talked::said] once the text's time on the keyboard's thread is known.
#[derive(Clone, Debug)]
pub struct Talked {
    engine: Engine,
    models: Models,
    after: Option<After>,
    asks: (usize, f64),
    undecoded: Option<usize>,
    pub decodes: Vec<Decode>,
    limits: Limits,
}

fn s(ms: f64) -> String {
    format!("{:.1}", ms.max(0.0) / 1000.0)
}

fn s2(ms: f64) -> String {
    format!("{:.2}", ms.max(0.0) / 1000.0)
}

/// The middle one, of an even count the upper.
pub fn median(of: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut v: Vec<f64> = of.into_iter().collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// The decodes' own thread on a core, and the others' cores' worth, as shares of their time; none where unread.
pub fn shares(decodes: &[Decode]) -> Option<(f64, f64)> {
    let wall: f64 = decodes.iter().map(Decode::ms).sum();
    let own: Option<f64> = decodes.iter().map(|d| d.own).sum();
    let others: Option<f64> = decodes.iter().map(|d| d.others).sum();
    (wall > 0.0).then_some(())?;
    Some((own? / wall, others? / wall))
}

// "14×3 3" with each core's clocks: the decodes' own thread's, the most used first
fn own_cores(decodes: &[Decode]) -> String {
    let mut by: BTreeMap<usize, (usize, i64, i64)> = BTreeMap::new();
    for (core, mhz) in decodes.iter().filter_map(|d| d.core) {
        let c = by.entry(core).or_insert((0, i64::MAX, 0));
        *c = (c.0 + 1, if mhz > 0 { c.1.min(mhz) } else { c.1 }, c.2.max(mhz));
    }
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|(_, c)| std::cmp::Reverse(c.0));
    let shown: Vec<String> = by
        .iter()
        .take(5)
        .map(|(core, (times, low, high))| match (*low, *high) {
            (_, 0) => format!("{core}×{times}"),
            (l, h) if l == h => format!("{core}×{times}（{h} MHz）"),
            (l, h) => format!("{core}×{times}（{l}~{h} MHz）"),
        })
        .collect();
    if shown.is_empty() { UNREAD.into() } else { shown.join(" ") }
}

fn or_unread(s: &str) -> &str {
    if s.is_empty() { UNREAD } else { s }
}

impl Talked {
    /// The page's lines under the talk's own; [to_text]: the lift to the text in the field as ArkTS has it, below 0 none.
    pub fn said(&self, to_text: f64) -> String {
        let fun = self.engine == Engine::Fun;
        let mut lines = vec![match self.models {
            Models::Kept => "模型：上次留着的，没重新装".to_string(),
            Models::Loading(from, Some(to)) => format!("模型：这次现装，{} s", s(to - from)),
            Models::Loading(_, None) => "模型：这次现装，说完还没装好".to_string(),
        }];
        let each = if fun { "次" } else { "块" };
        lines.push(match median(self.decodes.iter().map(Decode::ms)) {
            None => "解码：一次也没有".into(),
            Some(m) => {
                let most = self.decodes.iter().map(Decode::ms).fold(0.0, f64::max);
                let left = self
                    .undecoded
                    .map(|u| format!("；松手时压着 {} s 的音没解", s(u as f64 / 16.0)))
                    .unwrap_or_default();
                format!("解码：{} {each}，每{each}中位 {} s、最长 {} s{left}", self.decodes.len(), s2(m), s2(most))
            }
        });
        if let Some(a) = &self.after {
            let (n, longest) = self.asks;
            let asks = if n > 0 { format!("（{n} 次，最久 {}）", s2(longest)) } else { String::new() };
            let field = if to_text >= 0.0 { format!(" · 上屏 {}", s2(to_text - a.all)) } else { String::new() };
            lines.push(format!(
                "松手后（秒）：收尾录音 {} · 等模型 {} · 解码 {} · 标点 {} · 问词 {}{asks} · 断句 {} · 其他 {}{field}",
                s2(a.tail),
                s2(a.load),
                s2(a.decode),
                s2(a.tagger),
                s2(a.ask),
                s2(a.vad),
                s2(a.other)
            ));
        }
        if !self.decodes.is_empty() {
            let wall: f64 = self.decodes.iter().map(Decode::ms).sum();
            let cpu = match shares(&self.decodes) {
                Some((own, others)) => format!("主线程占 CPU {:.0}%、帮手共 {others:.1} 个核", own * 100.0),
                None => format!("CPU 时间{UNREAD}"),
            };
            let queued: Option<Vec<(f64, f64)>> = self.decodes.iter().map(|d| d.queued).collect();
            let queued = match queued {
                Some(q) => {
                    let (own, helpers) = q.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
                    format!("排队等核 主 {:.0}% 帮手 {:.0}%", 100.0 * own / wall, 100.0 * helpers / wall)
                }
                None => format!("排队{UNREAD}"),
            };
            let faults: i64 = self.decodes.iter().map(|d| d.faults).sum();
            lines.push(format!("解码时：{cpu} · {queued} · 从存储重读 {faults} 次"));
            let mut helpers: Vec<usize> = self.decodes.iter().flat_map(|d| d.helper_cores.iter().copied()).collect();
            helpers.sort_unstable();
            helpers.dedup();
            let helpers: Vec<String> = helpers.iter().map(usize::to_string).collect();
            let clocks = if self.decodes.iter().any(|d| d.core.is_some_and(|c| c.1 > 0)) {
                String::new()
            } else {
                format!("，当时主频{UNREAD}")
            };
            let helpers = if helpers.is_empty() { String::new() } else { format!(" · 帮手 {}", helpers.join(",")) };
            lines.push(format!("在哪个核：主线程 {}{clocks}{helpers}", own_cores(&self.decodes)));
        }
        let l = &self.limits;
        lines.push(format!(
            "系统限制：分组 {} · CPU 配额 {} · uclamp {}",
            or_unread(&l.cgroup),
            or_unread(&l.quota),
            or_unread(&l.uclamp)
        ));
        lines.join("\n")
    }
}

/// Plain work on several threads at once, this one and others it makes, as a recognizer's helpers are: what the cores
/// give, apart from any model.
#[derive(Clone, Copy, Debug, Default)]
pub struct Plain {
    /// The slowest thread's speed: the additions it did one after another, a clock cycle each, over its wall time.
    pub mhz: f64,
    /// A small piece each, then all waiting for the slowest, as a decode goes: µs a round.
    pub round_us: f64,
    /// From telling helpers asleep of work till every one is at it: µs, 0 with none.
    pub wake_us: f64,
}

// about a tenth of a second at 2.5 GHz; and a twentieth of a millisecond, a step of a decode
const ADDS: u64 = 250_000_000;
const PIECE: u64 = 125_000;
const ROUNDS: usize = 1000;
const WAKES: usize = 100;
// however slow the phone, each part's time
const PLAIN_MS: f64 = 1000.0;

/// [begin] is each helper's first act. [stopped]: cut short, its numbers no one's, as a talk wants the cores.
pub fn plain(threads: usize, begin: fn(), stopped: &dyn Fn() -> bool) -> Plain {
    let helpers = threads.max(1) - 1;
    let team = Team { all: AtomicUsize::new(helpers + 1), last: AtomicUsize::new(usize::MAX), ..Team::default() };
    let run = || {
        team.meet();
        let from = clock();
        std::hint::black_box(adds(ADDS));
        ADDS as f64 / (clock() - from) / 1000.0
    };
    std::thread::scope(|s| {
        let others: Vec<_> = (0..helpers)
            .map_while(|_| {
                let helper = || {
                    begin();
                    let mhz = run();
                    team.follow();
                    team.answer();
                    mhz
                };
                let made = std::thread::Builder::new().spawn_scoped(s, helper);
                made.inspect_err(|e| crate::voice_log(&format!("speed: a helper: {e}"))).ok()
            })
            .collect();
        // a thread the system refused is not waited for: those here already would spin for it for ever
        let helpers = others.len();
        team.all.store(helpers + 1, Ordering::Release);
        let own = run();
        let round_us = team.lead(stopped);
        let wake_us = team.wake(helpers, stopped);
        let mhz = others.into_iter().filter_map(|t| t.join().ok()).fold(own, f64::min);
        Plain { mhz, round_us, wake_us }
    })
}

#[derive(Default)]
struct Team {
    all: AtomicUsize,
    here: AtomicUsize,
    met: AtomicUsize,
    // the round they stop after: told by its number, as one slow to leave a meeting would read a flag a round early
    last: AtomicUsize,
    told: Mutex<usize>,
    news: Condvar,
    begun: AtomicUsize,
}

impl Team {
    // spinning, as ggml's threads and onnxruntime's wait for each other
    fn meet(&self) {
        let met = self.met.load(Ordering::Acquire);
        if self.here.fetch_add(1, Ordering::AcqRel) + 1 == self.all.load(Ordering::Acquire) {
            self.here.store(0, Ordering::Relaxed);
            self.met.store(met + 1, Ordering::Release);
        } else {
            while self.met.load(Ordering::Acquire) == met {
                std::hint::spin_loop();
            }
        }
    }

    fn lead(&self, stopped: &dyn Fn() -> bool) -> f64 {
        let from = clock();
        for n in 1.. {
            std::hint::black_box(adds(PIECE));
            if n == ROUNDS || clock() - from > PLAIN_MS || stopped() {
                self.last.store(n, Ordering::Release);
            }
            self.meet();
            if self.last.load(Ordering::Acquire) == n {
                return (clock() - from) * 1000.0 / n as f64;
            }
        }
        0.0
    }

    fn follow(&self) {
        for n in 1.. {
            std::hint::black_box(adds(PIECE));
            self.meet();
            if self.last.load(Ordering::Acquire) == n {
                return;
            }
        }
    }

    fn tell(&self, what: usize) {
        *self.told.lock().unwrap_or_else(|p| p.into_inner()) = what;
        self.news.notify_all();
    }

    fn wake(&self, helpers: usize, stopped: &dyn Fn() -> bool) -> f64 {
        let (from, mut waited, mut n) = (clock(), 0.0, 0);
        while helpers > 0 && n < WAKES && clock() - from < PLAIN_MS && !stopped() {
            // till they are asleep
            std::hint::black_box(adds(10 * PIECE));
            n += 1;
            let at = clock();
            self.tell(n);
            while self.begun.load(Ordering::Acquire) < helpers {
                std::hint::spin_loop();
            }
            waited += clock() - at;
            self.begun.store(0, Ordering::Release);
        }
        self.tell(usize::MAX);
        waited * 1000.0 / n.max(1) as f64
    }

    fn answer(&self) {
        let mut seen = 0;
        loop {
            let mut told = self.told.lock().unwrap_or_else(|p| p.into_inner());
            while *told == seen {
                told = self.news.wait(told).unwrap_or_else(|p| p.into_inner());
            }
            seen = *told;
            drop(told);
            if seen == usize::MAX {
                return;
            }
            self.begun.fetch_add(1, Ordering::AcqRel);
        }
    }
}

// [n] additions each waiting for the one before: a cycle apiece on any core
#[cfg(target_arch = "aarch64")]
fn adds(n: u64) -> u64 {
    let mut x = 1u64;
    // SAFETY: registers alone
    unsafe {
        std::arch::asm!(
            "2:",
            ".rept 50",
            "add {x}, {x}, {y}",
            ".endr",
            "subs {n}, {n}, #1",
            "b.ne 2b",
            x = inout(reg) x,
            y = in(reg) 3u64,
            n = inout(reg) (n / 50).max(1) => _,
            options(nomem, nostack)
        );
    }
    x
}

#[cfg(not(target_arch = "aarch64"))]
fn adds(n: u64) -> u64 {
    (0..n).fold(1u64, |x, _| std::hint::black_box(x.wrapping_add(3)))
}

/// GB read a second by one thread out of memory too large for any cache.
pub fn memory() -> f64 {
    let words = vec![1u64; 8 << 20];
    let from = Instant::now();
    let mut sum = 0u64;
    for _ in 0..4 {
        sum = sum.wrapping_add(std::hint::black_box(&words[..]).iter().fold(0, |a, b| a.wrapping_add(*b)));
    }
    std::hint::black_box(sum);
    (words.len() * 8 * 4) as f64 / from.elapsed().as_secs_f64() / 1e9
}

/// What the kernel tells of threads; nothing off Linux, the tests' host.
mod os {
    use super::Decode;

    /// The calling thread's and the process's CPU time in ms, the threads' waits for a core, the process's major faults.
    pub struct Seen {
        own: Option<f64>,
        all: Option<f64>,
        queued: Option<(f64, f64)>,
        faults: i64,
    }

    impl Seen {
        pub fn now(helpers: &[i32]) -> Seen {
            let wait = |tid: i32| {
                let read = std::fs::read_to_string(format!("/proc/self/task/{tid}/schedstat")).ok()?;
                read.split_whitespace().nth(1)?.parse::<f64>().ok().map(|ns| ns / 1e6)
            };
            let queued = wait(own_id()).map(|own| (own, helpers.iter().filter_map(|t| wait(*t)).sum()));
            Seen { own: own_cpu(), all: process_cpu(), queued, faults: major_faults() }
        }

        pub fn since(self, before: &Seen, from: f64, to: f64, helpers: &[i32]) -> Decode {
            let less = |a: Option<f64>, b: Option<f64>| a.zip(b).map(|(a, b)| (a - b).max(0.0));
            let own = less(self.own, before.own);
            let others = less(less(self.all, before.all), own);
            let queued = self.queued.zip(before.queued).map(|(a, b)| ((a.0 - b.0).max(0.0), (a.1 - b.1).max(0.0)));
            let core = core_of(own_id()).map(|c| (c, clock_of(c)));
            let helper_cores = helpers.iter().filter_map(|t| core_of(*t)).collect();
            Decode { from, to, own, others, queued, faults: self.faults - before.faults, core, helper_cores }
        }
    }

    // stat's 39th field, after a name that may hold spaces
    pub(super) fn last_core(stat: &str) -> Option<usize> {
        stat.rsplit_once(')')?.1.split_whitespace().nth(36)?.parse().ok()
    }

    fn core_of(tid: i32) -> Option<usize> {
        last_core(&std::fs::read_to_string(format!("/proc/self/task/{tid}/stat")).ok()?)
    }

    fn clock_of(core: usize) -> i64 {
        let path = format!("/sys/devices/system/cpu/cpu{core}/cpufreq/scaling_cur_freq");
        std::fs::read_to_string(path).ok().and_then(|f| f.trim().parse::<i64>().ok()).unwrap_or(0) / 1000
    }

    pub fn threads() -> Vec<i32> {
        let Ok(dir) = std::fs::read_dir("/proc/self/task") else { return Vec::new() };
        dir.flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect()
    }

    #[cfg(target_os = "linux")]
    mod sys {
        use std::ffi::{c_int, c_long};

        unsafe extern "C" {
            fn gettid() -> c_int;
            fn clock_gettime(clock: c_int, to: *mut [c_long; 2]) -> c_int;
            fn getrusage(who: c_int, to: *mut [c_long; 36]) -> c_int;
        }

        pub fn own_id() -> i32 {
            // SAFETY: asks the calling thread's number
            unsafe { gettid() }
        }

        pub fn cpu(clock: c_int) -> Option<f64> {
            let mut t = [0; 2];
            // SAFETY: a timespec is two longs on every 64-bit Linux
            (unsafe { clock_gettime(clock, &mut t) } == 0).then(|| t[0] as f64 * 1e3 + t[1] as f64 / 1e6)
        }

        pub fn major_faults() -> i64 {
            let mut r = [0; 36];
            // SAFETY: room for musl's rusage, the longer; ru_majflt is the sixth long after two timevals
            if unsafe { getrusage(0, &mut r) } == 0 { r[9] } else { 0 }
        }
    }

    #[cfg(target_os = "linux")]
    use sys::{major_faults, own_id};

    #[cfg(target_os = "linux")]
    pub fn own_cpu() -> Option<f64> {
        sys::cpu(3)
    }

    #[cfg(target_os = "linux")]
    fn process_cpu() -> Option<f64> {
        sys::cpu(2)
    }

    #[cfg(not(target_os = "linux"))]
    fn own_id() -> i32 {
        0
    }

    #[cfg(not(target_os = "linux"))]
    pub fn own_cpu() -> Option<f64> {
        None
    }

    #[cfg(not(target_os = "linux"))]
    fn process_cpu() -> Option<f64> {
        None
    }

    #[cfg(not(target_os = "linux"))]
    fn major_faults() -> i64 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(from: f64, to: f64, own: f64, others: f64, core: usize, mhz: i64) -> Decode {
        Decode {
            from,
            to,
            own: Some(own),
            others: Some(others),
            queued: Some((0.0, 100.0)),
            faults: 2,
            core: Some((core, mhz)),
            helper_cores: vec![5, 0],
        }
    }

    fn watch(engine: Engine, models: Models) -> Watch {
        let mut w = Watch::new(engine, true);
        w.models = models;
        w
    }

    fn span(stage: Stage, from: f64, to: f64) -> Span {
        Span { stage, from, to }
    }

    #[test]
    fn the_time_after_the_lift_goes_to_what_was_done_or_waited_for() {
        let mut w = watch(Engine::Base, Models::Loading(500.0, Some(1200.0)));
        w.mic_closed = Some(1400.0);
        let spans = [
            // under way at the lift: only what is after it counts
            span(Stage::Decode, 900.0, 1100.0),
            span(Stage::Vad, 1300.0, 1310.0),
            span(Stage::Decode, 1410.0, 2000.0),
            span(Stage::Ask, 2000.0, 2050.0),
            span(Stage::Tagger, 2050.0, 2070.0),
            span(Stage::Tagger, 2090.0, 9000.0),
        ];
        let a = w.after(1000.0, 2100.0, &spans);
        let want = After {
            all: 1100.0,
            load: 100.0,
            tail: 100.0 + 90.0,
            vad: 10.0,
            decode: 100.0 + 590.0,
            ask: 50.0,
            tagger: 20.0 + 10.0,
            other: 10.0 + 20.0,
        };
        assert_eq!(a, want);
    }

    #[test]
    fn the_enhanced_engines_calls_are_decoding_while_the_talks_thread_waits() {
        let mut w = watch(Engine::Fun, Models::Kept);
        w.mic_closed = Some(300.0);
        w.funs(vec![decode(200.0, 800.0, 600.0, 900.0, 1, 0)]);
        let a = w.after(0.0, 1000.0, &[span(Stage::Vad, 250.0, 260.0)]);
        assert_eq!((a.tail, a.vad, a.decode, a.other), (200.0, 10.0, 590.0, 200.0));
    }

    #[test]
    fn what_is_undecoded_at_the_lift_is_counted_by_the_lifts_time_not_when_it_is_read() {
        let mut w = Watch::new(Engine::Base, false);
        w.loaded();
        w.heard(32_000);
        w.fed(16_000);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let lift = clock();
        std::thread::sleep(std::time::Duration::from_millis(3));
        // decoded after the finger was up, before the talk read that it was
        w.fed(16_000);
        w.lifted(lift);
        w.heard(48_000);
        let talked = w.over();
        assert_eq!(talked.undecoded, Some(16_000));
        assert!(matches!(talked.models, Models::Loading(_, Some(_))));
    }

    #[test]
    fn a_talks_numbers_read_in_plain_lines() {
        let t = Talked {
            engine: Engine::Base,
            models: Models::Loading(0.0, Some(1234.0)),
            after: Some(After {
                all: 4500.0,
                tail: 300.0,
                load: 400.0,
                decode: 3500.0,
                tagger: 60.0,
                ask: 200.0,
                vad: 10.0,
                other: 30.0,
            }),
            asks: (3, 120.0),
            undecoded: Some(30_720),
            decodes: vec![
                decode(0.0, 1000.0, 980.0, 400.0, 14, 1200),
                decode(1000.0, 3000.0, 1960.0, 800.0, 14, 3100),
                decode(3000.0, 4000.0, 980.0, 400.0, 3, 0),
            ],
            limits: Limits { cgroup: "/".into(), ..Limits::default() },
        };
        assert_eq!(
            t.said(4600.0),
            "模型：这次现装，1.2 s\n\
             解码：3 块，每块中位 1.00 s、最长 2.00 s；松手时压着 1.9 s 的音没解\n\
             松手后（秒）：收尾录音 0.30 · 等模型 0.40 · 解码 3.50 · 标点 0.06 · 问词 0.20（3 次，最久 0.12） · 断句 0.01 · 其他 0.03 · 上屏 0.10\n\
             解码时：主线程占 CPU 98%、帮手共 0.4 个核 · 排队等核 主 0% 帮手 8% · 从存储重读 6 次\n\
             在哪个核：主线程 14×2（1200~3100 MHz） 3×1 · 帮手 0,5\n\
             系统限制：分组 / · CPU 配额 读不到 · uclamp 读不到"
        );
    }

    #[test]
    fn what_cannot_be_read_is_said_so() {
        let t = Talked {
            engine: Engine::Fun,
            models: Models::Kept,
            after: Some(After::default()),
            asks: (0, 0.0),
            undecoded: None,
            decodes: vec![Decode { to: 2000.0, ..Decode::default() }],
            limits: Limits::default(),
        };
        assert_eq!(
            t.said(-1.0),
            "模型：上次留着的，没重新装\n\
             解码：1 次，每次中位 2.00 s、最长 2.00 s\n\
             松手后（秒）：收尾录音 0.00 · 等模型 0.00 · 解码 0.00 · 标点 0.00 · 问词 0.00 · 断句 0.00 · 其他 0.00\n\
             解码时：CPU 时间读不到 · 排队读不到 · 从存储重读 0 次\n\
             在哪个核：主线程 读不到，当时主频读不到\n\
             系统限制：分组 读不到 · CPU 配额 读不到 · uclamp 读不到"
        );
    }

    #[test]
    fn the_processs_limits_are_found_under_either_cgroup() {
        let read = |files: &'static [(&str, &str)]| {
            Limits::of(&move |p| files.iter().find(|f| f.0 == p).map(|f| f.1.to_string()))
        };
        let v1 = read(&[
            ("/proc/self/cgroup", "4:cpuset:/background\n3:cpu,cpuacct:/bg\n1:memory:/\n0::/\n"),
            ("/dev/cpuctl/bg/cpu.cfs_quota_us", "50000\n"),
            ("/dev/cpuctl/bg/cpu.cfs_period_us", "100000\n"),
            ("/dev/cpuctl/bg/cpu.uclamp.max", "40.00\n"),
            ("/dev/cpuctl/bg/cpu.uclamp.min", "0.00\n"),
        ]);
        assert_eq!((v1.cgroup.as_str(), v1.quota.as_str()), ("cpu:/bg cpuset:/background", "0.5 个核"));
        assert_eq!(v1.uclamp, "0.00~40.00");
        let v2 = read(&[("/proc/self/cgroup", "0::/app/ime\n"), ("/sys/fs/cgroup/app/ime/cpu.max", "max 100000\n")]);
        assert_eq!((v2.cgroup.as_str(), v2.quota.as_str(), v2.uclamp.as_str()), ("/app/ime", "不限", ""));
        let root = read(&[("/proc/self/cgroup", "1:memory:/\n0::/\n")]);
        assert_eq!((root.cgroup.as_str(), root.quota.as_str()), ("/", ""));
        assert_eq!(read(&[]).cgroup, "");
        assert_eq!(quota_said("-1 100000"), "不限");
    }

    #[test]
    fn a_threads_core_is_read_past_a_name_with_spaces() {
        let fields: Vec<String> = (4..=52).map(|i| i.to_string()).collect();
        assert_eq!(os::last_core(&format!("77 (a ) b) S {}", fields.join(" "))), Some(39));
        assert_eq!(os::last_core("77 (a"), None);
    }

    #[test]
    fn a_decode_is_kept_for_its_own_thread() {
        take_decodes();
        assert_eq!(decoding(|| 7), 7);
        assert!(std::thread::spawn(|| take_decodes().is_empty()).join().unwrap());
        let d = take_decodes();
        assert_eq!(d.len(), 1);
        assert!(d[0].ms() >= 0.0);
        assert!(take_decodes().is_empty());
    }

    #[test]
    fn helpers_there_already_are_not_left_waiting_for_one_never_made() {
        let team = Team { all: AtomicUsize::new(3), ..Team::default() };
        std::thread::scope(|s| {
            s.spawn(|| team.meet());
            while team.here.load(Ordering::Acquire) == 0 {
                std::thread::yield_now();
            }
            team.all.store(2, Ordering::Release);
            team.meet();
        });
        assert_eq!(1, team.met.load(Ordering::Acquire));
    }

    #[test]
    fn plain_work_runs_on_every_thread_asked() {
        static BEGUN: AtomicUsize = AtomicUsize::new(0);
        let begin = || {
            BEGUN.fetch_add(1, Ordering::SeqCst);
        };
        let one = plain(1, begin, &|| false);
        assert!(one.mhz > 1.0 && one.round_us > 0.0);
        assert_eq!((one.wake_us, BEGUN.load(Ordering::SeqCst)), (0.0, 0));
        let three = plain(3, begin, &|| false);
        assert!(three.mhz > 1.0 && three.round_us > 0.0 && three.wake_us > 0.0);
        assert_eq!(BEGUN.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_recognizer_of_one_thread_has_no_helpers() {
        assert_eq!(helpers_of(2, &[1, 2], vec![1, 3, 2, 4]), [3, 4]);
        assert!(helpers_of(1, &[1, 2], vec![1, 3, 2]).is_empty());
    }

    #[test]
    fn plain_work_stopped_ends_after_a_round() {
        let asked = AtomicUsize::new(0);
        let cut = plain(2, || {}, &|| {
            asked.fetch_add(1, Ordering::SeqCst);
            true
        });
        // the rounds' first, then the wakes': none told
        assert_eq!((asked.load(Ordering::SeqCst), cut.wake_us), (2, 0.0));
    }
}
