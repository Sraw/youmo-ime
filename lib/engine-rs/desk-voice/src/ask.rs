//! What a talk asks the engine, which has the user's words and knows the language, and what it is told: JSON, a line
//! each.

use serde_json::{Value, json};
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;
use youmo_engine::text::Text;
use youmo_engine::voice::homophones::{CharTable, VoiceHomophones, Word};
use youmo_typist::voice::VoiceWords;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The user's words for a recognizer of `chars`, the learned ones where `habits`; `readings`: each character's too,
    /// the same as long as the engine lives.
    Words {
        chars: Vec<Text>,
        habits: bool,
        readings: bool,
    },
    /// Where words end in each.
    Boundaries(Vec<Text>),
    LogProbs(Vec<Text>),
    /// Which of the user's words, those of the last [Ask::Words], were meant.
    Pick {
        text: Text,
        before: Text,
        blocked: Vec<Text>,
    },
    Alike(Text),
}

fn said(text: &[u16]) -> String {
    String::from_utf16_lossy(text)
}

fn all<'a>(texts: impl IntoIterator<Item = &'a Text>) -> Value {
    texts.into_iter().map(|t| said(t)).collect()
}

fn text(v: &Value) -> Option<Text> {
    v.as_str().map(|s| s.encode_utf16().collect())
}

/// None: no list, or not of texts alone.
pub fn texts(v: &Value) -> Option<Vec<Text>> {
    v.as_array()?.iter().map(text).collect()
}

fn numbers(v: &Value) -> Option<Vec<i32>> {
    v.as_array()?.iter().map(|n| n.as_i64().and_then(|n| i32::try_from(n).ok())).collect()
}

impl Ask {
    pub fn line(&self, id: u64) -> String {
        let of = match self {
            Ask::Words { chars, habits, readings } => {
                json!({ "words": said(&chars.concat()), "habits": habits, "readings": readings })
            }
            Ask::Boundaries(texts) => json!({ "boundaries": all(texts) }),
            Ask::LogProbs(texts) => json!({ "log_probs": all(texts) }),
            Ask::Pick { text, before, blocked } => {
                json!({ "pick": said(text), "before": said(before), "blocked": all(blocked) })
            }
            Ask::Alike(text) => json!({ "alike": said(text) }),
        };
        json!({ "ask": id, "of": of }).to_string()
    }

    pub fn read(line: &str) -> Option<(u64, Ask)> {
        let v: Value = serde_json::from_str(line).ok()?;
        let (id, v) = (v.get("ask")?.as_u64()?, v.get("of")?);
        let ask = if let Some(chars) = v.get("words") {
            let chars = chars.as_str()?.chars().map(|c| c.encode_utf16(&mut [0; 2]).to_vec()).collect();
            Ask::Words { chars, habits: v.get("habits")?.as_bool()?, readings: v.get("readings")?.as_bool()? }
        } else if let Some(t) = v.get("boundaries") {
            Ask::Boundaries(texts(t)?)
        } else if let Some(t) = v.get("log_probs") {
            Ask::LogProbs(texts(t)?)
        } else if let Some(t) = v.get("pick") {
            Ask::Pick { text: text(t)?, before: text(v.get("before")?)?, blocked: texts(v.get("blocked")?)? }
        } else {
            Ask::Alike(text(v.get("alike")?)?)
        };
        Some((id, ask))
    }
}

/// The engine's line for the asking of this number.
pub fn answer(id: u64, said: &Value) -> String {
    format!("answer {id} {said}")
}

pub fn read_answer(line: &str) -> Option<(u64, Value)> {
    let (id, said) = line.strip_prefix("answer ")?.split_once(' ')?;
    Some((id.parse().ok()?, serde_json::from_str(said).ok()?))
}

/// The answer to [Ask::Words].
pub fn of_words(words: &VoiceWords, readings: bool) -> Value {
    let h = &words.homophones;
    let table = h.char_table().filter(|_| readings).map(|t| t.iter().map(|(c, r)| json!([c, r])).collect::<Value>());
    json!({
        "hotwords": words.hotwords,
        "blocked": words.blocked,
        "as_written": all(&words.blocked_as_written),
        "held": all(&words.held),
        "homophones": h.words().iter().map(|w| json!([said(&w.text), w.readings, w.bonus])).collect::<Value>(),
        "own": all(h.own()),
        "added": h.added(),
        "readings": table,
    })
}

/// `readings`: those told before, put here where these come with them.
pub fn read_words(v: &Value, readings: &mut Option<Arc<CharTable>>) -> Option<VoiceWords> {
    if let Some(table) = v.get("readings")?.as_array() {
        let one = |v: &Value| Some((u16::try_from(v.get(0)?.as_u64()?).ok()?, numbers(v.get(1)?)?));
        *readings = Some(Arc::new(table.iter().map(one).collect::<Option<CharTable>>()?));
    }
    let word = |v: &Value| {
        Some(Word {
            text: text(v.get(0)?)?,
            readings: v.get(1)?.as_array()?.iter().map(numbers).collect::<Option<_>>()?,
            bonus: v.get(2)?.as_f64()? as f32,
        })
    };
    let words = v.get("homophones")?.as_array()?.iter().map(word).collect::<Option<Vec<_>>>()?;
    let own = texts(v.get("own")?)?.into_iter().collect::<HashSet<_>>();
    let added = usize::try_from(v.get("added")?.as_u64()?).ok()?;
    Some(VoiceWords {
        hotwords: v.get("hotwords")?.as_str()?.to_owned(),
        blocked: v.get("blocked")?.as_str()?.to_owned(),
        homophones: if words.is_empty() {
            VoiceHomophones::none()
        } else {
            VoiceHomophones::new(words, own, readings.clone(), added)
        },
        held: texts(v.get("held")?)?.into_iter().collect::<BTreeSet<_>>(),
        blocked_as_written: texts(v.get("as_written")?)?,
    })
}

/// The answer to [Ask::Boundaries], in the order asked; None: there are none for that text.
pub fn read_boundaries(v: &Value) -> Option<Vec<Option<Vec<i32>>>> {
    Some(v.as_array()?.iter().map(numbers).collect())
}

pub fn read_log_probs(v: &Value) -> Option<Vec<f32>> {
    v.as_array()?.iter().map(|n| n.as_f64().map(|n| n as f32)).collect()
}

pub fn read_pick(v: &Value) -> Option<Text> {
    text(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Text {
        s.encode_utf16().collect()
    }

    #[test]
    fn every_asking_reads_back() {
        let asks = [
            Ask::Words { chars: vec![t("一"), t("\u{20BB6}")], habits: true, readings: false },
            Ask::Boundaries(vec![t("说\"好\"\n")]),
            Ask::LogProbs(vec![t("你好"), t("")]),
            Ask::Pick { text: t("公式"), before: t("在"), blocked: vec![t("攻势")] },
            Ask::Alike(t("公式")),
        ];
        for ask in asks {
            let line = ask.line(5);
            assert!(!line.contains('\n'), "{line}");
            assert_eq!(Ask::read(&line), Some((5, ask)));
        }
        assert_eq!(read_answer(&answer(5, &json!(["a b"]))), Some((5, json!(["a b"]))));
        assert_eq!(
            (Ask::read("{\"talk\":1,\"tail\":\"\"}"), read_answer("asked"), read_answer("answer 5")),
            (None, None, None)
        );
    }

    #[test]
    fn the_words_come_over_as_they_are_and_the_readings_once() {
        let table = Arc::new(CharTable::from([(0x4E00, vec![1, 2])]));
        let word = Word { text: t("徐婧"), readings: vec![vec![3], vec![4, 5]], bonus: 1.7 };
        let words = VoiceWords {
            hotwords: "徐 婧 :5.0".into(),
            blocked: "内 卷".into(),
            homophones: VoiceHomophones::new(vec![word], HashSet::from([t("徐婧")]), Some(table.clone()), 1),
            held: BTreeSet::from([t("\u{20BB6}")]),
            blocked_as_written: vec![t("内卷")],
        };
        let mut readings = None;
        for with in [true, false] {
            let line = of_words(&words, with).to_string();
            let got = read_words(&serde_json::from_str(&line).unwrap(), &mut readings).unwrap();
            assert_eq!((&got.hotwords, &got.blocked, &got.held), (&words.hotwords, &words.blocked, &words.held));
            assert_eq!(got.blocked_as_written, words.blocked_as_written);
            let (a, b) = (&got.homophones, &words.homophones);
            let of = |h: &VoiceHomophones| {
                h.words().iter().map(|w| (w.text.clone(), w.readings.clone(), w.bonus)).collect::<Vec<_>>()
            };
            assert_eq!((of(a), a.own(), a.added()), (of(b), b.own(), b.added()));
            assert_eq!(a.char_table(), Some(&table));
        }
        assert!(read_words(&json!(null), &mut readings).is_none());
        assert!(
            read_words(&of_words(&VoiceWords::none(), true), &mut readings).is_some_and(|w| w.homophones.is_empty())
        );
    }
}
