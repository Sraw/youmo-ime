// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Measures the engine: how right it is on typed sets, what it learns, and what each key costs. The sets are
//! `lib/ime-eval/data`'s; the data a release would ship, built by `youmo-dict`.

mod abbreviations;
mod args;
mod audit_2a;
mod aux_direct;
mod data_check;
mod engine;
mod english;
mod glide;
mod key_times;
mod key_work;
mod learn_ux;
mod learner;
mod mark_readings;
mod metrics;
mod pinyin;
mod random;
mod reads;
mod sets;
mod stroke_recall;
mod stroke_sentences;
mod strokes;
mod table;
mod table_blind;
mod table_grouped;
mod table_sentences;
mod table_words;
mod touch;
mod tuning;
mod typed;
mod typist;
mod voice_post;

use args::{Command, Options};
use metrics::{flips, flips_table, score as scores, table as scores_table};
use sets::{RunResult, Sample};
use std::io::Write;

#[global_allocator]
static COUNTED: audit_2a::Counted = audit_2a::Counted;

/// What stopped a command, and the exit code: 1 a run that failed, 2 one asked wrongly.
#[derive(Clone, Debug)]
pub struct Fail(pub String, pub i32);

pub type Result<T> = std::result::Result<T, Fail>;

pub fn fail<T>(why: String) -> Result<T> {
    Err(Fail(why, 1))
}

pub fn usage<T>(why: String) -> Result<T> {
    Err(Fail(why, 2))
}

/// Asked wrongly unless it holds.
#[macro_export]
macro_rules! ensure {
    ($holds:expr, $($why:tt)*) => {
        if !$holds {
            return $crate::usage(format!($($why)*));
        }
    };
}

pub fn read(path: &str) -> Result<String> {
    std::fs::read_to_string(path).or_else(|e| fail(format!("{path}: {e}")))
}

pub fn write_lines(path: &str, lines: impl IntoIterator<Item = String>) -> Result<()> {
    let write = || {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
        lines.into_iter().try_for_each(|l| writeln!(out, "{l}"))?;
        out.flush()
    };
    write().or_else(|e: std::io::Error| fail(format!("{path}: {e}")))
}

fn read_set(path: &str) -> Result<Vec<Sample>> {
    sets::parse(&read(path)?)
}

/// A set under its header, which says how it was made.
fn write_set(path: &str, header: String, samples: &[Sample]) -> Result<()> {
    let head = [
        "# SPDX-License-Identifier: LGPL-2.1-or-later".to_string(),
        "# SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors".to_string(),
        format!("# {header}"),
    ];
    write_lines(path, head.into_iter().chain(samples.iter().map(sets::line)))
}

/// The samples [convert] keeps, as they were: what another keyboard's set is compared with.
fn write_same(
    o: &Options,
    header: String,
    samples: &[Sample],
    convert: impl Fn(&[Sample]) -> Vec<Sample>,
) -> Result<()> {
    let Some(path) = o.get("same") else { return Ok(()) };
    let same: Vec<Sample> = samples.iter().filter(|s| !convert(std::slice::from_ref(s)).is_empty()).cloned().collect();
    write_set(path, header, &same)
}

const LEFT_OUT: &str = "samples without one exact reading left out";

fn to_shuangpin(operands: &[String], o: &Options) -> Result<i32> {
    let (name, set) = (&operands[0], &operands[1]);
    let Some(scheme) = typed::shuangpin(name) else { return usage(format!("no 双拼 scheme {name}")) };
    let on = o.get("keys");
    let keys = match on {
        None => None,
        Some(k) => match typed::shuangpin_keys(k) {
            None => {
                return usage(format!("shuangpin: --keys 18, 14, nine or a layout's own groups (qw,er,…), not {k}"));
            }
            keys => keys,
        },
    };
    if let Some(why) = on.and_then(|k| typed::not_offered(name, k)) {
        return usage(format!("shuangpin: {why}"));
    }
    let samples = read_set(set)?;
    let convert = |of: &[Sample]| typed::in_shuangpin(of, scheme, keys);
    let converted = convert(&samples);
    let on = on.map(|k| format!(" on the {}", if k == "nine" { "nine keys".into() } else { format!("{k} keys") }));
    let on = on.unwrap_or_default();
    write_set(&operands[2], format!("{set} typed in {name} 双拼{on} by `shuangpin`; {LEFT_OUT}"), &converted)?;
    write_same(o, format!("{set}: the samples `shuangpin` typed, as they were"), &samples, convert)?;
    println!("{} of {} samples typed in {name}{on}", converted.len(), samples.len());
    Ok(0)
}

fn to_t9(operands: &[String], o: &Options) -> Result<i32> {
    let set = &operands[0];
    let presses = o.one_of("presses", &["once", "letters"])?.unwrap_or("once");
    let on = o.get("keys").unwrap_or("nine");
    ensure!(presses == "once" || on == "nine", "t9: --presses {presses} is the nine keys' alone, not --keys {on}");
    let Some(keys) = typed::t9_keys(on) else {
        return usage(format!("t9: no keys {on}"));
    };
    let samples = read_set(set)?;
    let convert = |of: &[Sample]| typed::on_nine_keys(of, presses == "letters", keys);
    let converted = convert(&samples);
    write_set(
        &operands[1],
        format!("{set} typed on the {on} keys by `t9`, keys pressed {presses}; {LEFT_OUT}"),
        &converted,
    )?;
    write_same(o, format!("{set}: the samples `t9` typed, as they were"), &samples, convert)?;
    println!("{} of {} samples typed on the {on} keys", converted.len(), samples.len());
    Ok(0)
}

fn to_zhuyin(operands: &[String], o: &Options) -> Result<i32> {
    let set = &operands[0];
    let on = o.one_of("keys", &["nine", "full"])?.unwrap_or("full");
    let Some(keys) = typed::zhuyin_keys(on) else { return usage(format!("zhuyin: no keys {on}")) };
    let tones = match o.get("tones") {
        None => None,
        Some(lists) => {
            let (chars, phrases) = lists.split_once(',').unwrap_or((lists, ""));
            let phrases = if phrases.is_empty() { String::new() } else { read(phrases)? };
            Some(typed::Tones::of_lists(&read(chars)?, &phrases))
        }
    };
    let samples = read_set(set)?;
    let converted = typed::in_zhuyin(&samples, keys, tones.as_ref());
    let toned = if tones.is_some() { ", tones typed" } else { "" };
    write_set(&operands[1], format!("{set} typed in zhuyin on {on} keys by `zhuyin`{toned}; {LEFT_OUT}"), &converted)?;
    println!("{} of {} samples typed in zhuyin", converted.len(), samples.len());
    Ok(0)
}

fn to_slips(operands: &[String], o: &Options) -> Result<i32> {
    let set = &operands[0];
    let samples = read_set(set)?;
    let (slips, typed) = match o.get("scheme") {
        None => (typed::slips(&samples), String::new()),
        Some(name) => {
            let Some(scheme) = typed::shuangpin(name) else { return usage(format!("no 双拼 scheme {name}")) };
            (typed::shuangpin_slips(&samples, scheme), format!(" typed in 双拼 {name}"))
        }
    };
    let how = "with one syllable mixed up or slipped, by `slips`; the tag says how";
    write_set(&operands[1], format!("{set}{typed} {how}"), &slips)?;
    println!("{} samples", slips.len());
    Ok(0)
}

/// Accuracy and time of a run by tag, next to a [baseline](operands)'s with the samples that flipped.
fn score(operands: &[String], o: &Options) -> Result<i32> {
    let half = o.one_of("half", &sets::HALVES)?;
    let samples = read_set(&operands[0])?;
    let results = RunResult::parse(&read(&operands[1])?)?;
    let baseline = operands.get(2).map(|p| RunResult::parse(&read(p)?)).transpose()?;
    let of = scores(&samples, &results, half);
    let before = baseline.as_ref().map(|b| scores(&samples, b, half));
    println!("{}", scores_table(&of, before.as_deref()));
    if let Some(baseline) = &baseline {
        println!("\n{}", flips_table(&flips(&samples, &results, baseline, half)));
    }
    Ok(0)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = args::run(COMMANDS, &args).unwrap_or_else(|Fail(why, code)| {
        eprintln!("{why}");
        code
    });
    std::process::exit(code);
}

const COMMANDS: &[Command] = &[
    Command {
        name: "score",
        usage: "<set.tsv> <result.tsv> [<baseline-result.tsv>] [--half <half>]",
        operands: (2, 3),
        options: "half",
        run: score,
    },
    Command {
        name: "pinyin",
        usage: "<pinyin.data> <set.tsv> <result.tsv> [--scheme <scheme>] [--fuzzy all|<pair>,... [--fuzzy-cost <log10>]] [--half <half>] [--neighbours on|off] [--corrections twice,missed,swapped] [--typos on|off] [--latin on|off] [--tier low|medium|high --models <dir>] [--beam <n>] [--sentences <n>] [--layers <name>=<log10>,...] [--pack <file.words>] [--merged <dictionary.txt> [--stale]] [--threads <n>] [--taps <hand>:<α>[:<seed>]] [--sp-abbrev off|<extra penalty>] [--history <words.txt>] [--touch <keyboard>:<hand>:<clean|slip|miss|twice|swap>[:<seed>] [--places on|off] [--touched <set.tsv>]]",
        operands: (3, 3),
        options: "scheme fuzzy fuzzy-cost half neighbours corrections typos latin tier models beam sentences layers pack merged stale threads taps sp-abbrev history touch touched places",
        run: pinyin::command,
    },
    Command {
        name: "predict",
        usage: "<pinyin.data> <predict.tsv> [--offers <out.tsv>] [--threads <n>] [--rerank <model.safetensors> [--weight <w>]]",
        operands: (2, 2),
        options: "offers threads rerank weight",
        run: reads::predict,
    },
    Command {
        name: "english",
        usage: "<english.data> <sentences.txt> [--keys nine] [--noise <rate>] [--hand <s0.2>] [--max-correction <cost>] [--misses <out.tsv>] [--threads <n>]",
        operands: (2, 2),
        options: "keys noise hand max-correction misses threads",
        run: english::command,
    },
    Command {
        name: "english-glide",
        usage: "<english.data> <sentences.txt> [--wobble <key widths>] [--shape <w>] [--proximity <w>] [--edges <w>] [--corner <w>] [--turn <cos>] [--near <r>] [--ends <r>] [--misses <out.tsv>] [--threads <n>]",
        operands: (2, 2),
        options: "wobble shape proximity edges corner turn near ends misses threads",
        run: glide::english,
    },
    Command {
        name: "pinyin-glide",
        usage: "<pinyin.data> <set.tsv> [--syllables <n; 0, the words>] [--word <letters>] [--shuangpin <scheme, as EngineSettings names it>] [--keys nine [--fuzzy off|all|<pair>,...]] [--table <x.data>] [--wobble <key widths>] [--shape <w>] [--proximity <w>] [--edges <w>] [--corner <w>] [--turn <cos>] [--near <r>] [--ends <r>] [--misses <out.tsv>]",
        operands: (2, 2),
        options: "syllables word shuangpin keys fuzzy table wobble shape proximity edges corner turn near ends misses",
        run: glide::pinyin,
    },
    Command {
        name: "table-blind",
        usage: "<data dir> <text.txt or set.tsv>... [--tables <preset>,...] [--tiers low,medium,high] [--sight <how often looking>,...] [--own <words>,...] [--slip <p>] [--spell <p>] [--by-place on|off] [--chars <n a text>] [--day <chars>] [--seed <n>] [--threads <n>] [--out <out.tsv>]",
        operands: (2, usize::MAX),
        options: "tables tiers sight own slip spell by-place chars day seed threads out",
        run: table_blind::command,
    },
    Command {
        name: "table-words",
        usage: "<data dir> <text.txt or set.tsv>... [--labels <word, W|P|X>.tsv] [--tables <preset>,...] [--spell <p>,...] [--own <words>,...] [--chars <n a text>] [--seed <n>] [--threads <n>] [--out <words.tsv>]",
        operands: (2, usize::MAX),
        options: "labels tables spell own chars seed threads out",
        run: table_words::command,
    },
    Command {
        name: "key-times",
        usage: "<data dir> <set.tsv> [--tables <preset>,...] [--tiers low,medium,high] [--own <words>,...] [--imported <words>] [--new-words <n>] [--limit <samples>] [--seed <n>]",
        operands: (2, 2),
        options: "tables tiers own imported new-words limit seed",
        run: key_times::command,
    },
    Command {
        name: "predict-learn",
        usage: "<pinyin.data> <set.tsv> [--user-weight <w>] [--continuations on|off]",
        operands: (2, 2),
        options: "user-weight continuations",
        run: reads::predict_learn,
    },
    Command {
        name: "history",
        usage: "<pinyin.data> <words> <history.txt>",
        operands: (3, 3),
        options: "",
        run: learner::history,
    },
    Command {
        name: "history-log",
        usage: "<pinyin.data> <history.txt> <learn.log>",
        operands: (3, 3),
        options: "",
        run: learner::history_log,
    },
    Command {
        name: "mark-readings",
        usage: "<pinyin.data> <stroke.data> <out.tsv> <set.tsv>... [--keys t9,g14,g18,luan17,zy9,sp9] [--half tune|held-out] [--limit <n>] [--tier low|medium|high] [--models <dir>] [--threads <n>]",
        operands: (4, usize::MAX),
        options: "keys half limit tier models threads",
        run: mark_readings::command,
    },
    Command {
        name: "aux-direct",
        usage: "<pinyin.data> <set.tsv> <auxcode.data> [--scheme <name>] [--codes on] [--limit <n>] [--neighbours on] [--corrections twice,missed,swapped] [--touch <keyboard>:<hand>:<clean|slip|miss|twice|swap>[:<seed>]] [--tier low|medium|high] [--models <dir>] [--threads <n>]",
        operands: (3, 3),
        options: "scheme codes limit neighbours corrections touch tier models threads",
        run: aux_direct::command,
    },
    Command {
        name: "predict-set",
        usage: "<pinyin.data> <set.tsv> <predict.tsv>",
        operands: (3, 3),
        options: "",
        run: reads::predict_set,
    },
    Command {
        name: "sentences",
        usage: "<pinyin.data> <set.tsv> <out.tsv> [--scheme <scheme>] [--neighbours on|off] [--beam <n>] [--sentences <n>] [--threads <n>]",
        operands: (3, 3),
        options: "scheme neighbours beam sentences threads",
        run: pinyin::sentences,
    },
    Command {
        name: "voice-post",
        usage: "<seg-set.jsonl>... [--source app|top|tagged] [--tagger <polish-tagger.json>] [--guard on|off] [--fun-marks strip|keep] [--misses <out.tsv>] [--texts <out.tsv>] [--writing units[,<rules.txt>]|<rules.txt>] [--words <words.tsv> --data <engine-assets dir> [--bonus <added>,<learned>] [--picked <out dir>]]",
        operands: (1, usize::MAX),
        options: "source tagger guard fun-marks misses texts writing words data bonus picked",
        run: voice_post::command,
    },
    Command {
        name: "lm",
        usage: "<model.safetensors> <context> <text>...",
        operands: (3, usize::MAX),
        options: "",
        run: reads::lm,
    },
    Command {
        name: "shuangpin",
        usage: "<scheme> <set.tsv> <shuangpin-set.tsv> [--keys 18|14|nine|<qw,er,…>] [--same <set-kept.tsv>]",
        operands: (3, 3),
        options: "keys same",
        run: to_shuangpin,
    },
    Command {
        name: "t9",
        usage: "<set.tsv> <t9-set.tsv> [--presses once|letters] [--keys nine|14|18|<qw,er,…>] [--same <set-kept.tsv>]",
        operands: (2, 2),
        options: "presses keys same",
        run: to_t9,
    },
    Command {
        name: "zhuyin",
        usage: "<set.tsv> <zhuyin-set.tsv> [--keys nine|full] [--tones <chars.txt>[,<phrases.txt>]]",
        operands: (2, 2),
        options: "keys tones",
        run: to_zhuyin,
    },
    Command {
        name: "slips",
        usage: "<set.tsv> <slip-set.tsv> [--scheme <双拼 scheme>]",
        operands: (2, 2),
        options: "scheme",
        run: to_slips,
    },
    Command {
        name: "tune",
        usage: "<pinyin.data> <set.tsv> <slip-set.tsv> [--threads <n>]",
        operands: (3, 3),
        options: "threads",
        run: tuning::command,
    },
    Command {
        name: "ksc",
        usage: "<pinyin.data> <set.tsv> [--scheme <scheme>] [--fuzzy all|<pair>,...] [--half <half>] [--tier low|medium|high --models <dir>] [--user] [--merged <source>] [--imports <list>] [--threads <n>] [--outcomes <out.tsv>]",
        operands: (2, 2),
        options: "scheme fuzzy half tier models user merged imports threads outcomes",
        run: learner::ksc,
    },
    Command {
        name: "data-check",
        usage: "<asset dir>...",
        operands: (1, usize::MAX),
        options: "",
        run: data_check::command,
    },
    Command {
        name: "key-work",
        usage: "<pinyin.data> <dir of the sets>",
        operands: (2, 2),
        options: "",
        run: key_work::command,
    },
    Command {
        name: "sp-abbreviations",
        usage: "<pinyin.data> <pinyin-chat.tsv> [--tier low|medium|high --models <dir>] [--threads <n>]",
        operands: (2, 2),
        options: "tier models threads",
        run: abbreviations::command,
    },
    Command {
        name: "learn",
        usage: "<pinyin.data> <set.tsv> [--scheme <scheme>] [--fuzzy all|<pair>,...] [--neighbours on|off] [--tier low|medium|high --models <dir>] [--pack <file.words>] [--misses <out.tsv>] [--user-counts full|none|multi] [--short-guard on|off]",
        operands: (2, 2),
        options: "scheme fuzzy neighbours tier models pack misses user-counts short-guard",
        run: learner::learn,
    },
    Command {
        name: "learn-ux",
        usage: "<pinyin.data> <script.txt or a directory of them> [--seed <commits>] [--gate] [--tier low|medium|high --models <dir>] [--user-counts full|none|multi] [--short-guard on|off]",
        operands: (2, 2),
        options: "seed gate tier models user-counts short-guard",
        run: learn_ux::command,
    },
    Command {
        name: "strokes",
        usage: "<pinyin.data> <stroke.data> <set.tsv> [--scheme <scheme>] [--look-ahead <n>] [--first-char] [--tier low|medium|high --models <dir>]",
        operands: (3, 3),
        options: "scheme look-ahead first-char tier models",
        run: strokes::filter,
    },
    Command {
        name: "stroke-input",
        usage: "<pinyin.data> <stroke.data> <set.tsv> [--split] [--limit <n>]",
        operands: (3, 3),
        options: "split limit",
        run: strokes::input,
    },
    Command {
        name: "stroke-sentences",
        usage: "<pinyin.data> <stroke.data> <set.tsv>... [--strokes 1,2,3,4,all] [--limit <n>] [--page <n>] [--misses <out.tsv>]",
        operands: (3, usize::MAX),
        options: "strokes limit page misses",
        run: stroke_sentences::command,
    },
    Command {
        name: "stroke-recall",
        usage: "<data dir> <text.txt or set.tsv>... [--limit <lines>]",
        operands: (2, usize::MAX),
        options: "limit",
        run: stroke_recall::command,
    },
    Command {
        name: "readings",
        usage: "<pinyin.data> <readings.tsv> [--typed] [--misses <out.tsv>] [--gate]",
        operands: (2, 2),
        options: "typed misses gate",
        run: reads::readings,
    },
    Command { name: "chars", usage: "<pinyin.data>", operands: (1, 1), options: "", run: reads::chars },
    Command {
        name: "handwriting",
        usage: "<pinyin.data> <rows.tsv> [--weights <ink weight>,... (one with --models)] [--alternatives <n>] [--limit <rows>] [--tier low|medium|high --models <dir> [--model-weights <w>,...]]",
        operands: (2, 2),
        options: "weights models alternatives limit tier model-weights",
        run: reads::handwriting,
    },
    Command {
        name: "table",
        usage: "<table.data> <set.tsv> [--preset <preset> [--pinyin <pinyin.data> [--tier low|medium|high --models <dir>]]]",
        operands: (2, 2),
        options: "preset pinyin tier models",
        run: table::command,
    },
    Command {
        name: "audit-2a",
        usage: "<text pack's directory> <work dir> <probe>,...|seed:<sets dir> [--rounds <n>] [--level LOW|MEDIUM|HIGH] [--seeds <user>,...]",
        operands: (3, 3),
        options: "rounds level seeds",
        run: audit_2a::command,
    },
    Command {
        name: "table-grouped",
        usage: "<table.data> <pinyin.data> <set.tsv> --table <preset> [--keys 26|18|17|14|9|6|<rows by /, keys by ,>] [--typing full|simple|table] [--tier low|medium --models <dir>; without, the table's order] [--picked-char <log10>|off] [--by-place on|off] [--hand <σ, TouchSim's: s0.2side>] [--learned] [--own <words>] [--merged <words>] [--top on|off] [--half tune|held-out] [--threads <n>] [--misses <out.tsv>] [--scan <strings of keys>]",
        operands: (3, 3),
        options: "table keys typing tier models picked-char by-place hand learned own merged top half threads misses scan",
        run: table_grouped::command,
    },
    Command {
        name: "table-sentences",
        usage: "<table.data> <pinyin.data> <set.tsv> --table <preset> [--keys 26|18|17|14|9|<rows by /, keys by ,>] [--codes short,full,chars,mixed,some,half,pinyin] [--tier low|medium|high --models <dir>] [--half tune|held-out] [--limit <n>] [--threads <n>] [--misses <out.tsv>] [--type <codes>] [--learn <times>]",
        operands: (3, 3),
        options: "table keys codes tier models half limit threads misses type learn",
        run: table_sentences::command,
    },
    Command {
        name: "table-slips",
        usage: "<table.data> <set.tsv> [--preset <preset>] [--hand <σ, TouchSim's: s0.2>] [--seed <n>] [--half tune|held-out] [--floor <log10>] [--topping-floor <log10>] [--words <pinyin.data>] [--plan whole|prefix] [--misses <out.tsv>] [--touched <out.tsv>]",
        operands: (2, 2),
        options: "preset hand seed half floor topping-floor words plan misses touched",
        run: table::slips,
    },
];
