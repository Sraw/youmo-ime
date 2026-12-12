// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The enhanced voice's cuts (`FunCutter`), as silero's odds come, a window at a time, in samples from the opening.
//! Parts and blocks live in the cutter's arenas, named by index (a block's index is its place in the talk); what ended
//! in a window is handed back in order, as Kotlin's callbacks were called.

use super::config::FunConfig;
use crate::jtext::Text;

/// Samples [from] to [to] (-1 while it goes on) of one part, ticked as it grows and recognized again when it ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunPart {
    pub from: i64,
    pub to: i64,
    pub block: usize,
    /// The last tick's text, or the part end's once [is_final].
    pub text: Text,
    pub is_final: bool,
    pub last_tick_at: i64,
    pub ticks: i32,
    /// Ended by the soft cut, so a tick past [to] holds the next part's words.
    pub cut_in_speech: bool,
    /// Its end recognized as its block's whole would be (blocked phrases cleaned), for a block of this part alone.
    pub whole: Option<Text>,
    /// The blocked phrases that [whole] had taken out, to recognize it again without.
    pub blocked: Vec<Text>,
}

impl FunPart {
    pub fn ended(&self) -> bool {
        self.to >= 0
    }
}

/// Segments under the block pause apart, recognized whole once it ended; its text replaces its parts'.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunBlock {
    pub from: i64,
    pub to: i64,
    pub parts: Vec<usize>,
    pub whole: Option<Text>,
    pub aborts: i32,
    /// [whole] came with the untyped end of the block before; [seamable]: that end was held for it.
    pub seamed: bool,
    pub seamable: bool,
    /// Shown as typed.
    pub closed: bool,
}

impl FunBlock {
    fn new(from: i64) -> Self {
        FunBlock { from, to: -1, ..Default::default() }
    }

    pub fn ended(&self) -> bool {
        self.to >= 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Part(usize),
    Block(usize),
}

#[derive(Clone, Debug)]
pub struct FunCutter {
    min_speech: i64,
    pause: i64,
    pad: i64,
    lead: i64,
    part_length: i64,
    soft_cut: i64,
    block_pause: i64,
    block_length: i64,
    threshold: f32,
    hold_threshold: f32,
    // every window's end and odds, for the soft cut to look back over
    ends: Vec<i64>,
    probs: Vec<f32>,
    /// Samples so far.
    pub at: i64,
    pub parts: Vec<FunPart>,
    pub blocks: Vec<FunBlock>,
    /// The part being said, if a segment is under way.
    pub open: Option<usize>,
    /// Where speech started that is not yet long enough to be a segment.
    pub speech_from: Option<i64>,
    segment_from: i64,
    silence_from: Option<i64>,
    // where the segment before ended, in the open block or the last one, and where its speech did
    last_end: Option<i64>,
    last_spoke: i64,
    block: Option<usize>,
    ended: Vec<Ended>,
}

impl FunCutter {
    pub fn new(config: &FunConfig) -> Self {
        let samples = |ms: i64| ms * i64::from(config.sample_rate) / 1000;
        FunCutter {
            min_speech: samples(config.min_speech_ms),
            pause: samples(config.pause_ms),
            pad: samples(config.pad_ms),
            lead: samples(config.lead_ms),
            part_length: samples(config.part_ms),
            soft_cut: samples(config.soft_cut_ms),
            block_pause: samples(config.block_pause_ms),
            block_length: samples(config.block_ms),
            threshold: config.threshold,
            hold_threshold: config.hold_threshold,
            ends: Vec::new(),
            probs: Vec::new(),
            at: 0,
            parts: Vec::new(),
            blocks: Vec::new(),
            open: None,
            speech_from: None,
            segment_from: 0,
            silence_from: None,
            last_end: None,
            last_spoke: 0,
            block: None,
            ended: Vec::new(),
        }
    }

    /// The open part's speech has paused: it ends within the pause unless speech comes back.
    pub fn paused(&self) -> bool {
        self.silence_from.is_some()
    }

    pub fn window(&mut self, n: i32, prob: f32) -> Vec<Ended> {
        self.step(n, prob);
        std::mem::take(&mut self.ended)
    }

    fn step(&mut self, n: i32, prob: f32) {
        let start = self.at;
        self.at += i64::from(n);
        self.ends.push(self.at);
        self.probs.push(prob);
        let speech = prob >= self.threshold
            || ((self.open.is_some() || self.speech_from.is_some()) && prob >= self.hold_threshold);
        let Some(part) = self.open else {
            if !speech {
                self.speech_from = None;
            } else {
                let from = *self.speech_from.get_or_insert(start);
                if self.at - from >= self.min_speech {
                    self.begin(from);
                    return;
                }
            }
            self.close_block_after_pause();
            return;
        };
        if speech {
            self.silence_from = None;
        } else if self.silence_from.is_none() {
            self.silence_from = Some(start);
        }
        if let Some(silent) = self.silence_from
            && self.at - silent >= self.pause
        {
            // the odds fall before a soft last syllable has: without the pad after, its tail was left out
            self.end_segment((silent + self.pad).min(self.at), silent);
            return;
        }
        if self.at - self.parts[part].from >= self.part_length {
            self.cut_soft(part);
        }
        let block = self.block.expect("a block while a part is open");
        if self.at - self.blocks[block].from > self.block_length {
            self.cap_block();
        }
    }

    /// The release: what is under way ends here, speech too short for a segment included.
    pub fn end(&mut self) -> Vec<Ended> {
        if self.open.is_none()
            && let Some(from) = self.speech_from
        {
            self.begin(from);
        }
        if self.open.is_some() {
            let at = self.at;
            self.end_segment(at, at);
        }
        if let Some(b) = self.block {
            let end = self.last_end.expect("a block has ended a segment");
            self.close_block(b, end);
        }
        std::mem::take(&mut self.ended)
    }

    fn new_part(&mut self, from: i64, block: usize) -> usize {
        self.parts.push(FunPart { from, to: -1, block, last_tick_at: from, ..Default::default() });
        let id = self.parts.len() - 1;
        self.blocks[block].parts.push(id);
        id
    }

    fn begin(&mut self, from: i64) {
        self.speech_from = None;
        let start = (from - self.lead).max(self.last_end.unwrap_or(0)).max(0);
        let current = match self.block {
            Some(b) => b,
            None => {
                self.blocks.push(FunBlock::new(start));
                let b = self.blocks.len() - 1;
                self.block = Some(b);
                b
            }
        };
        self.segment_from = start;
        self.silence_from = None;
        self.open = Some(self.new_part(start, current));
    }

    fn end_segment(&mut self, end: i64, spoke: i64) {
        let id = self.open.take().expect("an open part");
        self.silence_from = None;
        let part = &mut self.parts[id];
        // a window of silence cut by the soft cut at its very end leaves an empty part
        part.to = end.max(part.from);
        self.last_end = Some(part.to);
        self.last_spoke = spoke.max(part.from);
        self.ended.push(Ended::Part(id));
    }

    fn close_block_after_pause(&mut self) {
        let (Some(current), Some(end)) = (self.block, self.last_end) else { return };
        // the pause is the speaker's, not the pad's
        if self.at - self.last_spoke >= self.block_pause
            && self.speech_from.is_none_or(|from| from - self.last_spoke >= self.block_pause)
        {
            self.close_block(current, end);
        }
    }

    fn close_block(&mut self, current: usize, end: i64) {
        self.blocks[current].to = end;
        self.block = None;
        self.ended.push(Ended::Block(current));
    }

    fn cut_soft(&mut self, id: usize) {
        let after = self.parts[id].from + self.part_length - self.soft_cut;
        let mut best: Option<usize> = None;
        let mut i = self.ends.len();
        while i > 0 && self.ends[i - 1] > after {
            i -= 1;
            if best.is_none_or(|b| self.probs[i] < self.probs[b]) {
                best = Some(i);
            }
        }
        let cut = best.map_or(self.at, |b| self.ends[b]);
        let block = self.parts[id].block;
        self.parts[id].to = cut;
        self.parts[id].cut_in_speech = true;
        self.ended.push(Ended::Part(id));
        self.open = Some(self.new_part(cut, block));
    }

    // the block ends where the segment that takes it past its length began, or for a lone segment, where its part did
    fn cap_block(&mut self) {
        let current = self.block.expect("an open block");
        let part = self.open.expect("an open part");
        let block_from = self.blocks[current].from;
        let (split_at, end) = if self.segment_from > block_from {
            (self.segment_from, self.last_end.expect("a segment before"))
        } else {
            let from = self.parts[part].from;
            (from, from)
        };
        self.blocks.push(FunBlock::new(split_at));
        let next = self.blocks.len() - 1;
        let (moving, staying): (Vec<usize>, Vec<usize>) =
            self.blocks[current].parts.iter().partition(|&&p| self.parts[p].from >= split_at);
        self.blocks[current].parts = staying;
        for &p in &moving {
            self.parts[p].block = next;
        }
        self.blocks[next].parts = moving;
        self.close_block(current, end);
        self.block = Some(next);
    }
}
