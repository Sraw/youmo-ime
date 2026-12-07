//! `ProtoWire.kt`: Protocol Buffers' wire format read by hand, without a schema: a message is its fields by number, a
//! length-delimited one read as a message, a string or bytes as the caller asks. A skin's message is hostile input: it
//! is held to [MAX_DEPTH] nested messages, [MAX_FIELDS] fields in all, varints of at most 10 bytes and lengths within
//! the message around them; past any of them, or on a group (wire types 3 and 4), it is a broken skin.

use super::look::{Reason, SkinError};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub const MAX_DEPTH: i32 = 32;
pub const MAX_FIELDS: i64 = 200_000;
pub const MAX_VARINT_BYTES: usize = 10;

pub const VARINT: i32 = 0;
pub const FIXED64: i32 = 1;
pub const LENGTH: i32 = 2;
pub const FIXED32: i32 = 5;

type R<T> = Result<T, SkinError>;

fn broken(why: impl std::fmt::Display) -> SkinError {
    SkinError::with(Reason::Broken, format!("protobuf: {why}"))
}

pub struct ProtoWire<'a> {
    bytes: &'a [u8],
    fields: Cell<i64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub number: i32,
    pub kind: i32,
    pub value: i64,
    pub from: usize,
    pub to: usize,
}

impl<'a> ProtoWire<'a> {
    pub fn new(bytes: &'a [u8]) -> ProtoWire<'a> {
        ProtoWire { bytes, fields: Cell::new(0) }
    }

    /// The whole of the bytes as a message.
    pub fn root<'w>(&'w self) -> Rc<Message<'w, 'a>> {
        Rc::new(Message::new(self, 0, self.bytes.len(), 1))
    }

    // a varint at [at] and where it ends, within [end]
    fn varint(&self, at: usize, end: usize) -> R<(i64, usize)> {
        let mut v = 0i64;
        let mut i = at;
        let mut shift = 0u32;
        loop {
            if i >= end {
                return Err(broken("cut short"));
            }
            if i - at == MAX_VARINT_BYTES {
                return Err(broken(format!("varint past {MAX_VARINT_BYTES} bytes")));
            }
            let b = self.bytes[i] as i64;
            i += 1;
            // Kotlin's `shl` takes the shift mod 64
            v |= (b & 0x7F).wrapping_shl(shift);
            if b & 0x80 == 0 {
                return Ok((v, i));
            }
            shift += 7;
        }
    }
}

pub struct Message<'w, 'a> {
    wire: &'w ProtoWire<'a>,
    from: usize,
    to: usize,
    depth: i32,
    fields: OnceCell<Vec<Field>>,
    by_number: OnceCell<HashMap<i32, Vec<usize>>>,
    children: RefCell<HashMap<usize, Rc<Message<'w, 'a>>>>,
}

impl<'w, 'a> Message<'w, 'a> {
    fn new(wire: &'w ProtoWire<'a>, from: usize, to: usize, depth: i32) -> Message<'w, 'a> {
        Message {
            wire,
            from,
            to,
            depth,
            fields: OnceCell::new(),
            by_number: OnceCell::new(),
            children: RefCell::default(),
        }
    }

    /// Its fields in the order written; read the first time asked (again after a failure, as Kotlin's `lazy`).
    pub fn fields(&self) -> R<&[Field]> {
        if let Some(f) = self.fields.get() {
            return Ok(f);
        }
        let read = self.read()?;
        Ok(self.fields.get_or_init(|| read))
    }

    fn by_number(&self) -> R<&HashMap<i32, Vec<usize>>> {
        let fields = self.fields()?;
        Ok(self.by_number.get_or_init(|| {
            let mut m: HashMap<i32, Vec<usize>> = HashMap::new();
            for (i, f) in fields.iter().enumerate() {
                m.entry(f.number).or_default().push(i);
            }
            m
        }))
    }

    /// The last [number] (protobuf's rule for a field written twice).
    pub fn field(&self, number: i32) -> R<Option<Field>> {
        let fields = self.fields()?;
        Ok(self.by_number()?.get(&number).and_then(|v| v.last()).map(|&i| fields[i]))
    }

    pub fn all(&self, number: i32) -> R<Vec<Field>> {
        let fields = self.fields()?;
        Ok(self.by_number()?.get(&number).map(|v| v.iter().map(|&i| fields[i]).collect()).unwrap_or_default())
    }

    pub fn long(&self, number: i32) -> R<Option<i64>> {
        Ok(self.field(number)?.filter(|f| f.kind == VARINT || f.kind == FIXED32 || f.kind == FIXED64).map(|f| f.value))
    }

    /// As protobuf's int32, uint32 and enums are: the low 32 bits.
    pub fn int(&self, number: i32) -> R<Option<i32>> {
        Ok(self.long(number)?.map(|v| v as i32))
    }

    pub fn float(&self, number: i32) -> R<Option<f32>> {
        Ok(self.field(number)?.filter(|f| f.kind == FIXED32).map(|f| f32::from_bits(f.value as u32)))
    }

    pub fn string(&self, number: i32) -> R<Option<String>> {
        Ok(self.field(number)?.and_then(|f| self.string_of(&f)))
    }

    /// Kotlin's `decodeToString`: a malformed sequence is U+FFFD.
    pub fn string_of(&self, f: &Field) -> Option<String> {
        (f.kind == LENGTH).then(|| String::from_utf8_lossy(&self.wire.bytes[f.from..f.to]).into_owned())
    }

    pub fn bytes_of(&self, f: &Field) -> Option<&'a [u8]> {
        (f.kind == LENGTH).then(|| &self.wire.bytes[f.from..f.to])
    }

    pub fn message(&self, number: i32) -> R<Option<Rc<Message<'w, 'a>>>> {
        match self.field(number)? {
            Some(f) => self.message_of(&f),
            None => Ok(None),
        }
    }

    pub fn message_of(&self, f: &Field) -> R<Option<Rc<Message<'w, 'a>>>> {
        if f.kind == LENGTH { self.child(f).map(Some) } else { Ok(None) }
    }

    pub fn messages(&self, number: i32) -> R<Vec<Rc<Message<'w, 'a>>>> {
        let mut out = Vec::new();
        for f in self.all(number)? {
            if let Some(m) = self.message_of(&f)? {
                out.push(m);
            }
        }
        Ok(out)
    }

    fn child(&self, f: &Field) -> R<Rc<Message<'w, 'a>>> {
        if self.depth >= MAX_DEPTH {
            return Err(broken(format!("nested past {MAX_DEPTH}")));
        }
        Ok(self
            .children
            .borrow_mut()
            .entry(f.from)
            .or_insert_with(|| Rc::new(Message::new(self.wire, f.from, f.to, self.depth + 1)))
            .clone())
    }

    fn read(&self) -> R<Vec<Field>> {
        let mut out = Vec::new();
        let mut at = self.from;
        let to = self.to;
        while at < to {
            let n = self.wire.fields.get() + 1;
            self.wire.fields.set(n);
            if n > MAX_FIELDS {
                return Err(broken(format!("more than {MAX_FIELDS} fields")));
            }
            let (tag, after) = self.wire.varint(at, to)?;
            at = after;
            let number = ((tag as u64) >> 3) as i64;
            let kind = (tag & 7) as i32;
            if !(number as i32 > 0 && number <= i32::MAX as i64) {
                return Err(broken(format!("field number {tag}")));
            }
            let number = number as i32;
            out.push(match kind {
                VARINT => {
                    let (v, next) = self.wire.varint(at, to)?;
                    at = next;
                    Field { number, kind, value: v, from: 0, to: 0 }
                }
                FIXED64 => {
                    let v = self.fixed(at, 8)?;
                    at += 8;
                    Field { number, kind, value: v, from: 0, to: 0 }
                }
                FIXED32 => {
                    let v = self.fixed(at, 4)?;
                    at += 4;
                    Field { number, kind, value: v, from: 0, to: 0 }
                }
                LENGTH => {
                    let (n, start) = self.wire.varint(at, to)?;
                    if !(n >= 0 && n <= (to - start) as i64) {
                        return Err(broken(format!("length {n} past its message")));
                    }
                    at = start + n as usize;
                    Field { number, kind, value: n, from: start, to: at }
                }
                _ => return Err(broken(format!("wire type {kind}"))),
            });
        }
        Ok(out)
    }

    fn fixed(&self, at: usize, n: usize) -> R<i64> {
        if self.to - at < n {
            return Err(broken("cut short"));
        }
        let mut v = 0i64;
        for i in (0..n).rev() {
            v = (v << 8) | self.wire.bytes[at + i] as i64;
        }
        Ok(v)
    }
}
