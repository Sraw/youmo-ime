// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Other input methods' word lists as the user dictionary imports them: text lines, and Sogou .scel read to such
//! lines (`ImportFiles`).

use super::dictionary_format::Reason;
use super::source_text::{java_double, trim};
use super::word_lists::is_number;
use crate::phrase::regex_space;
use crate::text::{Text, java_encoded};
use std::io;

/// `ImportFiles.frequency`: a list line's count, its last number (never the first field: `520 wu'er'ling` is a
/// word).
pub fn frequency(line: &str) -> Option<f64> {
    let fields: Vec<&str> = trim(line).split(regex_space).filter(|f| !f.is_empty()).collect();
    let last = fields.iter().skip(1).rev().find(|f| is_number(f, true))?;
    java_double(last)
}

/// `ImportFiles.Word`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: Text,
    pub pinyin: Text,
    pub frequency: Option<i32>,
}

impl Word {
    /// `line`: `text pin'yin` and the count if any, as Java writes a lone surrogate.
    pub fn line(&self) -> String {
        let (text, pinyin) = (java_encoded(&self.text), java_encoded(&self.pinyin));
        match self.frequency {
            Some(f) => format!("{text} {pinyin} {f}"),
            None => format!("{text} {pinyin}"),
        }
    }
}

/// `ImportFiles.Scel`: Sogou's .scel, as fcitx's scel2org5 reads it: a syllable table (Sogou's default if empty),
/// then word groups per reading with counts. The deleted words' table is not read; unknown syllables are left out.
pub mod scel {
    use super::*;

    const HEADERS: [[u8; 12]; 3] = [
        [0x40, 0x15, 0, 0, 0x44, 0x43, 0x53, 0x01, 0x01, 0, 0, 0],
        [0x40, 0x15, 0, 0, 0x45, 0x43, 0x53, 0x01, 0x01, 0, 0, 0],
        [0x40, 0x15, 0, 0, 0xd2, 0x6d, 0x53, 0x01, 0x01, 0, 0, 0],
    ];
    const PHRASE_OFFSET: i32 = 0x5C;
    const ENTRY_OFFSET: i32 = 0x120;
    const PINYIN_OFFSET: i32 = 0x1540;
    const PHRASE_INFO: i32 = 17;

    /// `MAX_WORDS`: Sogou's biggest have some hundred thousand; past this it is no cell dictionary.
    pub const MAX_WORDS: i32 = 1_000_000;

    /// UTF-8 of all its words' lines: a full dictionary of [MAX_WORDS] makes some 30 MB.
    pub const MAX_LINES_BYTES: usize = 128 << 20;

    /// Of a word's reading, copied to each of an entry's words: twice what the compiled base takes of a word.
    const MAX_READING: usize = 64;

    const MAX_SYLLABLES: i64 = 4096;

    /// `isScel`.
    pub fn is_scel(head: &[u8]) -> bool {
        HEADERS.iter().any(|h| head.starts_with(h))
    }

    /// `read`: the words of a whole .scel file, in its order, to [each]; an error if it is no cell dictionary, cut
    /// short, over 4096 syllables, or as [each] fails; `FileTooLarge` past [MAX_WORDS] or [MAX_LINES_BYTES].
    pub fn read(bytes: &[u8], each: &mut dyn FnMut(Word) -> io::Result<()>) -> io::Result<()> {
        if !is_scel(bytes) {
            return Err(io::Error::other("not a .scel file"));
        }
        let mut buffer = Buffer { bytes, pos: 0 };
        match read_words(&mut buffer, each) {
            Ok(()) => Ok(()),
            Err(Fail::Io(e)) => Err(e),
            Err(Fail::Underflow) => Err(io::Error::other("a .scel file cut short")),
        }
    }

    /// What a file [read] failed on is refused as.
    pub fn refusal(e: &io::Error) -> Reason {
        if e.kind() == io::ErrorKind::FileTooLarge { Reason::TooLarge } else { Reason::Unreadable }
    }

    /// `writeTextDictionary`: [bytes] as `scel2org5 -o` writes it: `词\tpin'yin\t0` per word, into [out].
    pub fn write_text_dictionary(bytes: &[u8], out: &mut dyn io::Write) -> io::Result<()> {
        read(bytes, &mut |w| {
            out.write_all(format!("{}\t{}\t0\n", java_encoded(&w.text), java_encoded(&w.pinyin)).as_bytes())
        })
    }

    enum Fail {
        Io(io::Error),
        Underflow,
    }

    // a ByteBuffer, little-endian: every read is relative or checked, so a file cut short underflows
    struct Buffer<'a> {
        bytes: &'a [u8],
        pos: i32,
    }

    impl Buffer<'_> {
        fn seek(&mut self, at: i32) -> Result<(), Fail> {
            if at < 0 || at as usize > self.bytes.len() {
                return Err(Fail::Underflow);
            }
            self.pos = at;
            Ok(())
        }

        fn skip(&mut self, n: i32) -> Result<(), Fail> {
            self.seek(self.pos.wrapping_add(n))
        }

        fn get(&mut self, n: usize) -> Result<&[u8], Fail> {
            let at = self.pos as usize;
            if self.bytes.len() - at < n {
                return Err(Fail::Underflow);
            }
            self.pos += n as i32;
            Ok(&self.bytes[at..at + n])
        }

        fn u16(&mut self) -> Result<i32, Fail> {
            let b = self.get(2)?;
            Ok(i32::from(u16::from_le_bytes([b[0], b[1]])))
        }

        fn int(&mut self) -> Result<i32, Fail> {
            let b = self.get(4)?;
            Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        }

        fn u32(&mut self) -> Result<i64, Fail> {
            Ok(i64::from(self.int()?) & 0xffffffff)
        }

        fn indices(&mut self) -> Result<Vec<i32>, Fail> {
            let size = self.u16()?;
            if size % 2 != 0 {
                return Err(Fail::Underflow);
            }
            (0..size / 2).map(|_| self.u16()).collect()
        }

        fn string(&mut self) -> Result<Text, Fail> {
            let units = self.indices()?;
            let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
            Ok(units[..end].iter().map(|&u| u as u16).collect())
        }
    }

    fn read_words(buffer: &mut Buffer, sink: &mut dyn FnMut(Word) -> io::Result<()>) -> Result<(), Fail> {
        buffer.seek(PHRASE_OFFSET)?;
        // unsigned: 2^31 or more is a file cut short, not one of no words
        let phrases = buffer.u32()?;
        let phrase_offset = buffer.int()?;
        buffer.seek(ENTRY_OFFSET)?;
        let entries = buffer.u32()?;
        buffer.seek(PINYIN_OFFSET)?;
        let syllables = syllables(buffer)?;
        let (mut taken, mut made) = (0, 0);
        let mut each = |word: Word| -> Result<(), Fail> {
            taken += 1;
            made += 3 * (word.text.len() + word.pinyin.len()) + LINE_REST;
            if taken > MAX_WORDS || made > MAX_LINES_BYTES {
                let why = format!("more than {MAX_WORDS} words or {MAX_LINES_BYTES} bytes of them: no cell dictionary");
                return Err(Fail::Io(io::Error::new(io::ErrorKind::FileTooLarge, why)));
            }
            sink(word).map_err(Fail::Io)
        };
        for _ in 0..entries {
            let words = buffer.u16()?;
            let indices = buffer.indices()?;
            let reading = pinyin(&indices, &syllables);
            for _ in 0..words {
                let text = buffer.string()?;
                let extra = buffer.u16()?;
                let after = buffer.pos + extra;
                let frequency = if extra >= 2 { Some(buffer.u16()?) } else { None };
                buffer.seek(after)?;
                if let Some(reading) = &reading
                    && !text.is_empty()
                {
                    each(Word { text, pinyin: reading.clone(), frequency })?;
                }
            }
        }
        if phrases > 0 {
            buffer.seek(phrase_offset)?;
        }
        for _ in 0..phrases {
            let info = buffer.get(PHRASE_INFO as usize)?;
            if info[2] == 1 {
                let indices = buffer.indices()?;
                let reading = pinyin(&indices, &syllables);
                let text = buffer.string()?;
                if let Some(reading) = reading
                    && !text.is_empty()
                {
                    each(Word { text, pinyin: reading, frequency: None })?;
                }
            } else {
                let n = buffer.u16()?;
                buffer.skip(n)?;
                let n = buffer.u16()?;
                buffer.skip(n)?;
            }
        }
        Ok(())
    }

    fn syllables(buffer: &mut Buffer) -> Result<Vec<Text>, Fail> {
        let count = buffer.u32()?;
        if count > MAX_SYLLABLES {
            return Err(Fail::Io(io::Error::other(format!("{count} syllables: no cell dictionary"))));
        }
        let mut out = Vec::new();
        for _ in 0..count {
            buffer.u16()?;
            let s = buffer.string()?;
            let ue = |l: u8| s.len() == 3 && s[0] == u16::from(l) && s[1] == u16::from(b'u') && s[2] == u16::from(b'e');
            out.push(if ue(b'l') || ue(b'n') { vec![s[0], u16::from(b'v'), u16::from(b'e')] } else { s });
        }
        if out.is_empty() {
            out = DEFAULT_SYLLABLES.split(' ').map(|s| s.encode_utf16().collect()).collect();
        }
        Ok(out)
    }

    fn pinyin(indices: &[i32], syllables: &[Text]) -> Option<Text> {
        // no syllable is longer (zhuang): a made file's long ones would join into gigabytes, and read as none anyway
        let read = |i: i32| i >= 0 && syllables.get(i as usize).is_some_and(|s| s.len() <= LONGEST_SYLLABLE);
        if indices.is_empty() || indices.len() > MAX_READING || !indices.iter().all(|&i| read(i)) {
            return None;
        }
        let mut out = Vec::new();
        for (n, &i) in indices.iter().enumerate() {
            if n != 0 {
                out.push(u16::from(b'\''));
            }
            out.extend_from_slice(&syllables[i as usize]);
        }
        Some(out)
    }

    const LONGEST_SYLLABLE: usize = 6;

    // a line's spaces, count and end
    const LINE_REST: usize = 8;

    // Sogou's syllables by index, for a file whose table is empty: scel2org5's guess
    const DEFAULT_SYLLABLES: &str = concat!(
        "a ai an ang ao ba bai ban bang bao bei ben beng bi bian biao bie bin bing bo bu ca cai can cang cao ce cen ceng cha ",
        "chai chan chang chao che chen cheng chi chong chou chu chua chuai chuan chuang chui chun chuo ci cong cou cu cuan ",
        "cui cun cuo da dai dan dang dao de dei den deng di dia dian diao die ding diu dong dou du duan dui dun duo e ei en ",
        "eng er fa fan fang fei fen feng fiao fo fou fu ga gai gan gang gao ge gei gen geng gong gou gu gua guai guan guang ",
        "gui gun guo ha hai han hang hao he hei hen heng hong hou hu hua huai huan huang hui hun huo ji jia jian jiang jiao ",
        "jie jin jing jiong jiu ju juan jue jun ka kai kan kang kao ke kei ken keng kong kou ku kua kuai kuan kuang kui kun ",
        "kuo la lai lan lang lao le lei leng li lia lian liang liao lie lin ling liu lo long lou lu luan lve lun luo lv ma ",
        "mai man mang mao me mei men meng mi mian miao mie min ming miu mo mou mu na nai nan nang nao ne nei nen neng ni ",
        "nian niang niao nie nin ning niu nong nou nu nuan nve nun nuo nv o ou pa pai pan pang pao pei pen peng pi pian ",
        "piao pie pin ping po pou pu qi qia qian qiang qiao qie qin qing qiong qiu qu quan que qun ran rang rao re ren reng ",
        "ri rong rou ru rua ruan rui run ruo sa sai san sang sao se sen seng sha shai shan shang shao she shei shen sheng ",
        "shi shou shu shua shuai shuan shuang shui shun shuo si song sou su suan sui sun suo ta tai tan tang tao te tei teng ",
        "ti tian tiao tie ting tong tou tu tuan tui tun tuo wa wai wan wang wei wen weng wo wu xi xia xian xiang xiao xie xin ",
        "xing xiong xiu xu xuan xue xun ya yan yang yao ye yi yin ying yo yong you yu yuan yue yun za zai zan zang zao ze zei ",
        "zen zeng zha zhai zhan zhang zhao zhe zhei zhen zheng zhi zhong zhou zhu zhua zhuai zhuan zhuang zhui zhun zhuo zi ",
        "zong zou zu zuan zui zun zuo A B C D E F G H I J K L M N O P Q R S T U V W X Y Z 0 1 2 3 4 5 6 7 8 9",
    );

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_reading_past_the_longest_syllable_is_none() {
            let s: Vec<Vec<u16>> = ["zhuang", "ni", "zhuangg"].iter().map(|s| s.encode_utf16().collect()).collect();
            assert_eq!(pinyin(&[0, 1], &s), Some("zhuang'ni".encode_utf16().collect()));
            assert_eq!(pinyin(&[1, 2], &s), None);
            assert_eq!(pinyin(&[3], &s), None);
        }

        fn u16(out: &mut Vec<u8>, v: usize) {
            out.extend_from_slice(&(v as u16).to_le_bytes());
        }

        fn indices(out: &mut Vec<u8>, values: &[usize]) {
            u16(out, values.len() * 2);
            values.iter().for_each(|&v| u16(out, v));
        }

        fn string(out: &mut Vec<u8>, text: &str) {
            indices(out, &text.encode_utf16().map(usize::from).collect::<Vec<_>>());
        }

        type Groups<'a> = &'a [(&'a [usize], &'a [(&'a str, Option<usize>)])];

        // a .scel as Sogou writes one: its table of syllables, its words by reading, and the later section's phrases
        fn made(kind: u8, table: &[&str], groups: Groups, phrases: &[(&[usize], &str)]) -> Vec<u8> {
            let mut body = Vec::new();
            body.extend_from_slice(&(table.len() as u32).to_le_bytes());
            for (i, p) in table.iter().enumerate() {
                u16(&mut body, i);
                string(&mut body, p);
            }
            for (reading, words) in groups {
                u16(&mut body, words.len());
                indices(&mut body, reading);
                for (text, count) in *words {
                    string(&mut body, text);
                    match count {
                        None => u16(&mut body, 0),
                        Some(n) => {
                            u16(&mut body, 10);
                            u16(&mut body, *n);
                            body.extend_from_slice(&[0; 8]);
                        }
                    }
                }
            }
            let offset = PINYIN_OFFSET as usize + body.len();
            for (reading, text) in phrases {
                let mut info = [0; PHRASE_INFO as usize];
                info[2] = 1;
                body.extend_from_slice(&info);
                indices(&mut body, reading);
                string(&mut body, text);
            }
            let mut out = vec![0; PINYIN_OFFSET as usize];
            out[..12].copy_from_slice(&[0x40, 0x15, 0, 0, kind, 0x43, 0x53, 0x01, 0x01, 0, 0, 0]);
            let mut int = |at: i32, v: usize| out[at as usize..][..4].copy_from_slice(&(v as u32).to_le_bytes());
            int(PHRASE_OFFSET, phrases.len());
            int(PHRASE_OFFSET + 4, offset);
            int(ENTRY_OFFSET, groups.len());
            out.extend(body);
            out
        }

        fn words(bytes: &[u8]) -> Result<Vec<String>, String> {
            let mut out = Vec::new();
            read(bytes, &mut |w| {
                out.push(w.line());
                Ok(())
            })
            .map(|()| out)
            .map_err(|e| e.to_string())
        }

        fn lines(all: &[&str]) -> Result<Vec<String>, String> {
            Ok(all.iter().map(|l| l.to_string()).collect())
        }

        // each of an entry's words has the whole reading: 460 KB would make 15 GB
        #[test]
        fn a_reading_too_long_for_a_word_is_none() {
            let reading = |n: usize| -> Vec<usize> { vec![0; n] };
            let two: &[(&str, Option<usize>)] = &[("鲸", None), ("京", Some(3))];
            let (longest, past, most) = (reading(MAX_READING), reading(MAX_READING + 1), reading(32_767));
            let bytes = made(0x44, &["zhuang"], &[(&most, two), (&past, two), (&longest, two)], &[(&past, "精")]);
            let pinyin = vec!["zhuang"; MAX_READING].join("'");
            assert_eq!(words(&bytes), lines(&[&format!("鲸 {pinyin}"), &format!("京 {pinyin} 3")]));
        }

        // @Uat("WD-14z3")
        #[test]
        fn words_past_the_most_text_a_dictionary_makes_are_refused_as_too_large() {
            let reading = vec![0; MAX_READING];
            let many = vec![("京", None); 60_000];
            let groups = vec![(&reading[..], &many[..]); 6];
            let mut bytes = 0;
            let e = read(&made(0x44, &["zhuang"], &groups, &[]), &mut |w| {
                bytes += w.line().len() + 1;
                Ok(())
            });
            assert_eq!(refusal(&e.unwrap_err()), Reason::TooLarge);
            assert!(bytes <= MAX_LINES_BYTES && bytes > MAX_LINES_BYTES / 4, "{bytes}");
            assert_eq!(refusal(&read(&[0; 9], &mut |_| Ok(())).unwrap_err()), Reason::Unreadable);
        }

        #[test]
        fn a_cell_dictionarys_words_come_with_their_readings_and_counts() {
            let groups: Groups = &[
                (&[0, 1], &[("鲸园", Some(120)), ("京源", None)]),
                (&[2, 3], &[("量子", Some(7))]),
                // a syllable its table lacks
                (&[2, 9], &[("两字", Some(1))]),
                (&[4], &[("略", Some(40000))]),
            ];
            let bytes = made(0x44, &["jing", "yuan", "liang", "zi", "lue"], groups, &[(&[0, 3], "鲸子")]);
            let want = ["鲸园 jing'yuan 120", "京源 jing'yuan", "量子 liang'zi 7", "略 lve 40000", "鲸子 jing'zi"];
            assert_eq!(words(&bytes), lines(&want));
        }

        #[test]
        fn a_file_of_no_syllable_table_reads_sogous_own() {
            assert_eq!(words(&made(0x45, &[], &[(&[0, 1], &[("阿爱", None)])], &[])), lines(&["阿爱 a'ai"]));
            assert_eq!(words(&made(0x44, &[], &[(&[448], &[("九", None)])], &[])), lines(&["九 9"]));
        }

        // a count from a made file is memory asked for, or a loop of billions
        #[test]
        fn a_count_too_large_is_no_cell_dictionary() {
            let table = vec!["a"; MAX_SYLLABLES as usize + 1];
            assert!(words(&made(0x44, &table, &[], &[])).is_err_and(|e| e.contains("syllables")));
            assert_eq!(words(&made(0x44, &table[1..], &[], &[])), lines(&[]));
            let mut huge = made(0x44, &["jing"], &[(&[0], &[("京", Some(1))])], &[]);
            huge[ENTRY_OFFSET as usize..][..4].copy_from_slice(&i32::MIN.to_le_bytes());
            assert!(words(&huge).is_err());
            let one: &[(&str, Option<usize>)] = &[("京", None)];
            let many = vec![one[0]; 50_000];
            let groups = vec![(&[0][..], &many[..]); 21];
            assert!(words(&made(0x44, &["jing"], &groups, &[])).is_err_and(|e| e.contains("more than 1000000 words")));
        }
    }
}
