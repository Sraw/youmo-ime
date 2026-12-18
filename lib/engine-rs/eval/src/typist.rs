// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A user typing a text through the app's own `Engines`, learning as the app learns: what `table-blind`, `table-words`
//! and `key-times` share.

use crate::args::Options;
use crate::engine::{self, Words};
use crate::learner::{StepClock, likeliest, silent};
use crate::random::Random;
use crate::{Result, fail, read, sets, table, usage};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use youmo_engine::data::{Bytes, NO_WORD, WordIndex};
use youmo_engine::learn::clock::DAY;
use youmo_engine::learn::{DayCounts, LearnRecord, Mine};
use youmo_engine::pinyin::LatinWords;
use youmo_engine::rerank::SentenceModel;
use youmo_engine::runtime::assets::{Blobs, DirBlobs, EngineAssets, Lazy};
use youmo_engine::runtime::engines::Engines;
use youmo_engine::runtime::factory::NoSeams;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::{REMEMBER, event};
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel, TableSettings};
use youmo_engine::runtime::shelf::{Shelf, TABLE_DIR, table_method};
use youmo_engine::session::predictions::ModelWords;
use youmo_engine::session::table_word_offers::is_han_script;
use youmo_engine::session::{Action, Clock, Context, Session, Snapshot, WordOffer};
use youmo_engine::stroke::Strokes;
use youmo_engine::table::{TableDictionary, TableOptions};
use youmo_engine::text::{Text, code_point_count, lossy, u16s};

/// What the engine does not do yet and the measurements wait for, all of it here: the step that brings one changes it
/// here alone, and a test says so when it has not.
pub mod yet {
    /// Characters typed one at a time make a word with no tap on its offer; till such a word is typed by its own code
    /// it stops no code from putting itself in.
    pub const MAKES_WORDS_UNTAPPED: bool = false;
    /// Said in place of a number that cannot be measured.
    pub const NOT_YET: &str = "not there yet";
    /// The orders a table is typed in: its settings' 调频 off and on. With the switch gone, the engine's one.
    pub const ORDERS: [(&str, Option<bool>); 2] = [("off", Some(false)), ("on", Some(true))];
}

/// A table by its preset's name, the input method its version learns as, and the one listed.
#[derive(Clone, Copy, Debug)]
pub struct Table {
    pub name: &'static str,
    pub own: &'static str,
    pub listed: &'static str,
}

pub const TABLES: [Table; 7] = [
    Table { name: "wubi", own: im::WUBI, listed: im::WUBI },
    Table { name: "wubi98", own: im::WUBI98, listed: im::WUBI },
    Table { name: "wubipinyin", own: im::WUBI_PINYIN, listed: im::WUBI_PINYIN },
    Table { name: "wubipinyin98", own: im::WUBI_PINYIN98, listed: im::WUBI_PINYIN },
    Table { name: "erbi", own: im::ERBI, listed: im::ERBI },
    Table { name: "ziranma", own: im::ZIRANMA, listed: im::ZIRANMA },
    Table { name: "cangjie", own: im::CANGJIE, listed: im::CANGJIE },
];

/// `--tables`, [default] where not given.
pub fn tables(o: &Options, default: &str) -> Result<Vec<Table>> {
    o.list("tables", default, |_: &String| true)?
        .iter()
        .map(|n| match TABLES.iter().find(|t| t.name == n) {
            Some(t) => Ok(*t),
            None => usage(format!("--tables: {}, not {n}", TABLES.map(|t| t.name).join(", "))),
        })
        .collect()
}

pub const ALL_TABLES: &str = "wubi,wubi98,wubipinyin,wubipinyin98,erbi,ziranma,cangjie";

/// `--tiers`.
pub fn tiers(o: &Options, default: &str) -> Result<Vec<ModelLevel>> {
    let of = |n: &String| [ModelLevel::Low, ModelLevel::Medium, ModelLevel::High].into_iter().find(|l| tier(*l) == n);
    o.list("tiers", default, |n| of(n).is_some()).map(|all| all.iter().filter_map(of).collect())
}

pub fn tier(level: ModelLevel) -> &'static str {
    engine::TIERS[level as usize]
}

/// The app's data, unpacked: the directory of a text pack, or the build's, whose parts each have an `engine`.
pub struct Files {
    roots: Vec<PathBuf>,
    // the highest tier asked for
    level: ModelLevel,
}

impl Files {
    /// With the sentence models [levels] run.
    pub fn read(dir: &str, levels: &[ModelLevel]) -> Result<Files> {
        let mut roots = vec![PathBuf::from(dir)];
        let parts = std::fs::read_dir(dir).or_else(|e| fail(format!("{dir}: {e}")))?;
        let parts: BTreeSet<PathBuf> = parts.filter_map(|p| Some(p.ok()?.path())).filter(|p| p.is_dir()).collect();
        roots.extend(parts);
        Ok(Files { roots, level: levels.iter().copied().max().unwrap_or(ModelLevel::Low) })
    }

    fn model(&self, name: &str, from: ModelLevel) -> Result<Option<&'static SentenceModel<'static>>> {
        if self.level < from {
            return Ok(None);
        }
        Ok(Some(Box::leak(Box::new(engine::model(&path(&self.roots, name)?)?))))
    }
}

fn path(roots: &[PathBuf], name: &str) -> Result<String> {
    match roots.iter().map(|r| r.join(name)).find(|p| p.is_file()) {
        Some(p) => Ok(p.to_string_lossy().into()),
        None => fail(format!("no {name} in {}", roots[0].display())),
    }
}

struct Parts(Vec<PathBuf>);

impl Blobs for Parts {
    fn load(&self, name: &str) -> std::io::Result<Bytes> {
        let at = self.0.iter().find(|r| r.join(name).is_file()).unwrap_or(&self.0[0]);
        DirBlobs(at.clone()).load(name)
    }
}

/// One thread's hold of [Files]: what keyboards are made of.
pub struct World {
    roots: Vec<PathBuf>,
    data: engine::Data,
    pub index: &'static WordIndex<'static, 'static>,
    latin: &'static LatinWords<'static, 'static>,
    blobs: &'static dyn Blobs,
    shelf_words: &'static ModelWords<'static>,
    words: Words,
    /// 笔画's, read for its keyboard alone.
    pub strokes: Option<&'static Strokes<'static>>,
    small: Option<&'static SentenceModel<'static>>,
    large: Option<&'static SentenceModel<'static>>,
}

impl World {
    pub fn new(files: &Files) -> Result<World> {
        let data = engine::data(&path(&files.roots, "engine/pinyin.data")?)?;
        let index = engine::index(data);
        Ok(World {
            roots: files.roots.clone(),
            data,
            index,
            latin: Box::leak(Box::new(LatinWords::of(&data.dictionary))),
            blobs: Box::leak(Box::new(Parts(files.roots.clone()))),
            shelf_words: Box::leak(Box::new(Shelf::words_of(data, index))),
            words: engine::text_words(data, index),
            strokes: None,
            small: files.model("engine/sentence-model.safetensors", ModelLevel::Medium)?,
            large: files.model("engine/sentence-model-large.safetensors", ModelLevel::High)?,
        })
    }

    /// The small and the large sentence model, where read.
    pub fn models(&self) -> [Option<&'static SentenceModel<'static>>; 2] {
        [self.small, self.large]
    }

    pub fn with_strokes(mut self) -> Result<World> {
        let file = path(&self.roots, "engine/stroke.data")?;
        self.strokes = Some(Box::leak(Box::new(engine::strokes(&file, self.data, self.index)?)));
        Ok(self)
    }

    /// A keyboard of [listed], its table's 98 version where [own] says so, with nothing learned.
    pub fn keyboard(&self, listed: &'static str, own: &'static str, as_set: &As) -> Keyboard {
        let data = self.data;
        let shelf = Shelf::new(data, self.index, self.blobs, self.strokes, self.shelf_words);
        let on_error = || Box::new(|e| eprintln!("{e}"));
        let mut assets = EngineAssets::new(data, self.index, self.latin, self.blobs, on_error())
            .with_shelf(Some(shelf))
            .with_strokes(self.strokes)
            .with_reads_ahead(as_set.as_typed);
        if as_set.level > ModelLevel::Low {
            assets = assets.with_models(Lazy::of(self.small), Lazy::of(self.large));
        }
        let clock = Arc::new(StepClock(AtomicI64::new(20_000 * DAY)));
        let mut engines =
            Engines::new(Rc::new(assets), None, None, clock.clone(), Clock::shared(), silent(), Box::new(NoSeams));
        let group = TableSettings { order_by_use: as_set.order_by_use, ..TableSettings::default() };
        engines.set_settings(EngineSettings {
            prediction: as_set.as_typed,
            emoji: false,
            symbols: false,
            built_in_phrases: false,
            model_level: as_set.level,
            wubi98: listed != own,
            tables: table_method(own).map(|m| (m.group.to_string(), group)).into_iter().collect(),
            ..EngineSettings::default()
        });
        Keyboard { engines, im: listed, clock, learning: true, before: String::new(), offer: None, shown: None }
    }

    /// [line] as it is typed: the model's words the table has, else its characters; one at a time [spell] of the words.
    pub fn units(&self, line: &str, order: &Order, dice: &mut Dice, spell: f64) -> Vec<Unit> {
        let mut out = Vec::new();
        for (han, run) in runs(line) {
            if !han {
                out.push(Unit::Other(run));
                continue;
            }
            let text = u16s(&run);
            for at in self.words.boundaries(&text).windows(2) {
                let word = characters(&text[at[0]..at[1]]);
                let mut i = 0;
                while i < word.len() {
                    let most = (word.len() - i).min(order.longest);
                    let whole = (2..=most).rev().find(|&n| order.known(&word[i..i + n].concat()).is_some());
                    let n = whole.unwrap_or(1);
                    if n > 1 && !dice.under(spell) {
                        out.push(Unit::Word(word[i..i + n].concat()));
                    } else {
                        out.extend(word[i..i + n].iter().map(|c| match order.known(c) {
                            Some(_) => Unit::Word(c.clone()),
                            None => Unit::Other(lossy(c)),
                        }));
                    }
                    i += n;
                }
            }
        }
        out
    }

    /// The model's words of [text].
    pub fn words(&self, text: &[u16]) -> Vec<Text> {
        self.words.boundaries(text).windows(2).map(|at| text[at[0]..at[1]].to_vec()).collect()
    }

    /// [n] words and names of 2 to 4 characters the dictionary has not, with their readings: likely characters and
    /// words joined, so from no one's text, and the same for the same [seed].
    pub fn made_up(&self, n: usize, seed: i64) -> Vec<(Text, String)> {
        const LIKELY: usize = 30_000;
        let mut parts: [Vec<(Text, String)>; 2] = Default::default();
        for line in likeliest(self.data, LIKELY) {
            let (text, reading) = line.split_once('\t').expect("a reading");
            let n = text.chars().count();
            if (1..=2).contains(&n) && text.chars().all(|c| is_han_script(c as u32)) {
                parts[n - 1].push((u16s(text), reading.to_string()));
            }
        }
        // a small data set has only so many
        let most = parts.iter().map(Vec::len).sum::<usize>().pow(2);
        let mut random = Random::new(seed);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for _ in 0..most.min(n * 50) {
            if out.len() == n {
                break;
            }
            let [a, b] = [(); 2].map(|_| &parts[random.int(2)]);
            if a.is_empty() || b.is_empty() {
                continue;
            }
            let (a, b) = (&a[random.int(a.len())], &b[random.int(b.len())]);
            let text = [a.0.as_slice(), &b.0].concat();
            if self.index.find(&text) == NO_WORD && seen.insert(text.clone()) {
                out.push((text, format!("{} {}", a.1, b.1)));
            }
        }
        out
    }
}

/// How a keyboard is set.
pub struct As {
    pub level: ModelLevel,
    pub order_by_use: Option<bool>,
    /// As in the app where it costs a key its time: 联想 on, the context read ahead between keys.
    pub as_typed: bool,
}

// [line] cut where Han ends or begins
fn runs(line: &str) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in line.chars() {
        let han = is_han_script(c as u32);
        match runs.last_mut() {
            Some((h, r)) if *h == han => r.push(c),
            _ => runs.push((han, c.to_string())),
        }
    }
    runs
}

pub fn characters(text: &[u16]) -> Vec<Text> {
    lossy(text).chars().map(|c| u16s(c.encode_utf8(&mut [0; 4]))).collect()
}

/// What a line is typed as: a word or character of the table's, or text typed some other way.
#[derive(Clone, Debug, PartialEq)]
pub enum Unit {
    Word(Text),
    Other(String),
}

/// An input method under the fingers, and the text its keys went into.
pub struct Keyboard {
    pub engines: Engines<'static>,
    pub im: &'static str,
    clock: Arc<StepClock>,
    pub learning: bool,
    pub before: String,
    /// What the last key offered to remember.
    pub offer: Option<WordOffer>,
    // a list is up: a code's, or 联想's (true)
    shown: Option<bool>,
}

impl Keyboard {
    pub fn send(&mut self, e: i32, arg: i32, payload: Option<&Action>) -> Snapshot {
        let s = self.engines.on_event(self.im, e, arg, self.learning, payload);
        for _ in 0..s.delete_before {
            self.before.pop();
        }
        self.before.push_str(&lossy(&s.commit));
        self.offer = s.word_offer.clone();
        self.shown = (!s.preedit.is_empty() || !s.candidates.is_empty()).then_some(s.predicting);
        s
    }

    pub fn key(&mut self, c: u16) -> Snapshot {
        self.send(event::CHAR, c as i32, None)
    }

    pub fn pick(&mut self, at: i32) -> Snapshot {
        self.send(event::PICK, at, None)
    }

    pub fn backspace(&mut self) {
        if !self.send(event::BACKSPACE, 0, None).handled {
            self.before.pop();
        }
    }

    /// The cursor now after [Keyboard::before]: a field [started], or text these keys did not write.
    pub fn context(&mut self, started: bool) {
        if started {
            self.before.clear();
        }
        // told nothing while a list is up
        match self.shown {
            Some(true) => drop(self.send(event::DROP_PREDICTIONS, 0, None)),
            Some(false) => drop(self.send(event::ESCAPE, 0, None)),
            None => {}
        }
        let tail: Vec<char> = self.before.chars().rev().take(Context::HOST_CHARS).collect();
        let before = u16s(&tail.into_iter().rev().collect::<String>());
        let c = Context { started, host: true, said: true, ..Context::of(before) };
        self.engines.context(self.im, &c, self.learning);
    }

    /// Text put in by other keys: punctuation, letters.
    pub fn other(&mut self, text: &str) {
        self.before.push_str(text);
        self.context(false);
    }

    /// The code typed given up.
    pub fn drop_code(&mut self) {
        self.context(false);
    }

    /// Types [code]: what went in on the way.
    pub fn code(&mut self, code: &[u16]) -> Text {
        code.iter().flat_map(|&c| self.key(c).commit).collect()
    }

    /// [text]'s place among the first [among] shown.
    pub fn at(&mut self, text: &[u16], among: i32) -> Option<i32> {
        self.engines.candidates(self.im, 0, among).iter().position(|c| c.text == text).map(|i| i as i32)
    }

    /// The typist stops with the offer of the last key up: all the engine hears of a stop. [tap]: takes its first word.
    pub fn stops(&mut self, tap: bool) {
        let Some(offer) = self.offer.take() else { return };
        self.send(event::CHAR, REMEMBER, Some(&Action::OfferShown(offer.id)));
        if tap {
            let before = u16s(&self.before);
            self.send(event::CHAR, REMEMBER, Some(&Action::Remember { id: offer.id, index: 0, before }));
        }
    }

    /// The day [n] days after the first.
    pub fn on_day(&self, n: usize) {
        self.clock.0.store((20_000 + n as i64) * DAY, Ordering::Relaxed);
    }

    /// The words that are the user's, whichever way they became so.
    pub fn own_words(&self) -> BTreeSet<Text> {
        let log = self.engines.learner().borrow_mut().log();
        let log = log.lock().unwrap_or_else(|e| e.into_inner());
        let state = log.state();
        let remembered = state.table_words.keys().map(|k| k.2.clone());
        // 笔画's go where words added by hand do
        let added = self.engines.lexicon().borrow().added_texts();
        state.mine.keys().cloned().chain(remembered).chain(added).collect()
    }

    pub fn is_own(&self, word: &Text) -> bool {
        self.own_words().contains(word)
    }

    /// Makes [words] the user's before anything is typed: each typed twice in pinyin, and once by keys with no
    /// reading, as a table's or 笔画's are kept.
    pub fn own(&mut self, words: &[(Text, String)]) {
        let log = self.engines.learner().borrow_mut().log();
        let mut log = log.lock().unwrap_or_else(|e| e.into_inner());
        let (day, local_day) = (log.state().day, log.state().local_day);
        let mut rows = Vec::with_capacity(words.len() * 3);
        for (i, (text, reading)) in words.iter().enumerate() {
            let reading = u16s(reading);
            let value = Mine {
                reading: reading.clone(),
                how: Mine::FORMED,
                since: day,
                since_seq: log.state().next_seq + i as i64,
                last_used_day: day,
                last_used_local_day: local_day,
                last_by: 0,
            };
            rows.push(LearnRecord::MineRow { text: text.clone(), value });
            for (reading, times) in [(reading, 2), (Text::new(), 1)] {
                rows.push(LearnRecord::WordUseRow {
                    text: text.clone(),
                    reading,
                    uses: DayCounts::of(&[(day, times)]),
                });
            }
        }
        log.absorb(&rows);
    }
}

/// How a word is typed by the table's own order: its code, its place there, whether it puts itself in.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub code: Text,
    pub at: i32,
    pub auto: bool,
}

impl Known {
    fn keys(&self) -> usize {
        self.code.len() + !self.auto as usize
    }
}

/// A table's fixed order, as one who knows it by heart has it: the table alone, with no one's habits and no text before.
pub struct Order {
    pub dictionary: Rc<TableDictionary<'static>>,
    options: TableOptions,
    codes: HashMap<Text, Vec<Text>>,
    known: RefCell<HashMap<Text, Option<Known>>>,
    longest: usize,
}

impl Order {
    pub fn new(files: &Files, table: Table) -> Result<Order> {
        let method = table_method(table.own).expect("a table");
        let dictionary = table::dictionary(&path(&files.roots, &format!("{TABLE_DIR}/{}", method.file))?)?;
        let mut codes: HashMap<Text, Vec<Text>> = HashMap::new();
        for i in 0..dictionary.size() {
            let code = dictionary.code(i);
            if !dictionary.is_pinyin(i) && code.iter().all(|&c| dictionary.keys.contains(c)) {
                let of = codes.entry(dictionary.text(i)).or_default();
                if !of.contains(&code) {
                    of.push(code);
                }
            }
        }
        codes.values_mut().for_each(|c| c.sort_by_key(Vec::len));
        let longest = codes.keys().map(|t| code_point_count(t)).max().unwrap_or(1);
        let options = TableOptions { order_by_use: false, ..(method.options)() };
        Ok(Order { dictionary, options, codes, known: RefCell::default(), longest })
    }

    /// [text] under [code]; None where it does not show, or another goes in first.
    pub fn under(&self, code: &[u16], text: &[u16]) -> Option<Known> {
        const LOOKED: i32 = 50;
        let mut session = table::session(&self.dictionary, &self.options, None, None);
        for (i, &c) in code.iter().enumerate() {
            let done = session.apply(&Action::key(c)).commit;
            if !done.is_empty() {
                let whole = i + 1 == code.len() && done == text;
                return whole.then(|| Known { code: code.to_vec(), at: 0, auto: true });
            }
        }
        let at = session.candidates(0, LOOKED).iter().position(|c| c.text == text)?;
        Some(Known { code: code.to_vec(), at: at as i32, auto: false })
    }

    /// Whether [code] puts its one entry in by itself, and no shorter one of it does.
    pub fn commits_itself(&self, code: &[u16]) -> bool {
        let mut session = table::session(&self.dictionary, &self.options, None, None);
        let went: Vec<bool> = code.iter().map(|&c| !session.apply(&Action::key(c)).commit.is_empty()).collect();
        went.iter().position(|&w| w) == code.len().checked_sub(1)
    }

    /// Whether the table has [text] under a code of its keys.
    pub fn has(&self, text: &[u16]) -> bool {
        self.codes.contains_key(text)
    }

    /// By the code with the fewest keys it is first under, else where it is nearest the front.
    pub fn known(&self, text: &[u16]) -> Option<Known> {
        if let Some(k) = self.known.borrow().get(text) {
            return k.clone();
        }
        let all: Vec<Known> = self.codes.get(text).into_iter().flatten().filter_map(|c| self.under(c, text)).collect();
        let first = all.iter().filter(|k| k.at == 0).min_by_key(|k| k.keys());
        let k = first.or_else(|| all.iter().min_by_key(|k| k.at)).cloned();
        self.known.borrow_mut().insert(text.to_vec(), k.clone());
        k
    }

    /// [text]'s longest code.
    pub fn full(&self, text: &[u16]) -> Text {
        self.codes[text].last().expect("a code").clone()
    }
}

pub struct Dice(Random);

impl Dice {
    pub fn new(seed: i64) -> Dice {
        Dice(Random::new(seed))
    }

    /// Whether what happens [p] of the time happens now.
    pub fn under(&mut self, p: f64) -> bool {
        p >= 1.0 || p > 0.0 && self.0.double() < p
    }
}

/// A text to type, a message a line: a set's, its texts once each, or any other file's lines.
pub struct Script {
    pub name: String,
    pub lines: Vec<String>,
}

pub fn scripts(paths: &[String]) -> Result<Vec<Script>> {
    let of = |path: &String| -> Result<Script> {
        let text = read(path)?;
        let name = PathBuf::from(path).file_stem().unwrap_or_default().to_string_lossy().into();
        let lines = if path.ends_with(".tsv") {
            table::texts(sets::parse(&text)?)
        } else {
            text.lines().map(str::to_string).collect()
        };
        Ok(Script { name, lines })
    };
    paths.iter().map(of).collect()
}

/// [rows] under their names, in columns as wide as they need.
pub fn columns(rows: &[Vec<String>]) -> String {
    let width = |t: &str| t.chars().map(|c| 1 + (c as u32 >= 0x2E80) as usize).sum::<usize>();
    let most = rows.iter().map(Vec::len).max().unwrap_or(0);
    let wide: Vec<usize> =
        (0..most).map(|i| rows.iter().filter_map(|r| r.get(i)).map(|t| width(t)).max().unwrap_or(0)).collect();
    let line = |r: &Vec<String>| {
        let cells = r.iter().enumerate().map(|(i, t)| {
            let pad = " ".repeat(wide[i] - width(t));
            if i == 0 { format!("{t}{pad}") } else { format!("{pad}{t}") }
        });
        cells.collect::<Vec<_>>().join("  ").trim_end().to_string() + "\n"
    };
    rows.iter().map(line).collect()
}

/// The labels of a words file: `word<TAB>W|P|X` a line, a word, a whole phrase or no word at all.
pub fn labels(path: &str) -> Result<BTreeMap<Text, char>> {
    let mut out = BTreeMap::new();
    for (i, line) in read(path)?.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let kind = line.split_once('\t').and_then(|(w, k)| Some((w, "WPX".chars().find(|c| k == c.to_string())?)));
        let Some((word, kind)) = kind else { return fail(format!("{path}:{}: not a word and W, P or X", i + 1)) };
        out.insert(u16s(word), kind);
    }
    Ok(out)
}
