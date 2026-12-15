// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The golden files of parity/voice/funtalk* (ime-core's FunTalkParityTest): made-up talks through FunTalk under a fake
//! clock, as ime-core's FunSim runs them: a call costs its time, the script's 32 ms windows heard meanwhile, so a tick
//! due or the release aborts it as on the phone.

use youmo_voice::blocking::Fix;
use youmo_voice::fun::config::FunConfig;
use youmo_voice::fun::talk::{
    FunCall, FunCallKind, FunCtx, FunNotice, FunOut, FunPace, FunResult, FunStep, FunTalk, FunWords,
};
use youmo_voice::fun::timing::{CalibrationState, Tier};
use youmo_voice::jmath::bits64;
use youmo_voice::jtext::{Text, contains};
use youmo_voice::quiet::VoiceQuiet;

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn s(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

const WINDOW_MS: i64 = 32;

struct Words {
    blocked: Text,
    hotwords: bool,
}

impl FunWords for Words {
    fn fix(&mut self, text: &[u16]) -> Fix {
        if !self.blocked.is_empty() && contains(text, &self.blocked) {
            Fix::Redecode(vec![self.blocked.clone()], text.to_vec())
        } else {
            Fix::Clean(text.to_vec())
        }
    }

    fn hotwords(&mut self, heard: &[u16]) -> Vec<Text> {
        if !self.hotwords {
            return Vec::new();
        }
        let mut out = Vec::new();
        if contains(heard, &t("片")) {
            out.push(t("片词"));
        }
        if contains(heard, &t("整")) {
            out.push(t("整词"));
        }
        out
    }
}

struct Sim {
    config: FunConfig,
    talk: FunTalk,
    quiet: VoiceQuiet,
    words: Words,
    probs: Vec<f32>,
    heard: Vec<bool>,
    now: i64,
    release_at: i64,
    released: bool,
    fed: usize,
    aborted: bool,
    prefix_to: i64,
    aborts: i32,
    adpf: bool,
    watch: bool,
    tick_k: f64,
    whole_per_s: f64,
    calls: Vec<String>,
    lives: Vec<String>,
    closed: Vec<String>,
    notices: Vec<String>,
    timing: Option<String>,
}

/// FunSim.mac: a Mac's tick by part length, straight between and beyond.
fn mac(seconds: f64) -> f64 {
    let xs = [0.0, 1.0, 2.0, 4.0, 6.0, 8.0];
    let ys = [20.0, 55.0, 90.0, 157.0, 218.0, 289.0];
    let i = (1..xs.len()).find(|&i| seconds <= xs[i]).unwrap_or(xs.len() - 1);
    ys[i - 1] + (ys[i] - ys[i - 1]) * (seconds - xs[i - 1]) / (xs[i] - xs[i - 1])
}

impl Sim {
    fn window(&self) -> usize {
        (i64::from(self.config.sample_rate) * WINDOW_MS / 1000) as usize
    }

    fn tenths(&self, samples: i64) -> i64 {
        samples * 10 / i64::from(self.config.sample_rate)
    }

    fn windows(seconds: f64) -> usize {
        // Kotlin's Math.round: half up
        (seconds * 1000.0 / WINDOW_MS as f64 + 0.5).floor() as usize
    }

    fn add(&mut self, seconds: f64, prob: f32, voiced: bool) {
        for _ in 0..Self::windows(seconds) {
            self.probs.push(prob);
            self.heard.push(voiced);
        }
    }

    fn ctx_step(&mut self) -> FunStep {
        let mut ctx = FunCtx { now: self.now, quiet: &mut self.quiet, words: &mut self.words };
        self.talk.step(&mut ctx)
    }

    fn collect(&mut self) {
        for out in self.talk.take_out() {
            match out {
                FunOut::Live(x) => self.lives.push(s(&x)),
                FunOut::Closed(x, _) => self.closed.push(s(&x)),
                FunOut::Notice(n) => self.notices.push(
                    match n {
                        FunNotice::Hot => "HOT",
                        FunNotice::Behind => "BEHIND",
                        FunNotice::Stopped => "STOPPED",
                    }
                    .into(),
                ),
                FunOut::Timing(x) => self.timing = Some(x.line()),
            }
        }
    }

    fn run(&mut self) {
        let script_ms = self.probs.len() as i64 * WINDOW_MS;
        if self.release_at < 0 {
            self.release_at = script_ms;
        }
        loop {
            self.feed();
            let step = self.ctx_step();
            self.collect();
            match step {
                FunStep::Done => return,
                FunStep::Idle => {
                    let next = if self.fed < self.probs.len() { (self.fed as i64 + 1) * WINDOW_MS } else { i64::MAX };
                    self.now = next.min(if self.released { i64::MAX } else { self.release_at });
                    assert_ne!(self.now, i64::MAX, "idle with nothing to come");
                }
                FunStep::Call(call) => self.call(call),
            }
        }
    }

    fn feed(&mut self) {
        let window = self.window();
        while self.fed < self.probs.len() && (self.fed as i64 + 1) * WINDOW_MS <= self.now && !self.released {
            let samples: Vec<f32> = (0..window).map(|i| (self.fed * window + i) as f32).collect();
            let speech = self.heard[self.fed] && self.probs[self.fed] >= self.config.threshold;
            self.quiet.window(&samples, Some(speech));
            self.talk.heard(&samples, self.probs[self.fed], self.now);
            self.fed += 1;
        }
        if !self.released && self.now >= self.release_at {
            self.released = true;
            self.talk.release(self.now);
        }
        if self.released && self.watch {
            self.talk.overdue(self.now);
        }
        if self.talk.take_abort() {
            self.aborted = true;
        }
        self.collect();
    }

    fn spend(&mut self, ms: i64) -> bool {
        let end = self.now + ms;
        let mut cut = self.aborted;
        while !cut && self.now < end {
            let next_window = (self.now / WINDOW_MS + 1) * WINDOW_MS;
            self.now = end.min(next_window);
            self.feed();
            cut = self.aborted;
        }
        if cut {
            self.aborts += 1;
        }
        !cut
    }

    fn call(&mut self, call: FunCall) {
        // as the runtime: an abort meant for the call before holds no more
        self.aborted = false;
        if call.part_end_first {
            self.prefix_to = -1;
        }
        let n = call.samples.len() as i64;
        let at = if n == 0 { 0 } else { call.samples[0] as i64 };
        if n > 0 {
            assert_eq!(call.samples[n as usize - 1] as i64, at + n - 1, "audio broken");
        }
        let secs = n as f64 / f64::from(self.config.sample_rate);
        let (kind, ms, prefix_to, prefix) = match &call.kind {
            FunCallKind::Tick { is_final } => {
                (if *is_final { 'P' } else { 't' }, (mac(secs) * self.tick_k) as i64, self.prefix_to, None)
            }
            FunCallKind::Whole => ('W', (self.whole_per_s * secs) as i64, -1, None),
            FunCallKind::Seam { prefix } => ('S', (self.whole_per_s * secs) as i64, -1, Some(s(prefix))),
        };
        let pace = match call.pace {
            FunPace::None => "NONE",
            FunPace::Draft => "DRAFT",
            FunPace::Fast => "FAST",
        };
        let paced = self.adpf && call.pace != FunPace::None;
        let index = self.calls.len();
        let line = |done: bool| {
            format!(
                "{kind}@{}:{at}+{n}={ms},{done},{prefix_to},{},{},{},{},{pace}:{}",
                self.now,
                call.draft.as_ref().map_or("null".into(), |d| s(d)),
                call.banned.iter().map(|b| s(b)).collect::<Vec<_>>().join("/"),
                call.hotwords.iter().map(|b| s(b)).collect::<Vec<_>>().join("/"),
                prefix.clone().unwrap_or("null".into()),
                call.target_ms,
            )
        };
        self.calls.push(line(false));
        let ok = self.spend(ms);
        let result = ok.then(|| {
            self.calls[index] = self.calls[index].replacen(",false,", ",true,", 1);
            if kind == 't' || kind == 'P' {
                self.prefix_to = if kind == 'P' { -1 } else { at + n };
            }
            let han = match kind {
                't' => "听",
                'P' => "片",
                'W' => "整",
                _ => "缝",
            };
            let text = format!(
                "{han}{}-{}|{}",
                self.tenths(at),
                self.tenths(at + n),
                if call.banned.is_empty() { "" } else { "复" }
            );
            FunResult { text: t(&text), ms, hit_cap: false }
        });
        let mut ctx = FunCtx { now: self.now, quiet: &mut self.quiet, words: &mut self.words };
        self.talk.result(result, paced, &mut ctx);
        self.collect();
    }
}

fn hex(d: f64) -> String {
    format!("{:x}", bits64(d))
}

fn run(f: &[&str]) -> Vec<String> {
    let (seam, whole_at) = f[1].split_once(',').unwrap();
    let config = FunConfig {
        seam_pause_ms: seam.parse().unwrap(),
        whole_at_part_end: whole_at == "true",
        ..FunConfig::default()
    };
    let calibration = if f[5] == "none" {
        CalibrationState::NONE
    } else {
        let c: Vec<&str> = f[5].split(',').collect();
        CalibrationState {
            tick_ms0: c[0].parse().unwrap(),
            tick_ms_per_s: c[1].parse().unwrap(),
            whole_ms_per_s: c[2].parse().unwrap(),
            samples: c[3].parse().unwrap(),
        }
    };
    let flags: Vec<bool> = f[8].split(',').map(|b| b == "true").collect();
    let mut sim = Sim {
        talk: FunTalk::new(config.clone(), calibration),
        config,
        quiet: VoiceQuiet::new(),
        words: Words { blocked: t(f[6]), hotwords: f[7] == "on" },
        probs: Vec::new(),
        heard: Vec::new(),
        now: 0,
        release_at: -1,
        released: false,
        fed: 0,
        aborted: false,
        prefix_to: -1,
        aborts: 0,
        adpf: flags[0],
        watch: flags[1],
        tick_k: f[2].parse().unwrap(),
        whole_per_s: f[3].parse().unwrap(),
        calls: Vec::new(),
        lives: Vec::new(),
        closed: Vec::new(),
        notices: Vec::new(),
        timing: None,
    };
    if flags[2] {
        sim.talk.heat(Tier::PartByPart);
    }
    for token in f[0].split(' ') {
        let (c, arg) = token.split_at(1);
        match c {
            "s" => sim.add(arg.parse().unwrap(), 0.9, true),
            "q" => sim.add(arg.parse().unwrap(), 0.05, true),
            "n" => sim.add(arg.parse().unwrap(), 0.9, false),
            _ => {
                for p in arg.split(',') {
                    sim.probs.push(p.parse().unwrap());
                    sim.heard.push(true);
                }
            }
        }
    }
    sim.release_at = f[4].parse().unwrap();
    sim.run();
    let after = sim.talk.calibration_after();
    vec![
        sim.calls.join(" "),
        sim.lives.join("/"),
        sim.closed.join("/"),
        sim.notices.join(","),
        sim.timing.clone().unwrap_or("null".into()),
        format!("{} {} {} {}", hex(after.tick_ms0), hex(after.tick_ms_per_s), hex(after.whole_ms_per_s), after.samples),
        format!("{} {}", sim.aborts, sim.now),
    ]
}

#[test]
fn talks_as_kotlin_has_them() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/voice");
    let input = std::fs::read_to_string(format!("{dir}/funtalk-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/funtalk.tsv")).unwrap();
    for (i, (l, e)) in input.lines().zip(expected.lines()).enumerate() {
        let fields: Vec<&str> = l.split('\t').collect();
        let made = run(&fields);
        let expected: Vec<&str> = e.split('\t').collect();
        assert_eq!(made, expected, "funtalk.tsv line {}: {l}", i + 1);
    }
    assert_eq!(input.lines().count(), expected.lines().count());
}

// on a hot phone a whole block has all the room there is: one that fails rather than being cut waits for the release
// as one aborted twice does, not asked again at once
#[test]
fn a_whole_block_failing_is_not_asked_again_and_again() {
    // the part's end its own call, so each whole call is the block's
    let config = FunConfig { whole_at_part_end: false, ..FunConfig::default() };
    let n = (i64::from(config.sample_rate) * WINDOW_MS / 1000) as usize;
    let mut talk = FunTalk::new(config, CalibrationState::NONE);
    talk.heat(Tier::PartByPart);
    let mut quiet = VoiceQuiet::new();
    let mut words = Words { blocked: Text::new(), hotwords: false };
    let (mut now, mut wholes) = (0, 0);
    // 3 s said, then 5 s of pause
    for i in 0..250 {
        now += WINDOW_MS;
        talk.heard(&vec![0.1; n], if i < 94 { 0.9 } else { 0.05 }, now);
        for _ in 0..10 {
            let mut ctx = FunCtx { now, quiet: &mut quiet, words: &mut words };
            let FunStep::Call(call) = talk.step(&mut ctx) else { break };
            let result = if call.kind == FunCallKind::Whole {
                wholes += 1;
                None
            } else {
                Some(FunResult { text: t("你好"), ms: 10, hit_cap: false })
            };
            talk.result(result, false, &mut ctx);
        }
    }
    assert!((1..=2).contains(&wholes), "{wholes} whole calls");
}
