// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Word lists as the Kotlin engine reads and writes them (`parity/user-imports/lists.tsv`, recorded by ime-eval's
//! UserWordListParityTest from `lists-in.txt` and `lists-ops.txt`): files of every layout, charset and flaw through
//! DictionaryFormat's analysis, WordListFiles and WordLists' line readers, and the lists' files changed op by op.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use youmo_engine::platform::StdFiles;
use youmo_engine::text::charset::{Charset, java_lines};
use youmo_engine::user::Entry;
use youmo_engine::user::dictionary_format::{
    self, AnalyseError, Analysis, Cancelled, GuessFailure, Options, Order, Reading, Source, Weight,
};
use youmo_engine::user::source_text::java_float_string;
use youmo_engine::user::word_list_files;
use youmo_engine::user::word_lists::{self, WordLists};

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/user-imports").join(name)
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if c < ' ' {
            write!(out, "\\u{:04x}", c as u32).unwrap();
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'\\') {
            chars.next();
            out.push('\\');
        } else if c == '\\' && chars.peek() == Some(&'u') {
            chars.next();
            let code: String = (0..4).map(|_| chars.next().unwrap()).collect();
            out.push(char::from_u32(u32::from_str_radix(&code, 16).unwrap()).unwrap());
        } else {
            out.push(c);
        }
    }
    out
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

/// Kotlin's `lines()`: a final break leaves an empty last line.
fn kt_lines(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => out.push(std::mem::take(&mut cur)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(std::mem::take(&mut cur));
            }
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn crc(lines: &[String]) -> u32 {
    let mut c = !0u32;
    for l in lines {
        for b in l.bytes().chain(*b"\n") {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
    }
    !c
}

fn shown(out: &mut String, tag: &str, lines: &[String]) {
    writeln!(out, "{}\t{}\t{:x}", tag.to_uppercase(), lines.len(), crc(lines)).unwrap();
    let picked: Vec<&String> = if lines.len() <= 8 {
        lines.iter().collect()
    } else {
        lines[..4].iter().chain(&lines[lines.len() - 4..]).collect()
    };
    for l in picked {
        writeln!(out, "{tag}\t{}", escape(l)).unwrap();
    }
}

fn separator(sep: &str) -> &'static str {
    match sep {
        "crlf" => "\r\n",
        "cr" => "\r",
        _ => "\n",
    }
}

fn encode(s: &str, enc: &str) -> Vec<u8> {
    match enc {
        "utf16le" | "utf16raw" => s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
        "utf16be" => s.encode_utf16().flat_map(u16::to_be_bytes).collect(),
        _ => s.as_bytes().to_vec(),
    }
}

fn case_bytes(body: &[&str], enc: &str, sep: &str, root: &Path) -> Vec<u8> {
    let s = separator(sep);
    let mut out = Vec::new();
    for line in body {
        let (kind, rest) = line.split_once('\t').unwrap_or((line, ""));
        match kind {
            "L" => out.extend(encode(&(unescape(rest) + s), enc)),
            "P" => out.extend(encode(&unescape(rest), enc)),
            "X" => out.extend(unhex(rest)),
            "U" => out.extend(std::fs::read(root.join(rest)).unwrap()),
            "R" => {
                let (n, template) = rest.split_once('\t').unwrap();
                let template = unescape(template);
                for i in 0..n.parse::<u32>().unwrap() {
                    let h = char::from_u32(0x4E00 + i % 20902).unwrap().to_string();
                    let l = template.replace("{i}", &i.to_string()).replace("{h}", &h);
                    out.extend(encode(&(l + s), enc));
                }
            }
            _ => panic!("{line}"),
        }
    }
    out
}

fn entry(e: Option<Entry>) -> String {
    e.map_or("-".into(), |e| {
        format!("{} {}", escape(&String::from_utf16_lossy(&e.text)), String::from_utf16_lossy(&e.apostrophed()))
    })
}

fn source(s: Source) -> &'static str {
    match s {
        Source::Rime => "RIME",
        Source::Plain => "PLAIN",
    }
}

fn order(o: Option<Order>) -> &'static str {
    match o {
        None => "-",
        Some(Order::TextFirst) => "TEXT_FIRST",
        Some(Order::PinyinFirst) => "PINYIN_FIRST",
    }
}

fn reading(r: Reading) -> &'static str {
    match r {
        Reading::Apostrophes => "APOSTROPHES",
        Reading::Spaces => "SPACES",
        Reading::RunTogether => "RUN_TOGETHER",
        Reading::None => "NONE",
    }
}

fn weight(w: Weight) -> &'static str {
    match w {
        Weight::Probability => "PROBABILITY",
        Weight::Count => "COUNT",
        Weight::Log => "LOG",
        Weight::None => "NONE",
    }
}

const WORDS: [(&str, &str); 32] = [
    ("你好", "ni hao"),
    ("幽默", "you mo"),
    ("输入法", "shu ru fa"),
    ("词库", "ci ku"),
    ("拼音", "pin yin"),
    ("测试", "ce shi"),
    ("西安", "xi an"),
    ("绿", "lv"),
    ("略", "lve"),
    ("忽略", "hu lve"),
    ("啊", "a"),
    ("的", "de"),
    ("中国", "zhong guo"),
    ("女儿", "nv er"),
    ("长城", "chang cheng"),
    ("重庆", "chong qing"),
    ("电脑", "dian nao"),
    ("你", "ni"),
    ("好", "hao"),
    ("方案", "fang an"),
    ("黑渐层", "hei jian ceng"),
    ("一", "yi"),
    ("银行", "yin hang"),
    ("𠀀", "ha"),
    ("A股", "A gu"),
    ("輸入法", "shu ru fa"),
    ("詞庫", "ci ku"),
    ("電腦", "dian nao"),
    ("資訊", "zi xun"),
    ("網際網路", "wang ji wang lu"),
    ("你好", "ni hao"),
    ("幽默", "you mo"),
];

const GUESS_DICT: [(&str, &str); 11] = [
    ("你好", "ni hao"),
    ("幽默", "you mo"),
    ("輸入法", "shu ru fa"),
    ("詞庫", "ci ku"),
    ("電腦", "dian nao"),
    ("資訊", "zi xun"),
    ("網際網路", "wang ji wang lu"),
    ("测试", "ce shi"),
    ("蓝鲸", "lan"),
    ("银行", "yin hang"),
    ("啊", "a"),
];

fn analysed(bytes: &[u8], c: &[&str], known: &std::collections::HashSet<(String, i32)>, out: &mut String) {
    let (guess_kind, knows_kind) = (c[4], c[5]);
    let mut written: Vec<String> = Vec::new();
    let mut progress: Vec<f32> = Vec::new();
    let mut batches: Vec<usize> = Vec::new();
    let cancel: Option<f32> = (c[7] != "-").then(|| c[7].parse().unwrap());
    let dict: HashMap<&str, &str> = GUESS_DICT.into_iter().collect();
    let result = {
        let mut open = || -> io::Result<Box<dyn Read + '_>> { Ok(Box::new(bytes)) };
        let mut write = |l: &str| written.push(l.to_string());
        let mut knows = |t: &str, s: &[i32]| match knows_kind {
            "dict" => known.contains(&(t.to_string(), s[0])),
            "true" => true,
            _ => false,
        };
        let mut guess = |texts: &[String]| {
            batches.push(texts.len());
            let each = |f: &dyn Fn(&str) -> Option<String>| texts.iter().map(|t| (t.clone(), f(t))).collect();
            match guess_kind {
                "dict" => Ok(each(&|t| dict.get(t).map(|p| p.to_string()))),
                "none" => Ok(each(&|_| None)),
                "allA" => Ok(each(&|_| Some("a".into()))),
                "throw" => Err(GuessFailure::Failed),
                "late" if batches.len() == 2 => Err(GuessFailure::Failed),
                "late" => Ok(each(&|_| Some("a".into()))),
                _ => Err(GuessFailure::Cancelled),
            }
        };
        let mut told = |p: f32| {
            progress.push(p);
            if cancel.is_some_and(|c| p > c) { Err(Cancelled) } else { Ok(()) }
        };
        let options = Options {
            size: if c[6] == "S" { bytes.len() as u64 } else { 0 },
            write: Some(&mut write),
            knows: if knows_kind == "-" { None } else { Some(&mut knows) },
            guess: if guess_kind == "-" { None } else { Some(&mut guess) },
            progress: Some(&mut told),
        };
        match dictionary_format::analyse(&mut open, options) {
            Ok(Analysis::Refused(r)) => format!("Refused\t{}", r.name()),
            Ok(Analysis::Detected(d)) => format!(
                "Detected\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                d.charset.name(),
                source(d.source),
                order(d.order),
                reading(d.reading),
                weight(d.weight),
                d.words,
                d.text_only,
                d.unread,
                d.guessed,
                d.unguessed,
                d.refused_for_base().map_or("-", |r| r.name())
            ),
            Err(AnalyseError::Cancelled) => "Cancelled".into(),
            Err(AnalyseError::Io(_)) => "Error".into(),
        }
    };
    writeln!(out, "A\t{result}").unwrap();
    shown(out, "w", &written);
    let p: Vec<String> = progress.iter().map(|&p| java_float_string(p)).collect();
    writeln!(out, "P\t{}", p.join(" ")).unwrap();
    let g: Vec<String> = batches.iter().map(usize::to_string).collect();
    writeln!(out, "G\t{}", g.join(" ")).unwrap();
}

fn files(bytes: &[u8], out: &mut String) {
    let mut open = || -> io::Result<Box<dyn Read + '_>> { Ok(Box::new(bytes)) };
    let charset = word_list_files::charset(&mut open).unwrap();
    write!(out, "F\t{}", charset.name()).unwrap();
    for n in [4096, 37, 3] {
        let head = &bytes[..n.min(bytes.len())];
        write!(out, "\t{}\t{}", word_list_files::is_own_export(head), word_list_files::is_user_export(head)).unwrap();
    }
    out.push('\n');
    let text = charset.decode(bytes);
    let decoded: Vec<String> = java_lines(&text).into_iter().map(String::from_utf16_lossy).collect();
    let base: Vec<String> = word_list_files::base_lines(decoded.clone()).collect();
    shown(out, "b", &base);
    shown(out, "d", &kt_lines(&word_lists::decode(bytes)));
    if bytes.len() < 20000 {
        for l in decoded.iter().take(15) {
            let read = word_lists::line(l);
            write!(out, "q\t{}\t", escape(l)).unwrap();
            match &read {
                Some(r) => {
                    write!(out, "{}\t{}\t{}", escape(&r.text), r.pinyin.as_deref().unwrap_or("-"), r.blocked).unwrap()
                }
                None => out.push('-'),
            }
            out.push('\t');
            match read.as_ref().and_then(|r| r.pinyin.as_ref().map(|p| (r, p))) {
                Some((r, p)) => write!(
                    out,
                    "{}\t{}",
                    entry(word_lists::entry(&r.text, p)),
                    entry(word_lists::blocked_entry(&r.text, p))
                )
                .unwrap(),
                None => out.push_str("-\t-"),
            }
            let wordly = read.map_or("-".to_string(), |r| word_lists::is_wordly(&r.text).to_string());
            writeln!(out, "\t{wordly}").unwrap();
        }
    }
}

fn cases(input: &str, root: &Path) -> String {
    let mut known = std::collections::HashSet::new();
    for (t, p) in WORDS {
        let Some(e) = word_lists::entry(t, p) else { continue };
        let points: Vec<char> = String::from_utf16_lossy(&e.text).chars().collect();
        if points.len() == e.syllables.len() {
            for (i, c) in points.iter().enumerate() {
                known.insert((c.to_string(), e.syllables[i]));
            }
        }
    }
    let mut out = String::new();
    let mut block: Option<Vec<&str>> = None;
    for line in input.lines() {
        if line.starts_with("C\t") {
            block = Some(vec![line]);
        } else if line == "E" {
            let b = block.take().unwrap();
            let c: Vec<&str> = b[0].split('\t').collect();
            let bytes = case_bytes(&b[1..], c[2], c[3], root);
            writeln!(out, "C\t{}\t{}", c[1], bytes.len()).unwrap();
            analysed(&bytes, &c, &known, &mut out);
            files(&bytes, &mut out);
        } else if let Some(b) = block.as_mut() {
            b.push(line);
        }
    }
    out
}

fn entries(s: &str) -> Vec<Entry> {
    s.split(',')
        .filter_map(|p| {
            let (t, y) = p.split_once('|').unwrap_or((p, p));
            word_lists::entry(t, y)
        })
        .collect()
}

fn show(es: &[Entry]) -> String {
    es.iter().map(|e| entry(Some(e.clone()))).collect::<Vec<_>>().join(",")
}

fn ops(script: &str) -> String {
    let mut out = String::new();
    let base = std::env::temp_dir().join(format!("youmo-lists-{}", std::process::id()));
    let mut dir = PathBuf::new();
    let mut lists: Option<WordLists> = None;
    let errors = Arc::new(AtomicUsize::new(0));
    let mut n = 0;
    for line in script.lines().filter(|l| !l.is_empty()) {
        let f: Vec<&str> = line.split('\t').collect();
        writeln!(out, ">\t{}", escape(line)).unwrap();
        let result: Option<String> = match f[0] {
            "N" => {
                n += 1;
                dir = base.join(n.to_string());
                std::fs::create_dir_all(&dir).unwrap();
                errors.store(0, Ordering::SeqCst);
                None
            }
            "pre" => {
                std::fs::write(dir.join(f[1]), unescape(f[2])).unwrap();
                None
            }
            "dir" => {
                std::fs::create_dir_all(dir.join(f[1])).unwrap();
                None
            }
            "open" => {
                let counted = errors.clone();
                let on_error: youmo_engine::store::OnError = Arc::new(move |_| {
                    counted.fetch_add(1, Ordering::SeqCst);
                });
                lists = Some(WordLists::new(Some(Arc::new(StdFiles::new(&dir))), on_error));
                None
            }
            "add" => Some(show(&lists.as_mut().unwrap().add_all(&entries(f[1])))),
            "remove" => Some(show(&lists.as_mut().unwrap().remove_all(&entries(f[1])))),
            "block" => Some(show(&lists.as_mut().unwrap().block_all(&entries(f[1])))),
            "unblock" => Some(show(&lists.as_mut().unwrap().unblock_all(&entries(f[1])))),
            "putBack" => {
                let back: Vec<(usize, Entry)> = f[1]
                    .split(',')
                    .filter_map(|p| {
                        let (i, e) = p.split_once(':').unwrap();
                        entries(e).into_iter().next().map(|e| (i.parse().unwrap(), e))
                    })
                    .collect();
                Some(show(&lists.as_mut().unwrap().put_back(&back)))
            }
            "setVoice" => Some(lists.as_mut().unwrap().set_voice_always(f[1], f[2] == "true").to_string()),
            "putVoice" => {
                let texts: Vec<String> = f[2].split(',').map(str::to_string).collect();
                lists.as_mut().unwrap().put_voice_always(&texts, f[1] == "true");
                None
            }
            "clear" => {
                lists.as_mut().unwrap().clear();
                None
            }
            _ => panic!("{line}"),
        };
        if let Some(r) = result {
            writeln!(out, "r\t{r}").unwrap();
        }
        if f[0] == "N" {
            lists = None;
        } else if let Some(l) = &lists {
            writeln!(
                out,
                "s\t{}\t{}\t{}\t{}\t{}",
                show(&l.added_words()),
                show(&l.blocked_words()),
                l.voice_always().join(","),
                l.added_changes,
                errors.load(Ordering::SeqCst)
            )
            .unwrap();
        }
        for name in [word_lists::ADDED, word_lists::BLOCKED, word_lists::ALWAYS] {
            let file = dir.join(name);
            let shown = if file.is_file() {
                escape(&Charset::Utf8.string(&std::fs::read(&file).unwrap()))
            } else if file.is_dir() {
                "<dir>".into()
            } else {
                "-".into()
            };
            writeln!(out, "f\t{name}\t{shown}").unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&base);
    out
}

#[test]
fn word_lists_read_as_kotlin() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let input = std::fs::read_to_string(parity("lists-in.txt")).unwrap();
    let script = std::fs::read_to_string(parity("lists-ops.txt")).unwrap();
    let actual = cases(&input, &root) + &ops(&script);
    let expected = std::fs::read_to_string(parity("lists.tsv")).unwrap();
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "lists.tsv line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count());
}
