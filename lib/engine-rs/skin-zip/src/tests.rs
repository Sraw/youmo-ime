use super::*;
use std::time::{Duration, Instant};
use youmo_zip::ZipWriter;

// the one name in the old encoding below: 中 and an ASCII end
fn gb(raw: &[u8]) -> String {
    String::from_utf8_lossy(raw).replacen("\u{FFFD}\u{FFFD}", "中", 1)
}

fn entries(b: &[u8], name: &str) -> R<Entries> {
    super::entries(b, name, &gb)
}

fn unzip(b: &[u8], budget: i64) -> R<Entries> {
    super::unzip(b, budget, &gb)
}

fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = ZipWriter::new(Vec::new());
    for (n, b) in files {
        z.deflated(n, *b).unwrap();
    }
    z.finish().unwrap()
}

fn reason(r: R<Entries>) -> Reason {
    r.err().expect("refused").reason
}

#[test]
fn a_zip_is_read_by_its_directory_or_without_it() {
    let whole = zip(&[("a/b.txt", b"hello"), ("c.txt", &[7; 5000])]);
    let cut = whole.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
    for b in [&whole[..], &whole[..cut]] {
        let e = entries(b, "x.zip").unwrap();
        assert_eq!(e.names().collect::<Vec<_>>(), ["a/b.txt", "c.txt"]);
        assert_eq!(e.get("a/b.txt"), Some(&b"hello"[..]));
        assert_eq!(e.get("c.txt"), Some(&[7; 5000][..]));
    }
    assert_eq!(reason(entries(&whole[..cut - 20], "x.zip")), Reason::NotZip);
    assert_eq!(reason(entries(b"text", "x.zip")), Reason::NotZip);
    assert_eq!(reason(entries(b"", "x.zip")), Reason::NotZip);
}

#[test]
fn one_skin_zipped_itself_is_opened_unless_the_outer_is_a_skin() {
    let skin = zip(&[("Info.txt", b"x")]);
    assert_eq!(entries(&zip(&[("my.bds", &skin)]), "x.zip").unwrap().names().next(), Some("Info.txt"));
    let own = zip(&[("extension.json", b"{}"), ("my.bds", &skin)]);
    assert!(entries(&own, "x.zip").unwrap().contains("my.bds"));
}

// @Uat("ST-731")
#[test]
fn a_theme_among_several_flex_files() {
    let keys = zip(&[("extension.json", b"{}"), ("layouts/a.json", b"{}")]);
    let theme = zip(&[("extension.json", b"{}"), ("stylesheets/a.json", b"{}")]);
    let e = entries(&zip(&[("dist/a.flex", &keys), ("dist/b.flex", &theme)]), "x.zip").unwrap();
    assert!(e.contains("stylesheets/a.json"));
    let broken = &theme[..theme.len() / 2];
    let e = entries(&zip(&[("a.flex", broken), ("b.flex", b"no zip"), ("c.flex", &theme)]), "x.zip").unwrap();
    assert!(e.contains("stylesheets/a.json"), "a broken one refuses none of the others");
    let none = entries(&zip(&[("a.flex", b"no zip"), ("b.flex", &theme[..40])]), "x.zip");
    assert_eq!(reason(none), Reason::NotZip, "none opens: the first one's fault, not that the ZIP is no skin");
    assert!(entries(&zip(&[("a.flex", b"no zip"), ("b.flex", &keys)]), "x.zip").unwrap().contains("b.flex"));
    let e = entries(&zip(&[("a.flex", &keys), ("b.flex", &keys)]), "x.zip").unwrap();
    assert!(e.contains("a.flex") && e.contains("b.flex"));
}

// @Uat("ST-731")
#[test]
fn a_skins_files_are_by_their_kind() {
    assert_eq!(entries(b"name: x\n", "dl/t.trime.yaml").unwrap().names().collect::<Vec<_>>(), ["t.trime.yaml"]);
    assert_eq!(reason(entries(&vec![b'#'; limits::MAX_TEXT_BYTES + 1], "big.yaml")), Reason::TooBig);
    let flex = zip(&[("extension.json", b"{}"), ("stylesheets/a.json", b"{}")]);
    // a download: a folder with one .flex in it
    let e = entries(&zip(&[("theme-main/README.md", b"x"), ("theme-main/a.flex", &flex)]), "theme-main.zip").unwrap();
    assert!(e.contains("stylesheets/a.json"));
    assert!(
        entries(&zip(&[("extension.json", b"{}"), ("old/a.flex", &flex)]), "x.flex").unwrap().contains("old/a.flex")
    );
}

#[test]
fn a_zip_of_one_flex_made_by_finder_is_unpacked_like_any_other() {
    let flex = zip(&[("extension.json", b"{}"), ("stylesheets/a.json", b"{}")]);
    // neither a second .flex nor an extension of the outer ZIP's own
    for (mac, bytes) in [("__MACOSX/._ink.flex", &[0, 5, 22, 7][..]), ("._extension.json", &[0])] {
        assert!(
            entries(&zip(&[("ink.flex", &flex), (mac, bytes)]), "ink.zip").unwrap().contains("stylesheets/a.json"),
            "{mac}"
        );
    }
}

#[test]
fn a_name_leading_out_and_a_bomb_are_refused() {
    for n in ["../a", "a/../../b", "/a", "C:/a", "a\\..\\b"] {
        let e = entries(&zip(&[(n, b"x")]), "x.zip").err().expect(n);
        assert_eq!((e.reason, e.detail), (Reason::UnsafeName, n.replace('\\', "/")));
    }
    assert_eq!(reason(entries(&zip(&[("a", &vec![0; 8 << 20])]), "x.zip")), Reason::UnpackedTooBig);
}

#[test]
fn its_files_are_held_to_their_sum() {
    // no bomb: 100 KB packed to a third
    let one: Vec<u8> = (0..50_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 29) as u8).collect();
    let b = zip(&[("a", &one), ("b", &one)]);
    assert!(unzip(&b, 100_000).is_ok());
    assert_eq!(reason(unzip(&b, 99_999)), Reason::UnpackedTooBig);
}

#[test]
fn an_old_chinese_name_is_read() {
    let mut b = zip(&[("zz.png", b"x")]);
    // 中 in GB18030, and no UTF-8 flag
    for at in (0..b.len() - 6).filter(|&i| &b[i..i + 6] == b"zz.png").collect::<Vec<_>>() {
        b[at..at + 2].copy_from_slice(&[0xD6, 0xD0]);
    }
    for (sig, flags) in [(LOCAL, 6), (CENTRAL, 8)] {
        let at = b.windows(4).position(|w| w == sig.to_le_bytes()).unwrap();
        b[at + flags + 1] &= !8;
    }
    assert!(entries(&b, "x.zip").unwrap().contains("中.png"));
}

/// What a tool against unpacking did to an entry of [odd].
#[derive(Clone, Default)]
struct Odd {
    stored: bool,
    // the encrypted bit in the local header, in the directory
    marked: (bool, bool),
    // the descriptor bit, and whether one is written, with its signature or without
    flagged: bool,
    descriptor: Option<bool>,
    // the local header's sizes and CRC-32 0, as a streaming writer leaves them
    streamed: bool,
    // the directory's sizes and offset 0xFFFFFFFF; with a ZIP64 field that holds them
    elsewhere: bool,
    wide: bool,
    // the directory's sizes alone 0xFFFFFFFF, its offset right; the local header's sizes so
    no_sizes: bool,
    local_no_sizes: bool,
    // ZipCrypto's work: 12 bytes before the data, none of it plain
    encrypted: bool,
}

fn deflated(b: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec(b, 6)
}

/// A ZIP of `files`; the end record's two counts and the directory's length are `end`'s where given.
fn odd(files: &[(&str, &[u8], Odd)], end: Option<(u16, u16, u32)>) -> Vec<u8> {
    let (mut b, mut dir) = (Vec::new(), Vec::new());
    for (name, plain, o) in files {
        let (at, crc, size) = (b.len() as u32, crc32_update(0, plain), plain.len() as u32);
        let mut data = if o.stored { plain.to_vec() } else { deflated(plain) };
        if o.encrypted {
            data = zip_crypto(&data, crc);
        }
        let method = if o.stored { 0u16 } else { 8 };
        let flags = |marked| u16::from(marked) | if o.flagged { DESCRIPTOR } else { 0 };
        let packed = data.len() as u32;
        let put = |b: &mut Vec<u8>, shorts: &[u16], sums: [u32; 3]| {
            shorts.iter().for_each(|x| b.extend(x.to_le_bytes()));
            sums.iter().for_each(|x| b.extend(x.to_le_bytes()));
            b.extend((name.len() as u16).to_le_bytes());
        };
        b.extend(LOCAL.to_le_bytes());
        let sums = match o {
            Odd { streamed: true, .. } => [0; 3],
            Odd { local_no_sizes: true, .. } => [crc, ELSEWHERE, ELSEWHERE],
            _ => [crc, packed, size],
        };
        put(&mut b, &[20, flags(o.marked.0), method, 0, 0], sums);
        b.extend([0, 0]);
        b.extend(name.as_bytes());
        b.extend(&data);
        if let Some(signed) = o.descriptor {
            let sig = signed.then_some(DESCRIPTOR_SIG);
            sig.into_iter().chain([crc, packed, size]).for_each(|x| b.extend(x.to_le_bytes()));
        }
        dir.extend(CENTRAL.to_le_bytes());
        let [p, s, offset] = match o {
            Odd { elsewhere: true, .. } => [ELSEWHERE; 3],
            Odd { no_sizes: true, .. } => [ELSEWHERE, ELSEWHERE, at],
            _ => [packed, size, at],
        };
        put(&mut dir, &[20, 20, flags(o.marked.1), method, 0, 0], [crc, p, s]);
        dir.extend((if o.wide { 32u16 } else { 0 }).to_le_bytes());
        dir.extend([0; 10]);
        dir.extend(offset.to_le_bytes());
        dir.extend(name.as_bytes());
        if o.wide {
            // another field first: the ZIP64 one is looked for
            dir.extend([7, 0, 0, 0, 1, 0, 24, 0]);
            [size, packed, at].iter().for_each(|&x| dir.extend(u64::from(x).to_le_bytes()));
        }
    }
    let (at, n) = (b.len() as u32, files.len() as u16);
    let (disk, all, len) = end.unwrap_or((n, n, dir.len() as u32));
    b.extend(dir);
    b.extend(END.to_le_bytes());
    [0, 0, disk, all].iter().for_each(|x| b.extend(x.to_le_bytes()));
    [len, at].iter().for_each(|x| b.extend(x.to_le_bytes()));
    b.extend([0, 0]);
    b
}

/// PKWARE's traditional encryption, by the password `x`.
fn zip_crypto(b: &[u8], crc: u32) -> Vec<u8> {
    // the CRC-32's step without its inversions
    let step = |k: u32, x: u8| !crc32_update(!k, &[x]);
    let mut keys = [0x1234_5678u32, 0x2345_6789, 0x3456_7890];
    let update = |keys: &mut [u32; 3], x: u8| {
        keys[0] = step(keys[0], x);
        keys[1] = keys[1].wrapping_add(keys[0] & 0xFF).wrapping_mul(134_775_813).wrapping_add(1);
        keys[2] = step(keys[2], (keys[1] >> 24) as u8);
    };
    update(&mut keys, b'x');
    let head = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, (crc >> 24) as u8];
    let mut out = Vec::new();
    for &x in head.iter().chain(b) {
        let t = (keys[2] | 2) & 0xFFFF;
        out.push(x ^ (t.wrapping_mul(t ^ 1) >> 8) as u8);
        update(&mut keys, x);
    }
    out
}

const TEXT: &[u8] = b"[PANEL]\nBACK_STYLE=1\nBACK_STYLE=1\nBACK_STYLE=1\n";

fn reads(b: &[u8], what: &str) {
    let e = entries(b, "x.bds").unwrap_or_else(|e| panic!("{what}: {:?} {:?}", e.reason, e.detail));
    assert_eq!(e.names().collect::<Vec<_>>(), ["port/a.ini", "b.png"], "{what}");
    assert_eq!((e.get("port/a.ini"), e.get("b.png")), (Some(TEXT), Some(&[9; 300][..])), "{what}");
}

/// Both files of [reads] spoiled as `o`, one of them stored if `stored`.
fn both(o: &Odd, stored: bool, end: Option<(u16, u16, u32)>) -> Vec<u8> {
    odd(&[("port/a.ini", TEXT, Odd { stored, ..o.clone() }), ("b.png", &[9; 300], o.clone())], end)
}

// @Uat("ST-406")
#[test]
fn a_skin_spoiled_against_unpacking_is_read() {
    let marks = [(false, false), (false, true), (true, true), (true, false)];
    let ends = [None, Some((0, 0, 0)), Some((1, 1, 7)), Some((2, 0, u32::MAX)), Some((0xFFFF, 0xFFFF, 0))];
    // the bit true, true of one unsigned, false of one not written, false of one written; and as a stream leaves it
    let told = [
        (false, None),
        (true, Some(true)),
        (true, Some(false)),
        (true, None),
        (false, Some(true)),
        (false, Some(false)),
    ];
    for (marked, end) in marks.iter().flat_map(|m| ends.iter().map(move |e| (*m, *e))) {
        for (flagged, descriptor) in told {
            for (elsewhere, wide) in [(false, false), (true, false), (true, true)] {
                for (streamed, stored) in [(false, false), (false, true), (true, false), (true, true)] {
                    // nothing tells where a stored one ends
                    if streamed && (descriptor.is_none() || (stored && elsewhere && !wide)) {
                        continue;
                    }
                    let o = Odd { marked, flagged, descriptor, streamed, elsewhere, wide, ..Odd::default() };
                    let what =
                        format!("{marked:?} {end:?} {flagged} {descriptor:?} {elsewhere} {wide} {streamed} {stored}");
                    reads(&both(&o, stored, end), &what);
                }
            }
        }
    }
}

#[test]
fn a_folder_or_a_second_file_of_a_name_is_passed_over() {
    let o = Odd { marked: (true, true), ..Odd::default() };
    let folder = Odd { stored: true, ..o.clone() };
    let files: [(&str, &[u8], Odd); 5] = [
        ("port/", b"", folder.clone()),
        ("port/a.ini/", b"", folder),
        ("port/a.ini", TEXT, o.clone()),
        ("b.png", &[9; 300], o.clone()),
        ("port/a.ini", b"another", o),
    ];
    reads(&odd(&files, None), "by the directory");
    let spoiled = files.map(|(n, b, o)| (n, b, Odd { elsewhere: true, flagged: true, ..o }));
    reads(&odd(&spoiled, None), "by the local headers");
}

#[test]
fn an_encrypted_entry_is_still_refused() {
    for stored in [false, true] {
        for (elsewhere, flagged) in [(false, false), (true, false), (false, true), (true, true)] {
            for streamed in [false, flagged] {
                let descriptor = flagged.then_some(true);
                let o = Odd {
                    marked: (true, true),
                    encrypted: true,
                    elsewhere,
                    flagged,
                    descriptor,
                    streamed,
                    ..Odd::default()
                };
                let err = entries(&both(&o, stored, None), "x.bds").err().expect("refused");
                // stored, its size told only after it: not found, encrypted or not
                let lost = stored && streamed && elsewhere;
                let reason = if lost { Reason::NotZip } else { Reason::Encrypted };
                assert_eq!(err.reason, reason, "{stored} {elsewhere} {flagged} {streamed}");
            }
        }
    }
}

#[test]
fn one_marked_as_encrypted_proves_itself_plain() {
    let o = Odd { marked: (true, true), ..Odd::default() };
    let good = both(&o, false, None);
    let crc = crc32_update(0, TEXT).to_le_bytes();
    let mut wrong = good.clone();
    for at in (0..good.len() - 4).filter(|&i| good[i..i + 4] == crc) {
        wrong[at] ^= 1;
    }
    assert_eq!(reason(entries(&wrong, "x.bds")), Reason::Encrypted, "another CRC-32");
    // `03 00` is a whole empty stream: 1 in 1024 encrypted ones begins so
    let mut empty =
        both(&Odd { flagged: true, streamed: true, elsewhere: true, descriptor: Some(true), ..o }, false, None);
    empty[40..42].copy_from_slice(&[3, 0]);
    assert_eq!(reason(entries(&empty, "x.bds")), Reason::Encrypted, "an empty stream before other bytes");
}

#[test]
fn a_spoiled_zip_is_held_to_the_limits() {
    let bomb = vec![0; 8 << 20];
    for marked in [(false, false), (true, true)] {
        for (flagged, elsewhere) in [(false, false), (false, true), (true, true)] {
            let o = Odd { marked, flagged, elsewhere, ..Odd::default() };
            let refused = if marked.0 { Reason::Encrypted } else { Reason::UnpackedTooBig };
            assert_eq!(reason(entries(&odd(&[("a", &bomb, o)], None), "x.bds")), refused);
        }
    }
    let one = Odd { stored: true, ..Odd::default() };
    let names: Vec<String> = (0..=limits::MAX_ENTRIES).map(|i| format!("{i}")).collect();
    for elsewhere in [false, true] {
        let many: Vec<(&str, &[u8], Odd)> =
            names.iter().map(|n| (n.as_str(), &b"x"[..], Odd { elsewhere, ..one.clone() })).collect();
        assert_eq!(reason(entries(&odd(&many, Some((1, 0, 0))), "x.bds")), Reason::TooManyFiles);
    }
}

#[test]
fn entries_sharing_their_data_do_not_have_it_read_over_and_over() {
    // empty stored blocks: 5 MB that inflate to nothing, so no limit on what comes out holds it
    let empty = [0u8, 0, 0, 0xFF, 0xFF].repeat(1 << 20);
    let mut b = odd(&[("a", b"", Odd::default())], None);
    let dir = b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
    let mut record = b[dir..dir + 47].to_vec();
    record[20..24].copy_from_slice(&(empty.len() as u32).to_le_bytes());
    b.splice(31..dir, empty);
    let at = b.len() - 22 - 47;
    b.splice(at..at + 47, record.repeat(4000));
    let end = b.len() - 6;
    b[end..end + 4].copy_from_slice(&(at as u32).to_le_bytes());
    let from = Instant::now();
    assert_eq!(reason(entries(&b, "x.bds")), Reason::UnpackedTooBig);
    assert!(from.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_place_past_the_file_is_no_place() {
    // the ZIP64 field's sizes and offset, each past what an index holds
    for at in 0..3 {
        let o = Odd { elsewhere: true, wide: true, ..Odd::default() };
        let mut b = both(&o, true, None);
        for i in (0..b.len() - 32).filter(|&i| b[i..i + 8] == [7, 0, 0, 0, 1, 0, 24, 0]).collect::<Vec<_>>() {
            b[i + 8 + at * 8..i + 16 + at * 8].fill(0xFF);
        }
        reads(&b, "by the local headers");
        // and not even a local header first
        b[0] = 0;
        assert_eq!(reason(entries(&b, "x.bds")), Reason::NotZip);
    }
}

#[test]
fn a_streamed_local_headers_zeros_are_no_size() {
    let marks = [(false, false), (false, true), (true, true)];
    for (marked, flagged, signed) in marks.iter().flat_map(|&m| [(m, true, true), (m, true, false), (m, false, true)]) {
        let o = Odd { marked, flagged, descriptor: Some(signed), streamed: true, no_sizes: true, ..Odd::default() };
        reads(&both(&o, false, None), &format!("{marked:?} {flagged} {signed}"));
        let stored = odd(&[("port/a.ini", TEXT, Odd { stored: true, ..o.clone() }), ("b.png", &[9; 300], o)], None);
        assert_eq!(reason(entries(&stored, "x.bds")), Reason::NotZip, "{marked:?} {flagged} {signed}");
    }
    // the directory's sums zeroed too: an encrypted file does not come out empty, a file that is empty does
    let o = Odd { marked: (true, true), stored: true, streamed: true, ..Odd::default() };
    let mut b = odd(&[("a.ini", TEXT, Odd { encrypted: true, ..o.clone() })], None);
    let dir = b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
    b[dir + 16..dir + 28].fill(0);
    assert_eq!(reason(entries(&b, "x.bds")), Reason::Encrypted);
    let e = entries(&odd(&[("a.ini", b"", o.clone()), ("b", b"", o)], None), "x.bds").unwrap();
    assert_eq!((e.get("a.ini"), e.get("b")), (Some(&b""[..]), Some(&b""[..])));
}

#[test]
fn files_the_directory_leaves_out_are_found() {
    for end in [None, Some((0, 0, 0)), Some((9, 9, 9))] {
        let good = both(&Odd::default(), false, end);
        let dir = good.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        let second = dir + 46 + "port/a.ini".len();
        let mut skipped = good.clone();
        let at = good.len() - 6;
        skipped[at..at + 4].copy_from_slice(&(second as u32).to_le_bytes());
        reads(&skipped, "the first record passed over");
        let mut covered = good.clone();
        covered[dir + 32..dir + 34].copy_from_slice(&((good.len() - 22 - second) as u16).to_le_bytes());
        reads(&covered, "the second in the first one's comment");
    }
    // the lying count happens to be that of the records left
    let mut lying = both(&Odd::default(), false, Some((2, 1, 112)));
    let dir = lying.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
    lying[dir + 32] = 46 + 5;
    reads(&lying, "one record, as one of the counts says");
    // what a tool deleted from the directory, its end right, stays so
    let mut deleted = both(&Odd::default(), false, None);
    let dir = deleted.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
    deleted.drain(dir..dir + 56);
    let end = deleted.len() - 22;
    deleted[end + 8..end + 16].copy_from_slice(&[1, 0, 1, 0, 46 + 5, 0, 0, 0]);
    assert_eq!(entries(&deleted, "x.bds").unwrap().names().collect::<Vec<_>>(), ["b.png"]);
}

#[test]
fn a_folder_said_to_be_deflated_is_passed_over() {
    for (flagged, descriptor) in [(false, None), (true, None), (true, Some(true)), (true, Some(false))] {
        let o = Odd { elsewhere: true, ..Odd::default() };
        let folder = Odd { stored: true, flagged, descriptor, ..o.clone() };
        let files: [(&str, &[u8], Odd); 3] =
            [("port/", b"", folder), ("port/a.ini", TEXT, o.clone()), ("b.png", &[9; 300], o)];
        let mut b = odd(&files, None);
        b[8] = 8;
        reads(&b, &format!("{flagged} {descriptor:?}"));
    }
}

#[test]
fn bytes_after_a_streams_end_are_let_be() {
    for signed in [true, false] {
        let o = Odd { flagged: true, streamed: true, descriptor: Some(signed), ..Odd::default() };
        let mut b = both(&o, false, None);
        b.truncate(b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap());
        // in each: the packed size told counts them
        for (name, plain) in [("b.png", &[9; 300][..]), ("port/a.ini", TEXT)] {
            let data = b.windows(name.len()).position(|w| w == name.as_bytes()).unwrap() + name.len();
            let end = data + deflated(plain).len();
            let size = end + if signed { 8 } else { 4 };
            let packed = (end - data + 7) as u32;
            b[size..size + 4].copy_from_slice(&packed.to_le_bytes());
            b.splice(end..end, *b"padding");
        }
        reads(&b, &format!("{signed}"));
        // no descriptor to find: the first file is whole all the same
        let cut = b.len() - 16;
        assert!(entries(&b[..cut], "x.bds").unwrap().contains("port/a.ini"));
    }
}

#[test]
fn an_offset_past_every_index_is_read_as_nothing() {
    for at in [usize::MAX, usize::MAX - 1, usize::MAX - 3] {
        assert_eq!((u16_(b"PK", at), u32_(b"PK", at)), (0, 0));
    }
    let mut b = both(&Odd::default(), false, None);
    let at = b.len() - 6;
    b[at..at + 4].fill(0xFF);
    reads(&b, "by the local headers");
}

#[test]
fn one_whose_size_no_header_gives_is_proven_by_its_crc() {
    for (elsewhere, no_sizes) in [(true, false), (false, true)] {
        let o = Odd { marked: (true, true), elsewhere, no_sizes, local_no_sizes: true, ..Odd::default() };
        reads(&both(&o, false, None), "plain");
        let b = both(&Odd { encrypted: true, ..o }, false, None);
        assert_eq!(reason(entries(&b, "x.bds")), Reason::Encrypted);
    }
}

/// [reads]' files behind an entry `old` that the directory no longer has; the end record's counts and length `end`.
fn with_a_deleted(old: (&str, &[u8], Odd), end: (u16, u16, u32)) -> Vec<u8> {
    let o = Odd::default();
    let len = 46 + old.0.len();
    let mut b = odd(&[old, ("port/a.ini", TEXT, o.clone()), ("b.png", &[9; 300], o)], Some(end));
    let dir = b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
    b.drain(dir..dir + len);
    b
}

#[test]
fn a_deleted_file_does_not_come_back_for_a_wrong_length() {
    for len in [0, 7, u32::MAX] {
        reads(&with_a_deleted(("b.png", b"old", Odd::default()), (2, 2, len)), "a file of a name still there");
        reads(&with_a_deleted(("gone", b"old", Odd::default()), (2, 2, len)), "a file of a name of its own");
    }
}

#[test]
fn a_directory_is_kept_where_the_scan_fails() {
    // stored and streamed: nothing before the data tells where it ends
    let old = Odd { stored: true, flagged: true, streamed: true, descriptor: Some(true), ..Odd::default() };
    for end in [(2, 2, 7), (0, 0, 0), (1, 2, 107), (0xFFFF, 0xFFFF, 107)] {
        reads(&with_a_deleted(("gone", b"old", old.clone()), end), &format!("{end:?}"));
    }
}

#[test]
fn a_copy_from_before_the_start_is_a_broken_file() {
    // a literal `a`, then three bytes copied from four before
    let b = [0x4B, 0x04, 0x62, 0x00, 0x00];
    assert!(matches!(inflated_of(&b, Some(b.len()), 100, "a"), Err(e) if e.reason == Reason::NotZip));
}
