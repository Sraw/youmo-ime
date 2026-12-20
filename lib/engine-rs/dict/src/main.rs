// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Compiles the data files the engine maps, from their text sources (specs/data-and-build.md), on the build host.

mod apart;
mod char_readings;
mod chars;
mod container;
mod emoji;
mod english;
#[cfg(test)]
mod kotlin_fixtures;
mod lists;
mod ngram;
mod pinyin;
mod table;
mod text;
mod words;

use char_readings::ReadingSource;
use std::collections::{BTreeMap, HashMap};
use std::process::ExitCode;
use text::{Fail, Ordered, Result, ensure, fixed, read};
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CharLevels, Misreading, WordLayers};
use youmo_engine::runtime::factory;
use youmo_engine::user::word_pack;
use youmo_engine::voice::is_han_script;
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};

/// [synopsis] lists the flags a command takes (bracketed: optional; each takes a value).
struct Command {
    synopsis: &'static str,
    about: &'static str,
    inputs: (usize, usize),
    run: fn(&Options) -> Result<()>,
}

const MANY: usize = usize::MAX;

const COMMANDS: [Command; 15] = [
    Command {
        synopsis: "pinyin -o <out> --lm <lm.arpa> [--remove <remove.tsv>] [--reject <reject.tsv>] [--readings <readings.tsv>] [--misreadings <misreadings.tsv>] [--apart <apart.tsv> [--together <together.tsv>] [--cut <out.tsv>]] [--char-tones <kX.txt>[:<kY.txt>...]] [--phrase-tones <pinyin.txt>] [--tones <tones.tsv>] <dict>...",
        about: "a pinyin dictionary and model, from libime's text and word packs (.words), each pack a layer of its own;
the text's words corrected by lexicon/'s lists; the tones of Unihan's readings (likeliest list first), of
phrase-pinyin-data's words and tones.tsv's",
        inputs: (1, MANY),
        run: pinyin_data,
    },
    Command {
        synopsis: "table -o <out> [--words <pack.words>] [--pinyin <pinyin.data>] <table.txt>",
        about: "a code table, with the words of a word pack and of compiled pinyin data its 组词规则 can code, the
commonest first",
        inputs: (1, 1),
        run: code_table,
    },
    Command {
        synopsis: "wubi98 -o <out.txt> <98五笔含词表.txt> [<wbpy.txt>]",
        about: "98wubi-tables' table as the text table `table` compiles; with libime's wbpy.txt, its pinyin entries too
(98 五笔拼音)",
        inputs: (1, 2),
        run: wubi98,
    },
    Command {
        synopsis: "opencc -o <out> <STPhrases.txt> <STCharacters.txt> <TWVariants.txt>",
        about: "OpenCC 1.2.0's s2tw dictionaries as ChineseConverter maps them",
        inputs: (3, 3),
        run: opencc,
    },
    Command {
        synopsis: "strokes -o <out> <stroke-order.tsv> <stroke-kinds.tsv>",
        about: "each character's one stroke order: the shapes, then the kinds of the rest",
        inputs: (2, 2),
        run: strokes,
    },
    Command {
        synopsis: "emoji -o <out> --test <emoji-test.txt> --lexicon <emoji.tsv> --pinyin <pinyin.data> <annotations/zh.xml>",
        about: "the emoji panel's groups and the Chinese words emoji stand for, from Unicode's emoji-test.txt, CLDR's
annotations and lexicon/emoji.tsv's edits, each word's pinyin as the data reads it",
        inputs: (1, 1),
        run: emoji_data,
    },
    Command {
        synopsis: "chaizi -o <out> --pinyin <pinyin.data> <chaizi-jt.txt>",
        about: "characters by the pinyin of their parts, from the open 汉语拆字字典 (kfcd/chaizi)",
        inputs: (1, 1),
        run: chaizi,
    },
    Command {
        synopsis: "charinfo -o <out> --unihan <Unihan.zip> --radicals <CJKRadicals.txt> --chaizi <chaizi-jt.txt> --strokes <stroke.dict.yaml> --orders <stroke-order.tsv> --pinyin <pinyin.data> --cover <chars.txt>",
        about: "each character's radical, strokes, parts and stroke order, for its card: Unihan's kRSUnicode and
kTotalStrokes, CJKRadicals, kfcd/chaizi, rime-stroke's orders where Unihan counts none, the mainland's orders,
each stroke's shape (lexicon/stroke-order.tsv; one unlike Unihan's count or, in the five kinds, rime-stroke's
orders with no note why, or noted with nothing to excuse, fails); how many of the characters handwriting knows
(--cover) have each, and readings, checked",
        inputs: (0, 0),
        run: char_info,
    },
    Command {
        synopsis: "charlevels -o <out> --unihan <Unihan.zip> <TSCharacters.txt>",
        about: "each listed character's group for 生僻字屏蔽: the 通用规范汉字表's three levels (Unihan's kTGH; not its 8,105
characters ranked 1 to 8,105 once each fails), and the traditional characters OpenCC's TSCharacters.txt makes
one of them",
        inputs: (1, 1),
        run: char_levels,
    },
    Command {
        synopsis: "english -o <out> --lm <english.arpa>",
        about: "the English words and model",
        inputs: (0, 0),
        run: english_data,
    },
    Command {
        synopsis: "hotwords -o <out> <pack.words>",
        about: "a word pack's words as the voice recognizer's hotwords, spelled as the app spells the user's",
        inputs: (1, 1),
        run: hotwords,
    },
    Command {
        synopsis: "check <pinyin.data> <lm.arpa>",
        about: "compare compiled scores with the model",
        inputs: (2, 2),
        run: check,
    },
    Command {
        synopsis: "known -o <out.txt> <pinyin.data>",
        about: "the base layer's words, which ime-dict-tool's `words` has no need to find",
        inputs: (1, 1),
        run: known,
    },
    Command {
        synopsis: "surprise -o <out.tsv> --data <pinyin.data> <runs.tsv>",
        about: "the runs `words` found, each with how much more often it occurs than the model predicts",
        inputs: (1, 1),
        run: surprise,
    },
    Command {
        synopsis: "pack -o <out.words> --data <pinyin.data> --layer <name> [--min-count <n>] [--min-pmi <x>] [--min-entropy <x>] [--min-surprise <x>] [--only <words.txt>] [--lexicon <add.tsv>] <candidates.tsv>",
        about: "a word pack of the candidates that pass, or of the words a curated list takes (lexicon/)",
        inputs: (1, 1),
        run: pack,
    },
];

impl Command {
    fn name(&self) -> &str {
        text::before(self.synopsis, ' ')
    }

    /// Its flags, and whether each is required.
    fn flags(&self) -> impl Iterator<Item = (&str, bool)> {
        self.synopsis.split(' ').filter_map(|w| match w.strip_prefix('[') {
            Some(flag) => flag.starts_with('-').then_some((flag, false)),
            None => w.starts_with('-').then_some((w, true)),
        })
    }
}

struct Options {
    values: HashMap<String, String>,
    inputs: Vec<String>,
}

impl Options {
    /// [args] as [command] takes them; None for a flag it does not take, a missing or repeated one, or the wrong
    /// number of inputs.
    fn parse(command: &Command, args: &[String]) -> Option<Options> {
        let is_flag = |a: &str| COMMANDS.iter().any(|c| c.flags().any(|f| f.0 == a));
        let mut out = Options { values: HashMap::new(), inputs: Vec::new() };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if command.flags().any(|f| f.0 == arg) {
                // `-o --lm x` names no output --lm
                let value = args.next().filter(|v| !is_flag(v))?;
                if out.values.insert(arg.clone(), value.clone()).is_some() {
                    return None;
                }
            } else if arg.starts_with('-') {
                // a path taken for an input would hide it
                return None;
            } else {
                out.inputs.push(arg.clone());
            }
        }
        let whole = command.flags().all(|(flag, required)| !required || out.values.contains_key(flag))
            && (command.inputs.0..=command.inputs.1).contains(&out.inputs.len());
        whole.then_some(out)
    }

    /// A flag the command requires.
    fn path(&self, flag: &str) -> &str {
        &self.values[flag]
    }

    fn number<T: std::str::FromStr>(&self, flag: &str, default: T) -> Result<T> {
        match self.values.get(flag) {
            Some(v) => v.parse().map_err(|_| format!("bad {flag} {v}").into()),
            None => Ok(default),
        }
    }

    fn text(&self, flag: &str) -> Result<Option<(String, &str)>> {
        self.values.get(flag).map(|path| Ok((read(path)?, path.as_str()))).transpose()
    }

    fn data(&self, flag: &str) -> Result<Vec<u8>> {
        bytes(self.path(flag))
    }

    fn write(&self, what: impl AsRef<[u8]>) -> Result<()> {
        let path = self.path("-o");
        std::fs::write(path, &what).map_err(|e| format!("{path}: {e}"))?;
        println!("wrote {path}: {} bytes", what.as_ref().len());
        Ok(())
    }
}

fn bytes(path: &str) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| format!("{path}: {e}").into())
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// 0, 1 for bad input data, 2 for a usage error.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().and_then(|name| COMMANDS.iter().find(|c| c.name() == name));
    let Some((command, options)) = command.and_then(|c| Some((c, Options::parse(c, &args[1..])?))) else {
        for c in &COMMANDS {
            eprintln!("youmo-dict {}\n    {}", c.synopsis, c.about.replace('\n', "\n    "));
        }
        return ExitCode::from(2);
    };
    match (command.run)(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn counts(counts: &[usize]) -> String {
    let counts: Vec<String> = counts.iter().map(usize::to_string).collect();
    format!("model: {} n-grams", counts.join(" / "))
}

fn pinyin_data(o: &Options) -> Result<()> {
    let (packs, texts): (Vec<&String>, Vec<&String>) = o.inputs.iter().partition(|p| p.ends_with(".words"));
    let packs = packs
        .into_iter()
        .map(|p| Ok((name_of(p), word_pack::parse(text::all_lines(&read(p)?), p)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut layers = vec![WordLayers::BASE.to_string()];
    for (_, pack) in &packs {
        if !layers.contains(&pack.layer) {
            layers.push(pack.layer.clone());
        }
    }
    let mut builder = pinyin::PinyinBuilder::new(&layers)?;
    let lm = o.path("--lm");
    let model = &mut builder.model;
    let removed = o.text("--remove")?.map(|(t, _)| lists::words(&t)).unwrap_or_default();
    let rejected = o.text("--reject")?.map(|(t, _)| lists::words(&t)).unwrap_or_default();
    let texts = texts.into_iter().map(|path| Ok((read(path)?, path))).collect::<Result<Vec<_>>>()?;
    let gone = lists::gone(&removed, rejected, texts.iter().map(|t| t.0.as_str()));
    let mut apart = match o.text("--apart")? {
        Some((text, path)) => apart::Apart::of(&text, path, factory::coarse_list())?,
        None => apart::Apart::default(),
    };
    ensure!(
        o.values.contains_key("--apart") || ["--together", "--cut"].iter().all(|f| !o.values.contains_key(*f)),
        "--together and --cut are for --apart"
    );
    if let Some((text, path)) = o.text("--together")? {
        apart.keep(&text, path)?;
    }
    let mut cut = apart::CutList::default();
    let read_all = ngram::read_arpa(&read(lm)?, lm, |words, prob, backoff| {
        let turned_down = words.iter().any(|w| gone.contains(*w));
        if let Some(why) = apart.cut(words).filter(|_| !turned_down) {
            cut.add(words, why, prob);
        } else if !turned_down {
            return model.ngram(words, prob, backoff);
        }
        model.leave_out(words, prob);
        Ok(())
    })?;
    println!("{}", counts(&read_all));
    model.weigh_backoffs();
    let idle = apart.idle(|w| model.id(w).is_some());
    if !idle.is_empty() {
        println!("lines of --apart and --together that do nothing: {}", idle.join(", "));
    }
    if o.values.contains_key("--cut") {
        let prob = |word: &str, after: Option<&str>| match after {
            Some(prev) => model.prob_after(model.id(prev)?, model.id(word)?),
            None => model.id(word).map(|w| model.prob(w)),
        };
        std::fs::write(o.path("--cut"), cut.text(&apart, prob))?;
    }
    println!("left out of the {}", counts(&model.left_out));

    let misread = o.text("--misreadings")?.map_or(Ok(Vec::new()), |(t, path)| lists::misreadings(&t, path))?;
    let mut dictionary = lists::Dictionary {
        removed,
        readings: o.text("--readings")?.map_or(Ok(Ordered::new()), |(t, path)| lists::curated(&t, path))?,
        misread: Ordered::new(),
        entries: 0,
        corrections: 0,
        unknown: BTreeMap::new(),
        skipped: 0,
    };
    for (m, typed) in &misread {
        dictionary.misread.put(m.word.clone(), std::iter::once(typed).chain(&m.misread).cloned().collect());
    }
    for (text, path) in &texts {
        dictionary.read(text, path, &mut builder)?;
    }
    dictionary.corrected(&mut builder)?;
    if dictionary.corrections > 0 {
        println!("corrected: {} readings of the dictionaries left out or replaced", dictionary.corrections);
    }
    // scored as a user's pack, but a word the dictionary has stays in its layer; the first pack to list a word holds it
    for (name, pack) in &packs {
        let layer = layers.iter().position(|l| *l == pack.layer).unwrap_or(0);
        let (mut scored, mut turned_down) = (0, 0);
        for word in &pack.words {
            let text = String::from_utf16_lossy(&word.entry.text);
            if gone.contains(&text) {
                turned_down += 1;
                continue;
            }
            builder.entry(&text, word.entry.syllables.clone(), 0.0, layer)?;
            if builder.model.id(&text).is_none() {
                builder.model.unigram(&text, word.score, 0.0)?;
                scored += 1;
            }
        }
        let words = pack.words.len() - turned_down;
        println!("{name}: {words} words in layer {}, {scored} of them scored as the pack says", pack.layer);
        if turned_down > 0 {
            println!("{name}: {turned_down} words left out, turned down since");
        }
    }
    println!("dictionary: {} readings", dictionary.entries);
    if dictionary.skipped > 0 {
        let unknown: Vec<String> = dictionary.unknown.iter().map(|(s, n)| format!("{s}×{n}")).collect();
        println!("skipped {} readings with unknown syllables: {}", dictionary.skipped, unknown.join(" "));
    }
    if !misread.is_empty() {
        println!("misread: {} words, typed by their misreadings too", misread.len());
    }
    // least trusted first: a later source's reading replaces an earlier one's; a path may hold a comma, no `:`
    for path in o.values.get("--char-tones").iter().flat_map(|paths| paths.split(':')) {
        let source = ReadingSource::of(name_of(path));
        lists::char_tones(&read(path)?, path, |cp, syllable, tone| {
            builder.char_tone(cp, syllable, tone)?;
            if let Some(source) = source {
                builder.readings.add(source, cp, syllable, tone);
            }
            Ok(())
        })?;
    }
    if let Some((text, path)) = o.text("--phrase-tones")? {
        lists::phrase_tones(&text, path, &mut builder)?;
    }
    if let Some((text, path)) = o.text("--tones")? {
        lists::curated_tones(&text, path, &mut builder)?;
    }
    for (m, _) in &misread {
        if let Some((syllables, tones)) = lists::toned(&m.word, &m.reading) {
            builder.word_tones(&m.word, syllables, tones)?;
        }
    }
    let sources: Vec<&str> = std::iter::once(lm).chain(o.inputs.iter().map(String::as_str)).map(name_of).collect();
    let mut meta = vec![("source".to_string(), sources.join(","))];
    meta.extend(misread.iter().map(|(m, _)| {
        (format!("{}{}", Misreading::META_PREFIX, m.word), format!("{}\t{}", m.reading, m.misread.join(",")))
    }));
    let built = builder.build(&meta)?;
    let data = PinyinData::open(&built, true)?;
    o.write(&built)?;
    println!("vocabulary: {} words, {} of them in the model", data.vocabulary.size(), data.model.vocabulary_size);
    println!("trie: {} nodes", data.dictionary.node_count());
    println!("tones: {} characters' readings, {} words' own", data.tones.characters(), data.tones.exceptions());
    println!("readings: {} characters' in order", data.char_readings.characters());
    Ok(())
}

fn code_table(o: &Options) -> Result<()> {
    let input = &o.inputs[0];
    let mut table = table::Table::read(&read(input)?, input)?;
    let (entries, phrases) = (table.entries.len(), table.phrases.len());
    let uncoded = table.code_phrases()?;
    println!("table: {entries} entries, {} phrases coded by the rules", phrases - uncoded);
    if uncoded > 0 {
        println!("{uncoded} phrases the rules cannot code, left out");
    }
    let words = o.text("--words")?;
    if words.is_some() || o.values.contains_key("--pinyin") {
        let mut pack: Vec<(String, f32)> = match &words {
            Some((text, path)) => {
                let pack = word_pack::parse(text::all_lines(text), path)?;
                pack.words.iter().map(|w| (String::from_utf16_lossy(&w.entry.text), w.score)).collect()
            }
            None => Vec::new(),
        };
        let held = o.values.get("--pinyin").map(|path| bytes(path)).transpose()?;
        let data = held.as_deref().map(|b| PinyinData::open(b, false)).transpose()?;
        // a word turned down since the pack was made is not in the data it went into
        if let Some(data) = &data {
            let held: std::collections::HashSet<String> =
                (0..data.vocabulary.size()).map(|id| data.vocabulary.word(id)).collect();
            pack.retain(|w| held.contains(&w.0));
        }
        let all = table::words_by_use(&pack, data.as_ref());
        let fresh: std::collections::HashSet<&str> = pack.iter().map(|w| w.0.as_str()).collect();
        let added = table.add_words(&all, table::scorer(&pack, data.as_ref()), |w| fresh.contains(w))?;
        println!(
            "words: {} new words and {} others of {} added, {} of them left out as rare beside their code's commonest",
            added.fresh,
            added.others,
            all.len(),
            added.dropped
        );
    }
    if !table.stray.is_empty() {
        let some: Vec<&str> = table.stray.iter().take(5).map(String::as_str).collect();
        println!("{} entries use characters outside 键码, e.g. {}", table.stray.len(), some.join(" | "));
    }
    o.write(table.bytes()?)
}

fn wubi98(o: &Options) -> Result<()> {
    let pinyin = o.inputs.get(1).map(|path| read(path)).transpose()?;
    let (text, entries) = table::wubi98(&bytes(&o.inputs[0])?, &o.inputs[0], pinyin.as_deref())?;
    println!("wubi98: {entries} entries{}", if pinyin.is_some() { " and the pinyin ones" } else { "" });
    o.write(text)
}

fn opencc(o: &Options) -> Result<()> {
    // by position: another order (STCharacters first) would convert character by character and still compile
    let names: Vec<&str> = o.inputs.iter().map(|p| name_of(p).trim_end_matches(".txt")).collect();
    ensure!(names == ChineseConverter::S2TW, "expected {:?} in that order, got {names:?}", ChineseConverter::S2TW);
    let dictionaries = o.inputs.iter().map(|p| Ok(OpenCcData::parse(&read(p)?))).collect::<Result<Vec<_>>>()?;
    o.write(OpenCcData::write(&dictionaries)?)
}

fn strokes(o: &Options) -> Result<()> {
    let (orders, kinds) = (&o.inputs[0], &o.inputs[1]);
    let table = table::strokes((&read(orders)?, orders), (&read(kinds)?, kinds))?;
    println!("strokes: {} characters", table.entries.len());
    o.write(table.bytes()?)
}

fn emoji_data(o: &Options) -> Result<()> {
    let held = o.data("--pinyin")?;
    let (test, xml, edits) = (read(o.path("--test"))?, read(&o.inputs[0])?, read(o.path("--lexicon"))?);
    let (text, said) =
        emoji::with_engine(&PinyinData::open(&held, true)?, |engine| emoji::emoji(&test, &xml, &edits, engine))?;
    print!("{said}");
    o.write(text)
}

fn chaizi(o: &Options) -> Result<()> {
    let held = o.data("--pinyin")?;
    let source = read(&o.inputs[0])?;
    let (text, said) = emoji::with_engine(&PinyinData::open(&held, true)?, |engine| emoji::chaizi(&source, engine));
    print!("{said}");
    o.write(text)
}

/// The text of the zip [path]'s [entry].
fn unzipped(path: &str, entry: &str) -> Result<String> {
    let bad = |e: youmo_zip::ZipError| Fail(format!("{path}: {e:?}"));
    let mut zip = youmo_zip::ZipStream::new(std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?);
    while let Some(header) = zip.next_entry().map_err(bad)? {
        if header.name != entry {
            continue;
        }
        let (mut out, mut buf) = (Vec::new(), vec![0; 1 << 16]);
        loop {
            match zip.read(&mut buf).map_err(bad)? {
                0 => return String::from_utf8(out).map_err(|e| format!("{path}: {entry}: {e}").into()),
                n => out.extend_from_slice(&buf[..n]),
            }
        }
    }
    Err(format!("{path}: no {entry}").into())
}

fn ranked(unihan: &str) -> Result<BTreeMap<i32, i32>> {
    const OTHER: &str = "Unihan_OtherMappings.txt";
    chars::ranked(&unzipped(unihan, OTHER)?, OTHER, chars::TABLE)
}

fn char_info(o: &Options) -> Result<()> {
    const IRG: &str = "Unihan_IRGSources.txt";
    let mut info = chars::Info::default();
    info.unihan(&unzipped(o.path("--unihan"), IRG)?, IRG)?;
    info.radicals(&read(o.path("--radicals"))?, o.path("--radicals"))?;
    info.chaizi(&read(o.path("--chaizi"))?);
    info.rime_strokes(&read(o.path("--strokes"))?);
    info.orders(&read(o.path("--orders"))?, o.path("--orders"))?;
    let built = info.build()?;
    let info = CharInfo::open(&built, true)?;
    println!("charinfo: {} characters, {} of them taken apart", info.size(), info.taken());
    let held = o.data("--pinyin")?;
    let table: Vec<i32> = ranked(o.path("--unihan"))?.into_keys().collect();
    let cover = o.path("--cover");
    print!("{}", chars::check_cover((&read(cover)?, cover), &table, &info, &PinyinData::open(&held, true)?)?);
    // written last: a failed check leaves the last file
    o.write(&built)
}

fn char_levels(o: &Options) -> Result<()> {
    let built = chars::levels(&ranked(o.path("--unihan"))?, &read(&o.inputs[0])?);
    let levels = CharLevels::open(&built, true)?;
    let mut counts: BTreeMap<_, usize> = BTreeMap::new();
    (0..levels.size()).for_each(|i| *counts.entry(levels.level_at(i)).or_default() += 1);
    let counts: Vec<String> = counts.iter().map(|(l, n)| format!("{} {n}", l.name())).collect();
    println!("charlevels: {}", counts.join(", "));
    o.write(&built)
}

fn english_data(o: &Options) -> Result<()> {
    let lm = o.path("--lm");
    let mut model = ngram::Ngrams::default();
    println!(
        "{}",
        counts(&ngram::read_arpa(&read(lm)?, lm, |words, prob, backoff| model.ngram(words, prob, backoff))?)
    );
    o.write(english::build(&model)?)
}

/// X-ASR's bpe hotwords: a Chinese word's characters apart by spaces, as the app spells the user's (VoiceHotwords). None
/// for one character, which would be pushed everywhere; one past U+FFFF is left out.
fn hotword(word: &str) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    let fits = (2..=12).contains(&chars.len()) && chars.iter().all(|&c| c.len_utf16() == 1 && is_han_script(c as u32));
    fits.then(|| chars.iter().map(char::to_string).collect::<Vec<_>>().join(" "))
}

fn hotwords(o: &Options) -> Result<()> {
    let mut words: Ordered<String, ()> = Ordered::new();
    for line in read(&o.inputs[0])?.lines().filter(|l| !l.starts_with('#')) {
        if let Some(spelled) = hotword(text::before(line, '\t')) {
            words.put(spelled, ());
        }
    }
    o.write(words.entries.iter().map(|w| format!("{}\n", w.0)).collect::<String>())
}

/// Each order's deviation of the compiled scores from the model's; unigrams are exact, the rest within quantisation.
fn check(o: &Options) -> Result<()> {
    #[derive(Default)]
    struct Errors {
        worst: f32,
        total: f64,
        count: usize,
    }
    impl Errors {
        fn add(&mut self, got: f32, expected: f32) {
            let error = (got - expected).abs();
            self.worst = self.worst.max(error);
            self.total += error as f64;
            self.count += 1;
        }

        fn said(&self) -> String {
            if self.count == 0 {
                return "-".into();
            }
            let mean = self.total / self.count as f64;
            format!("max error {}, mean {}", fixed(self.worst as f64, 4), fixed(mean, 5))
        }
    }
    let held = bytes(&o.inputs[0])?;
    let data = PinyinData::open(&held, true)?;
    let m = &data.model;
    let ids: HashMap<String, i32> = (0..data.vocabulary.size()).map(|i| (data.vocabulary.word(i), i as i32)).collect();
    let (mut prob, mut backoff): ([Errors; 3], [Errors; 2]) = Default::default();
    let lm = &o.inputs[1];
    let counts = ngram::read_arpa(&read(lm)?, lm, |words, p, b| {
        let id = |w: &&str| ids.get(*w).copied().ok_or_else(|| format!("\"{w}\" is not in the compiled vocabulary"));
        match words.iter().map(id).collect::<std::result::Result<Vec<i32>, String>>()?[..] {
            [w] => {
                prob[0].add(m.score1(w), p);
                backoff[0].add(m.backoff1(w), b);
            }
            [w1, w2] => {
                prob[1].add(m.score2(w1, w2), p);
                backoff[1].add(m.backoff2(w1, w2), b);
            }
            [w1, w2, w3] => prob[2].add(m.score_after_context(m.context(w1, w2), w3), p),
            _ => {}
        }
        Ok(())
    })?;
    for (i, count) in counts.iter().enumerate() {
        let backoff = if i + 1 < counts.len() { format!(", backoff {}", backoff[i].said()) } else { String::new() };
        println!("{}-grams: {count}, probability {}{backoff}", i + 1, prob[i].said());
    }
    Ok(())
}

fn known(o: &Options) -> Result<()> {
    o.write(words::base_words(&PinyinData::open(&bytes(&o.inputs[0])?, true)?))
}

fn surprise(o: &Options) -> Result<()> {
    let held = o.data("--data")?;
    o.write(words::surprised(&read(&o.inputs[0])?, &o.inputs[0], &PinyinData::open(&held, true)?)?)
}

fn pack(o: &Options) -> Result<()> {
    let held = o.data("--data")?;
    let layer = o.path("--layer");
    ensure!(word_pack::valid_layer(layer), "bad layer name \"{layer}\"");
    let least = words::Least {
        count: o.number("--min-count", 50)?,
        // a run ten times as frequent as its parts predict, with a handful of different neighbours
        pmi: o.number("--min-pmi", 1.0)?,
        entropy: o.number("--min-entropy", 1.5)?,
        // none by default: on FineWeb-2 it told the model's domain apart more than phrases from words
        surprise: o.number("--min-surprise", f64::NEG_INFINITY)?,
    };
    let take = match (o.text("--lexicon")?, o.text("--only")?) {
        (Some((text, path)), _) => words::Take::Curated(lists::curated(&text, path)?),
        (None, Some((text, _))) => words::Take::Only(lists::words(&text)),
        (None, None) => words::Take::Passing,
    };
    let input = &o.inputs[0];
    let (text, said) = words::pack((&read(input)?, input), &PinyinData::open(&held, true)?, layer, &least, take)?;
    print!("{said}");
    o.write(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Option<Options> {
        let args: Vec<String> = line.split(' ').map(Into::into).collect();
        Options::parse(COMMANDS.iter().find(|c| c.name() == args[0])?, &args[1..])
    }

    #[test]
    fn a_command_takes_its_own_flags_once_and_its_inputs() {
        let o = parse("table -o out --pinyin p in").unwrap();
        assert_eq!((o.path("-o"), o.inputs.as_slice()), ("out", &["in".to_string()][..]));
        for wrong in [
            "tables -o out in",
            "table in",
            "table -o out",
            "table -o out in in2",
            "table -o out -o out in",
            "table -o --pinyin p in",
            "table -o out --lm x in",
            "table -o out in --pinyin",
        ] {
            assert!(parse(wrong).is_none(), "{wrong}");
        }
        let o = parse("pack -o out --data d --layer new --min-count x in").unwrap();
        assert_eq!(o.number("--min-count", 1).unwrap_err().0, "bad --min-count x");
        assert_eq!(o.number("--min-pmi", 1.0).unwrap(), 1.0);
    }

    #[test]
    fn hotwords_are_chinese_words_spelled_apart() {
        assert_eq!(hotword("佛系").as_deref(), Some("佛 系"));
        assert_eq!(hotword("幽默输入法").as_deref(), Some("幽 默 输 入 法"));
        for none in ["佛", "", "YYDS", "A股", "你好！", "一二三四五六七八九十一二三", "\u{20BB6}仔"]
        {
            assert_eq!(hotword(none), None);
        }
    }

    #[test]
    fn a_zips_entry_is_read_by_its_name() {
        let dir = std::env::temp_dir().join(format!("youmo-dict-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("u.zip");
        let mut zip = youmo_zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, text) in [("a.txt", "甲"), ("b.txt", "乙")] {
            zip.deflated(name, text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let path = path.to_str().unwrap();
        assert_eq!(unzipped(path, "b.txt").unwrap(), "乙");
        assert!(unzipped(path, "c.txt").unwrap_err().0.ends_with("no c.txt"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
