// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A data file's bytes, as the engine's readers (`youmo_engine::data`) take them.

use crate::text::{Fail, Result, utf16_len};
use std::collections::BTreeMap;
use youmo_engine::data::write::{container, meta_bytes};
pub use youmo_engine::data::write::{elias_fano, packed};

/// A [DataFile](youmo_engine::data::DataFile) of [kind] at [version] being put together.
pub struct Writer {
    kind: u32,
    version: u32,
    sections: BTreeMap<i32, Vec<u8>>,
}

impl Writer {
    pub fn new(kind: u32, version: u32) -> Writer {
        Writer { kind, version, sections: BTreeMap::new() }
    }

    pub fn add(&mut self, id: i32, bytes: Vec<u8>) {
        assert!(self.sections.insert(id, bytes).is_none(), "section {id} added twice");
    }

    /// `key=value` lines, in the order given.
    pub fn meta(&mut self, id: i32, meta: &[(String, String)]) -> Result<()> {
        self.add(id, meta_bytes(meta).map_err(Fail)?);
        Ok(())
    }

    pub fn strings<'s>(&mut self, offsets: i32, chars: i32, strings: impl Iterator<Item = &'s str> + Clone) {
        let mut at = 0;
        let starts: Vec<i32> = std::iter::once(0)
            .chain(strings.clone().map(|s| {
                at += utf16_len(s) as i32;
                at
            }))
            .collect();
        self.add(offsets, packed(&starts));
        self.add(chars, strings.flat_map(|s| s.encode_utf16().flat_map(u16::to_le_bytes)).collect());
    }

    pub fn bytes(self) -> Vec<u8> {
        container(self.kind, self.version, &self.sections.into_iter().collect::<Vec<_>>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::data::{BitPacked, DataFile, EliasFano};

    #[test]
    fn the_engine_reads_back_what_is_packed() {
        for values in [vec![], vec![0], vec![5, 0, 1 << 20, 7], (0..500).map(|i| i * 13 % 257).collect::<Vec<_>>()] {
            let bytes = packed(&values);
            let read = BitPacked::new(&bytes).unwrap();
            assert_eq!((0..read.size).map(|i| read.get(i)).collect::<Vec<_>>(), values);
        }
        let runs = |v: &[i32]| v.windows(2).map(|w| (w[0], w[1])).collect::<Vec<_>>();
        for values in [vec![0], vec![3, 3, 3], (0..500).map(|i| i * i / 7).collect::<Vec<_>>(), vec![0, i32::MAX - 1]] {
            let bytes = elias_fano(&values);
            let read = EliasFano::new(&bytes).unwrap();
            assert_eq!((0..read.size - 1).map(|i| read.run(i)).collect::<Vec<_>>(), runs(&values));
        }
    }

    #[test]
    fn the_engine_opens_what_is_written() {
        let mut w = Writer::new(2, 1);
        w.add(7, vec![1, 2, 3]);
        w.meta(1, &[("a".into(), "1".into())]).unwrap();
        w.strings(2, 3, ["甲", "", "\u{20BB7}"].into_iter());
        assert!(w.meta(4, &[("a=b".into(), String::new())]).is_err());
        let bytes = w.bytes();
        let file = DataFile::open(&bytes, 2, 1, true).unwrap();
        assert_eq!(file.section(7).unwrap(), [1, 2, 3]);
        assert_eq!(file.meta(1).unwrap()["a"], "1");
        let offsets = file.bit_packed(2).unwrap();
        assert_eq!((0..4).map(|i| offsets.get(i)).collect::<Vec<_>>(), [0, 1, 1, 3]);
    }
}
