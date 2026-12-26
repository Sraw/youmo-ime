// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! One talk recognized by Fun-ASR-Nano (`FunTalk`), as steps: the capture hands it audio and odds ([FunTalk::heard]),
//! [FunTalk::step] picks the next job and hands back the call to make, [FunTalk::result] takes what the call gave.
//! One job at a time, first found: a part's end (never dropped, in order), then at the release the blocks chosen,
//! else a tick due, else a whole block that fits before the next tick is due, newest first. A tick due (on a hot
//! phone, a part's end) aborts a whole block; one aborted twice waits for the release. Typed text is never redone.

use super::config::FunConfig;
use super::cutter::{Ended, FunCutter, FunPart};
use super::timing::{CalibrationState, FunCalibration, FunInterval, Tier, release_plan, release_seams};
use super::typed::{self, BlockView, FunClosing, FunHeld, FunTyped};
use crate::blocking::{self, Fix};
use crate::jtext::{Text, among, is_ws, trim_end_by};
use crate::live;
use crate::marks::{self, unseamed};
use crate::quiet::VoiceQuiet;
use std::collections::{HashSet, VecDeque};

/// The blocked phrases and the user's words, as the talk asks them.
pub trait FunWords {
    /// What a result becomes when it holds a phrase the user blocked (`FunBlocked`).
    fn fix(&mut self, text: &[u16]) -> Fix;
    /// The user's words to tell the recognizer of on a whole block, by the text heard of it.
    fn hotwords(&mut self, heard: &[u16]) -> Vec<Text>;
}

/// The status line's sentences, each told at most once a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FunNotice {
    /// The phone is hot: each part's text comes once it ends.
    Hot,
    /// Far behind: the end will be slow.
    Behind,
    /// So far behind the microphone stopped.
    Stopped,
}

/// What the talk tells, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum FunOut {
    Live(Text),
    /// A block's text; held: the next may take its end, so the mark ending it stays.
    Closed {
        text: Text,
        held: bool,
        /// Some of what showed with it is unclosed yet: its held end, the next blocks.
        more: bool,
    },
    Notice(FunNotice),
    Timing(FunTiming),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunPace {
    /// As the system would run it anyway: a hot phone's calls.
    None,
    /// A live tick: slower clocks are welcome while it ends within its time.
    Draft,
    /// Text the user waits for or that types: as fast as the phone can.
    Fast,
}

/// [ms]: how long it took; [hit_cap]: it stopped at its token limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FunResult {
    pub text: Text,
    pub ms: i64,
    pub hit_cap: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FunCallKind {
    /// The current part from its start to now, again; final: the part ended.
    Tick { is_final: bool },
    /// A whole block at once, nothing kept from ticks.
    Whole,
    /// A block with the untyped end of the one before, its audio from that one's start; [prefix] what is typed of it.
    Seam { prefix: Text },
}

/// A call for the platform to make of the recognizer.
#[derive(Clone, Debug, PartialEq)]
pub struct FunCall {
    pub kind: FunCallKind,
    pub samples: Vec<f32>,
    pub draft: Option<Text>,
    pub banned: Vec<Text>,
    pub hotwords: Vec<Text>,
    /// The recognizer drops the prefix its ticks kept, before this call.
    pub part_end_first: bool,
    pub pace: FunPace,
    /// The time a [FunPace::Draft] call may take.
    pub target_ms: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FunStep {
    Call(FunCall),
    /// Nothing to do till more is heard.
    Idle,
    /// The talk is done.
    Done,
}

/// One talk's numbers for `voice timing:`.
#[derive(Clone, Debug, PartialEq)]
pub struct FunTiming {
    pub tier: Tier,
    pub ticks: i32,
    pub part_ends: i32,
    pub wholes: i32,
    pub wholes_dropped: i32,
    pub wholes_aborted: i32,
    pub release_ms: i64,
    pub blocks: i32,
    pub audio_ms: i64,
    pub tick_ms: i64,
    pub part_end_ms: i64,
    pub whole_ms: i64,
    pub interval_min_ms: i64,
    pub interval_max_ms: i64,
    pub backlog_max_ms: i64,
    pub slowed: bool,
    pub given_up: bool,
    pub seams_mid: i32,
    pub seams_last: i32,
    pub seam_downs_mid: i32,
    pub seam_downs_last: i32,
    pub seam_ms: i64,
    pub wholes_at_part_end: i32,
    pub adpf_ticks: i32,
    pub adpf_fast: i32,
    pub tick_target_ms: i64,
    pub ticks_late: i32,
    pub tick_max_ms: i64,
}

impl FunTiming {
    /// The debug line, numbers only: nothing said is in it.
    pub fn line(&self) -> String {
        let tier = if self.tier == Tier::Stream { "stream" } else { "part_by_part" };
        format!(
            "voice timing: engine=fun tier={tier} audioMs={} releaseMs={} ticks={} tickMs={} intervalMinMs={} intervalMaxMs={} partEnds={} \
partEndMs={} blocks={} wholes={} wholeMs={} wholesDropped={} wholesAborted={} backlogMaxMs={} slowed={} givenUp={} \
seamsMid={} seamsLast={} seamDownsMid={} seamDownsLast={} seamMs={} wholesAtPartEnd={} adpfTicks={} adpfFast={} tickTargetMs={} \
ticksLate={} tickMaxMs={}",
            self.audio_ms,
            self.release_ms,
            self.ticks,
            self.tick_ms,
            self.interval_min_ms,
            self.interval_max_ms,
            self.part_ends,
            self.part_end_ms,
            self.blocks,
            self.wholes,
            self.whole_ms,
            self.wholes_dropped,
            self.wholes_aborted,
            self.backlog_max_ms,
            i32::from(self.slowed),
            i32::from(self.given_up),
            self.seams_mid,
            self.seams_last,
            self.seam_downs_mid,
            self.seam_downs_last,
            self.seam_ms,
            self.wholes_at_part_end,
            self.adpf_ticks,
            self.adpf_fast,
            self.tick_target_ms,
            self.ticks_late,
            self.tick_max_ms,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cut {
    TickDue,
    PartEnded,
    Release,
    GiveUp,
}

#[derive(Clone, Debug)]
enum JobKind {
    Tick {
        part: usize,
        to: i64,
    },
    /// [as_whole]: recognized as its block's whole would be, which it then is if the block holds this part alone.
    Final {
        part: usize,
        as_whole: bool,
    },
    /// [prefix] some: a seam, the audio from [from], the block before's start. [heard]: a second try's first text.
    Whole {
        block: usize,
        draft: Option<Text>,
        banned: Vec<Text>,
        from: i64,
        prefix: Option<Text>,
        heard: Text,
    },
}

#[derive(Clone, Debug)]
struct Job {
    kind: JobKind,
    cut: Option<Cut>,
    started_at: i64,
    target_ms: i64,
    paced: bool,
    words: Vec<Text>,
}

// a second try at a blocked phrase: [text] the first's with it taken out
#[derive(Clone, Debug)]
struct Redo {
    phrases: Vec<Text>,
    text: Text,
    seam: bool,
}

struct Outcome {
    result: Option<FunResult>,
    text: Text,
    redo: Vec<Text>,
    unprompted: bool,
}

/// What each step reads besides the talk: the time (ms, the platform's monotonic clock), the quiet the capture feeds,
/// the blocked phrases and words.
pub struct FunCtx<'a> {
    pub now: i64,
    pub quiet: &'a mut VoiceQuiet,
    pub words: &'a mut dyn FunWords,
}

const MAX_ABORTS: i32 = 2;
const MS_PER_S: f64 = 1000.0;
// fa.h's FA_MAX_SAMPLES
const MAX_SAMPLES: i64 = 960_000;

pub struct FunTalk {
    config: FunConfig,
    typed: FunTyped,
    // the samples from [base] on: what is typed already is dropped as it goes
    audio: Vec<f32>,
    base: i64,
    count: i64,
    calibrating: FunCalibration,
    interval: FunInterval,
    finals: VecDeque<usize>,
    pub cutter: FunCutter,
    tier: Tier,
    released_at: i64,
    cancelled: bool,
    done: bool,
    planned: bool,
    given_up: bool,
    running: Option<Job>,
    last_final_at: i64,
    // the part whose ticks the recognizer keeps a prefix of, and the end of the tick it is of
    prefix_of: Option<usize>,
    prefix_to: i64,
    // the end of the last tick answered
    ticked_to: i64,
    part_end_due: bool,
    at_release: HashSet<usize>,
    fallback: HashSet<usize>,
    redo: Vec<(usize, Redo)>,
    upgraded: HashSet<usize>,
    // the last closed block's untyped end; [held_from] the audio kept for it
    held: Option<FunHeld>,
    held_from: Option<i64>,
    notices: Vec<FunNotice>,
    told: HashSet<FunNotice>,
    ticks: i32,
    tick_ms: i64,
    part_ends: i32,
    part_end_ms: i64,
    wholes: i32,
    whole_ms: i64,
    wholes_aborted: i32,
    seam_ms: i64,
    wholes_at_part_end: i32,
    // a block took its part end's text as the capture ended it: nothing else may show it till the next job
    adopted: bool,
    interval_min: i64,
    interval_max: i64,
    backlog_max: i64,
    slowed: bool,
    adpf_ticks: i32,
    adpf_fast: i32,
    tick_target_max: i64,
    ticks_late: i32,
    tick_max: i64,
    out: Vec<FunOut>,
    abort: bool,
}

impl FunTalk {
    pub fn new(config: FunConfig, calibration: CalibrationState) -> Self {
        FunTalk {
            typed: FunTyped::default(),
            audio: Vec::new(),
            base: 0,
            count: 0,
            calibrating: FunCalibration::new(calibration, config.slowed),
            interval: FunInterval::new(&config),
            finals: VecDeque::new(),
            cutter: FunCutter::new(&config),
            config,
            tier: Tier::Stream,
            released_at: -1,
            cancelled: false,
            done: false,
            planned: false,
            given_up: false,
            running: None,
            last_final_at: 0,
            prefix_of: None,
            prefix_to: 0,
            ticked_to: 0,
            part_end_due: false,
            at_release: HashSet::new(),
            fallback: HashSet::new(),
            redo: Vec::new(),
            upgraded: HashSet::new(),
            held: None,
            held_from: None,
            notices: Vec::new(),
            told: HashSet::new(),
            ticks: 0,
            tick_ms: 0,
            part_ends: 0,
            part_end_ms: 0,
            wholes: 0,
            whole_ms: 0,
            wholes_aborted: 0,
            seam_ms: 0,
            wholes_at_part_end: 0,
            adopted: false,
            interval_min: -1,
            interval_max: -1,
            backlog_max: 0,
            slowed: false,
            adpf_ticks: 0,
            adpf_fast: 0,
            tick_target_max: 0,
            ticks_late: 0,
            tick_max: 0,
            out: Vec::new(),
            abort: false,
        }
    }

    /// What was told since last asked.
    pub fn take_out(&mut self) -> Vec<FunOut> {
        std::mem::take(&mut self.out)
    }

    /// The call under way is to be aborted: it answers none soon.
    pub fn take_abort(&mut self) -> bool {
        std::mem::take(&mut self.abort)
    }

    pub fn blocks_so_far(&self) -> usize {
        self.cutter.blocks.len()
    }

    pub fn buffered_samples(&self) -> usize {
        self.audio.len()
    }

    /// Released: the capture's audio all in.
    pub fn released(&self) -> bool {
        self.released_at >= 0
    }

    /// Something said before sample [to] is not recognized yet.
    pub fn behind(&self, to: i64) -> bool {
        let c = &self.cutter;
        // one the soft cut opened before where the last tick, the part before's, got to: none of it shows yet
        let shows = |p: &FunPart| !p.ended() && p.ticks > 0 && self.ticked_to >= to;
        let unread = |p: &FunPart| !p.is_final && c.blocks[p.block].whole.is_none() && !shows(p);
        c.speech_from.is_some_and(|s| s < to) || c.parts.iter().any(|p| p.from < to && unread(p))
    }

    /// Part by part, no tick shows what is being said: some of it shows only once its part ends.
    pub fn unshown(&self) -> bool {
        self.tier != Tier::Stream && self.behind(self.count)
    }

    pub fn calibration_after(&self) -> CalibrationState {
        self.calibrating.after()
    }

    /// The capture's: [prob] is silero's for these samples.
    pub fn heard(&mut self, samples: &[f32], prob: f32, now: i64) {
        if self.released_at >= 0 || self.cancelled {
            return;
        }
        self.fit();
        self.audio.extend_from_slice(samples);
        self.count += samples.len() as i64;
        for e in self.cutter.window(samples.len() as i32, prob) {
            self.ended(e);
        }
        let due =
            matches!(&self.running, Some(Job { kind: JobKind::Whole { .. }, cut: None, .. })) && self.tick_due(now);
        if due {
            self.cut(Cut::TickDue);
        }
        self.backlog(now);
    }

    /// Only lowers the tier.
    pub fn heat(&mut self, tier: Tier) {
        self.lower(tier);
    }

    pub fn release(&mut self, now: i64) {
        if self.released_at < 0 && !self.cancelled {
            self.stop(now);
        }
    }

    /// Nothing more is typed; a recognition under way is aborted.
    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.abort = true;
    }

    /// The platform's timer: past the give-up time since the release or the last final text, gives up, the call under
    /// way aborted; the steps then type what is final and end. True if it gave up.
    pub fn overdue(&mut self, now: i64) -> bool {
        let ending = self.released_at >= 0 && !self.done && !self.cancelled;
        if !ending || self.given_up || now - self.last_final_at < self.config.give_up_ms {
            return false;
        }
        self.give_up();
        if self.running.is_some() {
            self.cut(Cut::GiveUp);
        }
        true
    }

    /// Each notice once.
    pub fn tell(&mut self) {
        for n in std::mem::take(&mut self.notices) {
            self.out.push(FunOut::Notice(n));
        }
    }

    /// The next job's call, or none till more is heard, or the talk done. Not while a call is under way.
    pub fn step(&mut self, ctx: &mut FunCtx) -> FunStep {
        assert!(self.running.is_none(), "a call under way");
        self.tell();
        let now = ctx.now;
        if self.cancelled || self.done {
            return FunStep::Done;
        }
        if self.released_at >= 0 {
            if !self.planned {
                self.plan(now);
            }
            if now - self.last_final_at >= self.config.give_up_ms {
                self.give_up();
            }
        }
        let next = if self.given_up { None } else { self.next(now) };
        let Some(mut job) = next else {
            if self.released_at < 0 {
                // a held end whose pause ran out is typed as it is, a block that took its part end's text closes
                let held_out = self.held.as_ref().is_some_and(|h| !self.holds(h.block)) || self.adopted;
                self.adopted = false;
                if held_out {
                    self.show(ctx);
                }
                return FunStep::Idle;
            }
            self.done = true;
            self.finish(ctx);
            return FunStep::Done;
        };
        job.started_at = now;
        let pace = self.pace_of(&job);
        // an abort meant for the job before never reaches this one
        self.abort = false;
        let call = self.call(&mut job, pace, ctx);
        self.running = Some(job);
        FunStep::Call(call)
    }

    /// What the call gave: none if it was aborted (or failed). [paced]: the phone was told how fast to run it.
    pub fn result(&mut self, result: Option<FunResult>, paced: bool, ctx: &mut FunCtx) {
        let mut job = self.running.take().expect("a call under way");
        job.paced = paced;
        let outcome = self.ran(&job, result, ctx);
        if self.cancelled {
            return;
        }
        self.apply(&job, outcome, ctx.now);
        self.show(ctx);
    }

    fn cut(&mut self, why: Cut) {
        if let Some(job) = self.running.as_mut() {
            job.cut = Some(why);
        }
        self.abort = true;
    }

    // what is typed already is left behind: speech starting now begins its part leadMs early
    fn fit(&mut self) {
        let lead = self.samples(self.config.lead_ms);
        let open = self.cutter.blocks.iter().find(|b| !b.closed).map_or(self.count, |b| b.from);
        let keep = open
            .min(self.held_from.unwrap_or(self.count))
            .min(self.cutter.speech_from.unwrap_or(self.count) - lead)
            .min(self.count - lead)
            .clamp(self.base, self.count);
        // a second's slack, so the copy is not made for every window
        if keep - self.base >= i64::from(self.config.sample_rate) {
            self.audio.drain(..(keep - self.base) as usize);
            self.base = keep;
        }
    }

    fn stop(&mut self, now: i64) {
        self.released_at = now;
        self.last_final_at = now;
        for e in self.cutter.end() {
            self.ended(e);
        }
        let cut = match &self.running {
            Some(Job { kind: JobKind::Tick { .. }, .. }) => true,
            // one expected to end within the budget would only start again from nothing
            Some(job @ Job { kind: JobKind::Whole { .. }, .. }) => {
                job.started_at as f64 + self.job_ms(job) - self.released_at as f64
                    > self.config.release_budget_ms as f64
            }
            _ => false,
        };
        if cut {
            self.cut(Cut::Release);
        }
    }

    fn ended(&mut self, e: Ended) {
        match e {
            Ended::Part(p) => self.part_ended(p),
            Ended::Block(b) => self.adopt(b),
        }
    }

    fn part_ended(&mut self, id: usize) {
        let part = &mut self.cutter.parts[id];
        if part.to == part.from {
            part.is_final = true;
            return;
        }
        self.finals.push_back(id);
        let (tick_of_part, whole) = match &self.running {
            Some(Job { kind: JobKind::Tick { part, .. }, cut: None, .. }) => (*part == id, false),
            Some(Job { kind: JobKind::Whole { .. }, cut: None, .. }) => (false, true),
            _ => (false, false),
        };
        if tick_of_part {
            self.cut(Cut::PartEnded);
        }
        // on a hot phone no tick bounds a whole block's time: a part's end does not wait behind it
        let part_by_part = self.tier != Tier::Stream && self.released_at < 0;
        if whole && part_by_part {
            self.cut(Cut::PartEnded);
        }
    }

    fn samples(&self, ms: i64) -> i64 {
        ms * i64::from(self.config.sample_rate) / 1000
    }

    fn ms(&self, samples: i64) -> i64 {
        samples * 1000 / i64::from(self.config.sample_rate)
    }

    fn seconds(&self, samples: i64) -> f64 {
        samples as f64 / f64::from(self.config.sample_rate)
    }

    // a hot phone runs slower than it measured cool: a whole pass kept or started on the release's budget must still fit
    fn whole_ms_from(&self, b: usize, from: i64) -> f64 {
        let k = if self.tier == Tier::Stream { 1.0 } else { self.config.slowed };
        self.calibrating.now.whole_ms(self.seconds(self.cutter.blocks[b].to - from)) * k
    }

    fn whole_ms_of(&self, b: usize) -> f64 {
        self.whole_ms_from(b, self.cutter.blocks[b].from)
    }

    fn job_ms(&self, job: &Job) -> f64 {
        match &job.kind {
            JobKind::Whole { block, from, .. } => self.whole_ms_from(*block, *from),
            _ => 0.0,
        }
    }

    // the speaker's pause: a block starts leadMs before its speech and ends padMs past it
    fn paused_for(&self, p: usize, c: usize) -> bool {
        let (p, c) = (&self.cutter.blocks[p], &self.cutter.blocks[c]);
        c.from - p.to + self.samples(self.config.lead_ms) + self.samples(self.config.pad_ms)
            < self.samples(self.config.seam_pause_ms)
    }

    // the end of the block before b is held for it, near enough: b may be recognized with it
    fn seam_of(&self, b: usize) -> Option<FunHeld> {
        let h = self.held.as_ref()?;
        if b == 0 || b - 1 != h.block || !self.cutter.blocks[b].ended() {
            return None;
        }
        let near = self.cutter.blocks[b].to - h.from <= self.samples(self.config.seam_max_ms);
        if self.paused_for(h.block, b) && near { Some(h.clone()) } else { None }
    }

    // where a seam of b ending at [to] would start, as the release plans before the block before may have closed
    fn seam_from(&self, b: usize, to: i64) -> Option<i64> {
        if b < 1 || !self.paused_for(b - 1, b) {
            return None;
        }
        let from = self.held.as_ref().filter(|h| h.block == b - 1).map_or(self.cutter.blocks[b - 1].from, |h| h.from);
        if to - from <= self.samples(self.config.seam_max_ms) { Some(from) } else { None }
    }

    // the same audio as the block's whole (a part starts where its block does): one call where there were two
    fn as_whole(&self, part: usize) -> bool {
        let p = &self.cutter.parts[part];
        let b = &self.cutter.blocks[p.block];
        self.config.whole_at_part_end
            && self.released_at < 0
            && b.parts.len() == 1
            && b.parts[0] == part
            && p.from == b.from
            && self.seam_from(p.block, p.to).is_none()
    }

    fn redo_index(&self, b: usize) -> Option<usize> {
        self.redo.iter().position(|(k, _)| *k == b)
    }

    // a block ended (or its one part's end recognized as its whole): that text is its whole if the part is all of it
    fn adopt(&mut self, b: usize) {
        let block = &self.cutter.blocks[b];
        if !block.ended() || block.whole.is_some() || self.redo_index(b).is_some() {
            return;
        }
        if block.parts.len() != 1 {
            return;
        }
        let part = &self.cutter.parts[block.parts[0]];
        if part.from != block.from || part.to != block.to {
            return;
        }
        let Some(text) = part.whole.clone() else { return };
        let blocked = part.blocked.clone();
        self.adopted = true;
        // the block's own whole would read the blocked phrase again: tried again without it straight away
        if blocked.is_empty() {
            self.cutter.blocks[b].whole = Some(text);
            self.wholes_at_part_end += 1;
        } else {
            self.redo.push((b, Redo { phrases: blocked, text, seam: false }));
        }
    }

    fn joined(texts: impl Iterator<Item = Text>) -> Text {
        texts.fold(Text::new(), |all, t| live::join(&all, &t))
    }

    fn parts_text(&self, b: usize) -> Text {
        Self::joined(self.cutter.blocks[b].parts.iter().map(|&p| self.cutter.parts[p].text.clone()))
    }

    fn seam_job(&self, b: usize, h: &FunHeld, banned: Vec<Text>, heard: Text) -> Job {
        // as a whole block's: what showed of it, the held end without its mark first
        let tail = unseamed(trim_end_by(&h.tail, |c| among(c, marks::JOINING)));
        let draft =
            if banned.is_empty() { Some(live::join(&tail, &self.parts_text(b))).filter(|d| !blank(d)) } else { None };
        let kind = JobKind::Whole { block: b, draft, banned, from: h.from, prefix: Some(unseamed(&h.prefix)), heard };
        Self::job(kind)
    }

    fn whole_job(&self, b: usize, draft: Option<Text>, banned: Vec<Text>, heard: Text) -> Job {
        Self::job(JobKind::Whole { block: b, draft, banned, from: self.cutter.blocks[b].from, prefix: None, heard })
    }

    fn job(kind: JobKind) -> Job {
        Job { kind, cut: None, started_at: 0, target_ms: 0, paced: false, words: Vec::new() }
    }

    // the block before b may yet hold its end for it: b began, or speech may begin, within the seam's pause
    fn holds(&self, b: usize) -> bool {
        if b + 1 < self.cutter.blocks.len() {
            return self.paused_for(b, b + 1);
        }
        if self.released_at >= 0 || self.cancelled {
            return false;
        }
        self.cutter.speech_from.unwrap_or(self.count) - self.cutter.blocks[b].to + self.samples(self.config.pad_ms)
            < self.samples(self.config.seam_pause_ms)
    }

    // after the release: started now, it would end within the budget
    fn fits(&self, cost: f64, now: i64) -> bool {
        (now - self.released_at) as f64 + cost <= self.config.release_budget_ms as f64
    }

    fn interval_ms(&mut self, part: usize, now: i64) -> i64 {
        let s = self.seconds(self.count - self.cutter.parts[part].from);
        let tick = self.calibrating.now.tick_ms(s);
        self.interval.ms(now, tick)
    }

    fn tick_due(&mut self, now: i64) -> bool {
        let Some(part) = self.cutter.open else { return false };
        if self.tier != Tier::Stream || !self.finals.is_empty() || self.cutter.paused() {
            return false;
        }
        let every = self.interval_ms(part, now);
        self.count - self.cutter.parts[part].last_tick_at >= self.samples(every)
    }

    fn next(&mut self, now: i64) -> Option<Job> {
        if let Some(&p) = self.finals.front() {
            return Some(Self::job(JobKind::Final { part: p, as_whole: self.as_whole(p) }));
        }
        if let Some(j) = self.redone(now) {
            return Some(j);
        }
        if self.released_at >= 0 {
            return self.release_next(now);
        }
        if let Some(part) = self.cutter.open
            && self.tick_due(now)
        {
            let every = self.interval_ms(part, now);
            self.interval_min = if self.interval_min < 0 { every } else { self.interval_min.min(every) };
            self.interval_max = self.interval_max.max(every);
            self.cutter.parts[part].last_tick_at = self.count;
            let tick_ms = self.calibrating.now.tick_ms(self.seconds(self.count - self.cutter.parts[part].from));
            let mut job = Self::job(JobKind::Tick { part, to: self.count });
            job.target_ms = self.interval.tick_target_ms(now, every, tick_ms);
            return Some(job);
        }
        let room = self.room(now);
        for b in (0..self.cutter.blocks.len()).rev() {
            if !self.waiting(b) {
                continue;
            }
            // with the end before it if that fits too, else alone: never put off for the seam, nor tried twice
            if self.cutter.blocks[b].aborts == 0
                && let Some(h) = self.seam_of(b)
                && self.whole_ms_from(b, h.from) <= room
            {
                return Some(self.seam_job(b, &h, Vec::new(), Text::new()));
            }
            if self.whole_ms_of(b) <= room {
                return Some(self.whole_job(b, self.draft(b), Vec::new(), Text::new()));
            }
        }
        None
    }

    // a hot phone's as they are: its tier already holds the work back
    fn pace_of(&self, job: &Job) -> FunPace {
        if self.tier != Tier::Stream {
            FunPace::None
        } else if matches!(job.kind, JobKind::Tick { .. }) {
            FunPace::Draft
        } else {
            FunPace::Fast
        }
    }

    fn waiting(&self, b: usize) -> bool {
        let block = &self.cutter.blocks[b];
        block.ended() && block.whole.is_none() && self.redo_index(b).is_none() && block.aborts < MAX_ABORTS
    }

    fn release_next(&mut self, now: i64) -> Option<Job> {
        loop {
            let block = (0..self.cutter.blocks.len())
                .find(|b| self.at_release.contains(b) && self.cutter.blocks[*b].whole.is_none())?;
            if self.upgraded.contains(&block)
                && let Some(h) = self.seam_of(block)
                && self.fits(self.whole_ms_from(block, h.from), now)
            {
                return Some(self.seam_job(block, &h, Vec::new(), Text::new()));
            }
            if self.fits(self.whole_ms_of(block), now) {
                return Some(self.whole_job(block, self.draft(block), Vec::new(), Text::new()));
            }
            self.parts_instead(block);
            // its parts' ends come first
            if let Some(&p) = self.finals.front() {
                return Some(Self::job(JobKind::Final { part: p, as_whole: false }));
            }
        }
    }

    // a second try at a blocked phrase, as a whole block's first
    fn redone(&mut self, now: i64) -> Option<Job> {
        for (b, entry) in self.redo.clone() {
            // a seam's again as a seam: its first text holds the end before
            let seam = if entry.seam { self.seam_of(b) } else { None };
            let job = match seam {
                Some(h) => self.seam_job(b, &h, entry.phrases.clone(), entry.text.clone()),
                None => self.whole_job(b, None, entry.phrases.clone(), entry.text.clone()),
            };
            let cost = self.job_ms(&job);
            if self.released_at < 0 {
                if self.cutter.blocks[b].aborts < MAX_ABORTS && cost <= self.room(now) {
                    return Some(job);
                }
            } else if self.fits(cost, now) {
                return Some(job);
            } else {
                self.cutter.blocks[b].whole = Some(entry.text.clone());
                self.cutter.blocks[b].seamed = entry.seam;
                self.redo.retain(|(k, _)| *k != b);
            }
        }
        None
    }

    // past the budget after all: the block takes its parts' text, their ends recognized again as before the release
    fn parts_instead(&mut self, b: usize) {
        self.at_release.remove(&b);
        self.fallback.insert(b);
        let mut all: Vec<usize> = self.finals.iter().copied().collect();
        for &p in &self.cutter.blocks[b].parts {
            let part = &self.cutter.parts[p];
            if part.ended() && !part.is_final && part.to > part.from {
                all.push(p);
            }
        }
        all.sort_by_key(|&p| self.cutter.parts[p].from);
        self.finals = all.into();
    }

    // ms till the next tick may be due: in a pause, speech starting now would have its first after an interval
    fn room(&mut self, now: i64) -> f64 {
        if self.tier != Tier::Stream {
            return f64::INFINITY;
        }
        if let Some(p) = self.cutter.open {
            let every = self.interval_ms(p, now);
            return self.ms(self.cutter.parts[p].last_tick_at + self.samples(every) - self.count) as f64;
        }
        let from = self.cutter.speech_from.unwrap_or(self.count);
        let tick = self.calibrating.now.tick_ms(self.config.tick_ms as f64 / MS_PER_S);
        let first = self.interval.ms(now, tick);
        self.ms(from - self.samples(self.config.lead_ms) + self.samples(first) - self.count) as f64
    }

    fn draft(&self, b: usize) -> Option<Text> {
        Some(self.parts_text(b)).filter(|d| !blank(d))
    }

    fn pcm(&self, from: i64, to: i64) -> Vec<f32> {
        let n = to - from;
        assert!(n <= MAX_SAMPLES, "{n} samples");
        let at = (from - self.base) as usize;
        self.audio[at..at + n as usize].to_vec()
    }

    // another part's tick must not start from the prefix the recognizer keeps
    fn start_part(&mut self, part: usize) {
        if self.prefix_of == Some(part) {
            return;
        }
        self.part_end_due = true;
        self.prefix_of = Some(part);
        self.prefix_to = self.cutter.parts[part].from;
    }

    fn call(&mut self, job: &mut Job, pace: FunPace, ctx: &mut FunCtx) -> FunCall {
        let (kind, samples, draft, banned) = match job.kind.clone() {
            JobKind::Tick { part, to } => {
                self.start_part(part);
                (FunCallKind::Tick { is_final: false }, self.pcm(self.cutter.parts[part].from, to), None, Vec::new())
            }
            JobKind::Final { part, as_whole: true } => {
                let p = &self.cutter.parts[part];
                let draft = Some(p.text.clone()).filter(|d| !blank(d));
                job.words = ctx.words.hotwords(draft.as_deref().unwrap_or(&[]));
                (FunCallKind::Whole, self.pcm(p.from, p.to), draft, Vec::new())
            }
            JobKind::Final { part, as_whole: false } => {
                // a soft cut looks back up to 3 s: a tick past it holds the next part's words
                let p = &self.cutter.parts[part];
                if p.cut_in_speech && self.prefix_to > p.to {
                    self.prefix_of = None;
                }
                self.start_part(part);
                let p = &self.cutter.parts[part];
                (FunCallKind::Tick { is_final: true }, self.pcm(p.from, p.to), None, Vec::new())
            }
            JobKind::Whole { block, draft, banned, from, prefix, heard } => {
                // a second try has no draft: its first try's text is what was heard
                let heard = draft.clone().unwrap_or(heard);
                job.words = ctx.words.hotwords(&heard);
                let to = self.cutter.blocks[block].to;
                let kind = match prefix {
                    Some(prefix) => FunCallKind::Seam { prefix },
                    None => FunCallKind::Whole,
                };
                (kind, self.pcm(from, to), draft, banned)
            }
        };
        let part_end_first = std::mem::take(&mut self.part_end_due);
        FunCall {
            kind,
            samples,
            draft,
            banned,
            hotwords: job.words.clone(),
            part_end_first,
            pace,
            target_ms: job.target_ms,
        }
    }

    fn ran(&mut self, job: &Job, result: Option<FunResult>, ctx: &mut FunCtx) -> Outcome {
        match &job.kind {
            JobKind::Tick { to, .. } => {
                if result.is_some() {
                    self.prefix_to = *to;
                }
                Outcome { result, text: Text::new(), redo: Vec::new(), unprompted: false }
            }
            JobKind::Final { as_whole: true, .. } => {
                // the prefix the part's ticks kept is of no use to the next part
                if result.is_some() {
                    self.part_end_due = true;
                    self.prefix_of = None;
                }
                let outcome = self.judged(result, &[], ctx);
                // the last tick misses what came after it: the block's whole is given the words then
                if outcome.result.is_some() && ctx.words.hotwords(&outcome.text).iter().any(|w| !job.words.contains(w))
                {
                    Outcome { unprompted: true, ..outcome }
                } else {
                    outcome
                }
            }
            JobKind::Final { as_whole: false, .. } => {
                if result.is_some() {
                    self.part_end_due = true;
                    self.prefix_of = None;
                }
                Outcome { result, text: Text::new(), redo: Vec::new(), unprompted: false }
            }
            JobKind::Whole { banned, .. } => self.judged(result, banned, ctx),
        }
    }

    // a whole block's text clean of blocked phrases, or those to recognize again without
    fn judged(&mut self, result: Option<FunResult>, banned: &[Text], ctx: &mut FunCtx) -> Outcome {
        let Some(r) = result else {
            return Outcome { result: None, text: Text::new(), redo: Vec::new(), unprompted: false };
        };
        if !banned.is_empty() {
            let text = typed::clean(&r.text, ctx.words);
            return Outcome { result: Some(r), text, redo: Vec::new(), unprompted: false };
        }
        match ctx.words.fix(&r.text) {
            Fix::Clean(text) => Outcome { result: Some(r), text, redo: Vec::new(), unprompted: false },
            Fix::Redecode(phrases, judged) => {
                let text = typed::clean(&blocking::gapped(&judged, &phrases), ctx.words);
                Outcome { result: Some(r), text, redo: phrases, unprompted: false }
            }
        }
    }

    fn apply(&mut self, job: &Job, outcome: Outcome, now: i64) {
        let hot = self.tier != Tier::Stream;
        let ms = outcome.result.as_ref().map(|r| r.ms);
        if ms.is_some() && job.paced && !matches!(job.kind, JobKind::Tick { .. }) {
            self.adpf_fast += 1;
        }
        match &job.kind {
            JobKind::Tick { part, to } => {
                let Some(r) = outcome.result else { return };
                self.ticked_to = *to;
                self.ticks += 1;
                self.tick_ms += r.ms;
                self.tick_max = self.tick_max.max(r.ms);
                let p = &mut self.cutter.parts[*part];
                p.ticks += 1;
                // done as its part was cut before where it got to: the part's end says what is in it
                if !p.is_final && !(p.ended() && *to > p.to) {
                    p.text = r.text.clone();
                }
                let from = p.from;
                if job.paced {
                    self.adpf_ticks += 1;
                    self.tick_target_max = self.tick_target_max.max(job.target_ms);
                    if r.ms > job.target_ms {
                        self.ticks_late += 1;
                    }
                }
                let s = self.seconds(*to - from);
                let slow = self.calibrating.tick(s, r.ms, hot, if job.paced { job.target_ms } else { 0 });
                self.learnt(slow);
            }
            JobKind::Final { part, as_whole } => {
                let Some(r) = outcome.result else { return };
                let part = *part;
                self.finals.retain(|&p| p != part);
                let p = &mut self.cutter.parts[part];
                p.text = r.text.clone();
                p.is_final = true;
                let (from, to, block) = (p.from, p.to, p.block);
                self.part_ends += 1;
                self.part_end_ms += r.ms;
                self.interval.part_end(now, r.ms);
                let s = self.seconds(to - from);
                // a whole's run on a tick's draft or none decodes longer than the whole line's, drafted by part ends
                if !as_whole {
                    let slow = self.calibrating.tick(s, r.ms, hot, 0);
                    self.learnt(slow);
                }
                self.last_final_at = now;
                // a second try without a blocked phrase is given the words its first's text reads as anyway
                if *as_whole && (!outcome.unprompted || !outcome.redo.is_empty()) {
                    let p = &mut self.cutter.parts[part];
                    p.whole = Some(outcome.text.clone());
                    p.blocked = outcome.redo.clone();
                    self.adopt(block);
                }
            }
            JobKind::Whole { .. } => self.apply_whole(job, outcome, hot, now),
        }
    }

    fn apply_whole(&mut self, job: &Job, outcome: Outcome, hot: bool, now: i64) {
        let JobKind::Whole { block: b, from, prefix, .. } = &job.kind else { unreachable!("a whole job") };
        let b = *b;
        let Some(r) = outcome.result else {
            // a second try cut short stays one: tried again, else its first's text as redone() decides
            if matches!(job.cut, Some(Cut::TickDue) | Some(Cut::PartEnded)) {
                self.cutter.blocks[b].aborts += 1;
                self.wholes_aborted += 1;
            } else if job.cut.is_none() {
                // failed, not cut: counted too, else a hot phone's unbounded room asks the same block again at once
                self.cutter.blocks[b].aborts += 1;
            }
            return;
        };
        let seam = prefix.is_some();
        if seam {
            self.seam_ms += r.ms;
        } else {
            self.wholes += 1;
            self.whole_ms += r.ms;
        }
        // a seam's prefix is read, not written, so it runs cheaper a second than a whole block's line: not learnt from
        if !seam {
            let s = self.seconds(self.cutter.blocks[b].to - from);
            let slow = self.calibrating.whole(s, r.ms, hot);
            self.learnt(slow);
        }
        self.last_final_at = now;
        self.redo.retain(|(k, _)| *k != b);
        if !outcome.redo.is_empty() && (self.released_at < 0 || self.fits(self.job_ms(job), now)) {
            self.redo.push((b, Redo { phrases: outcome.redo, text: outcome.text, seam }));
        } else {
            self.cutter.blocks[b].whole = Some(outcome.text);
            self.cutter.blocks[b].seamed = seam;
        }
    }

    fn learnt(&mut self, slow: bool) {
        if !slow {
            return;
        }
        self.slowed = true;
        self.lower(Tier::PartByPart);
    }

    fn lower(&mut self, to: Tier) {
        if to <= self.tier {
            return;
        }
        self.tier = to;
        self.notify(FunNotice::Hot);
    }

    fn notify(&mut self, n: FunNotice) {
        if self.told.insert(n) {
            self.notices.push(n);
        }
    }

    fn backlog(&mut self, now: i64) {
        let behind = self.ms(self.finals.iter().map(|&p| self.cutter.parts[p].to - self.cutter.parts[p].from).sum());
        self.backlog_max = self.backlog_max.max(behind);
        if behind > self.config.behind_ms {
            self.notify(FunNotice::Behind);
        }
        if behind > self.config.stop_ms {
            self.notify(FunNotice::Stopped);
            self.stop(now);
        }
    }

    fn plan(&mut self, now: i64) {
        self.planned = true;
        let pending: Vec<usize> = (0..self.cutter.blocks.len())
            .filter(|&b| self.cutter.blocks[b].whole.is_none() && self.redo_index(b).is_none())
            .collect();
        // less what a whole block kept running past the release took
        let costs: Vec<f64> = pending.iter().map(|&b| self.whole_ms_of(b)).collect();
        let budget = self.config.release_budget_ms - (now - self.released_at);
        let last_is_talks = !pending.is_empty() && pending.last() == Some(&(self.cutter.blocks.len() - 1));
        let chosen = release_plan(&costs, last_is_talks, budget);
        let seam_costs: Vec<Option<f64>> = pending
            .iter()
            .map(|&b| self.seam_from(b, self.cutter.blocks[b].to).map(|from| self.whole_ms_from(b, from)))
            .collect();
        let seams = release_seams(&costs, &seam_costs, &chosen, budget);
        for (i, &b) in pending.iter().enumerate() {
            if seams[i] {
                self.upgraded.insert(b);
            }
        }
        for (i, &b) in pending.iter().enumerate() {
            if chosen[i] {
                self.at_release.insert(b);
                let parts = &self.cutter.parts;
                self.finals.retain(|&p| parts[p].block != b);
            } else {
                self.fallback.insert(b);
            }
        }
    }

    // what is final is typed, a second try's first text too; the rest is lost
    fn give_up(&mut self) {
        self.given_up = true;
        for (b, entry) in std::mem::take(&mut self.redo) {
            self.cutter.blocks[b].whole = Some(entry.text);
            self.cutter.blocks[b].seamed = entry.seam;
        }
        for b in 0..self.cutter.blocks.len() {
            if self.cutter.blocks[b].whole.is_none() {
                self.fallback.insert(b);
            }
        }
        self.finals.clear();
    }

    fn resolved(&self, b: usize) -> bool {
        let block = &self.cutter.blocks[b];
        block.ended()
            && (block.whole.is_some()
                || (self.fallback.contains(&b)
                    && (self.given_up || block.parts.iter().all(|&p| self.cutter.parts[p].is_final))))
    }

    fn finish(&mut self, ctx: &mut FunCtx) {
        self.show(ctx);
        let blocks = &self.cutter.blocks;
        let last = blocks.len().checked_sub(1);
        let mid = |f: &dyn Fn(usize) -> bool| (0..blocks.len()).filter(|&b| Some(b) != last && f(b)).count() as i32;
        let timing = FunTiming {
            tier: self.tier,
            ticks: self.ticks,
            part_ends: self.part_ends,
            wholes: self.wholes,
            wholes_dropped: self.fallback.len() as i32,
            wholes_aborted: self.wholes_aborted,
            release_ms: ctx.now - self.released_at,
            blocks: blocks.len() as i32,
            audio_ms: self.ms(self.count),
            tick_ms: self.tick_ms,
            part_end_ms: self.part_end_ms,
            whole_ms: self.whole_ms,
            interval_min_ms: self.interval_min,
            interval_max_ms: self.interval_max,
            backlog_max_ms: self.backlog_max,
            slowed: self.slowed,
            given_up: self.given_up,
            seams_mid: mid(&|b| blocks[b].seamed),
            seams_last: i32::from(last.is_some_and(|l| blocks[l].seamed)),
            seam_downs_mid: mid(&|b| blocks[b].seamable && !blocks[b].seamed),
            seam_downs_last: i32::from(last.is_some_and(|l| blocks[l].seamable && !blocks[l].seamed)),
            seam_ms: self.seam_ms,
            wholes_at_part_end: self.wholes_at_part_end,
            adpf_ticks: self.adpf_ticks,
            adpf_fast: self.adpf_fast,
            tick_target_ms: self.tick_target_max,
            ticks_late: self.ticks_late,
            tick_max_ms: self.tick_max,
        };
        self.tell();
        self.out.push(FunOut::Timing(timing));
    }

    /// Blocks resolved are closed in order; what is not closed shows. One the next may be recognized with types up to
    /// its last clause and holds the rest, which the next takes: rewritten by a seam, else joined to its text.
    fn show(&mut self, ctx: &mut FunCtx) {
        let mut closing: Vec<FunClosing> = Vec::new();
        let mut out_of_time: Option<FunHeld> = None;
        if let Some(h) = &self.held
            && !self.holds(h.block)
        {
            out_of_time = self.held.take();
        }
        let first_open = self.cutter.blocks.iter().position(|b| !b.closed).unwrap_or(self.cutter.blocks.len());
        for b in first_open..self.cutter.blocks.len() {
            if !self.resolved(b) {
                break;
            }
            self.cutter.blocks[b].closed = true;
            let whole = self.cutter.blocks[b].whole.clone();
            let raw = match &whole {
                Some(w) => w.clone(),
                None => Self::joined(
                    self.cutter.blocks[b]
                        .parts
                        .iter()
                        .filter(|&&p| self.cutter.parts[p].is_final)
                        .map(|&p| self.cutter.parts[p].text.clone()),
                ),
            };
            closing.push(FunClosing { block: b, raw, clean: whole.is_some(), hold: self.holds(b) });
        }
        let mut chain = self.held.clone();
        // the audio a seam would need, kept from now: the closings' texts are not known till below
        if closing.iter().any(|c| c.hold) {
            let first = self.cutter.blocks[closing[0].block].from;
            self.held_from = Some(chain.as_ref().map_or(i64::MAX, |h| h.from).min(first));
        }
        let open: Vec<(Text, i64, i64)> = (0..self.cutter.blocks.len())
            .filter(|&b| !self.cutter.blocks[b].closed)
            .map(|b| {
                let block = &self.cutter.blocks[b];
                let text = block.whole.clone().unwrap_or_else(|| self.parts_text(b));
                (text, block.from, if block.ended() { block.to } else { self.count })
            })
            .collect();
        // each block judged alone, as close() judges it: a voiced one beside shows no noise's text
        let mut kept = Vec::new();
        for (text, from, to) in open {
            let cleaned = typed::clean(&text, ctx.words);
            if ctx.quiet.keeps(&cleaned, from, to) {
                kept.push(text);
            }
        }
        let live_text = Self::joined(kept.into_iter());
        self.tell();
        let from = self.out.len();
        if let Some(h) = &out_of_time {
            self.typed.closed(&h.tail, false, &mut self.out);
        }
        if !closing.is_empty() {
            for c in &closing {
                let block = &mut self.cutter.blocks[c.block];
                let view =
                    BlockView { from: block.from, to: block.to, seamed: block.seamed, seamable: &mut block.seamable };
                chain = self.typed.close(c, view, chain.as_ref(), &self.config, ctx.quiet, ctx.words, &mut self.out);
            }
            self.held_from = chain.as_ref().map(|h| h.from);
            self.held = chain.clone();
        } else if out_of_time.is_some() {
            self.held_from = None;
        }
        let all = match &chain {
            Some(h) => live::join(&h.tail, &live_text),
            None => live_text,
        };
        let mut follows = !all.is_empty();
        for o in self.out[from..].iter_mut().rev() {
            if let FunOut::Closed { more, .. } = o {
                *more = std::mem::replace(&mut follows, true);
            }
        }
        self.typed.live(&all, ctx.words, &mut self.out);
    }
}

fn blank(t: &[u16]) -> bool {
    t.iter().all(|&c| is_ws(c))
}
