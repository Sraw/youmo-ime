// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{kt_lines_at, line_end};
use crate::data::Bytes;

/// A text file's `<key><TAB>...` lines found by their keys, read where the file lies: a map of its strings took
/// megabytes of an iOS keyboard's 77 (iPhone 11).
#[derive(Clone, Debug)]
pub(super) struct KeyedLines {
    // UTF-8, as [new](Self::new) leaves it
    text: Bytes,
    // where each key's line starts, by key
    starts: Vec<u32>,
}

impl KeyedLines {
    /// The lines of [text] that [keeps] takes, each with a tab; of those with one key, the last.
    pub fn new(text: Bytes, keeps: impl Fn(&str) -> bool) -> Self {
        let text = match String::from_utf8_lossy(&text) {
            std::borrow::Cow::Borrowed(_) => text,
            std::borrow::Cow::Owned(mended) => Bytes::from(mended.into_bytes()),
        };
        let mut lines = KeyedLines { text, starts: Vec::new() };
        let kept = || lines.all().filter(|(_, line)| keeps(line)).map(|(at, _)| at as u32);
        // counted first: a list grown by doubling leaves its smaller copies' pages in the heap
        let mut starts = Vec::with_capacity(kept().count());
        starts.extend(kept());
        starts.sort_unstable_by(|&a, &b| lines.key(a).cmp(lines.key(b)).then(b.cmp(&a)));
        starts.dedup_by(|a, b| lines.key(*a) == lines.key(*b));
        lines.starts = starts;
        lines
    }

    /// [key]'s line.
    pub fn get(&self, key: &str) -> Option<&str> {
        let at = self.starts.binary_search_by(|&s| self.key(s).cmp(key.as_bytes())).ok()?;
        Some(self.line(self.starts[at]))
    }

    /// The [index]th key's line, by key.
    pub fn at(&self, index: usize) -> Option<&str> {
        self.starts.get(index).map(|&s| self.line(s))
    }

    /// Every key's line, by key.
    pub fn sorted(&self) -> impl Iterator<Item = &str> {
        self.starts.iter().map(|&s| self.line(s))
    }

    /// Every line of the file in its order, kept or not, with where it starts.
    pub fn all(&self) -> impl Iterator<Item = (usize, &str)> {
        kt_lines_at(std::str::from_utf8(&self.text).unwrap_or_default())
    }

    pub fn len(&self) -> usize {
        self.starts.len()
    }

    fn key(&self, start: u32) -> &[u8] {
        let rest = &self.text[start as usize..];
        &rest[..rest.iter().position(|&b| b == b'\t').unwrap_or(rest.len())]
    }

    fn line(&self, start: u32) -> &str {
        let rest = &self.text[start as usize..];
        std::str::from_utf8(&rest[..line_end(rest)]).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Chaizi, EmojiData, distinct, kt_lines, len16};
    use crate::data::Bytes;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::time::Instant;

    type Map = HashMap<String, Vec<String>>;

    fn strings(field: &str) -> Vec<String> {
        field.split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect()
    }

    // the files as maps of strings, as the Kotlin reads them
    fn chaizi_map(text: &str) -> Map {
        let mut chars = HashMap::new();
        for line in kt_lines(text) {
            let Some((letters, rest)) = line.split_once('\t') else { continue };
            if letters.is_empty() || !letters.bytes().all(|c| c.is_ascii_lowercase()) {
                continue;
            }
            let found = strings(rest);
            if !found.is_empty() {
                chars.insert(letters.to_string(), found.into_iter().take(Chaizi::MAX).collect());
            }
        }
        chars
    }

    #[derive(Default)]
    struct EmojiMap {
        groups: Vec<(String, Vec<String>)>,
        words: Map,
        // in file order
        pinyin: Vec<(String, Vec<String>)>,
    }

    fn emoji_map(text: &str) -> EmojiMap {
        let mut data = EmojiMap::default();
        for line in kt_lines(text) {
            let fields: Vec<&str> = line.split('\t').collect();
            let name = fields[0];
            if line.starts_with('#') || fields.len() < 2 || name.is_empty() {
                continue;
            }
            let emoji = strings(fields[1]);
            if let Some(id) = name.strip_prefix('@') {
                data.groups.push((id.to_string(), emoji));
            } else if len16(name) <= EmojiData::MAX_WORD && !emoji.is_empty() {
                let kept = distinct(emoji).into_iter().take(EmojiData::MAX_EMOJI).collect();
                data.words.insert(name.to_string(), kept);
                let syllables = strings(fields.get(2).unwrap_or(&""));
                if !syllables.is_empty() {
                    data.pinyin.push((name.to_string(), syllables));
                }
            }
        }
        data
    }

    fn per<T>(keys: &[&str], f: impl Fn(&str) -> T) -> u128 {
        let at = Instant::now();
        keys.iter().for_each(|k| drop(std::hint::black_box(f(k))));
        at.elapsed().as_nanos() / keys.len().max(1) as u128
    }

    fn same(name: &str, map: &Map, of: impl Fn(&str) -> Vec<String>, size: usize) {
        assert_eq!(size, map.len(), "{name}");
        for (key, found) in map {
            assert_eq!(of(key), *found, "{name} {key}");
            // a key's neighbours: none but the map's
            for near in [
                format!("{key}a"),
                format!("{key}\t"),
                key[..key.len() - key.chars().last().unwrap().len_utf8()].into(),
            ] {
                assert_eq!(of(&near), map.get(&near).cloned().unwrap_or_default(), "{name} {near:?}");
            }
        }
        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
        let (m, f) = (per(&keys, |k| map.get(k).cloned()), per(&keys, &of));
        println!("{name}: {} keys, map {m} ns each, lines {f}", keys.len());
    }

    fn same_files(chaizi: &[u8], emoji: &[u8]) {
        let at = Instant::now();
        let map = chaizi_map(&String::from_utf8_lossy(chaizi));
        println!("chaizi's map made in {:?}", at.elapsed());
        let at = Instant::now();
        let read = Chaizi::open(Bytes::from(chaizi.to_vec()));
        println!("chaizi opened in {:?}", at.elapsed());
        same("chaizi", &map, |k| read.of(k), read.size());
        let mut sorted: Vec<(String, Vec<String>)> = map.into_iter().collect();
        sorted.sort();
        let listed: Vec<_> =
            read.spellings().map(|(s, chars)| (s.to_string(), chars.map(str::to_string).collect())).collect();
        assert_eq!(listed, sorted, "every spelling, sorted");

        let at = Instant::now();
        let map = emoji_map(&String::from_utf8_lossy(emoji));
        println!("emoji's map made in {:?}", at.elapsed());
        let at = Instant::now();
        let read = EmojiData::open(Bytes::from(emoji.to_vec()));
        println!("emoji opened in {:?}", at.elapsed());
        same("emoji", &map.words, |k| read.of(k), read.size());
        assert_eq!(read.groups(), map.groups);
        // a word's whole pinyin finds it: EXACT of one word at least, ties in file order
        for (_, syllables) in map.pinyin.iter().step_by(map.pinyin.len() / 200 + 1) {
            let typed = syllables.concat();
            let exact = map.pinyin.iter().filter(|(_, s)| s.concat() == typed && s.len() == syllables.len());
            let first = distinct(exact.flat_map(|(w, _)| map.words[w].clone()));
            let found = read.search(&typed, usize::MAX);
            let least = map.pinyin.iter().filter(|(_, s)| s.concat() == typed).map(|(_, s)| s.len()).min();
            if least == Some(syllables.len()) {
                assert_eq!(found[..first.len()], first, "{typed}");
            }
        }
    }

    #[test]
    fn lines_read_as_the_maps() {
        let chaizi = "# c\nniu\t牛\r\nb\t一 二  三 四 五 六 七 八 九 十\rniu\t犇 牛\n\nNiu\t大\nniu\t \nmu\t\n\t木\nab\t𠀀\tx y\nno\na\t甲";
        let emoji = "#x\t😀\n@smileys\t😀 😃\n@\t😀\n@none\n笑\t😀 😀 😃\txiao\n哈\t1 2 3 4 5 6 7 8 9\tha\r\n\
            笑\t😄\txiao\r孝\t🙏\txiao\n笑\t \txiao\n一二三四五六七八九\t9\tyi\n一二三四五六七八\t8\n\t😀\n无\n#\n";
        same_files(chaizi.as_bytes(), emoji.as_bytes());
        let (mut bad_chaizi, mut bad_emoji) = (chaizi.as_bytes().to_vec(), emoji.as_bytes().to_vec());
        bad_chaizi.extend(b"\nzz\t\xE4\xB8 \xFF");
        bad_emoji.extend(b"\n\xE4\xB8\t\xFF");
        same_files(&bad_chaizi, &bad_emoji);
        same_files(b"", b"");
        assert_eq!(Chaizi::read(chaizi).of("niu"), ["犇", "牛"], "the last line that parses");
    }

    // the same over the app's own data, with the time each lookup takes; `YOUMO_GENERATED=<app/build/generated> cargo
    // test --release -p youmo-engine --lib keyed_lines -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_lines_read_as_the_maps() {
        let dir = PathBuf::from(std::env::var("YOUMO_GENERATED").expect("YOUMO_GENERATED"));
        let file = |name: &str| std::fs::read(dir.join(name)).expect(name);
        same_files(&file("engine-chaizi/engine/chaizi.data"), &file("engine-emoji/engine/emoji.data"));
    }
}
