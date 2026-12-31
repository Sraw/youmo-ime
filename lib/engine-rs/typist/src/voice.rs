//! What voice input asks the engine, on its thread: the user's words as the recognizer listens for them (Android's
//! `VoiceEngine.userHotwords` over `VoiceHotwords`), and the language's answers (`VoiceEngine.language`).

use crate::typist::{Typist, describe};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use youmo_board::voice_ask::Now;
use youmo_engine::text::Text;
use youmo_engine::voice::homophones::{CharTable, VoiceHomophones};
use youmo_engine::voice::is_han_script;
use youmo_engine_ffi::{RsUserWord, RsUserWordKind, RsVoiceSet, RustEngine, Utf16};

/// Per token: 3 is too much for everyday speech.
pub const SCORE: f32 = 1.5;
/// For words added by hand: at [SCORE] they were misheard every time.
pub const ADDED_SCORE: f32 = 5.0;
// the graph is rebuilt per stretch from the pack's words and these: a few thousand add little
const MAX_USER: usize = 3000;

/// `VoiceHotwords.Words`: one stream's words.
#[derive(Clone)]
pub struct VoiceWords {
    /// sherpa-onnx's hotwords, `/` apart.
    pub hotwords: String,
    pub blocked: String,
    pub homophones: VoiceHomophones,
    /// 生僻字屏蔽's held characters among the recognizer's tokens.
    pub held: BTreeSet<Text>,
    /// The blocked as written, for what was recognized: also those the search cannot spell (A股, a sentence).
    pub blocked_as_written: Vec<Text>,
}

impl VoiceWords {
    pub fn none() -> Self {
        VoiceWords {
            hotwords: String::new(),
            blocked: String::new(),
            homophones: VoiceHomophones::none(),
            held: BTreeSet::new(),
            blocked_as_written: Vec::new(),
        }
    }

    pub fn blocked_words(&self) -> Vec<Text> {
        self.blocked_as_written.clone()
    }

    /// The blocked words, then each held character as a token of its own.
    pub fn search_blocked(&self) -> String {
        let held = self.held.iter().map(|h| String::from_utf16_lossy(h));
        (!self.blocked.is_empty()).then(|| self.blocked.clone()).into_iter().chain(held).collect::<Vec<_>>().join("/")
    }

    /// [habits] off: none of the user's words, the blocked still blocked.
    pub fn with_habits(self, habits: bool) -> Self {
        if habits { self } else { VoiceWords { hotwords: String::new(), homophones: VoiceHomophones::none(), ..self } }
    }
}

/// `HotwordSpelling.spelled`: X-ASR's bpe hotwords, characters apart by spaces; none for non-Chinese, one character
/// (it would be pushed everywhere) or one beyond the BMP.
pub fn spelled(word: &[u16]) -> Option<String> {
    let han = (2..=12).contains(&word.len())
        && word.iter().all(|&c| !(0xD800..0xE000).contains(&c) && is_han_script(u32::from(c)));
    han.then(|| word.iter().map(|&c| String::from_utf16_lossy(&[c])).collect::<Vec<_>>().join(" "))
}

/// `VoiceHotwords.unheld`: less those with a held character, the blocked kept.
pub fn unheld(words: Vec<RsUserWord>, held: &HashSet<Text>) -> Vec<RsUserWord> {
    if held.is_empty() {
        return words;
    }
    words.into_iter().filter(|w| w.kind == RsUserWordKind::Blocked || !held.contains(&w.text.0)).collect()
}

// one character is blocked by its code alone, as in typing; one all letters on the English keyboard, for its completions
fn blocked_as_written(words: &[RsUserWord]) -> Vec<Text> {
    let mut seen = HashSet::new();
    words
        .iter()
        .filter(|w| w.kind == RsUserWordKind::Blocked && w.table.0.is_empty())
        .map(|w| w.text.0.iter().copied().filter(|&c| c != u16::from(b' ')).collect::<Text>())
        .filter(|w| char::decode_utf16(w.iter().copied()).nth(1).is_some() && has_han(w) && seen.insert(w.clone()))
        .collect()
}

fn has_han(word: &[u16]) -> bool {
    char::decode_utf16(word.iter().copied()).flatten().any(|c| is_han_script(u32::from(c)))
}

/// `VoiceHotwords.ofUser`: added then learned as hotwords, blocked as blocked; [held] keeps only [chars]'.
pub fn of_user(words: &[RsUserWord], held: &HashSet<Text>, chars: &[Text]) -> VoiceWords {
    let spell = |mine: bool| {
        let mut seen = HashSet::new();
        // added first whatever the caller's order: a word also learned keeps the added score
        let added = |w: &&RsUserWord| w.kind == RsUserWordKind::Added;
        words
            .iter()
            .filter(added)
            .chain(words.iter().filter(|w| !added(w)))
            // a table's remembered words are the table's: voice does not listen for them
            .filter(|w| (w.kind == RsUserWordKind::Blocked) != mine && w.table.0.is_empty())
            .filter_map(|w| spelled(&w.text.0).map(|s| (s, w.kind)))
            .filter(|(s, _)| seen.insert(s.clone()))
            .take(MAX_USER)
            .map(|(s, kind)| if kind == RsUserWordKind::Added { format!("{s} :{ADDED_SCORE:.1}") } else { s })
            .collect::<Vec<_>>()
            .join("/")
    };
    VoiceWords {
        hotwords: spell(true),
        blocked: spell(false),
        homophones: VoiceHomophones::none(),
        held: chars.iter().filter(|c| held.contains(*c)).cloned().collect(),
        blocked_as_written: blocked_as_written(words),
    }
}

/// A talk's homophones as the engine has them.
pub type Set = Arc<RsVoiceSet>;

/// The engine for voice alone: on the engine's own thread, as all of it.
#[derive(Clone)]
pub struct Language {
    engine: Arc<RustEngine>,
}

impl Typist {
    pub fn voice(&self) -> Language {
        Language { engine: self.engine.clone() }
    }
}

impl Language {
    /// The user's words for a talk; [chars] the recognizer's characters (youmo-voice's `recognizer_chars`). A failure
    /// costs the words, never the talk.
    pub fn words(&self, chars: &[Text], habits: bool) -> VoiceWords {
        self.read_words(chars)
            .inspect_err(|e| crate::typist::to_sink(crate::typist::Level::Warn, "voice words not read", e))
            .unwrap_or_else(|_| VoiceWords::none())
            .with_habits(habits)
    }

    fn read_words(&self, chars: &[Text]) -> Result<VoiceWords, String> {
        let e = &self.engine;
        let all = e.user_words(None).map_err(|e| describe(&e))?;
        let texts = |t: &mut dyn Iterator<Item = Text>| t.map(Utf16).collect::<Vec<_>>();
        let mut held: HashSet<Text> = HashSet::new();
        for t in [texts(&mut all.iter().map(|w| w.text.0.clone())), texts(&mut chars.iter().cloned())] {
            held.extend(e.rare_held(t).map_err(|e| describe(&e))?.into_iter().map(|t| t.0));
        }
        let kept = unheld(all, &held);
        let mut words = of_user(&kept, &held, chars);
        // the homophones' failure costs the homophones only, never the hotwords
        match self.homophones(kept) {
            Ok(h) => words.homophones = h,
            Err(why) => crate::typist::to_sink(crate::typist::Level::Warn, "voice homophones not made", &why),
        }
        Ok(words)
    }

    fn homophones(&self, words: Vec<RsUserWord>) -> Result<VoiceHomophones, String> {
        let e = &self.engine;
        let made = e.voice_homophones(words).map_err(|e| describe(&e))?;
        let chars: CharTable = e
            .voice_chars()
            .map_err(|e| describe(&e))?
            .into_iter()
            .filter_map(|c| u16::try_from(c.char).ok().map(|u| (u, c.syllables)))
            .collect();
        Ok(youmo_engine_ffi::homophones(made, Some(Arc::new(chars))))
    }

    /// `logProbs`; none if it cannot say.
    pub fn log_probs(&self, texts: &[Text]) -> Option<Vec<f32>> {
        self.engine.log_probs(texts.iter().cloned().map(Utf16).collect()).ok()
    }

    /// `wordBoundaries` as voice takes them: none for a text it cannot say.
    pub fn boundaries(&self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        let found = self.engine.word_boundaries(texts.iter().cloned().map(Utf16).collect()).unwrap_or_default();
        found.into_iter().map(|b| (b.text.0, b.ends.into_iter().map(|e| e as i32).collect())).collect()
    }

    /// [homophones] made once for a talk's picks.
    pub fn set(&self, homophones: &VoiceHomophones) -> Option<Set> {
        self.engine.voice_set(homophones.into()).ok()
    }

    /// `voicePick` over a talk's [set].
    pub fn pick(&self, set: Set, text: &[u16], before: &[u16], blocked: &[Text]) -> Option<Text> {
        let blocked = blocked.iter().cloned().map(Utf16).collect();
        self.engine.voice_pick_in(set, Utf16(text.to_vec()), Utf16(before.to_vec()), blocked).ok().map(|t| t.0)
    }

    pub fn alike(&self, text: &[u16]) -> Vec<Text> {
        self.engine.voice_alike(Utf16(text.to_vec())).map(|v| v.into_iter().map(|t| t.0).collect()).unwrap_or_default()
    }

    /// Kept by the engine where 用我的输入习惯 is on, for 记住 to judge a word where voice did; where [now] does not ask it
    /// has no use for them and holds no spoken text.
    pub fn stretches(&self, texts: &[Text], now: Now) {
        if !now.asks() {
            return;
        }
        let _ = self.engine.voice_stretches(texts.iter().cloned().map(Utf16).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{NOW, ZONE, pack};

    fn t(s: &str) -> Text {
        s.encode_utf16().collect()
    }

    fn word(text: &str, kind: RsUserWordKind, table: &str) -> RsUserWord {
        RsUserWord {
            text: Utf16(t(text)),
            pinyin: Utf16(Vec::new()),
            kind,
            count: 1.0,
            never_corrected: false,
            last_used: 0,
            idle: 0,
            order: 0,
            voice_always: false,
            table: Utf16(t(table)),
        }
    }

    #[test]
    fn spelled_a_character_a_token_chinese_of_two_to_twelve_only() {
        assert_eq!(Some("幽 默 输 入 法".to_string()), spelled(&t("幽默输入法")));
        for no in ["佛", "", "YYDS", "A股", "你好！", "一二三四五六七八九十一二三", "\u{20BB6}仔"] {
            assert_eq!(None, spelled(&t(no)), "{no}");
        }
    }

    #[test]
    fn the_users_words_listened_for_and_those_blocked_never() {
        use RsUserWordKind::*;
        let words = vec![
            word("幽默", Added, ""),
            word("佛系", Learned, ""),
            word("幽默", Learned, ""),
            word("OK", Added, ""),
            word("经验", Learned, "wbx"),
            word("尬聊", Blocked, ""),
            word("内卷", Blocked, ""),
        ];
        let got = of_user(&words, &HashSet::new(), &[]);
        assert_eq!("幽 默 :5.0/佛 系", got.hotwords);
        assert_eq!("尬 聊/内 卷", got.blocked);
        assert_eq!(vec![t("尬聊"), t("内卷")], got.blocked_words());
        // what the search cannot spell is looked for in what was recognized; one character by its code alone
        let long = "一二三四五六七八九十一二三";
        let words =
            ["A股", long, "\u{20BB6}仔", "佛", "\u{20BB6}", "A股", "ass", "hell", "sex"].map(|w| word(w, Blocked, ""));
        let odd = of_user(&words, &HashSet::new(), &[]);
        assert_eq!("", odd.blocked);
        assert_eq!(vec![t("A股"), t(long), t("\u{20BB6}仔")], odd.blocked_words());
        let many: Vec<_> = (0..MAX_USER + 5).map(|i| word(&format!("甲{i}"), Blocked, "")).collect();
        assert_eq!(MAX_USER + 5, of_user(&many, &HashSet::new(), &[]).blocked_words().len());
        let off = got.with_habits(false);
        assert_eq!(("", "尬 聊/内 卷"), (off.hotwords.as_str(), off.blocked.as_str()));
        let learned_first = [word("幽默", Learned, ""), word("佛系", Learned, ""), word("幽默", Added, "")];
        assert_eq!("幽 默 :5.0/佛 系", of_user(&learned_first, &HashSet::new(), &[]).hotwords);
    }

    #[test]
    fn a_word_with_a_character_held_back_is_no_hotword_and_the_characters_are_never_completed() {
        use RsUserWordKind::*;
        let words = vec![word("大龘", Added, ""), word("佛系", Learned, ""), word("龘龘", Blocked, "")];
        let held: HashSet<Text> = ["大龘", "龘", "\u{24770}", "龘龘", "䶮"].iter().map(|s| t(s)).collect();
        let chars = [t("大"), t("龘"), t("\u{24770}")];
        let kept = unheld(words, &held);
        let got = of_user(&kept, &held, &chars);
        assert_eq!("佛 系", got.hotwords);
        assert_eq!("龘 龘", got.blocked);
        assert_eq!(BTreeSet::from([t("龘"), t("\u{24770}")]), got.held);
        assert_eq!("龘 龘/龘/\u{24770}", got.search_blocked());
    }

    #[test]
    fn at_most_so_many() {
        let words: Vec<_> = (0..MAX_USER as u32 + 10)
            .map(|i| word(&format!("词{}", char::from_u32(0x4E00 + i).unwrap()), RsUserWordKind::Learned, ""))
            .collect();
        assert_eq!(MAX_USER, of_user(&words, &HashSet::new(), &[]).hotwords.split('/').count());
    }

    #[test]
    fn the_engines_words_are_read_for_a_talk() {
        let p = pack("voice-words");
        let typist = Typist::open(&p, None, ZONE, NOW).unwrap();
        typist.put_word("亭乩", "wo men", false).unwrap();
        let got = typist.voice().words(&[t("亭")], true);
        assert_eq!("亭 乩 :5.0", got.hotwords);
        assert!(got.held.is_empty());
        assert!(typist.voice().words(&[], false).hotwords.is_empty());
        assert!(typist.voice().log_probs(&[t("我们")]).is_some_and(|l| l.len() == 1));
    }
}
