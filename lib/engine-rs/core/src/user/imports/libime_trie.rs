// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! libime's `DATrie` as saved, walked for its keys (`LibimeTrie`), and the big-endian reader of its files
//! (`BigEndianInput`).

use crate::data::DataError;

const MAX_DEPTH: i32 = 1024;

// libime's 电报码 table hands out a third of its size in keys, zhwiki and moegirl 0.6: room to spare
const KEYS_PER_BYTE: i64 = 4;

// NO_VALUE and NO_PATH: -1 and -2 in an integer trie, NaN 1 and 2 in a float one
const NO_VALUES: [i32; 4] = [-1, -2, 0x7fc00001, 0x7fc00002];

// what Kotlin throws: a DataFormatException, or an index out of bounds it reports as the trie pointing past its end
enum Fail {
    Corrupt(String),
    Bounds,
}

/// `LibimeTrie`: cedar's double array with tails, not trusted to be a tree: a node is a child only of the one its
/// check names, tails are read no more than their length, and the keys handed out are capped at a few times the
/// file size.
pub struct LibimeTrie<'a> {
    tail: &'a [u8],
    // a node's base and check, big-endian; its sibling and child
    nodes: &'a [u8],
    links: &'a [u8],
}

struct Walk<'t, 'v> {
    trie: &'t LibimeTrie<'t>,
    visitor: &'v mut dyn FnMut(&[u8], i32),
    tail_read: i32,
    key_bytes: i64,
    max_key_bytes: i64,
    key: Vec<u8>,
}

impl<'a> LibimeTrie<'a> {
    /// `LibimeTrie.read`, in place: a large file's is never in memory twice.
    pub fn read(input: &mut BigEndianInput<'a>) -> Result<LibimeTrie<'a>, DataError> {
        let tail_length = input.u32()?;
        let size = input.u32()?;
        // node, sibling/child and block arrays: 8 + 2 + 20 / 256 bytes a node
        if tail_length < 0 || size < 0 || i64::from(tail_length) + i64::from(size) * 10 > i64::from(input.remaining()) {
            return Err(DataError(format!("libime trie of {size} nodes past the end")));
        }
        let tail = input.bytes(tail_length)?;
        let nodes = input.bytes(size * 8)?;
        input.skip(12)?; // the heads of cedar's block lists
        let links = input.bytes(size * 2)?;
        input.skip(((size as u32) >> 8) as i32 * 20)?; // cedar's blocks, for inserting
        Ok(LibimeTrie { tail, nodes, links })
    }

    fn base(&self, node: i32) -> Result<i32, Fail> {
        let n = row(self.nodes, 8, node)?;
        Ok(i32::from_be_bytes([n[0], n[1], n[2], n[3]]))
    }

    fn sibling(&self, node: i32) -> Result<i32, Fail> {
        Ok(i32::from(row(self.links, 2, node)?[0]))
    }

    fn child(&self, node: i32) -> Result<i32, Fail> {
        Ok(i32::from(row(self.links, 2, node)?[1]))
    }

    /// `forEach`: each key with a value, in the trie's order, its bytes and its value.
    pub fn for_each(&self, visitor: &mut dyn FnMut(&[u8], i32)) -> Result<(), DataError> {
        if self.nodes.is_empty() {
            return Ok(());
        }
        // what its keys may come to: the trie as saved, a node 10 bytes
        let max_key_bytes = KEYS_PER_BYTE * (self.tail.len() as i64 + 10 * (self.nodes.len() / 8) as i64);
        let mut walk = Walk { trie: self, visitor, tail_read: 0, key_bytes: 0, max_key_bytes, key: vec![0; 64] };
        match walk.walk(0, 0) {
            Ok(()) => Ok(()),
            Err(Fail::Corrupt(m)) => Err(DataError(m)),
            Err(Fail::Bounds) => Err(DataError("libime trie points past its end".into())),
        }
    }
}

impl Walk<'_, '_> {
    fn walk(&mut self, from: i32, depth: i32) -> Result<(), Fail> {
        let t = self.trie;
        let b = t.base(from)?;
        if b < 0 {
            return self.tail_key(b.wrapping_neg(), depth);
        }
        let mut label = t.child(from)?;
        // the root's first child is cedar's placeholder
        if from == 0 {
            label = t.sibling(self.node(b ^ label, from, true)?)?;
        }
        if from == 0 && label == 0 {
            return Ok(());
        }
        loop {
            let to = self.node(b ^ label, from, false)?;
            if depth >= MAX_DEPTH {
                return Err(Fail::Corrupt(format!("libime trie deeper than {MAX_DEPTH}")));
            }
            if label == 0 {
                let value = t.base(to)?;
                self.visit(depth, value)?;
            } else {
                let d = depth as usize;
                if d + 1 >= self.key.len() {
                    self.key.resize(self.key.len() * 2, 0);
                }
                self.key[d] = label as u8;
                self.walk(to, depth + 1)?;
            }
            let next = t.sibling(to)?;
            if next == 0 {
                return Ok(());
            }
            // siblings come in order: one that does not loops
            if next <= label {
                return Err(Fail::Corrupt("libime trie siblings out of order".into()));
            }
            label = next;
        }
    }

    fn tail_key(&mut self, at: i32, depth: i32) -> Result<(), Fail> {
        let tail = self.trie.tail;
        let mut i = at;
        let mut length = depth as usize;
        while byte_at(tail, i)? != 0 {
            self.tail_read += 1;
            if self.tail_read as usize > tail.len() {
                return Err(Fail::Corrupt("libime trie keys share its tail".into()));
            }
            if length == self.key.len() {
                self.key.resize(self.key.len() * 2, 0);
            }
            self.key[length] = tail[i as usize];
            length += 1;
            i += 1;
        }
        // a tail's value is little-endian, unlike the rest of the file
        let at = i.wrapping_add(1);
        let le32 = byte_at(tail, at)?
            | (byte_at(tail, at.wrapping_add(1))? << 8)
            | (byte_at(tail, at.wrapping_add(2))? << 16)
            | (byte_at(tail, at.wrapping_add(3))? << 24);
        self.visit(length as i32, le32)
    }

    // cedar's marks for an erased key or an empty node are no value
    fn visit(&mut self, length: i32, value: i32) -> Result<(), Fail> {
        if NO_VALUES.contains(&value) {
            return Ok(());
        }
        self.key_bytes += i64::from(length);
        if self.key_bytes > self.max_key_bytes {
            return Err(Fail::Corrupt(format!("libime trie's keys come to more than {KEYS_PER_BYTE} times its size")));
        }
        (self.visitor)(&self.key[..length as usize], value);
        Ok(())
    }

    fn node(&self, index: i32, parent: i32, placeholder: bool) -> Result<i32, Fail> {
        let t = self.trie;
        // the root is its own parent, as cedar's placeholder: no other node leads back to it
        let child =
            if index == 0 { placeholder } else { row(t.nodes, 8, index).is_ok_and(|n| n[4..] == parent.to_be_bytes()) };
        if !child {
            return Err(Fail::Corrupt(format!("libime trie node {index} is not a child of {parent}")));
        }
        Ok(index)
    }
}

// the [i]th of rows of [size] bytes
fn row(a: &[u8], size: usize, i: i32) -> Result<&[u8], Fail> {
    let from = usize::try_from(i).ok().and_then(|i| i.checked_mul(size)).ok_or(Fail::Bounds)?;
    a.get(from..).and_then(|rest| rest.get(..size)).ok_or(Fail::Bounds)
}

fn byte_at(a: &[u8], i: i32) -> Result<i32, Fail> {
    row(a, 1, i).map(|b| i32::from(b[0]))
}

/// `BigEndianInput`.
pub struct BigEndianInput<'a> {
    data: &'a [u8],
    pos: i32,
}

impl<'a> BigEndianInput<'a> {
    pub fn new(data: &'a [u8], pos: i32) -> Self {
        BigEndianInput { data, pos }
    }

    pub fn remaining(&self) -> i32 {
        self.data.len() as i32 - self.pos
    }

    fn need(&self, n: i32) -> Result<(), DataError> {
        if n < 0 || n > self.remaining() {
            return Err(DataError("libime file cut short".into()));
        }
        Ok(())
    }

    pub fn u8(&mut self) -> Result<i32, DataError> {
        self.need(1)?;
        let v = self.data[self.pos as usize];
        self.pos += 1;
        Ok(i32::from(v))
    }

    pub fn u32(&mut self) -> Result<i32, DataError> {
        self.need(4)?;
        let at = self.pos as usize;
        self.pos += 4;
        Ok(i32::from_be_bytes([self.data[at], self.data[at + 1], self.data[at + 2], self.data[at + 3]]))
    }

    pub fn bytes(&mut self, n: i32) -> Result<&'a [u8], DataError> {
        self.need(n)?;
        let at = self.pos as usize;
        self.pos += n;
        Ok(&self.data[at..at + n as usize])
    }

    pub fn skip(&mut self, n: i32) -> Result<(), DataError> {
        self.need(n)?;
        self.pos += n;
        Ok(())
    }
}
