// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, EliasFano, Result, crc32, ensure, rd32, rd64};
use std::collections::HashMap;

/// Every compiled engine data file, as `engine/data/DataFile.kt` writes it:
///
/// ```text
/// "FCITXIME"  u32 containerVersion  u32 kind  u32 sectionCount  u32 kindVersion
/// sectionCount x (u32 id, u32 crc32, u64 offset, u64 length)
/// ```
pub struct DataFile<'a> {
    buf: &'a [u8],
    sections: HashMap<i32, (usize, usize)>,
}

impl<'a> DataFile<'a> {
    pub const VERSION: u32 = 2;
    pub const KIND_PINYIN: u32 = 1;
    pub const KIND_ENGLISH: u32 = 3;

    pub(super) const MAGIC: &'static [u8; 8] = b"FCITXIME";
    const HEADER_BYTES: usize = 24;
    const ENTRY_BYTES: usize = 24;
    // capped, not just bounded by the file's size: a crafted file could declare millions
    const MAX_SECTIONS: u32 = 256;
    pub(super) const MAX_META_BYTES: usize = 64 * 1024;

    /// [verify] checks every section's CRC, which bounds checks cannot: flipped bits pass them.
    pub fn open(buf: &'a [u8], kind: u32, kind_version: u32, verify: bool) -> Result<Self> {
        ensure!(buf.len() >= Self::HEADER_BYTES, "file too short");
        ensure!(&buf[..8] == Self::MAGIC, "not an engine data file");
        let version = rd32(buf, 8);
        ensure!(version == Self::VERSION, "container version {version}, this build reads {}", Self::VERSION);
        let actual_kind = rd32(buf, 12);
        ensure!(actual_kind == kind, "file kind {actual_kind}, expected {kind}");
        let actual_version = rd32(buf, 20);
        ensure!(
            actual_version == kind_version,
            "kind {kind} format version {actual_version}, this build reads {kind_version}"
        );
        let count = rd32(buf, 16);
        ensure!(
            count <= Self::MAX_SECTIONS && Self::HEADER_BYTES + count as usize * Self::ENTRY_BYTES <= buf.len(),
            "bad section count {count}"
        );
        let mut sections = HashMap::new();
        let mut checksums = Vec::new();
        for i in 0..count as usize {
            let entry = Self::HEADER_BYTES + i * Self::ENTRY_BYTES;
            let id = rd32(buf, entry) as i32;
            let offset = rd64(buf, entry + 8);
            let length = rd64(buf, entry + 16);
            // this way round so garbage lengths cannot overflow
            let capacity = buf.len() as u64;
            ensure!(offset <= capacity && length <= capacity - offset, "section {id} out of bounds");
            ensure!(sections.insert(id, (offset as usize, length as usize)).is_none(), "section {id} listed twice");
            checksums.push((id, rd32(buf, entry + 4)));
        }
        let file = DataFile { buf, sections };
        if verify {
            for (id, sum) in checksums {
                ensure!(crc32(file.section(id)?) == sum, "section {id} is damaged (checksum mismatch)");
            }
        }
        Ok(file)
    }

    /// The version of its kind's format a file that starts with [head] is in; none if it is no engine data file.
    pub fn kind_version(head: &[u8]) -> Option<u32> {
        let ours = head.len() >= Self::HEADER_BYTES && &head[..8] == Self::MAGIC && rd32(head, 8) == Self::VERSION;
        ours.then(|| rd32(head, 20))
    }

    /// What tells the file in [buf], opened already, from any other: its header, every section's checksum in it.
    pub(super) fn identity(buf: &[u8]) -> u32 {
        crc32(&buf[..Self::HEADER_BYTES + rd32(buf, 16) as usize * Self::ENTRY_BYTES])
    }

    pub fn has(&self, id: i32) -> bool {
        self.sections.contains_key(&id)
    }

    pub fn section(&self, id: i32) -> Result<&'a [u8]> {
        Ok(&self.buf[self.span(id)?])
    }

    /// Where section [id] lies in the file.
    pub fn span(&self, id: i32) -> Result<std::ops::Range<usize>> {
        let Some(&(offset, length)) = self.sections.get(&id) else {
            return Err(super::DataError(format!("missing section {id}")));
        };
        Ok(offset..offset + length)
    }

    pub fn bit_packed(&self, id: i32) -> Result<BitPacked<'a>> {
        BitPacked::new(self.section(id)?).map_err(|e| super::DataError(format!("section {id}: {e}")))
    }

    pub fn elias_fano(&self, id: i32) -> Result<EliasFano<'a>> {
        EliasFano::new(self.section(id)?).map_err(|e| super::DataError(format!("section {id}: {e}")))
    }

    /// `key=value` lines.
    pub fn meta(&self, id: i32) -> Result<HashMap<String, String>> {
        let s = self.section(id)?;
        ensure!(s.len() <= Self::MAX_META_BYTES, "meta section of {} bytes", s.len());
        // bytes that are not UTF-8 read as U+FFFD, as Kotlin's String(bytes, UTF_8)
        let text = String::from_utf8_lossy(s);
        let mut out = HashMap::new();
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            let Some(eq) = line.find('=') else {
                return Err(super::DataError(format!("bad meta line \"{line}\"")));
            };
            out.insert(line[..eq].to_string(), line[eq + 1..].to_string());
        }
        Ok(out)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A container as DataFile.Writer writes one: sections by id, each 8-byte aligned.
    pub(crate) fn container(kind: u32, kind_version: u32, sections: &[(i32, Vec<u8>)]) -> Vec<u8> {
        let mut sorted: Vec<&(i32, Vec<u8>)> = sections.iter().collect();
        sorted.sort_by_key(|s| s.0);
        let align = |n: usize| (n + 7) & !7;
        let mut out = Vec::new();
        out.extend_from_slice(b"FCITXIME");
        for v in [DataFile::VERSION, kind, sorted.len() as u32, kind_version] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let mut offset = align(24 + sorted.len() * 24);
        let mut offsets = Vec::new();
        for (id, bytes) in &sorted {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&crc32(bytes).to_le_bytes());
            out.extend_from_slice(&(offset as u64).to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            offsets.push(offset);
            offset = align(offset + bytes.len());
        }
        for ((_, bytes), at) in sorted.iter().zip(offsets) {
            out.resize(at, 0);
            out.extend_from_slice(bytes);
        }
        out
    }

    #[test]
    fn reads_sections_and_meta() {
        let buf = container(1, 4, &[(1, b"a=1\nb=two\nc=\xff\n".to_vec()), (7, vec![1, 2, 3])]);
        let f = DataFile::open(&buf, 1, 4, true).unwrap();
        assert_eq!(f.section(7).unwrap(), &[1, 2, 3]);
        let meta = f.meta(1).unwrap();
        assert_eq!(meta["a"], "1");
        assert_eq!(meta["b"], "two");
        assert_eq!(meta["c"], "\u{fffd}", "as Kotlin's String(bytes, UTF_8)");
        assert!(!f.has(2));
        assert_eq!(f.section(2).unwrap_err().0, "missing section 2");
    }

    #[test]
    fn refuses_what_does_not_fit() {
        let buf = container(1, 4, &[(7, vec![1, 2, 3])]);
        assert!(DataFile::open(&buf[..10], 1, 4, false).is_err());
        assert_eq!(DataFile::open(&buf, 2, 4, false).err().unwrap().0, "file kind 1, expected 2");
        assert!(DataFile::open(&buf, 1, 5, false).is_err());
        let mut damaged = buf.clone();
        *damaged.last_mut().unwrap() ^= 1;
        assert!(DataFile::open(&damaged, 1, 4, false).is_ok());
        assert_eq!(DataFile::open(&damaged, 1, 4, true).err().unwrap().0, "section 7 is damaged (checksum mismatch)");
        let mut long = buf.clone();
        // the section's length, past the file's end
        long[24 + 16..24 + 24].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(DataFile::open(&long, 1, 4, false).err().unwrap().0, "section 7 out of bounds");
    }
}
