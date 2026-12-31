//! The phones' voice (ffi-ohos's driver of the shared rules) on a computer's microphone, with a pack the user put in.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use youmo_desk_voice::ask::{Ask, read_boundaries, read_log_probs, read_pick, read_words, texts};
use youmo_desk_voice::line::{Manner, Said};
use youmo_desk_voice::memory;
use youmo_engine::text::Text;
use youmo_typist::voice::VoiceWords;
use youmo_voice::end::Field;
use youmo_voice::post::recognizer_chars;
use youmo_voice::run::{Engine, RunConfig};
use youmo_voice::writing::VoiceWriting;

use crate::talker::{Did, Talker};
use crate::voice::{Answer, Ask as Asked, FUN_KEEP_MS, PackAt, Press, Start, Turn, Voice, pack, pack::State};
use crate::voice_models::PackLoader;
use crate::{Heard, voice_room};

const PER_MS: u64 = 16;

/// `file`, checked and unpacked to where a talk looks for the pack: its version, or what the user is told.
pub fn import(file: &Path, packs: &Path) -> Result<i32, String> {
    let input = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let size = input.metadata().map_err(|e| e.to_string())?.len();
    pack::import(youmo_pack::built::checker, |_| None, input, 0, size, packs, u64::MAX)
}

pub struct Real {
    voice: Voice,
    packs: PathBuf,
    // whose models were asked room for, and when they were last used
    fits: Option<(PackAt, u64)>,
    // the pack was read through, or need not be, since this process has it
    looked: bool,
    beats: u32,
    lifted: bool,
    // silence given up to here, in place of a microphone that is closed
    silent: Option<u64>,
    engine: crate::Engine,
    // the recognizer's characters
    chars: Option<(PackAt, Vec<Text>)>,
    // the talk begun, till it is ready
    begun: Option<(PackAt, RunConfig, Manner)>,
}

impl Real {
    /// `packs`: where the voice pack is. `silero`: what tells speech from noise.
    pub fn new(packs: PathBuf, silero: Vec<u8>, news: Sender<Heard>, engine: crate::Engine) -> Real {
        let notify = Arc::new(move || {
            let _ = news.send(Heard::News);
        });
        let voice = Voice::new(Arc::new(PackLoader { silero }), notify, &voice_room::ROOM);
        Real {
            voice,
            packs,
            fits: None,
            looked: false,
            beats: 0,
            lifted: false,
            silent: None,
            engine,
            chars: None,
            begun: None,
        }
    }
}

impl Real {
    // without the engine's answer a talk goes on without them
    fn words(&mut self, at: &PackAt, habits: bool) -> VoiceWords {
        if self.chars.as_ref().is_none_or(|(of, _)| of != at) {
            let fun = at.engine == Engine::Fun;
            let tokens = if fun { None } else { std::fs::read_to_string(Path::new(&at.dir).join("tokens.txt")).ok() };
            let tokens: Text = tokens.unwrap_or_default().encode_utf16().collect();
            self.chars = Some((at.clone(), recognizer_chars(fun, &tokens)));
        }
        let chars = self.chars.as_ref().map(|(_, chars)| chars.clone()).unwrap_or_default();
        let said = self.engine.ask(&Ask::Words { chars, habits });
        said.and_then(|v| read_words(&v)).unwrap_or_else(VoiceWords::none)
    }
}

fn asks(engine: &mut crate::Engine, asked: &Asked) -> Answer {
    match asked {
        Asked::Boundaries(of) => {
            let ends = engine.ask(&Ask::Boundaries(of.clone())).and_then(|v| read_boundaries(&v)).unwrap_or_default();
            Answer::Boundaries(of.iter().cloned().zip(ends).filter_map(|(t, ends)| Some((t, ends?))).collect())
        }
        Asked::LogProbs(of) => {
            Answer::LogProbs(engine.ask(&Ask::LogProbs(of.clone())).and_then(|v| read_log_probs(&v)))
        }
        // the engine has the talk's words, which it told
        Asked::Pick(_, text, before, blocked) => {
            let ask = Ask::Pick { text: text.clone(), before: before.clone(), blocked: blocked.clone() };
            Answer::Pick(engine.ask(&ask).and_then(|v| read_pick(&v)))
        }
        Asked::Alike(text) => {
            Answer::Alike(engine.ask(&Ask::Alike(text.clone())).and_then(|v| texts(&v)).unwrap_or_default())
        }
        // for what the phones ask after a word voice typed was corrected
        Asked::Stretches(_) => Answer::None,
    }
}

impl Talker for Real {
    fn begin(&mut self, manner: Manner, now_ms: u64) -> Result<(), String> {
        let checker = youmo_pack::built::checker;
        let Some(at) = pack::installed(checker(), &self.packs) else {
            return Err(match pack::state(checker(), &self.packs) {
                State::NeedsUpdate { .. } => "语音包太旧：在设置的首页导入新的",
                State::NeedsNewerApp { .. } => "语音包是给更新版用的：请先更新幽默输入法",
                State::Damaged { .. } => "语音包已损坏：在设置的首页重新导入",
                State::Missing | State::Ready { .. } => "还没有语音包：在设置的首页导入",
            }
            .into());
        };
        // one put in by a test version that took it
        if let Some(why) = youmo_pack::built::FUN_REFUSED.filter(|_| at.engine == Engine::Fun) {
            return Err(why.into());
        }
        // no talk has the files of one replaced open now
        if self.fits.as_ref().is_none_or(|(before, _)| *before != at) {
            pack::sweep(checker(), &self.packs);
            self.looked = false;
        }
        // models still loaded have their room; the enhanced pack's are given up before this process is
        let fun = at.engine == Engine::Fun;
        let loaded = |(pack, used): &(PackAt, u64)| *pack == at && (!fun || now_ms.saturating_sub(*used) < FUN_KEEP_MS);
        if !self.fits.as_ref().is_some_and(loaded) {
            memory::short(fun, memory::free()).map_or(Ok(()), Err)?;
        }
        self.fits = Some((at.clone(), now_ms));
        (self.lifted, self.silent) = (false, None);
        let config = RunConfig {
            // the engine holds back a held talk's
            as_it_goes: true,
            composes: true,
            end_mark: manner.end,
            field: if manner.line { Field::Line } else { Field::Other },
            polish_hinted: Vec::new(),
            enhanced: fun,
            sensitivity: manner.sensitivity,
            marks_as_spaces: manner.marks_as_spaces,
        };
        self.begun = Some((at, config, manner));
        Ok(())
    }

    fn ready(&mut self) -> Result<(), String> {
        let Some((at, config, manner)) = self.begun.take() else { return Ok(()) };
        self.engine.again();
        let words = self.words(&at, manner.habits);
        let writing = if manner.units { VoiceWriting::new(true, &[]) } else { VoiceWriting::none() };
        self.voice
            .begin(Start { pack: at, config, words, writing, hold: None, pressed: false })
            .map_err(|_| "语音识别出错".to_owned())
    }

    fn sound(&mut self, samples: &[i16]) {
        self.voice.pcm(samples);
    }

    fn lift(&mut self, _: u64) {
        // heard out, not cut at what shows; a second one would end it there
        if !std::mem::replace(&mut self.lifted, true) {
            self.voice.press(Press::Quiet);
        }
    }

    fn closed(&mut self, now_ms: u64) {
        self.silent = Some(now_ms);
    }

    fn did(&mut self, now_ms: u64) -> Vec<Did> {
        self.fits.iter_mut().for_each(|f| f.1 = now_ms);
        // the end of the last word is found in what follows it
        if let Some(from) = &mut self.silent {
            let ms = now_ms.saturating_sub(*from).min(1_000);
            *from = now_ms;
            self.voice.pcm(&vec![0; (ms * PER_MS) as usize]);
        }
        let mut out = Vec::new();
        let (voice, engine) = (&mut self.voice, &mut self.engine);
        for turn in voice.turn(&mut |asked| asks(engine, asked)) {
            if matches!(turn, Turn::End(_)) && !std::mem::replace(&mut self.looked, true) {
                let packs = self.packs.clone();
                std::thread::spawn(move || pack::verify(youmo_pack::built::checker(), &packs, true));
            }
            match turn {
                Turn::Status(status) => out.push(Did::Say(Said::Status(status.into()))),
                Turn::Compose { typed, composing } => {
                    if !typed.is_empty() {
                        out.push(Did::Say(Said::Piece(typed)));
                    }
                    out.push(Did::Say(Said::Tail(composing)));
                }
                Turn::Commit(text) if !text.is_empty() => out.push(Did::Say(Said::Piece(text))),
                Turn::StopMic => out.push(Did::Heard),
                Turn::End(notice) => out.push(Did::Say(Said::Over(notice.into()))),
                // the phones' card, and a field the engine here looks after
                Turn::Commit(_) | Turn::Show(_) | Turn::Level(_) | Turn::Untyped(_) => {}
            }
        }
        out
    }

    fn lives(&mut self) -> bool {
        let beats = self.voice.beats();
        std::mem::replace(&mut self.beats, beats) != beats
    }

    fn stop(&mut self) {
        self.voice.cancel();
    }
}
