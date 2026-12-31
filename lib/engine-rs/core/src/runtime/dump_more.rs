// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine dump's lines beyond typing (ime-eval's `EngineDumpMore` at the tag v0.7.3, whose doc gives the format):
//! the user's words, imports, English's list, 生僻字屏蔽, the dictionary's readings, backups and restore stashes.

use super::engines::Engines;
use super::lexicon::Additions;
use super::settings::ModelLevel;
use super::{UserWord, UserWordKind};
use crate::learn::backup::learn_backup::BackupHead;
use crate::learn::backup::restore_stash;
use crate::learn::control::backup_ops::{BackupOp, BackupResult};
use crate::learn::control::learning_op::LearningOp;
use crate::platform::{StdFiles, UserFiles};
use crate::session::script::{esc, unesc};
use crate::text::{Text, code_points, lossy, u16s};
use crate::voice::edits::Ask;
use crate::voice::rerank::{self, Hypothesis};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

/// What a remade engine is made over: a user directory and install file (None: in memory), 生僻字屏蔽's choice.
pub struct Remake {
    pub user_dir: Option<PathBuf>,
    pub install: Option<PathBuf>,
    pub additions: Additions,
}

/// The state these lines keep between them (`EngineDumpMore`).
#[derive(Default)]
pub struct More {
    root: Option<PathBuf>,
    // the user directories an earlier `@userdir` made, removed with this one's
    before: Vec<PathBuf>,
    rare: String,
    // `@phrases` and `@commonwords`: the additions' texts, read when the engine is remade or reloads
    phrases: String,
    common: String,
    slots: Vec<Vec<u8>>,
    kept: Vec<String>,
    // the last ask confirmed, for 记住 and its 撤销
    ask: Option<Ask>,
    // the last commit an event answered, for `^` in the voice lines
    commit: Text,
    // `?homophones`' value, for `?keptpick` after the engine is remade
    homophones: Option<crate::voice::homophones::VoiceHomophones>,
    // `@dictionary`: the merged file the additions name; `@dictionaries`: which they are
    dictionary: Option<super::lexicon::MergedRef>,
    dictionaries: String,
    // `@indexes on`: where tables keep their indexes of it
    indexes: Option<PathBuf>,
}

fn q(out: &mut String, fields: &[String]) {
    line(out, "Q", fields);
}

fn line(out: &mut String, tag: &str, fields: &[String]) {
    out.push_str(tag);
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

fn b(v: bool) -> String {
    (if v { "1" } else { "0" }).to_string()
}

fn texts(f: &[&str]) -> Vec<Text> {
    f[1..].iter().map(|t| unesc(t)).collect()
}

fn kind(name: &str) -> UserWordKind {
    match name {
        "ADDED" => UserWordKind::Added,
        "LEARNED" => UserWordKind::Learned,
        "BLOCKED" => UserWordKind::Blocked,
        other => panic!("no word kind {other}"),
    }
}

fn kind_name(k: UserWordKind) -> &'static str {
    match k {
        UserWordKind::Added => "ADDED",
        UserWordKind::Learned => "LEARNED",
        UserWordKind::Blocked => "BLOCKED",
    }
}

/// `ModelLevel.valueOf`.
pub fn model(name: &str) -> ModelLevel {
    match name {
        "LOW" => ModelLevel::Low,
        "MEDIUM" => ModelLevel::Medium,
        "HIGH" => ModelLevel::High,
        other => panic!("no model level {other}"),
    }
}

impl More {
    /// An event's commit, kept for `^` in the voice lines.
    pub fn committed(&mut self, commit: &[u16]) {
        if !commit.is_empty() {
            self.commit = commit.to_vec();
        }
    }

    // `^` in a voice line: the last commit
    fn filled(&self, t: Text) -> Text {
        let mut out = Vec::with_capacity(t.len());
        for c in t {
            if c == u16::from(b'^') { out.extend_from_slice(&self.commit) } else { out.push(c) }
        }
        out
    }

    fn user_dir(&self) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join("user"))
    }

    fn remake(&self) -> Remake {
        Remake {
            user_dir: self.user_dir(),
            install: self.root.as_ref().map(|r| r.join("install")),
            additions: self.additions(),
        }
    }

    fn additions(&self) -> Additions {
        Additions {
            phrases: self.phrases.clone(),
            common_words: self.common.clone(),
            rare_chars: self.rare.clone(),
            dictionary: self.dictionary.clone(),
            dictionaries: self.dictionaries.clone(),
            indexes: self.indexes.as_ref().map(|d| Arc::new(StdFiles::new(d.clone())) as Arc<dyn UserFiles>),
            ..Additions::default()
        }
    }

    /// A setting-line answered here: Some(remake) where the engine is to be remade, None if not one of these.
    pub fn set(&mut self, e: &mut Engines, name: &str, f: &[&str], out: &mut String) -> Option<Option<Remake>> {
        match name {
            "userdir" => {
                let root = fresh_dir();
                std::fs::write(root.join("install"), f[1]).expect("the install file");
                self.before.extend(self.root.replace(root));
                return Some(Some(self.remake()));
            }
            "reopen" => return Some(Some(self.remake())),
            "rare" => {
                self.rare = if f[1] == "-" { String::new() } else { lossy(&unesc(f[1])) };
                return Some(Some(self.remake()));
            }
            "phrases" => self.phrases = lossy(&unesc(f[1])),
            "commonwords" => self.common = lossy(&unesc(f[1])),
            "rarechars" => self.rare = lossy(&unesc(f[1])),
            "indexes" => {
                let dir = (f[1] == "on").then(fresh_dir);
                self.before.extend(std::mem::replace(&mut self.indexes, dir));
            }
            "dictionaries" => self.dictionaries = f.get(1).map_or(String::new(), |d| d.to_string()),
            "dictionary" => self.dictionary = (f[1] != "-").then(|| merged_ref(f[1], e.parts.assets.blobs())),
            "reload" => e.reload(self.additions()),
            "removewords" => {
                let words = listed(e, f);
                e.remove_words(&words);
            }
            "restorecorrection" => e.restore_english_correction(&texts(f)),
            "stash" => {
                let dir = self.user_dir().expect("a user directory").join(restore_stash::DIR).join(f[1]);
                std::fs::create_dir_all(&dir).expect("the stash");
                std::fs::write(dir.join(restore_stash::BACKUP), self.slots.last().expect("a copy")).expect("the stash");
            }
            "slotexport" => self.slots.push(e.export_words().join("\n").into_bytes()),
            "import" => {
                let lines: Vec<String> = f[2..].iter().map(|l| lossy(&unesc(l))).collect();
                let i = e.import_words(&lines, &lossy(&unesc(f[1])));
                let n = |v: usize| v.to_string();
                q(out, &[n(i.added), n(i.blocked), n(i.unread), n(i.learned), n(i.imported)]);
            }
            "addenglish" => q(out, &[b(e.add_english_word(&unesc(f[1])))]),
            "forgetenglish" => e.forget_english_words(&texts(f)),
            "dropimport" => {
                let n = e.drop_import(f[1].parse().expect("a batch"));
                q(out, &[n.map_or("-".into(), |n| n.to_string())]);
            }
            "restoreimport" => q(out, &[b(e.restore_import(f[1].parse().expect("a batch")))]),
            "voicesaid" => e.voice_said(&unesc(f[1]), read(f[2]).as_deref(), f[3] == "1"),
            "voicestretches" => e.voice_stretches(&texts(f)),
            "voiceend" => e.voice_edits_end(),
            "voiceremember" => q(out, &[b(e.voice_remember(self.ask.as_ref().expect("an ask")))]),
            "voiceforget" => e.voice_forget(self.ask.as_ref().expect("an ask")),
            _ => return None,
        }
        Some(None)
    }

    /// A question answered here; false if not one of these.
    pub fn ask(&mut self, e: &mut Engines, f: &[&str], out: &mut String) -> bool {
        match f[0] {
            "?pinyinof" => {
                let t = texts(f);
                let m = e.pinyins_of(&t);
                for x in &t {
                    q(out, &[esc(x), m.get(x).cloned().flatten().map_or("-".into(), |p| esc(&p))]);
                }
            }
            "?bounds" => {
                let t = texts(f);
                let m = e.word_boundaries(&t);
                for x in &t {
                    let ends: Vec<String> = m[x].iter().map(usize::to_string).collect();
                    q(out, &[esc(x), ends.join(",")]);
                }
            }
            "?logprobs" => {
                let t = texts(f);
                for (x, p) in t.iter().zip(e.log_probs(&t)) {
                    q(out, &[esc(x), (p.to_bits() as i32).to_string()]);
                }
            }
            "?card" => card(e, f, out),
            "?charcard" => {
                let reading = f.get(2).map(|r| crate::reading::dump::card_reading(r));
                crate::reading::dump::char_card_lines(e.char_card_of(&lossy(&unesc(f[1])), reading).as_ref(), out);
            }
            "?charsyl" => {
                let all = e.char_syllables();
                for c in texts(f) {
                    let cp = code_points(&c).next().unwrap_or(0);
                    let s =
                        all.get(&cp).map_or("-".into(), |r| r.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
                    q(out, &[esc(&c), s]);
                }
            }
            "?charreading" => {
                for c in texts(f) {
                    let r = e.char_reading(&lossy(&c));
                    q(out, &[esc(&c), esc(&u16s(&r))]);
                }
            }
            "?rareheld" => {
                let t = texts(f);
                let held: HashSet<Text> = e.rare_held(&t).into_iter().collect();
                let shown: Vec<String> = t.iter().filter(|x| held.contains(*x)).map(|x| esc(x)).collect();
                q(out, &shown);
            }
            "?raregrid" => match e.rare_grid() {
                None => q(out, &["-".into()]),
                Some(g) => {
                    let mut hash: i32 = 0;
                    for i in 0..g.size() {
                        hash = hash
                            .wrapping_mul(31)
                            .wrapping_add(g.chars[i].wrapping_mul(7))
                            .wrapping_add(g.level(i) as i32);
                    }
                    let unread: Vec<String> = g.unread.iter().map(i32::to_string).collect();
                    let first: Vec<String> =
                        (0..g.size().min(5)).map(|i| format!("{}:{}", g.chars[i], g.spelling(i))).collect();
                    q(out, &[g.size().to_string(), unread.join(","), hash.to_string(), first.join(",")]);
                }
            },
            "?samecodes" => {
                let ims: Vec<&str> = f[1].split(',').collect();
                for (text, words) in e.same_codes(&texts(&f[1..]), &ims).expect("the tables read") {
                    let words: Vec<String> = words.iter().map(|(im, w)| format!("{im}:{}", esc(w))).collect();
                    q(out, &[esc(&text), words.join(",")]);
                }
            }
            "?tablekeys" => {
                let keys: Vec<String> = e.table_keys(f[1]).iter().map(u16::to_string).collect();
                q(out, &[keys.join(",")]);
            }
            "?tablekeyboard" => match e.table_keyboard(f[1]) {
                None => q(out, &["-".into()]),
                Some(k) => {
                    let keys: Vec<String> = k.keys.iter().map(u16::to_string).collect();
                    let labels = match k.labels {
                        crate::table::KeyLabels::None => "NONE",
                        crate::table::KeyLabels::Names => "NAMES",
                        crate::table::KeyLabels::Roots => "ROOTS",
                    };
                    let fields =
                        [keys.join(","), b(k.looking_up), labels.into(), b(k.roots.is_some()), b(k.look_up_key)];
                    q(out, &fields);
                }
            },
            "?english" => {
                for w in e.english_words() {
                    let bits = (w.count.to_bits() as i32).to_string();
                    q(out, &[esc(&w.text), kind_name(w.kind).into(), bits, b(w.never_corrected)]);
                }
            }
            "?export" => {
                for l in e.export_words() {
                    q(out, &[esc(&u16s(&l))]);
                }
            }
            "?batches" => {
                for x in e.import_batches() {
                    let n = |v: i32| v.to_string();
                    q(out, &[n(x.id), esc(&x.file), n(x.local_day), n(x.count), n(x.left)]);
                }
            }
            "?imported" => {
                let batch = (f[1] != "-").then(|| f[1].parse().expect("a batch"));
                for w in e.imported_words(batch) {
                    q(out, &[esc(&w.text), esc(&w.pinyin), w.batch.to_string()]);
                }
            }
            "?voiceputin" => {
                let r = e.voice_put_in(&self.filled(unesc(f[1])));
                q(out, &[b(r.open)]);
                ask(r.ask.as_ref(), out);
            }
            "?voiceconfirm" => {
                let (before, after) = (read(f[1]).map(|t| self.filled(t)), read(f[2]).map(|t| self.filled(t)));
                let a = e.voice_confirm(before.as_deref(), after.as_deref());
                ask(a.as_ref(), out);
                if a.is_some() {
                    self.ask = a;
                }
            }
            "?voicecands" => {
                let words = e.all_user_words();
                let h = e.voice_homophones(&words);
                for s in h.candidates(&unesc(f[1])) {
                    let w = h.word(&s);
                    let readings: Vec<String> = w.readings.iter().map(|r| joined(r, ",")).collect();
                    let bonus = (w.bonus.to_bits() as i32).to_string();
                    q(
                        out,
                        &[
                            (s.at + s.start).to_string(),
                            (s.at + s.end).to_string(),
                            esc(&w.text),
                            readings.join(";"),
                            bonus,
                        ],
                    );
                }
            }
            "?homophones" => {
                let words = e.all_user_words();
                let h = e.voice_homophones(&words);
                for w in h.words() {
                    let readings: Vec<String> = w.readings.iter().map(|r| joined(r, ",")).collect();
                    q(out, &[esc(&w.text), readings.join(";"), (w.bonus.to_bits() as i32).to_string()]);
                }
                let mut own: Vec<&Text> = h.own().iter().collect();
                own.sort();
                let own: Vec<String> = own.into_iter().map(|t| esc(t)).collect();
                q(out, &["own".into(), own.join(","), h.added().to_string()]);
                self.homophones = Some(h);
            }
            "?keptpick" => {
                let h = self.homophones.as_ref().expect("?homophones first");
                q(out, &[esc(&e.voice_pick(h, &unesc(f[2]), &unesc(f[1]), &texts(&f[2..])))]);
            }
            "?voicepick" => {
                let words = e.all_user_words();
                let h = e.voice_homophones(&words);
                q(out, &[esc(&e.voice_pick(&h, &unesc(f[2]), &unesc(f[1]), &texts(&f[2..])))]);
            }
            "?voicererank" => {
                let nbest: Vec<Hypothesis> = f[2..]
                    .chunks(2)
                    .map(|h| Hypothesis { text: unesc(h[0]), score: h[1].parse().expect("a score") })
                    .collect();
                rerank(e, &unesc(f[1]), &nbest, out);
            }
            "?voicealike" => {
                for t in texts(f) {
                    let mut fields = vec![esc(&t)];
                    fields.extend(e.voice_alike(&t).iter().map(|a| esc(a)));
                    q(out, &fields);
                }
            }
            _ => return false,
        }
        true
    }

    /// A management-door op of these lines, or None.
    pub fn op(&mut self, e: &mut Engines, f: &[&str]) -> Option<LearningOp> {
        let at = |k: usize| -> usize { f[k].parse().expect("an index") };
        Some(match f[0] {
            "!removewords" => LearningOp::RemoveWords(listed(e, f)),
            "!restorecorrection" => LearningOp::RestoreCorrection(texts(f)),
            "!backup" => LearningOp::Backup(match f[1] {
                "KEPT" => BackupOp::Kept,
                "DELETE" => BackupOp::Delete(self.kept[at(2)].clone()),
                "PEEK" => BackupOp::Peek(self.slots[at(2)].clone()),
                "RESTORE" => BackupOp::Restore(self.slots[at(2)].clone()),
                "RESTORE_KEPT" => BackupOp::RestoreKept(self.kept[at(2)].clone()),
                "REVERT" => BackupOp::Revert,
                "COPY" => BackupOp::Copy,
                "AUTO" => BackupOp::SetAuto(f[2] == "on"),
                other => panic!("no backup op {other}"),
            }),
            _ => return None,
        })
    }

    /// A backup's answer: kept ones remembered by place for the next ops.
    pub fn backup(&mut self, r: &BackupResult, out: &mut String) {
        if let Some(bytes) = &r.bytes {
            self.slots.push(bytes.clone());
        }
        if !r.backups.is_empty() {
            self.kept = r.backups.iter().map(|i| i.name.clone()).collect();
        }
        let size = r.bytes.as_ref().map_or("-".into(), |b| b.len().to_string());
        line(out, "L", &["Backup".into(), b(r.ok), b(r.can_revert), b(r.own), size, b(r.error.is_some())]);
        if let Some(h) = &r.head {
            line(out, "H", &head(h));
        }
        for i in &r.backups {
            let mut fields = vec![esc(&u16s(&i.name)), b(i.own), i.size.to_string()];
            fields.extend(head(&i.head));
            line(out, "B", &fields);
        }
    }

    /// The directories made, removed as the dump ends.
    pub fn clean(&self) {
        for root in self.root.iter().chain(&self.indexes).chain(&self.before) {
            let _ = std::fs::remove_dir_all(root);
        }
    }
}

// `KIND i,i|all`: the user's words of a kind by place in their list
fn listed(e: &mut Engines, f: &[&str]) -> Vec<UserWord> {
    let all = e.user_words(kind(f[1]));
    if f[2] == "all" { all } else { f[2].split(',').map(|i| all[i.parse::<usize>().unwrap()].clone()).collect() }
}

// `-` for a text not read
fn read(s: &str) -> Option<Text> {
    (s != "-").then(|| unesc(s))
}

fn joined(v: &[i32], by: &str) -> String {
    v.iter().map(i32::to_string).collect::<Vec<_>>().join(by)
}

// `@dictionary path`: named with the file's stamp, as the app's merged dictionary is
fn merged_ref(path: &str, blobs: &dyn super::assets::Blobs) -> super::lexicon::MergedRef {
    let bytes = super::dump::merged_bytes(path, blobs).unwrap_or_else(|| Vec::new().into());
    let stamp = crate::user::dictionary_file::DictionaryFile::open(&bytes, false).map(|f| f.stamp).unwrap_or_default();
    super::lexicon::MergedRef { path: path.to_string(), stamp }
}

// the app's shown form for `?card`: a few made-up traditional characters
fn shown(text: &str) -> String {
    const TRADITIONAL: [(char, char); 6] =
        [('东', '東'), ('个', '個'), ('书', '書'), ('亚', '亞'), ('业', '業'), ('为', '爲')];
    text.chars().map(|c| TRADITIONAL.iter().find(|t| t.0 == c).map_or(c, |t| t.1)).collect()
}

// `?card im i text|*|+ [1]`
fn card(e: &mut Engines, f: &[&str], out: &mut String) {
    use crate::reading::CandidateCard;
    use crate::reading::dump::{char_card_lines, word_card_lines};
    let (im, i) = (f[1], f[2].parse().expect("an index"));
    let mut own = || e.candidates(im, i, 1).into_iter().next().map(|c| lossy(&c.text)).unwrap_or_default();
    let text = match f[3] {
        "*" => own(),
        "+" => shown(&own()),
        t => lossy(&unesc(t)),
    };
    let plus = f[3] == "+";
    let through = |_: &mut Engines, t: &str| if plus { shown(t) } else { t.to_string() };
    match e.card(im, i, &text, f.get(4) == Some(&"1"), &through) {
        None => q(out, &["-".into()]),
        Some(CandidateCard::Looked(c)) => {
            q(out, &["Looked".into()]);
            char_card_lines(Some(&c), out);
        }
        Some(CandidateCard::Char { line, card }) => {
            q(out, &["Char".into(), esc(&u16s(&line))]);
            char_card_lines(Some(&card), out);
        }
        Some(CandidateCard::Word { line, card }) => {
            q(out, &["Word".into(), esc(&u16s(&line))]);
            word_card_lines(&card, out);
        }
        Some(CandidateCard::Line { text, line }) => q(out, &["Line".into(), esc(&u16s(&text)), esc(&u16s(&line))]),
    }
}

fn ask(a: Option<&Ask>, out: &mut String) {
    let Some(a) = a else { return q(out, &["-".into()]) };
    let replaces = a.replaces.as_ref().map_or("-".into(), |r| esc(r));
    let fields = [esc(&a.word), esc(&a.pinyin), esc(&a.heard), replaces, b(a.hint), b(a.always), b(a.added)];
    line(out, "A", &fields);
}

// as VoiceChoice.choose reranks a stretch's n-best, then puts the user's words in after [before]
fn rerank(e: &mut Engines, before: &[u16], nbest: &[Hypothesis], out: &mut String) {
    let hypotheses = rerank::distinct(nbest);
    let candidates = rerank::candidates(&hypotheses);
    let bare: Vec<Text> = candidates.iter().map(|c| rerank::bare(&c.text)).collect();
    let log_probs = e.log_probs(&bare);
    for (c, p) in candidates.iter().zip(&log_probs) {
        q(out, &[esc(&c.text), (p.to_bits() as i32).to_string()]);
    }
    let best = if candidates.len() < 2 { &hypotheses[0] } else { rerank::best(&candidates, Some(&log_probs)) };
    let words = e.all_user_words();
    let h = e.voice_homophones(&words);
    q(out, &[esc(&best.text), esc(&e.voice_pick(&h, &best.text, before, &[]))]);
}

fn head(h: &BackupHead) -> Vec<String> {
    vec![h.time.to_string(), h.day.to_string(), h.install_id.to_string(), h.kind.to_string(), esc(&h.version)]
}

// a new directory of the dump's own under the system's temporary one
fn fresh_dir() -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let n = MADE.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("youmo-engine-dump-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temporary directory");
    dir
}
