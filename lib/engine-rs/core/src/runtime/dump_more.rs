// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine dump's lines beyond typing (ime-eval's `EngineDumpMore`, whose doc gives the format): the user's words,
//! imports, English's list, 生僻字屏蔽, the dictionary's readings, backups and restore stashes.

use super::engines::Engines;
use super::settings::ModelLevel;
use super::{UserWord, UserWordKind};
use crate::learn::backup::learn_backup::BackupHead;
use crate::learn::backup::restore_stash;
use crate::learn::control::backup_ops::{BackupOp, BackupResult};
use crate::learn::control::learning_op::LearningOp;
use crate::session::script::{esc, unesc};
use crate::text::{Text, code_points, lossy, u16s};
use std::collections::HashSet;
use std::path::PathBuf;

/// What a remade engine is made over: a user directory and install file (None: in memory), 生僻字屏蔽's choice.
pub struct Remake {
    pub user_dir: Option<PathBuf>,
    pub install: Option<PathBuf>,
    pub rare_chars: String,
}

/// The state these lines keep between them (`EngineDumpMore`).
#[derive(Default)]
pub struct More {
    root: Option<PathBuf>,
    rare: String,
    slots: Vec<Vec<u8>>,
    kept: Vec<String>,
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
    fn user_dir(&self) -> Option<PathBuf> {
        self.root.as_ref().map(|r| r.join("user"))
    }

    fn remake(&self) -> Remake {
        Remake {
            user_dir: self.user_dir(),
            install: self.root.as_ref().map(|r| r.join("install")),
            rare_chars: self.rare.clone(),
        }
    }

    /// A setting-line answered here: Some(remake) where the engine is to be remade, None if not one of these.
    pub fn set(&mut self, e: &mut Engines, name: &str, f: &[&str], out: &mut String) -> Option<Option<Remake>> {
        match name {
            "userdir" => {
                let root = fresh_dir();
                std::fs::write(root.join("install"), f[1]).expect("the install file");
                self.root = Some(root);
                return Some(Some(self.remake()));
            }
            "reopen" => return Some(Some(self.remake())),
            "rare" => {
                self.rare = if f[1] == "-" { String::new() } else { lossy(&unesc(f[1])) };
                return Some(Some(self.remake()));
            }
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
            "?charsyl" => {
                let all = e.char_syllables(&crate::learn::Simplifier::none());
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
                for (text, words) in e.same_codes(&texts(&f[1..]), &ims) {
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
            _ => return false,
        }
        true
    }

    /// A management-door op of these lines, or None.
    pub fn op(&mut self, e: &mut Engines, f: &[&str]) -> Option<LearningOp> {
        let at = |k: usize| -> usize { f[k].parse().expect("an index") };
        Some(match f[0] {
            "!removewords" => {
                let all = e.user_words(kind(f[1]));
                let words: Vec<UserWord> = if f[2] == "all" {
                    all
                } else {
                    f[2].split(',').map(|i| all[i.parse::<usize>().unwrap()].clone()).collect()
                };
                LearningOp::RemoveWords(words)
            }
            "!restorecorrection" => LearningOp::RestoreCorrection(texts(f)),
            "!resettableorder" => LearningOp::ResetTableOrder(u16s(f[1])),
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
        if let Some(root) = &self.root {
            let _ = std::fs::remove_dir_all(root);
        }
    }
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
