//! What makes words of a talk's sound.

use youmo_desk_voice::fake::Fake;
use youmo_desk_voice::line::{Manner, Said};

pub enum Did {
    Say(Said),
    /// It has heard enough: the microphone closes.
    Heard,
}

pub trait Talker {
    /// What the user is told where it cannot.
    fn begin(&mut self, manner: Manner, now_ms: u64) -> Result<(), String>;
    /// The microphone is being opened: what may take time, as the sound waits.
    fn ready(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn sound(&mut self, samples: &[i16]);
    /// Nothing more is being said: the rest is to be recognized.
    fn lift(&mut self, now_ms: u64);
    /// The microphone is closed: no more sound comes.
    fn closed(&mut self, now_ms: u64);
    /// Since last asked; [Said::Over] is its last.
    fn did(&mut self, now_ms: u64) -> Vec<Did>;
    /// Whether it got on since last asked.
    fn lives(&mut self) -> bool;
    fn stop(&mut self);
}

const REFUSED: &str = "还没有语音包";

/// Made-up words.
#[derive(Default)]
pub struct MadeUp {
    talk: Option<Fake>,
    out: Vec<Did>,
    refuses: bool,
}

impl MadeUp {
    /// `refuses`: as with no voice pack.
    pub fn new(refuses: bool) -> MadeUp {
        MadeUp { refuses, ..MadeUp::default() }
    }
}

impl Talker for MadeUp {
    fn begin(&mut self, _: Manner, now_ms: u64) -> Result<(), String> {
        if self.refuses {
            return Err(REFUSED.into());
        }
        self.talk = Some(Fake::new(now_ms));
        self.out = vec![Did::Say(Said::Status("准备中…".into()))];
        Ok(())
    }

    fn sound(&mut self, _: &[i16]) {}

    fn lift(&mut self, now_ms: u64) {
        self.talk.iter_mut().for_each(|t| t.lift(now_ms));
        self.out.extend([Did::Heard, Did::Say(Said::Status("识别中…".into()))]);
    }

    fn closed(&mut self, _: u64) {}

    fn did(&mut self, now_ms: u64) -> Vec<Did> {
        let mut out = std::mem::take(&mut self.out);
        out.extend(self.talk.as_mut().map(|t| t.said(now_ms)).unwrap_or_default().into_iter().map(Did::Say));
        out
    }

    fn lives(&mut self) -> bool {
        true
    }

    fn stop(&mut self) {
        self.talk = None;
    }
}
