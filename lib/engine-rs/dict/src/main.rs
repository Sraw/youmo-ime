// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Compiles the data files the engine maps, from their text sources (specs/data-and-build.md), on the build host.

mod apart;
mod aux_codes;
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
use std::collections::{BTreeMap, HashMap, HashSet};
use std::process::ExitCode;
use text::{Fail, Ordered, Result, ensure, fixed, read};
use youmo_engine::PinyinData;
use youmo_engine::data::{CharInfo, CharLevels, CodeTable, Misreading, WordIndex, WordLayers};
use youmo_engine::runtime::factory;
use youmo_engine::stroke::{Strokes, char_score, rank_words};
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

const COMMANDS: [Command; 17] = [
    Command {
        synopsis: "pinyin -o <out> --lm <lm.arpa> [--remove <remove.tsv>] [--reject <reject.tsv>] [--readings <readings.tsv>] [--misreadings <misreadings.tsv>] [--char-readings <char-readings.tsv>] [--apart <apart.tsv> [--together <together.tsv>] [--cut <out.tsv>] [--idle <out.tsv>]] [--char-tones <kX.txt>[:<kY.txt>...]] [--phrase-tones <pinyin.txt>] [--tones <tones.tsv>] <dict>...",
        about: "a pinyin dictionary and model, from libime's text and word packs (.words), each pack a layer of its own;
the text's words corrected by lexicon/'s lists; the tones of Unihan's readings (likeliest list first), of
phrase-pinyin-data's words and tones.tsv's; what --apart and --together have to no use fails it, or with --idle,
for a model they were not made for, is written there",
        inputs: (1, MANY),
        run: pinyin_data,
    },
    Command {
        synopsis: "table -o <out> [--remove <remove.tsv>] [--words <pack.words>] [--pinyin <pinyin.data>] <table.txt>",
        about: "a code table without its words of --remove, with those of a word pack and of compiled pinyin data its
组词规则 can code, the commonest first",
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
        synopsis: "auxcode -o <out> --form <tabbed|column|wubi> [--column <name>] [--note <text>] <table>",
        about: "a 辅助码 table (字=码) from 墨奇码's or 魔然's 字<tab>码 lines, a column of 万象's aux_code.csv, or the full
codes of a 五笔 table `table` compiles; --note is a comment on its first line: whose it is and its terms",
        inputs: (1, 1),
        run: aux_code,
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
        synopsis: "stroke-words -o <out> --pinyin <pinyin.data> <stroke.data>",
        about: "the pinyin data's words by their characters' first strokes, ranked, as 笔画's 分词 finds them",
        inputs: (1, 1),
        run: stroke_words,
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
        synopsis: "check --data <pinyin.data> --lm <lm.arpa> [--remove <remove.tsv>] [--reject <reject.tsv>] [--apart <apart.tsv> [--together <together.tsv>]] <dict>...",
        about: "compare compiled scores with the model, less what the lists it was compiled with take out",
        inputs: (1, MANY),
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

    fn finite(&self, flag: &str, default: f64) -> Result<f64> {
        let value = self.number(flag, default)?;
        ensure!(value.is_finite() || !self.values.contains_key(flag), "bad {flag} {value}");
        Ok(value)
    }

    fn text(&self, flag: &str) -> Result<Option<(String, &str)>> {
        self.values.get(flag).map(|path| Ok((read(path)?, path.as_str()))).transpose()
    }

    fn data(&self, flag: &str) -> Result<Vec<u8>> {
        bytes(self.path(flag))
    }

    fn write(&self, what: impl AsRef<[u8]>) -> Result<()> {
        self.write_to("-o", what)
    }

    fn write_to(&self, flag: &str, what: impl AsRef<[u8]>) -> Result<()> {
        let path = self.path(flag);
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

/// `--lm`'s n-grams as `pinyin` compiles them, without the words [gone](lists::gone) and what `--apart` cuts.
struct Cleaned {
    model: ngram::Ngrams,
    gone: HashSet<String>,
    apart: apart::Apart,
    cut: apart::CutList,
}

impl Cleaned {
    /// [texts]: the dictionaries'.
    fn of<'t>(o: &Options, removed: &HashSet<String>, texts: impl Iterator<Item = &'t str>) -> Result<Cleaned> {
        let rejected = o.text("--reject")?.map(|(t, _)| lists::words(&t)).unwrap_or_default();
        let gone = lists::gone(removed, rejected, texts);
        let mut apart = match o.text("--apart")? {
            Some((text, path)) => apart::Apart::of(&text, path, factory::coarse_list())?,
            None => apart::Apart::default(),
        };
        ensure!(
            o.values.contains_key("--apart")
                || ["--together", "--cut", "--idle"].iter().all(|f| !o.values.contains_key(*f)),
            "--together, --cut and --idle are for --apart"
        );
        if let Some((text, path)) = o.text("--together")? {
            apart.keep(&text, path)?;
        }
        let (mut model, mut cut) = (ngram::Ngrams::default(), apart::CutList::default());
        let lm = o.path("--lm");
        let read_all = ngram::read_arpa(&read(lm)?, lm, |words, prob, backoff| {
            if !words.iter().any(|w| gone.contains(*w)) {
                let Some(why) = apart.cut(words) else { return model.ngram(words, prob, backoff) };
                cut.add(words, why, prob);
            }
            model.leave_out(words, prob);
            Ok(())
        })?;
        println!("{}", counts(&read_all));
        model.weigh_backoffs();
        Ok(Cleaned { model, gone, apart, cut })
    }
}

/// The word packs among the inputs, and the dictionaries.
fn packs_and_texts(o: &Options) -> (Vec<&String>, Vec<&String>) {
    o.inputs.iter().partition(|p| p.ends_with(".words"))
}

fn pinyin_data(o: &Options) -> Result<()> {
    let (packs, texts) = packs_and_texts(o);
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
    let removed = o.text("--remove")?.map(|(t, _)| lists::words(&t)).unwrap_or_default();
    let texts = texts.into_iter().map(|path| Ok((read(path)?, path))).collect::<Result<Vec<_>>>()?;
    let Cleaned { model, gone, apart, cut } = Cleaned::of(o, &removed, texts.iter().map(|t| t.0.as_str()))?;
    builder.model = model;
    let model = &builder.model;
    // before the idle rules can stop it: a new model's are told by reading what they cut
    if o.values.contains_key("--cut") {
        let prob = |word: &str, after: Option<&str>| match after {
            Some(prev) => model.prob_after(model.id(prev)?, model.id(word)?),
            None => model.id(word).map(|w| model.prob(w)),
        };
        o.write_to("--cut", cut.text(&apart, prob))?;
    }
    let idle = apart.idle(|w| model.id(w).is_some());
    if o.values.contains_key("--idle") {
        println!("idle: {} words and lines of --apart and --together do nothing in this model", idle.len());
        o.write_to("--idle", idle.iter().map(|line| format!("{line}\n")).collect::<String>())?;
    } else {
        ensure!(
            idle.is_empty(),
            "--apart and --together have what does nothing, to be taken out:\n{}",
            idle.join("\n")
        );
    }
    println!("left out of the {}", counts(&model.left_out));

    let misread = o.text("--misreadings")?.map_or(Ok(Vec::new()), |(t, path)| lists::misreadings(&t, path))?;
    let mut dictionary = lists::Dictionary {
        removed,
        readings: o.text("--readings")?.map_or(Ok(Ordered::new()), |(t, path)| lists::curated(&t, path))?,
        misread: Ordered::new(),
        chars: o.text("--char-readings")?.map_or(Ok(Ordered::new()), |(t, path)| lists::char_edits(&t, path))?,
        met: HashSet::new(),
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
    if let Some((removed, _)) = o.text("--remove")? {
        println!("{} entries of {input} left out", table.leave_out(&lists::words(&removed)));
    }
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
            let held: HashSet<String> = (0..data.vocabulary.size()).map(|id| data.vocabulary.word(id)).collect();
            pack.retain(|w| held.contains(&w.0));
        }
        let all = table::words_by_use(&pack, data.as_ref());
        let fresh: HashSet<&str> = pack.iter().map(|w| w.0.as_str()).collect();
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

fn aux_code(o: &Options) -> Result<()> {
    let (path, form) = (&o.inputs[0], o.path("--form"));
    let text = read(path)?;
    let made = match (form, o.values.get("--column")) {
        ("tabbed", None) => aux_codes::tabbed(&text, path)?,
        ("column", Some(name)) => aux_codes::column(&text, path, name)?,
        ("wubi", None) => aux_codes::full_codes(&table::Table::read(&text, path)?, path)?,
        _ => return Err(format!("not a form, or not with its --column: {form}").into()),
    };
    let note = o.values.get("--note").map(|n| format!("# {n}\n")).unwrap_or_default();
    ensure!(note.lines().count() <= 1, "--note is one line");
    let table = &made.table;
    println!("auxcode: {} characters, {} codes, {} left out", table.chars(), table.codes_count(), made.left_out);
    o.write(note + &table.normalized())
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

fn stroke_words(o: &Options) -> Result<()> {
    let (held, table) = (o.data("--pinyin")?, bytes(&o.inputs[0])?);
    let data = PinyinData::open(&held, true)?;
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let strokes = Strokes::new(CodeTable::open(&table, true)?, char_score(&data, &index))?;
    o.write(rank_words(&strokes, &data, &index))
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
    print!("{}", deviations(o)?);
    Ok(())
}

fn deviations(o: &Options) -> Result<String> {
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
    let held = o.data("--data")?;
    let data = PinyinData::open(&held, true)?;
    let removed = o.text("--remove")?.map(|(t, _)| lists::words(&t)).unwrap_or_default();
    let texts = packs_and_texts(o).1.into_iter().map(|path| read(path)).collect::<Result<Vec<_>>>()?;
    let model = Cleaned::of(o, &removed, texts.iter().map(String::as_str))?.model;
    let m = &data.model;
    let compiled: HashMap<String, i32> =
        (0..data.vocabulary.size()).map(|i| (data.vocabulary.word(i), i as i32)).collect();
    let ids = (model.words.iter())
        .map(|w| compiled.get(w).copied().ok_or_else(|| format!("\"{w}\" is not in the compiled vocabulary").into()))
        .collect::<Result<Vec<i32>>>()?;
    let (mut prob, mut backoff): ([Errors; 3], [Errors; 2]) = Default::default();
    model.each(|words, p, b| {
        let words: Vec<i32> = words.iter().map(|&w| ids[w as usize]).collect();
        match words[..] {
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
    });
    let mut out = String::new();
    for (i, prob) in prob.iter().enumerate() {
        let backoff = backoff.get(i).map(|b| format!(", backoff {}", b.said())).unwrap_or_default();
        out.push_str(&format!("{}-grams: {}, probability {}{backoff}\n", i + 1, prob.count, prob.said()));
    }
    Ok(out)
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
        pmi: o.finite("--min-pmi", 1.0)?,
        entropy: o.finite("--min-entropy", 1.5)?,
        // none by default: on FineWeb-2 it told the model's domain apart more than phrases from words
        surprise: o.finite("--min-surprise", f64::NEG_INFINITY)?,
    };
    ensure!(least.count >= 1, "bad --min-count {}", least.count);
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

    /// A directory of its own, gone with it.
    struct Files(std::path::PathBuf);

    impl Files {
        fn new(test: &str) -> Files {
            let dir = std::env::temp_dir().join(format!("youmo-dict-{test}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Files(dir)
        }

        fn with(self, files: &[(&str, &str)]) -> Files {
            files.iter().for_each(|(name, text)| std::fs::write(self.0.join(name), text).unwrap());
            self
        }

        /// [line]'s options, `@` the directory.
        fn options(&self, line: &str) -> Options {
            parse(&line.replace('@', &format!("{}/", self.0.display()))).unwrap_or_else(|| panic!("{line}"))
        }

        fn run(&self, line: &str) -> Result<()> {
            let name = text::before(line, ' ');
            (COMMANDS.iter().find(|c| c.name() == name).unwrap().run)(&self.options(line))
        }

        fn bytes(&self, name: &str) -> Option<Vec<u8>> {
            std::fs::read(self.0.join(name)).ok()
        }

        fn text(&self, name: &str) -> String {
            String::from_utf8(self.bytes(name).unwrap()).unwrap()
        }
    }

    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // 快三 is in reject.tsv, 坏词 in remove.tsv; 成人 电影 a line of apart.tsv, 成人 教育 kept by together.tsv
    const LM: &str = "\\data\\\nngram 1=9\nngram 2=5\nngram 3=3\n\n\\1-grams:\n\
        -5\t<unk>\n-1\t你\t-0.5\n-1.5\t好\n-3\t成人\t-0.2\n-3\t电影\n-3\t教育\n-4\t快三\t-0.3\n-4\t坏词\n-2\t甲丙\n\n\\2-grams:\n\
        -0.3\t你 好\t-0.1\n-0.5\t成人 电影\t-0.1\n-0.6\t成人 教育\t-0.4\n-1\t你 快三\n-1\t快三 成人\n\n\\3-grams:\n\
        -0.7\t你 好 你\n-0.2\t快三 成人 教育\n-0.9\t成人 教育 好\n\n\\end\\\n";

    fn lists(test: &str) -> Files {
        Files::new(test).with(&[
            ("lm.arpa", LM),
            (
                "dict.txt",
                "你\tni\t0\n好 hao\n坏词 huai'ci\n成人 cheng'ren\n教育 jiao'yu\n电影 dian'ying\n甲丙 jia'bing\n",
            ),
            ("remove.tsv", "坏词\tjunk\n"),
            ("reject.tsv", "快三\tjunk\n好\tphrase\n"),
            ("apart.tsv", "成人 + 电影 教育\n"),
            ("together.tsv", "成人\t教育\n"),
            (
                "new.words",
                "# youmo words 1\n# layer: new\n耗子\thao'zi\t-4.000\n好\thao\t-3.000\n快三\tkuai'san\t-2.000\n",
            ),
            ("latin.words", "# youmo words 1\n# layer: latin\n好耶\thao'ye\t-5.000\n耗子\thao'zi\t-6.000\n"),
        ])
    }

    const LISTS: &str =
        "--lm @lm.arpa --remove @remove.tsv --reject @reject.tsv --apart @apart.tsv --together @together.tsv";

    #[test]
    fn the_data_is_the_model_less_the_lists_and_the_packs_in_layers() {
        let d = lists("pinyin");
        d.run(&format!("pinyin -o @p.data {LISTS} @dict.txt @new.words @latin.words")).unwrap();
        let held = d.bytes("p.data").unwrap();
        let data = PinyinData::open(&held, true).unwrap();
        let words: Vec<String> = (0..data.vocabulary.size()).map(|i| data.vocabulary.word(i)).collect();
        let id = |w: &str| words.iter().position(|x| x == w).map(|i| i as i32);
        // 快三 from the model and the pack, though the pack was made before; 好 is in reject.tsv and a dictionary
        assert_eq!((id("快三"), id("坏词")), (None, None));
        let word = |w: &str| (data.layers.layer(id(w).unwrap()), data.model.score1(id(w).unwrap()));
        assert_eq!(word("好"), (0, -1.5), "the dictionary's layer and the model's score");
        assert_eq!(word("耗子"), (1, -4.0), "the first pack's");
        assert_eq!(word("好耶"), (2, -5.0));
        let pair = |a: &str, b: &str| data.model.context(id(a).unwrap(), id(b).unwrap()) as i32 >= 0;
        assert!(pair("你", "好") && pair("成人", "教育") && !pair("成人", "电影"));
        assert!(
            data.model.backoff1(id("成人").unwrap()) != -0.2,
            "成人 lost 电影, so what it backs off to is weighed anew"
        );
        assert_eq!(data.model.backoff1(id("好").unwrap()), 0.0);

        let exact = "probability max error 0.0000, mean 0.00000";
        let said = deviations(&d.options(&format!("check --data @p.data {LISTS} @dict.txt @new.words"))).unwrap();
        assert_eq!(
            said,
            format!(
                "1-grams: 7, {exact}, backoff max error 0.0000, mean 0.00000\n2-grams: 2, {exact}, backoff max error 0.0000, mean 0.00000\n3-grams: 2, {exact}\n"
            )
        );
        // a pair's probability half off in the one, its context's and the others' as they were
        let d = d.with(&[("off.arpa", &LM.replace("-0.3\t你 好", "-0.8\t你 好"))]);
        let off = LISTS.replace("@lm.arpa", "@off.arpa");
        let said = deviations(&d.options(&format!("check --data @p.data {off} @dict.txt @new.words"))).unwrap();
        assert!(said.contains(&format!("1-grams: 7, {exact}")), "{said}");
        assert!(said.contains("2-grams: 2, probability max error 0.5000, mean 0.25000"), "{said}");
        // against the model as it came, what was taken out is missed
        let whole = deviations(&d.options("check --data @p.data --lm @lm.arpa @dict.txt")).unwrap_err().0;
        assert_eq!(whole, "\"快三\" is not in the compiled vocabulary");
    }

    #[test]
    fn rules_that_do_nothing_stop_the_compile_unless_they_are_asked_for() {
        let d = lists("idle").with(&[("together.tsv", "成人\t教育\n你\t好\n成人\t快三\n")]);
        // 成人 快三 too goes with 快三, not by the rules
        let d = d.with(&[("apart.tsv", "成人 + 电影 教育 快三\n"), ("lm.arpa", &LM.replace("你 快三", "成人 快三"))]);
        let compile = format!("pinyin -o @p.data {LISTS} --cut @cut.tsv");
        let stopped = d.run(&format!("{compile} @dict.txt")).unwrap_err().0;
        assert!(stopped.ends_with("to be taken out:\n你\t好\n快三\n成人\t快三"), "{stopped}");
        assert!(d.bytes("p.data").is_none());
        assert_eq!(
            d.text("cut.tsv").split('\t').take(2).collect::<Vec<_>>(),
            ["成人", "电影"],
            "to be read all the same"
        );
        d.run(&format!("{compile} --idle @idle.tsv @dict.txt")).unwrap();
        assert_eq!(d.text("idle.tsv"), "你\t好\n快三\n成人\t快三\n");
        assert!(d.bytes("p.data").is_some());

        let nowhere = d.run(&format!("pinyin -o @p.data {LISTS} --idle @idle.tsv --cut @no/cut.tsv @dict.txt"));
        assert!(nowhere.unwrap_err().0.contains("no/cut.tsv: "));
        let alone = d.run("pinyin -o @p.data --lm @lm.arpa --idle @idle.tsv @dict.txt").unwrap_err().0;
        assert_eq!(alone, "--together, --cut and --idle are for --apart");
    }

    // contract: lexicon/'s files, passed as EngineDataPlugin passes them, are read by this build
    #[test]
    fn the_lists_the_app_build_passes_compile() {
        let lexicon = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lexicon");
        // char-readings.tsv's lines are of a dictionary that has what they change
        let edits = std::fs::read_to_string(format!("{lexicon}/char-readings.tsv")).unwrap();
        let edited = edits.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('\t').collect::<Vec<_>>());
        let had: String = edited.filter(|f| f[2] != "add").map(|f| format!("{} {} 0\n", f[0], f[1])).collect();
        let d = lists("lexicon").with(&[("chars.txt", &had)]);
        let flags = ["remove", "reject", "apart", "together", "readings", "misreadings", "char-readings", "tones"]
            .map(|list| format!("--{list} {lexicon}/{list}.tsv"));
        d.run(&format!(
            "pinyin -o @p.data --lm @lm.arpa --idle @idle.tsv {} @dict.txt @chars.txt {lexicon}/latin.words",
            flags.join(" ")
        ))
        .unwrap();
    }

    #[test]
    fn a_table_takes_the_packs_words_the_data_still_has() {
        let table = "键码=abcd\n码长=4\n[组词规则]\ne2=p11+p12+p21+p22\n[数据]\naa 甲\nbb 乙\ncc 丙\ndd 丁\naacc 旧\naadc 串\nbbdc 串\n";
        let d = lists("table").with(&[
            ("t.txt", table),
            ("t.words", "# youmo words 1\n# layer: new\n乙丁\tyi'ding\t-4.000\n快三\tkuai'san\t-2.000\n甲丁\tjia'ding\t-2.000\n"),
            ("gone.tsv", "甲丁\tjunk\n"),
            ("wrong.txt", &format!("{table}aacc 错词\n")),
            ("remove.tsv", "错词\ttypo\t2026-12-21\n"),
        ]);
        d.run("pinyin -o @p.data --lm @lm.arpa --reject @gone.tsv @dict.txt @t.words").unwrap();
        d.run("table -o @t.data --words @t.words --pinyin @p.data @t.txt").unwrap();
        let held = d.bytes("t.data").unwrap();
        let t = youmo_engine::data::CodeTable::open(&held, true).unwrap();
        let of = |code: &str| -> Vec<String> {
            t.exact_range(&youmo_engine::text::u16s(code)).map(|i| String::from_utf16_lossy(&t.text(i))).collect()
        };
        assert_eq!(of("bbdd"), ["乙丁"], "the pack's");
        assert_eq!(of("aacc"), ["甲丙", "旧"], "the model's");
        assert!(of("aadd").is_empty(), "turned down since the pack was made");
        d.run("table -o @t.data --remove @remove.tsv @wrong.txt").unwrap();
        let held = d.bytes("t.data").unwrap();
        let t = youmo_engine::data::CodeTable::open(&held, true).unwrap();
        assert_eq!((t.size(), t.exact_range(&youmo_engine::text::u16s("aacc")).len()), (7, 1), "its own, removed");
    }

    #[test]
    fn a_pack_is_refused_thresholds_that_compare_with_nothing() {
        let d = lists("pack");
        d.run("pinyin -o @p.data --lm @lm.arpa @dict.txt").unwrap();
        let rows = "你\t999\t2025\t5.0\t2.0\t2.0\t0.0\t1\n好\t99\t2025\t5.0\t2.0\t2.0\t0.0\t1\n好好\t99\t2025\t5.0\t2.0\t2.0\t0.0\t0\n";
        let d = d.with(&[("c.tsv", &format!("{}\n{rows}", words::HEADER))]);
        let pack =
            |flags: &str| d.run(&format!("pack -o @n.words --data @p.data --layer new{flags} @c.tsv")).map_err(|e| e.0);
        let refused = [
            ("every run is seen once or more", " --min-count 0", "bad --min-count 0"),
            ("nothing is less than NaN", " --min-pmi nan", "bad --min-pmi NaN"),
            ("nothing reaches infinity", " --min-entropy inf", "bad --min-entropy inf"),
            ("everything is over minus infinity", " --min-surprise -inf", "bad --min-surprise -inf"),
        ];
        text::agree(refused.map(|(why, flags, wrong)| (why, pack(flags).unwrap_err(), wrong.to_string())));
        pack(" --min-count 1 --min-pmi -1").unwrap();
        assert_eq!(d.text("n.words").lines().nth(2).and_then(|l| l.split('\t').nth(1)), Some("hao'hao"));
    }

    #[test]
    fn a_zips_entry_is_read_by_its_name() {
        let d = Files::new("zip");
        let path = d.0.join("u.zip");
        let mut zip = youmo_zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, text) in [("a.txt", "甲"), ("b.txt", "乙")] {
            zip.deflated(name, text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let path = path.to_str().unwrap();
        assert_eq!(unzipped(path, "b.txt").unwrap(), "乙");
        assert!(unzipped(path, "c.txt").unwrap_err().0.ends_with("no c.txt"));
    }
}
