// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a user model and the decoder over it make of a learning log and a script (`UserDump` of ime-eval's
//! UserParityTest, which says the lines): `parity/user` holds this to the Kotlin model, and `youmo-engine user-dump`
//! to it over real data.

use super::{CharGate, DictionaryFile, Entry, HabitCounts, HeldWords, LearningUse, UserModel, UserScorer, long_words};
use crate::data::{NO_WORD, PinyinData, Vocabulary, WordIndex};
use crate::dump;
use crate::lattice::{Decoder, DecoderParts, LayerPrior, PackLayers, UserWords, WordScorer};
use crate::learn::records::{FORMAT, Reader};
use crate::learn::{LearnRecord, LearnState};
use crate::pinyin::{PinyinSegmenter, Segmenter, ShuangpinScheme, ShuangpinSegmenter, syllables};
use crate::text::{lossy, u16s};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

struct Session<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    merged: Option<&'d DictionaryFile<'d>>,
    records: Vec<LearnRecord>,
    next: usize,
    state: LearnState,
    user: UserModel<'d>,
    habits: HabitCounts,
    held: Option<String>,
    prior: Option<String>,
    shuangpin: bool,
    probes: Vec<String>,
}

impl<'d> Session<'d> {
    fn model(
        data: &'d PinyinData<'d>,
        index: &'d WordIndex<'d, 'd>,
        merged: Option<&'d DictionaryFile<'d>>,
    ) -> UserModel<'d> {
        UserModel::new(&data.dictionary, &data.vocabulary, Some(index), merged.map(|m| Arc::new(m.clone())), false)
    }

    fn held_words(&self, chars: &str) -> Arc<HeldWords> {
        let set: BTreeSet<u32> = chars.chars().map(|c| c as u32).collect();
        HeldWords::of(CharGate::of(move |cp| set.contains(&cp)), &self.data.vocabulary)
    }

    fn attach(&mut self) {
        self.user = Self::model(self.data, self.index, self.merged);
        if let Some(chars) = self.held.clone() {
            let held = self.held_words(&chars);
            self.user.set_held(held);
        }
        self.habits = HabitCounts::new();
        self.habits.attach(&mut self.user, &self.state);
    }
}

fn records(log: &[u8]) -> Vec<LearnRecord> {
    let mut reader = Reader::new();
    let mut out = Vec::new();
    FORMAT.read(log, &mut |_| {}, None, &mut |kind, fields| {
        if let Some(r) = reader.decode(kind, fields) {
            out.push(r);
        }
        Ok(())
    });
    out
}

fn entry(text: &str, reading: &str) -> Option<Entry> {
    let s: Vec<i32> = reading.split('\'').map(|p| syllables().id(p)).collect();
    if text.is_empty() || s.iter().any(|&i| i < 0) { None } else { Entry::try_new(u16s(text), s) }
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn bits(f: f32) -> String {
    format!("{:08x}", f.to_bits())
}

fn shown(e: Option<&Entry>) -> String {
    e.map_or("-".to_string(), |e| format!("{}:{}", lossy(&e.text), lossy(&e.apostrophed())))
}

fn apostrophed(s: &[i32]) -> String {
    s.iter().map(|&i| syllables().spelling(i)).collect::<Vec<_>>().join("'")
}

// as Kotlin's String order: UTF-16 units
fn sorted16(mut v: Vec<String>) -> Vec<String> {
    v.sort_by_key(|s| s.encode_utf16().collect::<Vec<u16>>());
    v
}

pub fn run(
    data: &PinyinData,
    index: &WordIndex,
    merged: Option<&DictionaryFile>,
    log: &[u8],
    script: &[&str],
) -> String {
    let mut s = Session {
        data,
        index,
        merged,
        records: records(log),
        next: 0,
        state: LearnState::new(),
        user: Session::model(data, index, merged),
        habits: HabitCounts::new(),
        held: None,
        prior: None,
        shuangpin: false,
        probes: Vec::new(),
    };
    let mut out = String::new();
    for line in script.iter().filter(|l| !l.is_empty()) {
        if let Some(d) = line.strip_prefix('@') {
            out.push_str(line);
            out.push('\n');
            set(&mut s, d, &mut out);
        } else {
            decode(&s, &line[1..], &mut out);
        }
    }
    out
}

fn set(s: &mut Session, directive: &str, out: &mut String) {
    let args: Vec<&str> = directive.split(' ').collect();
    let e = || entry(args[1], args[2]).expect("an entry");
    match args[0] {
        "apply" => {
            for _ in 0..args[1].parse::<usize>().unwrap() {
                if s.next < s.records.len() {
                    s.state.apply(&s.records[s.next]);
                    s.next += 1;
                }
            }
            let changes = s.state.take_changes();
            s.habits.apply(&mut s.user, &s.state, &changes);
        }
        "attach" => s.attach(),
        "settle" => s.habits.settle(&mut s.user, &s.state),
        "rebuild" => s.habits.rebuild(&mut s.user, &s.state),
        "list" => writeln!(out, "={}", s.user.list(&e())).unwrap(),
        "unlist" => s.user.unlist(&e()),
        "hand" => writeln!(out, "={}", s.user.list_by_hand(&e())).unwrap(),
        "unhand" => s.user.unlist_by_hand(&e()),
        "block" => writeln!(out, "={}", s.user.block(&e())).unwrap(),
        "unblock" => s.user.unblock(&e()),
        "scored" => {
            let id = s.user.list_scored(&e(), args[3].parse().unwrap(), args[4].parse().unwrap(), 0);
            writeln!(out, "={id}").unwrap();
        }
        "held" => {
            s.held = (args[1] != "-").then(|| args[1].to_string());
            let held = match s.held.clone() {
                Some(chars) => s.held_words(&chars),
                None => HeldWords::none(),
            };
            s.user.set_held(held);
        }
        "prior" => s.prior = (args[1] != "-").then(|| args[1].to_string()),
        "shuangpin" => s.shuangpin = args[1] != "-",
        "probe" => s.probes = args[1].split(',').map(str::to_string).collect(),
        "after" => after(s, args[1], out),
        "state" => state(s, out),
        _ => panic!("no directive {directive}"),
    }
}

fn after(s: &Session, before: &str, out: &mut String) {
    let before = u16s(before);
    let starts: Vec<i32> =
        (0..before.len()).filter(|&i| !(0xDC00..0xE000).contains(&before[i])).map(|i| i as i32).collect();
    let last_len = if before.len() >= 2 && (0xDC00..0xE000).contains(&before[before.len() - 1]) { 2 } else { 1 };
    let last = &before[before.len() - last_len..];
    for f in s.user.continuations_after_default(&before, &starts, last) {
        writeln!(out, "P\t{}\t{}\t{}", lossy(&f.whole), lossy(&f.rest), f.count).unwrap();
    }
}

fn id_of(user: &UserModel, text: &str) -> i32 {
    if text.is_empty() { NO_WORD } else { user.ids_of_text(&u16s(text)).first().copied().unwrap_or(NO_WORD) }
}

fn decode(s: &Session, line: &str, out: &mut String) {
    let fields: Vec<&str> = line.split('\t').collect();
    let (prev2, prev) = match fields.get(1) {
        Some(c) => {
            let (a, b) = c.split_once(',').expect("prev2,prev");
            (id_of(&s.user, a), id_of(&s.user, b))
        }
        None => (NO_WORD, NO_WORD),
    };
    let segmenter: Box<dyn Segmenter> = if s.shuangpin {
        let scheme = ShuangpinScheme::named("ZIRANMA").expect("a scheme");
        Box::new(ShuangpinSegmenter::new(scheme, &[], true, true))
    } else {
        Box::new(PinyinSegmenter::with(&[], true, false))
    };
    let layers: Option<&dyn PackLayers> = Some(&s.user);
    let prior = s.prior.as_ref().map(|spec| LayerPrior::parse(&s.data.layers, spec, &[], layers).expect("a prior"));
    let use_ = LearningUse::DEFAULT;
    let main = UserScorer::new(&s.data.model, &s.user, use_.weight());
    let plain = UserScorer::new(&s.data.model, &s.user, 0.0);
    let (main_p, plain_p) = (prior.as_ref().map(|p| p.scorer(&main)), prior.as_ref().map(|p| p.scorer(&plain)));
    let scorer: &dyn WordScorer = main_p.as_ref().map_or(&main as &dyn WordScorer, |p| p);
    let zero: &dyn WordScorer = plain_p.as_ref().map_or(&plain as &dyn WordScorer, |p| p);
    let mut parts = DecoderParts::new(&s.data.dictionary, &s.data.vocabulary, scorer);
    parts.user = Some(&s.user);
    parts.whole_first = segmenter.types_letters();
    parts.whole = use_.whole(true).map(|_| zero);
    parts.uncounted = use_.uncounted(true).map(|_| zero);
    let mut decoder = Decoder::new(parts);
    let graph = segmenter.segment_touched(&u16s(fields[0]), None, None);
    dump::write(out, line, &decoder.decode(&graph, prev2, prev));
    for (i, c) in s.user.completions(&graph, 3, long_words::TYPED).iter().enumerate() {
        let (text, reading) = (lossy(&c.entry.text), lossy(&c.entry.apostrophed()));
        writeln!(out, "C\t{i}\t{text}\t{reading}\t{}\t{}\t{}", b(c.mine), bits(c.count), c.id).unwrap();
    }
}

fn word(u: &UserModel, vocabulary: &Vocabulary, id: i32) -> String {
    let reading = u.reading(id).map_or("-".to_string(), |r| apostrophed(&r));
    [
        id.to_string(),
        bits(UserWords::count(u, id)),
        b(UserWords::chosen(u, id)).into(),
        b(u.owns(id)).into(),
        b(u.added_by_hand(id)).into(),
        b(UserWords::blocked_anyhow(u, id)).into(),
        u.model_word_of(id).to_string(),
        PackLayers::layer_of(u, id).to_string(),
        bits(u.score(id)),
        bits(u.merged_score(id)),
        b(UserWords::start_only(u, id)).into(),
        b(UserWords::typed(u, id)).into(),
        if id < u.vocabulary_size() { vocabulary.word(id as usize) } else { lossy(&UserWords::text(u, id)) },
        reading,
    ]
    .join("\t")
}

fn state(s: &mut Session, out: &mut String) {
    let u = &mut s.user;
    writeln!(out, "N\t{}\t{}\t{}\t{}\t{}", u.size(), bits(u.total), u.ids_changed(), u.changes, u.listings).unwrap();
    let mut counts = Vec::new();
    {
        let mut pairs = Vec::new();
        u.for_each_count(&mut |e, c| counts.push(format!("U\t{}\t{}", shown(Some(e)), bits(c))), &mut |a, e, c| {
            pairs.push(format!("B\t{}\t{}\t{}", shown(Some(a)), shown(Some(e)), bits(c)))
        });
        counts.extend(pairs);
    }
    for line in sorted16(counts) {
        writeln!(out, "{line}").unwrap();
    }
    let mut texts = Vec::new();
    for probe in s.probes.clone() {
        let (text, reading) = probe.split_once(':').expect("text:reading");
        texts.push(text.to_string());
        let Some(e) = entry(text, reading) else { continue };
        write!(out, "E\t{probe}\t{}\t{}\t{}", u.origin(&e), b(u.is_imported(&e)), b(u.knows(&e))).unwrap();
        let id = u.known(&e);
        if id != NO_WORD {
            write!(out, "\t{}", word(u, &s.data.vocabulary, id)).unwrap();
        }
        out.push('\n');
    }
    let mut texts = sorted16(texts);
    texts.dedup();
    let mut ids = BTreeSet::new();
    for t in &texts {
        let t16 = u16s(t);
        let of = u.ids_of_text(&t16);
        ids.extend(of.iter().copied());
        let of: Vec<String> = of.iter().map(i32::to_string).collect();
        let entries = sorted16(u.entries_of(&t16).iter().map(|e| shown(Some(e))).collect()).join(",");
        writeln!(
            out,
            "T\t{t}\t{}\t{}\t{}\t{}\t{}\t{entries}\t{}\t{}",
            of.join(","),
            b(u.knows_text(&t16)),
            b(u.blocks_text(&t16)),
            b(u.typed_text(&t16)),
            b(u.has_text(&t16)),
            shown(u.new_entry_of(&t16).as_ref()),
            shown(u.imported_entry_of(&t16, None).as_ref()),
        )
        .unwrap();
    }
    for id in ids {
        let mut after = BTreeSet::new();
        u.for_each_after(id, &mut |w| {
            after.insert(w);
        });
        let mut predicted = BTreeMap::new();
        u.for_each_predicted(id, &mut |w, c| {
            predicted.insert(w, c);
        });
        let after: Vec<String> = after
            .iter()
            .map(|&w| format!("{w}:{}:{}", bits(u.probability(id, w)), bits(u.decoder_probability(id, w))))
            .collect();
        let predicted: Vec<String> = predicted.iter().map(|(w, c)| format!("{w}:{}", bits(*c))).collect();
        writeln!(out, "A\t{id}\t{}\t{}", after.join(","), predicted.join(",")).unwrap();
    }
    let own: Vec<String> = u.own_words().iter().map(|(e, c)| format!("{}={}", shown(Some(e)), bits(*c))).collect();
    writeln!(out, "O\t{}", sorted16(own).join(",")).unwrap();
    writeln!(out, "L\t{}", sorted16(u.listed_texts().iter().map(|t| lossy(t)).collect()).join(",")).unwrap();
    writeln!(out, "X\t{}", sorted16(u.own_texts().iter().map(|t| lossy(t)).collect()).join(",")).unwrap();
    let typed: Vec<String> =
        (0..s.data.dictionary.node_count() as i32).filter(|&n| u.typed_below(n)).map(|n| n.to_string()).collect();
    writeln!(out, "Y\t{}", typed.join(",")).unwrap();
}
