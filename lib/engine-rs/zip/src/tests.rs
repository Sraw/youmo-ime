use crate::{Limits, Strict, ZipError, ZipStream, ZipWriter, crc32_update, deflates_within};

const ROOMY: Limits = Limits {
    file_bytes: 1 << 31,
    entries: 20_000,
    entry_bytes: 1 << 30,
    total_bytes: 1 << 31,
    ratio: 200,
    ratio_from: 1 << 20,
    ratio_slack: 6 << 20,
};

fn strict_all(zip: &[u8], limits: Limits) -> Result<Vec<(String, Vec<u8>)>, ZipError> {
    let mut z = Strict::new(zip, limits);
    let mut out = Vec::new();
    while let Some(h) = z.next_entry()? {
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let n = z.read(&mut buf)?;
            if n == 0 {
                break;
            }
            data.extend_from_slice(&buf[..n]);
        }
        out.push((h.name, data));
    }
    Ok(out)
}

fn lenient_all(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = ZipStream::new(zip);
    let mut out = Vec::new();
    while let Some(h) = z.next_entry().unwrap() {
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        while let n @ 1.. = z.read(&mut buf).unwrap() {
            data.extend_from_slice(&buf[..n]);
        }
        out.push((h.name, data));
    }
    out
}

// bytes that hardly compress
fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x2545_f491_u32;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

fn sample() -> Vec<(String, Vec<u8>)> {
    vec![
        ("youmo-backup.json".into(), br#"{"format":1}"#.to_vec()),
        ("words/".into(), Vec::new()),
        ("words/用户词库.txt".into(), "你好 nihao\n".repeat(5000).into_bytes()),
        ("data/empty.txt".into(), Vec::new()),
        ("data/noise.bin".into(), noise(300_000)),
    ]
}

fn write(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut w = ZipWriter::new(Vec::new());
    for (i, (name, data)) in entries.iter().enumerate() {
        if i == 0 || name.ends_with('/') {
            w.stored(name, data).unwrap();
        } else {
            w.deflated(name, &data[..]).unwrap();
        }
    }
    w.finish().unwrap()
}

fn too_big<T>(r: Result<T, ZipError>) -> String {
    match r {
        Err(ZipError::TooBig(m)) => m,
        Err(e) => panic!("not refused as too big: {e:?}"),
        Ok(_) => panic!("not refused as too big"),
    }
}

fn refused<T>(r: Result<T, ZipError>) -> String {
    match r {
        Err(ZipError::Zip(m)) => m,
        Err(e) => panic!("not refused: {e:?}"),
        Ok(_) => panic!("not refused"),
    }
}

#[test]
fn written_reads_back_both_ways_and_the_same_twice() {
    let entries = sample();
    let zip = write(&entries);
    assert_eq!(strict_all(&zip, ROOMY).unwrap(), entries);
    assert_eq!(lenient_all(&zip), entries);
    assert_eq!(write(&entries), zip);
    // compressed where it pays
    assert!(zip.len() < 300_000 + 20_000);
}

// contract: app/src/test/resources/backups/legacy, every release's backup, read by this reader as each release wrote it
#[test]
fn every_release_backup_reads_strictly_as_leniently() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/src/test/resources/backups/legacy");
    let mut n = 0;
    for f in std::fs::read_dir(dir).unwrap() {
        let path = f.unwrap().path();
        let zip = std::fs::read(&path).unwrap();
        let strict = strict_all(&zip, ROOMY).unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
        assert!(!strict.is_empty());
        assert_eq!(strict, lenient_all(&zip), "{}", path.display());
        n += 1;
    }
    assert_eq!(n, 11);
}

// a zip by hand: STORED entries, the central directory as given
fn local(name: &str, data: &[u8], crc: u32, csize: u32) -> Vec<u8> {
    let mut h = Vec::new();
    h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    for v in [20u16, 0, 0, 0, 0x21] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    for v in [crc, csize, data.len() as u32] {
        h.extend_from_slice(&v.to_le_bytes());
    }
    h.extend_from_slice(&(name.len() as u16).to_le_bytes());
    h.extend_from_slice(&0u16.to_le_bytes());
    h.extend_from_slice(name.as_bytes());
    h.extend_from_slice(data);
    h
}

fn central(name: &str, data: &[u8], offset: u32, mode: u32) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    for v in [0x0314u16, 20, 0, 0, 0, 0x21] {
        c.extend_from_slice(&v.to_le_bytes());
    }
    for v in [crc32_update(0, data), data.len() as u32, data.len() as u32] {
        c.extend_from_slice(&v.to_le_bytes());
    }
    for v in [name.len() as u16, 0, 0, 0, 0] {
        c.extend_from_slice(&v.to_le_bytes());
    }
    c.extend_from_slice(&(mode << 16).to_le_bytes());
    c.extend_from_slice(&offset.to_le_bytes());
    c.extend_from_slice(name.as_bytes());
    c
}

fn end(count: u16, size: u32, start: u32) -> Vec<u8> {
    let mut e = Vec::new();
    e.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    for v in [0u16, 0, count, count] {
        e.extend_from_slice(&v.to_le_bytes());
    }
    e.extend_from_slice(&size.to_le_bytes());
    e.extend_from_slice(&start.to_le_bytes());
    e.extend_from_slice(&0u16.to_le_bytes());
    e
}

// locals for `names`, then a central directory listing `listed` of them (by index)
fn by_hand(names: &[&str], listed: &[usize], mode: u32) -> Vec<u8> {
    let mut zip = Vec::new();
    let mut offsets = Vec::new();
    for n in names {
        offsets.push(zip.len() as u32);
        zip.extend(local(n, n.as_bytes(), crc32_update(0, n.as_bytes()), n.len() as u32));
    }
    let start = zip.len() as u32;
    let mut cd = Vec::new();
    for &i in listed {
        cd.extend(central(names[i], names[i].as_bytes(), offsets[i], mode));
    }
    zip.extend(&cd);
    zip.extend(end(listed.len() as u16, cd.len() as u32, start));
    zip
}

#[test]
fn central_directory_must_match_what_was_streamed() {
    assert_eq!(strict_all(&by_hand(&["a", "b"], &[0, 1], 0), ROOMY).unwrap().len(), 2);
    // a short directory after more entries, one out of order, one too many
    refused(strict_all(&by_hand(&["a", "b", "c"], &[0, 1], 0), ROOMY));
    refused(strict_all(&by_hand(&["a", "b"], &[1, 0], 0), ROOMY));
    refused(strict_all(&by_hand(&["a", "b"], &[0, 1, 1], 0), ROOMY));
    // what the lenient reader lets through
    let zip = by_hand(&["a", "b", "c"], &[0, 1], 0);
    assert_eq!(lenient_all(&zip).len(), 3);
}

#[test]
fn central_directory_fields_and_end_checked() {
    let good = by_hand(&["ab"], &[0], 0);
    let cd = good.len() - 22 - (46 + 2);
    // name, method, CRC, compressed size, size, offset in the directory
    for at in [cd + 46, cd + 10, cd + 16, cd + 20, cd + 24, cd + 42] {
        let mut z = good.clone();
        z[at] ^= 1;
        refused(strict_all(&z, ROOMY));
    }
    // the end's disk numbers, counts, size, offset; bytes after it; cut short
    let e = good.len() - 22;
    for at in [e + 4, e + 6, e + 8, e + 10, e + 12, e + 16] {
        let mut z = good.clone();
        z[at] ^= 1;
        refused(strict_all(&z, ROOMY));
    }
    let mut z = good.clone();
    z.push(0);
    refused(strict_all(&z, ROOMY));
    refused(strict_all(&good[..good.len() - 1], ROOMY));
    refused(strict_all(&[], ROOMY));
}

#[test]
fn stored_header_may_not_lie_about_its_size_or_crc() {
    let mut zip = local("a", b"xy", crc32_update(0, b"xy"), 9);
    zip.extend(central("a", b"xy", 0, 0));
    zip.extend(end(1, 47, 33));
    refused(strict_all(&zip, ROOMY));
    let mut zip = local("a", b"", 7, 0);
    zip.extend(central("a", b"", 0, 0));
    zip.extend(end(1, 47, 31));
    refused(strict_all(&zip, ROOMY));
}

#[test]
fn unix_modes_are_not_read() {
    // a symlink entry (S_IFLNK) is its target's bytes, a plain entry
    let zip = by_hand(&["link"], &[0], 0o120_777);
    assert_eq!(strict_all(&zip, ROOMY).unwrap(), vec![("link".to_string(), b"link".to_vec())]);
}

#[test]
fn methods_past_stored_and_deflated_refused() {
    let mut zip = by_hand(&["a"], &[0], 0);
    zip[8] = 12; // bzip2
    // at its header: before the caller makes a file for it
    let mut z = Strict::new(&zip[..], ROOMY);
    assert!(matches!(z.next_entry(), Err(ZipError::Zip(m)) if m.contains("method 12")));
}

#[test]
fn limits_count_what_is_made_not_what_headers_say() {
    let zeros = vec![("m".to_string(), b"{}".to_vec()), ("z".to_string(), vec![0u8; 2 << 20])];
    let zip = write(&zeros);
    // the header says 0 (a data descriptor follows): the bytes are counted as they come
    assert!(too_big(strict_all(&zip, Limits { entry_bytes: 1 << 20, ..ROOMY })).contains("z's bytes"));
    assert!(too_big(strict_all(&zip, Limits { total_bytes: 1 << 20, ..ROOMY })).contains("all entries"));
    assert!(too_big(strict_all(&zip, ROOMY)).contains("ratio"));
    assert_eq!(strict_all(&zip, Limits { ratio_from: 4 << 20, ..ROOMY }).unwrap(), zeros);
    // two entries of 600 KB each: under the entry limit, over the total
    let two = write(&[("m".into(), Vec::new()), ("a".into(), noise(600_000)), ("b".into(), noise(600_000))]);
    assert!(too_big(strict_all(&two, Limits { entry_bytes: 1 << 20, total_bytes: 1 << 20, ..ROOMY })).contains("all"));
    assert!(too_big(strict_all(&two, Limits { file_bytes: 1 << 20, ..ROOMY })).contains("file"));
    let three = by_hand(&["a", "b", "c"], &[0, 1, 2], 0);
    assert!(too_big(strict_all(&three, Limits { entries: 2, ..ROOMY })).contains("entries"));
    assert_eq!(strict_all(&three, Limits { entries: 3, ..ROOMY }).unwrap().len(), 3);
}

#[test]
fn a_descriptor_that_lies_is_refused() {
    let mut zip = write(&[("a".into(), noise(1000))]);
    // the descriptor's size: right after the compressed bytes, before the central directory
    let cd = u32::from_le_bytes(zip[zip.len() - 6..zip.len() - 2].try_into().unwrap()) as usize;
    zip[cd - 4] ^= 1;
    assert!(strict_all(&zip, ROOMY).is_err());
}

#[test]
fn skipped_entries_count_too() {
    let zip = write(&[("m".into(), Vec::new()), ("a".into(), vec![0u8; 2 << 20]), ("b".into(), b"b".to_vec())]);
    let mut z = Strict::new(&zip[..], Limits { total_bytes: 1 << 20, ..ROOMY });
    z.next_entry().unwrap();
    assert_eq!(z.next_entry().unwrap().unwrap().name, "a");
    // not read by the caller: read through all the same
    too_big(z.next_entry());
    let mut z = Strict::new(&zip[..], Limits { ratio_from: 4 << 20, ..ROOMY });
    let mut names = Vec::new();
    while let Some(h) = z.next_entry().unwrap() {
        names.push(h.name);
    }
    assert_eq!(names, ["m", "a", "b"]);
}

/// The bytes a read of `zip` hands over before it is refused.
fn made_before_refused(zip: &[u8]) -> usize {
    let mut z = Strict::new(zip, ROOMY);
    let (mut made, mut buf) = (0, vec![0u8; 1 << 16]);
    let e = 'read: loop {
        match z.next_entry() {
            Ok(h) => assert!(h.is_some(), "taken, {made} bytes"),
            Err(e) => break e,
        }
        loop {
            match z.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => made += n,
                Err(e) => break 'read e,
            }
        }
    };
    assert!(too_big::<()>(Err(e)).contains("ratio"));
    made
}

#[test]
fn a_bomb_stops_on_its_way() {
    let slack = ROOMY.ratio_slack as usize;
    // 16 KB of zip for 16 MB; as one entry after some noise, its own ratio
    let one = write(&[("m".into(), Vec::new()), ("z".into(), vec![0u8; 16 << 20])]);
    let made = made_before_refused(&one);
    assert!(made <= slack + (4 << 20), "{made}");
    let after = write(&[("m".into(), Vec::new()), ("n".into(), noise(1 << 20)), ("z".into(), vec![0u8; 16 << 20])]);
    let made = made_before_refused(&after);
    assert!(made <= slack + (5 << 20), "{made}");
    // each under `ratio_from`, so never looked at alone
    let zeros = |n| if n == 0 { Vec::new() } else { vec![0u8; (1 << 20) - 1] };
    let small: Vec<_> = (0..40).map(|n| (format!("{n}"), zeros(n))).collect();
    let made = made_before_refused(&write(&small));
    assert!(made <= slack + (16 << 20), "{made}");
}

#[test]
fn what_deflates_past_the_ratio_is_told_and_stored() {
    let within = |d: &[u8]| deflates_within(d, d.len() as u64, 200, 6 << 20).unwrap();
    let zeros = vec![0u8; 2 << 20];
    assert!(within(&noise(3 << 20)) && within(b"") && !within(&zeros));
    // within it at the end, past it on the way
    let mut later = vec![0u8; 14 << 20];
    later.extend(noise(1 << 20));
    assert!(!within(&later));
    let crc = crc32_update(0, &zeros);
    let mut z = ZipWriter::new(Vec::new());
    z.stored_from("z", zeros.len() as u64, crc, &zeros[..]).unwrap();
    assert_eq!(strict_all(&z.finish().unwrap(), ROOMY).unwrap(), [("z".to_string(), zeros.clone())]);
    assert!(ZipWriter::new(Vec::new()).stored_from("z", zeros.len() as u64, crc ^ 1, &zeros[..]).is_err());
    assert!(ZipWriter::new(Vec::new()).stored_from("z", 1, crc, &zeros[..]).is_err());
}

// an empty buffer reads nothing and ends nothing: inflate would make no progress, a stored entry would end early
#[test]
fn an_empty_read_leaves_the_entry_whole() {
    let entries = sample();
    let zip = write(&entries);
    let mut z = ZipStream::new(&zip[..]);
    for (name, data) in entries {
        assert_eq!(z.next_entry().unwrap().unwrap().name, name);
        assert_eq!(z.read(&mut []).unwrap(), 0, "{name}");
        let mut read = Vec::new();
        let mut buf = [0u8; 4096];
        while let n @ 1.. = z.read(&mut buf).unwrap() {
            read.extend_from_slice(&buf[..n]);
        }
        assert_eq!(read, data, "{name}");
    }
}
