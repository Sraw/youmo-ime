// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `youmo-engine`: the Rust engine run from the command line, to compare it with the Kotlin one.
//!
//! - `dump <pinyin.data> <inputs> [--no-typos]`: each input line decoded from scratch, in the format of
//!   ime-eval's `decode-dump`, so the two outputs compare byte for byte.
//! - `bench <pinyin.data> <inputs> [rounds]`: decode times, whole inputs and every key prefix.
//! - `user-dump <pinyin.data> <script> <learn.fxlr> [<merged.ymd>]`: a user model made from the log as the script
//!   says, and the decoder over it, in the lines of ime-eval's UserDump.
//! - `dict-compile <pinyin.data> <out.ymd> <source>...`: libime text dictionaries merged into a user dictionary, as
//!   DictionaryCompiler makes it over the same base; the counts and time on stderr.
//! - `stroke-dump <pinyin.data> <stroke.data> <inputs> [--charinfo <charinfo.data>]`: 笔画's lists for a script, in
//!   the format of ime-eval's `stroke-dump`; the time to make the index and to run the script on stderr.
//! - `table-dump <table.data> <inputs> [<pinyin.data>]`: each code's candidates in a table, in the format of
//!   ime-eval's `table-dump`; the pinyin data's model weighs them where the script turns it on.
//! - `english-dump <english.data> <script>`: an English script read, in the format of ime-eval's `english-dump`.
//! - `english-bench <english.data> <script> [rounds]`: the same script's reads timed.
//! - `english-session-dump <english.data> <script>`: an English session driven by a script, in the format of
//!   ime-eval's `english-session-dump`.
//! - `rerank-dump <model.safetensors> <large.safetensors|-> <inputs>`: the sentence reranker's scores and picks
//!   ([`rerank_dump`]).
//! - `phrase-dump <dir> <inputs> [--charinfo <charinfo.data>] [--words <pinyin.data>]`: the phrase lookups' answers
//!   for a script over the dir's chaizi.txt, emoji.txt, phrases.txt, common.txt and guesses.tsv, in the format of
//!   ime-eval's `phrase-dump`.
//! - `reading-dump <pinyin.data> <charinfo.data> <inputs> [--strokes <stroke.data>]`: candidates' readings, cards
//!   and tones for a script, in the format of ime-eval's `reading-dump`.
//! - `session-dump <pinyin.data> <script>`: a pinyin session driven by a script, each step's snapshot and answers,
//!   in the format of ime-eval's `session-dump`; the time to run it on stderr.
//! - `engine-dump <pinyin.data> <script> [<dir>[:<dir>...]]`: the engine driven through its doors by a script, in the
//!   format of ime-eval's `engine-dump`; optional files (emoji, 拆字) under the dirs as the text pack lays them out, the
//!   first dir holding a file giving it. A directory for the script: each `*.script` in it, the data read once, its
//!   lines to `*.rust` beside it (the UAT replay's, `uat-rust`).
//! - `stroke-session-dump <pinyin.data> <stroke.data> <script> [--charinfo <charinfo.data>]`: the 笔画 sessions
//!   driven by a script, in the format of ime-eval's `stroke-session-dump`; the times to make and run on stderr.
//! - `table-session-dump <table.data> <pinyin.data> <script>`: a table session driven by a script, the pinyin data
//!   its word model and lookup, in the format of ime-eval's `table-session-dump`; the time to run it on stderr.
//! - `glide-session-dump <pinyin.data> <script> [--table <table.data> --name <kind>]` and
//!   `handwriting-session-dump <pinyin.data> <script>`: glides on a stand-in input method, and handwriting alone or
//!   under an InkOver, in the formats of ime-eval's commands of those names.

mod rerank_dump;
mod voice_post;

use std::io::{BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;
use youmo_engine::data::{CharInfo, CodeTable, ModelScorer, NO_WORD, WordIndex};
use youmo_engine::english::EnglishData;
use youmo_engine::lattice::{Decoder, DecoderParts, ModelScores, TextWords};
use youmo_engine::phrase::dump::{PhraseData, PhraseDump, PhraseTexts};
use youmo_engine::reading::dump::ReadingDump;
use youmo_engine::stroke::char_score;
use youmo_engine::stroke::dump::{StrokeDump, StrokeParts};
use youmo_engine::stroke::session_dump::StrokeSessionData;
use youmo_engine::stroke::{Mainland, StrokeIndex, StrokeWords, Strokes};
use youmo_engine::table::TableDictionary;
use youmo_engine::user::{DictionaryFile, dictionary_compiler};
use youmo_engine::{PinyinData, PinyinSegmenter, Segmenter};

fn usage() -> ExitCode {
    eprintln!(
        "usage: youmo-engine dump <pinyin.data> <inputs> [--no-typos]\n       youmo-engine bench <pinyin.data> <inputs> [rounds]\n       youmo-engine stroke-dump <pinyin.data> <stroke.data> <inputs> [--charinfo <charinfo.data>]\n       youmo-engine table-dump <table.data> <inputs> [<pinyin.data>]\n       youmo-engine english-dump <english.data> <script>\n       youmo-engine english-bench <english.data> <script> [rounds]\n       youmo-engine english-session-dump <english.data> <script>\n       youmo-engine rerank-dump <model.safetensors> <large.safetensors|-> <inputs>\n       youmo-engine user-dump <pinyin.data> <script> <learn.fxlr> [<merged.ymd>]\n       youmo-engine dict-compile <pinyin.data> <out.ymd> <source>...\n       youmo-engine phrase-dump <dir> <inputs> [--charinfo <charinfo.data>] [--words <pinyin.data>]\n       youmo-engine reading-dump <pinyin.data> <charinfo.data> <inputs> [--strokes <stroke.data>]\n       youmo-engine session-dump <pinyin.data> <script>\n       youmo-engine engine-dump <pinyin.data> <script|dir> [<dir>[:<dir>...]]\n       youmo-engine stroke-session-dump <pinyin.data> <stroke.data> <script> [--charinfo <charinfo.data>]\n       youmo-engine table-session-dump <table.data> <pinyin.data> <script>\n       youmo-engine glide-session-dump <pinyin.data> <script> [--table <table.data> --name <kind>]\n       youmo-engine handwriting-session-dump <pinyin.data> <script>\n       youmo-engine voice-post <clips.tsv>"
    );
    ExitCode::from(2)
}

fn stats(out: &mut impl Write, name: &str, ns: &mut [u64]) -> std::io::Result<()> {
    ns.sort_unstable();
    let n = ns.len().max(1);
    let sum: u64 = ns.iter().sum();
    let pct = |p: f64| ns.get(((p * n as f64) as usize).min(n - 1)).copied().unwrap_or(0) as f64 / 1000.0;
    writeln!(
        out,
        "{name}\tcalls={}\tmean_us={:.1}\tp50_us={:.1}\tp95_us={:.1}\tp99_us={:.1}\tmax_us={:.1}",
        ns.len(),
        sum as f64 / n as f64 / 1000.0,
        pct(0.5),
        pct(0.95),
        pct(0.99),
        ns.last().copied().unwrap_or(0) as f64 / 1000.0
    )
}

fn map(path: &str) -> std::io::Result<memmap2::Mmap> {
    let file = std::fs::File::open(path)?;
    // SAFETY: the file is read only, and nothing here writes it while it is mapped.
    unsafe { memmap2::Mmap::map(&file) }
}

fn engine_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let data_map = map(&args[2])?;
    let data = PinyinData::open(&data_map, false)?;
    let blobs = Roots(args.get(4).map(|d| d.split(':').map(std::path::PathBuf::from).collect()).unwrap_or_default());
    let started = Instant::now();
    let given = std::path::Path::new(&args[3]);
    if given.is_dir() {
        let mut scripts: Vec<std::path::PathBuf> = std::fs::read_dir(given)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "script"))
            .collect();
        scripts.sort();
        let texts = scripts
            .iter()
            .map(|p| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display())))
            .collect::<Result<Vec<_>, _>>()?;
        let mut failed = None;
        youmo_engine::runtime::dump::run_each(&data, &blobs, texts, |n, lines| {
            if let Err(e) = std::fs::write(scripts[n].with_extension("rust"), lines) {
                failed.get_or_insert(e);
            }
        });
        if let Some(e) = failed {
            return Err(e.into());
        }
        eprintln!("scripts\t{}\trun_ms\t{:.1}", scripts.len(), started.elapsed().as_secs_f64() * 1000.0);
        return Ok(());
    }
    let script = std::fs::read_to_string(given)?;
    let mut lines = String::new();
    youmo_engine::runtime::dump::run(&data, &blobs, &script, &mut lines);
    eprintln!("run_ms\t{:.1}", started.elapsed().as_secs_f64() * 1000.0);
    std::io::stdout().lock().write_all(lines.as_bytes())?;
    Ok(())
}

/// The engine's optional files under each of the dirs in turn, as the dumps' `DumpBlobs` reads one.
struct Roots(Vec<std::path::PathBuf>);

impl youmo_engine::runtime::assets::Blobs for Roots {
    fn load(&self, name: &str) -> std::io::Result<youmo_engine::runtime::assets::Bytes> {
        match self.0.iter().map(|d| d.join(name)).find(|p| p.is_file()) {
            Some(p) => std::fs::read(p).map(Into::into),
            None => Err(std::io::Error::new(std::io::ErrorKind::NotFound, name.to_string())),
        }
    }
}

fn session_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let data_map = map(&args[2])?;
    let data = PinyinData::open(&data_map, false)?;
    let script = std::fs::read_to_string(&args[3])?;
    let started = Instant::now();
    let mut lines = String::new();
    youmo_engine::session::dump::run(&data, &script, &mut lines);
    eprintln!("run_ms\t{:.1}", started.elapsed().as_secs_f64() * 1000.0);
    std::io::stdout().lock().write_all(lines.as_bytes())?;
    Ok(())
}

/// `glide-session-dump <pinyin.data> <script> [--table <table.data> --name <kind>]` and
/// `handwriting-session-dump <pinyin.data> <script>`.
fn wrapping_session_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|at| args.get(at + 1));
    let data_map = map(&args[2])?;
    let data = PinyinData::open(&data_map, false)?;
    let script = std::fs::read_to_string(&args[3])?;
    let started = Instant::now();
    let mut lines = String::new();
    if args[1] == "glide-session-dump" {
        let table_map = option("--table").map(|p| map(p)).transpose()?;
        let table =
            table_map.as_ref().map(|m| CodeTable::open(m, false)).transpose()?.map(TableDictionary::new).transpose()?;
        let name = option("--name").map_or("", String::as_str);
        youmo_engine::glide::dump::run(&data, table.map(std::rc::Rc::new), name, &script, &mut lines);
    } else {
        youmo_engine::handwriting::session_dump::run(&data, &script, &mut lines);
    }
    eprintln!("run_ms\t{:.1}", started.elapsed().as_secs_f64() * 1000.0);
    std::io::stdout().lock().write_all(lines.as_bytes())?;
    Ok(())
}

fn user_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let data_map = map(&args[2])?;
    let data = PinyinData::open(&data_map, false)?;
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let script = std::fs::read_to_string(&args[3])?;
    let script: Vec<&str> = script.lines().filter(|l| l.starts_with('#') || l.starts_with('@')).collect();
    let log = std::fs::read(args.get(4).ok_or("a learn.fxlr")?)?;
    let merged_map = args.get(5).map(|p| map(p)).transpose()?;
    let merged = merged_map.as_ref().map(|m| DictionaryFile::open(m, true)).transpose()?;
    let lines = youmo_engine::user::dump::run(&data, &index, merged.as_ref(), &log, &script);
    let mut out = BufWriter::new(std::io::stdout().lock());
    out.write_all(lines.as_bytes())?;
    out.flush()?;
    Ok(())
}

fn dict_compile(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let data_map = map(&args[2])?;
    let data = PinyinData::open(&data_map, false)?;
    let texts = args[4..].iter().map(std::fs::read_to_string).collect::<Result<Vec<_>, _>>()?;
    let lines: Vec<Vec<&str>> = texts.iter().map(|t| t.lines().collect()).collect();
    let sources: Vec<&[&str]> = lines.iter().map(Vec::as_slice).collect();
    let names: Vec<&str> = args[4..].iter().map(|p| p.rsplit('/').next().unwrap_or(p)).collect();
    let started = Instant::now();
    let made = dictionary_compiler::compile(&sources, "cli", "", &dictionary_compiler::in_base(&data), &names)?;
    let took = started.elapsed();
    std::fs::write(&args[3], &made.bytes)?;
    let (words, base, unread) = (made.words, made.in_base, made.unread);
    eprintln!("{words} words, {base} in the base, {unread} unread; {:.0} ms", took.as_secs_f64() * 1e3);
    Ok(())
}

fn stroke_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (data_map, table_map) = (map(&args[2])?, map(&args[3])?);
    let script = std::fs::read_to_string(&args[4])?;
    let info_map = match args.iter().position(|a| a == "--charinfo") {
        Some(at) => Some(map(args.get(at + 1).ok_or("--charinfo needs a file")?)?),
        None => None,
    };
    let started = Instant::now();
    let data = PinyinData::open(&data_map, false)?;
    let char_info = info_map.as_ref().map(|m| CharInfo::open(m, false)).transpose()?;
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let strokes = Strokes::new(CodeTable::open(&table_map, false)?, char_score(&data, &index))?;
    let words = StrokeWords::of(&strokes, &data, &index);
    let parts =
        StrokeParts { data: &data, index: &index, strokes: &strokes, words: &words, char_info: char_info.as_ref() };
    let mut dump = StrokeDump::new(&parts);
    let made = started.elapsed();
    let (mut lines, mut out) = (String::new(), BufWriter::new(std::io::stdout().lock()));
    let ran = Instant::now();
    for line in script.lines() {
        dump.line(line, &mut lines)?;
    }
    let ran = ran.elapsed();
    out.write_all(lines.as_bytes())?;
    out.flush()?;
    eprintln!(
        "made in {:.0} ms ({} word places); script in {:.0} ms",
        made.as_secs_f64() * 1e3,
        words.places(),
        ran.as_secs_f64() * 1e3
    );
    Ok(())
}

fn stroke_session_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (data_map, table_map) = (map(&args[2])?, map(&args[3])?);
    let script = std::fs::read_to_string(&args[4])?;
    let info_map = match args.iter().position(|a| a == "--charinfo") {
        Some(at) => Some(map(args.get(at + 1).ok_or("--charinfo needs a file")?)?),
        None => None,
    };
    let started = Instant::now();
    let data = PinyinData::open(&data_map, false)?;
    let char_info = info_map.as_ref().map(|m| CharInfo::open(m, false)).transpose()?;
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let strokes = Strokes::new(CodeTable::open(&table_map, false)?, char_score(&data, &index))?;
    let words = StrokeWords::of(&strokes, &data, &index);
    let text_words = TextWords::new(&data.model, &index, ModelScores(&data.model));
    let orders: &dyn Mainland = match char_info.as_ref() {
        Some(c) => c,
        None => &(),
    };
    let (with_mainland, without) = (StrokeIndex::new(&strokes, orders), StrokeIndex::new(&strokes, &()));
    let d = StrokeSessionData {
        data: &data,
        index: &index,
        strokes: &strokes,
        words: std::rc::Rc::new(words),
        text_words: &text_words,
        with_mainland: std::rc::Rc::new(with_mainland),
        without: std::rc::Rc::new(without),
        char_info: char_info.as_ref(),
    };
    let made = started.elapsed();
    let ran = Instant::now();
    let mut lines = String::new();
    youmo_engine::stroke::session_dump::run(&d, &script, &mut lines);
    let ran = ran.elapsed();
    let mut out = BufWriter::new(std::io::stdout().lock());
    out.write_all(lines.as_bytes())?;
    out.flush()?;
    eprintln!("made in {:.0} ms; script in {:.0} ms", made.as_secs_f64() * 1e3, ran.as_secs_f64() * 1e3);
    Ok(())
}

fn table_session_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let table_map = map(&args[2])?;
    let table = TableDictionary::new(CodeTable::open(&table_map, false)?)?;
    let data_map = map(&args[3])?;
    let data = PinyinData::open(&data_map, false)?;
    let script = std::fs::read_to_string(args.get(4).ok_or("a script")?)?;
    let started = Instant::now();
    let mut lines = String::new();
    youmo_engine::table_session_dump::run(std::rc::Rc::new(table), &data, &script, &mut lines);
    eprintln!("run_ms\t{:.1}", started.elapsed().as_secs_f64() * 1000.0);
    std::io::stdout().lock().write_all(lines.as_bytes())?;
    Ok(())
}

fn table_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let table_map = map(&args[2])?;
    let script = std::fs::read_to_string(&args[3])?;
    let script: Vec<&str> = script.lines().collect();
    let table = TableDictionary::new(CodeTable::open(&table_map, false)?)?;
    let pinyin_map = args.get(4).map(|p| map(p)).transpose()?;
    let data = pinyin_map.as_ref().map(|m| PinyinData::open(m, false)).transpose()?;
    let index = data.as_ref().map(|d| WordIndex::new(&d.vocabulary, d.model.vocabulary_size as usize));
    let words = data.as_ref().zip(index.as_ref()).map(|(d, i)| TextWords::new(&d.model, i, ModelScores(&d.model)));
    let mut lines = String::new();
    youmo_engine::table_dump::run(&table, words.as_ref(), &script, &mut lines);
    let mut out = BufWriter::new(std::io::stdout().lock());
    out.write_all(lines.as_bytes())?;
    out.flush()?;
    Ok(())
}

fn phrase_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|at| args.get(at + 1));
    let dir = std::path::Path::new(&args[2]);
    let text = |name: &str| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    let texts = PhraseTexts {
        chaizi: text("chaizi.txt"),
        emoji: text("emoji.txt"),
        phrases: text("phrases.txt"),
        common: text("common.txt"),
        guesses: text("guesses.tsv"),
    };
    let script = std::fs::read_to_string(&args[3])?;
    let info_map = option("--charinfo").map(|p| map(p)).transpose()?;
    let char_info = info_map.as_ref().map(|m| CharInfo::open(m, false)).transpose()?;
    let pinyin_map = option("--words").map(|p| map(p)).transpose()?;
    let data = pinyin_map.as_ref().map(|m| PinyinData::open(m, false)).transpose()?;
    let phrase_data = PhraseData::read(&texts);
    let mut lines = String::new();
    PhraseDump::new(&phrase_data, char_info.as_ref(), data.as_ref()).run(&script, &mut lines);
    let mut out = BufWriter::new(std::io::stdout().lock());
    out.write_all(lines.as_bytes())?;
    out.flush()?;
    Ok(())
}

fn reading_dump(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (data_map, info_map) = (map(&args[2])?, map(&args[3])?);
    let script = std::fs::read_to_string(&args[4])?;
    let stroke_map = match args.iter().position(|a| a == "--strokes") {
        Some(at) => Some(map(args.get(at + 1).ok_or("--strokes needs a file")?)?),
        None => None,
    };
    let data = PinyinData::open(&data_map, false)?;
    let info = CharInfo::open(&info_map, false)?;
    let strokes = match &stroke_map {
        Some(m) => Some(Strokes::new(CodeTable::open(m, false)?, Box::new(|_| 0.0))?),
        None => None,
    };
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let mut lines = String::new();
    ReadingDump::new(&data, &index, &info, strokes.as_ref()).run(&script, &mut lines);
    let mut out = BufWriter::new(std::io::stdout().lock());
    out.write_all(lines.as_bytes())?;
    out.flush()?;
    Ok(())
}

fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    if args[1] == "reading-dump" {
        return if args.len() < 5 {
            Err("reading-dump <pinyin.data> <charinfo.data> <inputs>".into())
        } else {
            reading_dump(args)
        };
    }
    if args[1] == "phrase-dump" {
        return if args.len() < 4 { Err("phrase-dump <dir> <inputs>".into()) } else { phrase_dump(args) };
    }
    if args[1] == "stroke-session-dump" {
        return if args.len() < 5 {
            Err("stroke-session-dump <pinyin.data> <stroke.data> <script>".into())
        } else {
            stroke_session_dump(args)
        };
    }
    if args[1] == "stroke-dump" {
        return if args.len() < 5 {
            Err("stroke-dump <pinyin.data> <stroke.data> <inputs>".into())
        } else {
            stroke_dump(args)
        };
    }
    let (mode, data_path, inputs_path) = (&args[1], &args[2], &args[3]);
    if mode == "dict-compile" {
        return dict_compile(args);
    }
    if mode == "user-dump" {
        return user_dump(args);
    }
    if mode == "engine-dump" {
        return engine_dump(args);
    }
    if mode == "session-dump" {
        return session_dump(args);
    }
    if mode == "table-session-dump" {
        return table_session_dump(args);
    }
    if mode == "glide-session-dump" || mode == "handwriting-session-dump" {
        return wrapping_session_dump(args);
    }
    if mode == "table-dump" {
        return table_dump(args);
    }
    if mode.starts_with("english-") {
        return english(args);
    }
    let inputs: Vec<String> = std::fs::read_to_string(inputs_path)?
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let started = Instant::now();
    let map = map(data_path)?;
    let data = PinyinData::open(&map, false)?;
    let opened = started.elapsed();
    let typos = !args.iter().skip(4).any(|a| a == "--no-typos");
    let segmenter = PinyinSegmenter::with_typos(typos);
    let scorer = ModelScorer(&data.model);
    let mut decoder = Decoder::new(DecoderParts::new(&data.dictionary, &data.vocabulary, &scorer));
    let mut out = BufWriter::new(std::io::stdout().lock());
    match mode.as_str() {
        "dump" => {
            let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
            let mut lines = String::new();
            youmo_engine::dump::run(&data, &inputs, typos, &mut lines);
            out.write_all(lines.as_bytes())?;
        }
        "bench" => {
            let rounds: usize = args.get(4).map(|r| r.parse()).transpose()?.unwrap_or(5);
            writeln!(out, "open_ms\t{:.1}", opened.as_secs_f64() * 1000.0)?;
            let (mut whole, mut keys) = (Vec::new(), Vec::new());
            for round in 0..=rounds {
                for s in &inputs {
                    let a = Instant::now();
                    decoder.decode(&segmenter.segment(s), NO_WORD, NO_WORD);
                    if round > 0 {
                        whole.push(a.elapsed().as_nanos() as u64);
                    }
                    for n in s.char_indices().map(|(at, c)| at + c.len_utf8()) {
                        let a = Instant::now();
                        decoder.decode(&segmenter.segment(&s[..n]), NO_WORD, NO_WORD);
                        if round > 0 {
                            keys.push(a.elapsed().as_nanos() as u64);
                        }
                    }
                }
            }
            stats(&mut out, "whole", &mut whole)?;
            stats(&mut out, "keys", &mut keys)?;
        }
        _ => return Err(format!("no mode {mode}").into()),
    }
    out.flush()?;
    Ok(())
}

// a script's lines as they are: a trailing space in the text before a word is part of it
fn english(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (mode, data_path, script_path) = (&args[1], &args[2], &args[3]);
    let script = std::fs::read_to_string(script_path)?;
    let lines: Vec<&str> = script.lines().collect();
    let started = Instant::now();
    let file = std::fs::File::open(data_path)?;
    // SAFETY: the file is read only, and nothing here writes it while it is mapped.
    let map = unsafe { memmap2::Mmap::map(&file)? };
    let data = EnglishData::open(&map, false)?;
    let opened = started.elapsed();
    let mut out = BufWriter::new(std::io::stdout().lock());
    match mode.as_str() {
        "english-dump" => {
            let mut text = String::new();
            youmo_engine::english::dump::run(&data, &lines, &mut text);
            out.write_all(text.as_bytes())?;
        }
        "english-session-dump" => {
            let mut text = String::new();
            youmo_engine::english::session_dump::run(&data, &script, &mut text);
            out.write_all(text.as_bytes())?;
        }
        "english-bench" => {
            let rounds: usize = args.get(4).map(|r| r.parse()).transpose()?.unwrap_or(5);
            writeln!(out, "open_ms\t{:.1}", opened.as_secs_f64() * 1000.0)?;
            let mut ns = Vec::new();
            for round in 0..=rounds {
                let a = Instant::now();
                youmo_engine::english::dump::run(&data, &lines, &mut String::new());
                if round > 0 {
                    ns.push(a.elapsed().as_nanos() as u64);
                }
            }
            stats(&mut out, "script", &mut ns)?;
        }
        _ => return Err(format!("no mode {mode}").into()),
    }
    out.flush()?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "voice-post" {
        return match voice_post::run(&args[2], &mut BufWriter::new(std::io::stdout().lock())) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("youmo-engine: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.len() < 4 {
        return usage();
    }
    let done = if args[1] == "rerank-dump" {
        if args.len() < 5 {
            return usage();
        }
        rerank_dump::run(&args, &mut BufWriter::new(std::io::stdout().lock()))
    } else {
        run(&args)
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("youmo-engine: {e}");
            ExitCode::FAILURE
        }
    }
}
