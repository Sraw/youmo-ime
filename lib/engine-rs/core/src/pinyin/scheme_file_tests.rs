use super::*;
use crate::pinyin::{Fuzzy, Segmenter, ShuangpinSegmenter};

const APPS_OWN: [&str; 5] = ["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"];

fn read_text(text: &str) -> SchemeRead {
    read(text.as_bytes()).unwrap_or_else(|e| panic!("{e}: {text}"))
}

fn said(text: &str) -> String {
    read(text.as_bytes()).map(|r| format!("{r:?}")).unwrap_or_else(|e| e.to_string())
}

fn codes(scheme: &ShuangpinScheme, syllable: &str) -> Vec<String> {
    let (i, f) = split(syllable).unwrap();
    scheme.codes(i, f)
}

/// 小鹤 as 百度's file has it: every initial and final, and the syllables without one written out.
fn baidu() -> String {
    let mut out = String::from("[sheng]\n");
    for i in INITIALS {
        out.push_str(&format!("{i}={}\n", ShuangpinScheme::named("XIAOHE").unwrap().initial_keys(i)));
    }
    out.push_str("\n[yun]\n");
    for f in finals_in_order().iter().filter(|f| **f != "er") {
        out.push_str(&format!("{f}={}\n", ShuangpinScheme::named("XIAOHE").unwrap().final_keys(f)));
    }
    out + "\n[yinjie]\na=aa\nai=ai\nan=an\nang=ah\nao=ao\ne=ee\nei=ei\nen=en\neng=eg\ner=er\no=oo\nou=ou\n"
}

// a file's keys read as the app's own scheme's: the same edges for every two keys, with and without fuzzy sounds
fn reads_alike(a: &ShuangpinScheme, b: &ShuangpinScheme) {
    for fuzzy in [&[][..], &Fuzzy::ALL[..]] {
        let [x, y] = [a, b].map(|s| ShuangpinSegmenter::new(s, fuzzy, true, true));
        let keys: Vec<u16> = (b'a'..=b'z').chain(*b";").map(u16::from).collect();
        for &p in &keys {
            for &q in &keys {
                let edges = |s: &ShuangpinSegmenter| {
                    let g = s.segment_touched(&[p, q], None, None);
                    (0..2)
                        .flat_map(|at| {
                            g.edges(at).map(|e| format!("{at}{:?}{:?}", g.kind(e), g.matches(e))).collect::<Vec<_>>()
                        })
                        .collect::<Vec<_>>()
                };
                assert_eq!(edges(&x), edges(&y), "{p} {q}");
            }
        }
        for id in 0..syllables().count() as i32 {
            assert_eq!(x.typed_as(id), y.typed_as(id), "{}", syllables().spelling(id));
        }
    }
}

// @Uat("SP-113")
#[test]
fn a_scheme_written_and_read_back_types_every_syllable_as_before() {
    for name in APPS_OWN {
        let keys = SchemeKeys::built_in(name).unwrap();
        let r = read_text(&keys.write("我的", "own-0123abcd"));
        assert_eq!((r.name.as_deref(), r.id.as_deref()), (Some("我的"), Some("own-0123abcd")));
        assert_eq!((&r.keys, r.keys.same_as_built_in()), (&keys, Some(name)));
        assert!(r.skipped.is_empty() && r.led_by_o.is_empty(), "{name} {:?}", r.notes());
        reads_alike(&r.keys.scheme(), ShuangpinScheme::named(name).unwrap());
    }
    for (id, name) in ready_made() {
        let keys = SchemeKeys::ready(id).unwrap();
        let r = read_text(&keys.write(name, id));
        assert_eq!((r.name.as_deref(), r.id.as_deref(), &r.keys), (Some(name), Some(id), &keys), "fcitx's names too");
        assert_eq!(r.keys.same_as_built_in(), None);
    }
}

// ids are kept in learning records and backups: a change here loses the order a user's scheme learned
#[test]
fn the_text_ids_are_made_of_never_changes() {
    let hash = |name: &str| format!("{:016x}", SchemeKeys::built_in(name).unwrap().hash());
    assert_eq!(
        APPS_OWN.map(hash),
        ["6a2c8c6976e9f622", "56c2b79071b25838", "006ab90edfc23538", "6901325c0e2ec469", "0fd014ff2dcd20f3"]
    );
}

// @Uat("SP-114")
#[test]
fn the_other_programs_files_read() {
    let r = read_text(&baidu());
    assert_eq!((r.skipped.len(), r.led_by_o.len()), (0, 0));
    assert_eq!(codes(&r.keys.scheme(), "ang"), ["ah"]);
    assert_eq!(codes(&r.keys.scheme(), "zhuang"), ["vl"]);
    // the same lines pasted with no section, or led by 零声母=q
    let bare: String = baidu().lines().filter(|l| !l.starts_with('[')).map(|l| format!("{l}\r\n")).collect();
    assert_eq!(read_text(&bare).keys, r.keys);
    let q = read_text(&format!("{}零声母=q\n", bare.split("a=aa").next().unwrap()));
    assert_eq!(codes(&q.keys.scheme(), "an"), ["qj"]);
    // 搜狗's: van beside uan, eng commented out, a BOM
    let sogou = format!("\u{FEFF}[metadata]\ntitle=德沃夏克\n{}van=R\n", baidu().replace("eng=eg", ";eng=eg"));
    let s = read_text(&sogou);
    assert_eq!((s.name.as_deref(), s.led_by_o.as_slice()), (Some("德沃夏克"), &["eng".to_string()][..]));
    assert_eq!(codes(&s.keys.scheme(), "eng"), ["og"]);
    assert_eq!(s.notes()[0], "eng 没写怎么打，按 o 加韵母打");
    // as UTF-16 saves it, with its mark and without
    let wide: Vec<u8> = sogou.encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(read(&wide).unwrap(), s);
    assert_eq!(read(&wide[2..]).unwrap(), s);
    assert_eq!(read(&[&wide[..], b"\n"].concat()).unwrap(), s, "a line end of one byte put after it");
    // and as GBK does
    let ascii = sogou.trim_start_matches('\u{FEFF}').replace("德沃夏克", "@");
    let named = ascii.find('@').unwrap();
    assert!(ascii.is_ascii());
    let gbk =
        [&ascii.as_bytes()[..named], b"\xB5\xC2\xCE\xD6\xCF\xC4\xBF\xCB", &ascii.as_bytes()[named + 1..]].concat();
    assert_eq!(read(&gbk).unwrap(), s);
}

#[test]
fn what_a_file_says_of_u_umlaut_and_whole_syllables() {
    let xiaohe = SchemeKeys::built_in("XIAOHE").unwrap().body();
    let with = |more: &str| read_text(&format!("{xiaohe}{more}")).keys.scheme();
    assert_eq!(codes(&with("shi=is\nSHI=xx\n"), "shi"), ["is", "xx", "ui"]);
    assert_eq!(with("shi=is\n").encode(syllables().id("shi")).as_deref(), Some("is"));
    assert_eq!(codes(&with("vn=p\n"), "jun"), ["jp", "jy"]);
    assert_eq!(codes(&with("vn=p\n"), "lun"), ["ly"]);
    let no_ve = xiaohe.replace("ve=T\n", "");
    assert_eq!(read_text(&no_ve).keys.body(), xiaohe);
    assert_eq!(read_text(&no_ve.replace("ue=", "üe=")).keys.body(), xiaohe);
    // a syllable's code led by `;` makes it a key of the scheme's anywhere
    let s = with("xun=;x\n");
    assert!(s.types(b';'.into()) && s.types_initial(';'));
}

#[test]
fn full_width_signs_are_read_as_the_plain_ones() {
    let xiaohe = SchemeKeys::built_in("XIAOHE").unwrap().body();
    let plain = read_text(&xiaohe.replace("ing=K", "ing=;")).keys;
    for wide in ["ing＝；", "ing ＝ ;", "ing=；"] {
        assert_eq!(read_text(&xiaohe.replace("ing=K", wide)).keys, plain, "{wide}");
    }
}

#[test]
fn two_ways_to_type_a_final_both_read_the_first_the_main_one() {
    let r = read_text(&SchemeKeys::built_in("XIAOHE").unwrap().body().replace("an=J\n", "an=T\nan=J\n"));
    assert_eq!(codes(&r.keys.scheme(), "ban"), ["bt", "bj"]);
    assert_ne!(r.keys.hash(), SchemeKeys::built_in("XIAOHE").unwrap().hash());
    assert!(r.notes().iter().any(|n| n.contains("个编码对应两个以上的音")));
}

#[test]
fn what_cannot_be_typed_or_read_is_said() {
    let xiaohe = SchemeKeys::built_in("XIAOHE").unwrap().body();
    let e = said(&xiaohe.replace("ing=K\n", ""));
    assert!(e.starts_with("ing 没有写在哪个键，bing、ding、jing 等 ") && e.ends_with("个音打不出"), "{e}");
    assert!(said(&xiaohe.replace("zh=V\n", "")).starts_with("zh 没有写在哪个键，zha、zhai、zhan 等 "));
    assert_eq!(said(&xiaohe.replace("ing=K", "ing=,")), "第 21 行：ing=, 的键只能是字母或 ;");
    // the line of it that went unused is told with it
    for (key, part) in [("K ; x", "ing"), ("K,L", "ing"), ("", "ue")] {
        let at = xiaohe.lines().position(|l| l.starts_with(&format!("{part}="))).unwrap();
        let line = xiaohe.lines().nth(at).unwrap();
        let without_ve = xiaohe.replace("ve=T\n", "");
        let e = said(&without_ve.replace(line, &format!("{part}={key}")));
        assert!(
            e.starts_with(&format!("第 {} 行没用上：{part} 的键不对", at + 1)) && e.contains(" 没有写在哪个键"),
            "{e}"
        );
    }
    assert_eq!(said("你好"), "里面没有双拼的键位，要一行一个「声母=键」或「韵母=键」");
    assert_eq!(said(""), said("[声母]\n# 没有\n"));
    assert!(said("schema:\n  schema_id: double\nspeller:\n  - xform/ian$/M/").starts_with("这是 Rime 的方案文件"));
    assert!(said("Windows Registry Editor Version 5.00\n").starts_with("这是微软拼音"));
    assert_eq!(read(&[b'a', 0, b'b']), Err(SchemeError::NotText));
    assert_eq!(read(&[0xB7, 0xBD, 0xB0, 0xB8]), Err(SchemeError::Empty), "GBK");
    assert_eq!(read(&[0xB7, 0xBD, 0xB0]), Err(SchemeError::NotText), "GBK cut short");
    assert_eq!(read(&vec![b'#'; MOST_BYTES + 1]), Err(SchemeError::TooLarge));
    assert_eq!(read(&vec![b'\n'; MOST_LINES + 1]), Err(SchemeError::TooLarge));
    let all_on_one: String = finals_in_order().iter().filter(|f| **f != "er").map(|f| format!("{f}=k\n")).collect();
    let e = said(&format!("{xiaohe}{all_on_one}"));
    assert!(e.ends_with(" 等），多半是写错了") && e.matches('、').count() == 2, "{e}");
}

#[test]
fn lines_of_no_use_are_left_out_and_told_the_first_five() {
    let xiaohe = SchemeKeys::built_in("XIAOHE").unwrap().body();
    let r = read_text(&format!("{xiaohe}pia=pa\nhello\nan=\nan=xyz\nzhong=v\nxx=y\nan=a\nan=b\nan=c\nan=d\n"));
    let notes = r.notes();
    assert_eq!(notes[0], format!("第 {} 行没用上：没有 pia 这个音", xiaohe.lines().count() + 1));
    assert!(notes[1].ends_with("「hello」不是「拼音=键」"), "{notes:?}");
    assert_eq!((r.skipped.len(), notes[5].as_str()), (7, "一共 7 行没用上"));
    assert!(r.skipped[6].why.ends_with("已经有 4 种打法"));
}

#[test]
fn names_and_ids_are_made_safe() {
    assert_eq!(clean_name(" 我的\n小\u{202E}鹤\u{0} ").as_deref(), Some("我的小鹤"));
    assert_eq!(clean_name("\u{200B} \t"), None);
    assert_eq!(clean_name(&"长".repeat(99)).unwrap().chars().count(), MOST_NAME);
    for id in ["own-3f9a1c07", "ABC", "GB Standard", "Sogou"] {
        assert!(is_id(id), "{id}");
    }
    for id in ["", "own-", "own-3F9A1C07", "own-3f9a1c0", "own-../../a", "../own-3f9a1c07", "Xiaohe", "own-3f9a1c07 "] {
        assert!(!is_id(id), "{id}");
    }
    let r = read_text(&SchemeKeys::built_in("XIAOHE").unwrap().write("好", "../../x"));
    assert_eq!(r.id, None);
}

#[test]
fn the_key_map_says_what_each_key_types() {
    let xiaohe = ShuangpinScheme::named("XIAOHE").unwrap();
    assert_eq!(legend(xiaohe, 'v'), (vec!["zh"], vec!["ui"]));
    assert_eq!(legend(xiaohe, 't'), (vec![], vec!["ue"]));
    assert_eq!(legend(xiaohe, 'l'), (vec![], vec!["iang", "uang"]));
    assert_eq!(legend(ShuangpinScheme::named("MICROSOFT").unwrap(), ';'), (vec![], vec!["ing"]));
    assert_eq!(legend(ShuangpinScheme::named("LUAN17").unwrap(), 'c').0, ["ch"]);
    assert!(zero_ways(xiaohe).contains(&("ang", "ah".to_string())));
}

// strangers' files: whatever the bytes, an answer; and what is read is written and read back as it was
#[test]
fn no_input_panics() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as usize % n
    };
    let starts: Vec<Vec<u8>> = APPS_OWN
        .iter()
        .map(|n| SchemeKeys::built_in(n).unwrap().write("名", "own-00000000").into_bytes())
        .chain([baidu().into_bytes(), vec![0xFF, 0xFE], vec![0xFE, 0xFF, b'a'], Vec::new()])
        .collect();
    let bits: [&[u8]; 16] = [
        b"=",
        b"\n",
        b";",
        b"*",
        b"=O*\n",
        "ü".as_bytes(),
        "零声母=".as_bytes(),
        "编号=".as_bytes(),
        b"ve=",
        b"vn=q\n",
        b"\xFF",
        b"\0",
        b"[",
        b"zhuang=;;\n",
        b"er=",
        "İ=ß\n".as_bytes(),
    ];
    let mut read_ones = 0;
    for _ in 0..3000 {
        let mut b = starts[next(starts.len())].clone();
        for _ in 0..next(12) {
            let at = next(b.len() + 1);
            match next(4) {
                0 => b.truncate(at),
                1 if at < b.len() => b[at] = next(256) as u8,
                2 if at < b.len() => {
                    b.remove(at);
                }
                _ => {
                    b.splice(at..at, bits[next(bits.len())].iter().copied());
                }
            }
        }
        match read(&b) {
            Ok(r) => {
                read_ones += 1;
                let again = read_text(&r.keys.write("名", "own-00000000"));
                assert_eq!((&again.keys, again.shared), (&r.keys, r.shared), "{}", String::from_utf8_lossy(&b));
                if read_ones % 8 == 0 {
                    ShuangpinSegmenter::new(&r.keys.scheme(), &Fuzzy::ALL, true, true);
                }
                r.notes();
            }
            Err(e) => assert!(!e.to_string().is_empty()),
        }
    }
    assert!(read_ones > 200, "{read_ones}");
}
