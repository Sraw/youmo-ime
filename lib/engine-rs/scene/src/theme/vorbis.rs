//! How much an Ogg Vorbis file decodes to, from its packets' block sizes: its pages' own positions may say less (Kotlin
//! Vorbis). The setup header is read from its start, as a decoder does: what follows its last bit is ignored there, so a
//! mode list looked for from the end could be another.

const ID_BLOCKS: usize = 28;
const HEADERS: usize = 3;
// "\x05vorbis"
const SETUP_MAGIC: usize = 7;
const BLOCK_POWERS: std::ops::RangeInclusive<u32> = 6..=13;

/// The least a decoder makes of [packets] (samples a channel), the last block left out: a file's end is cut within it.
/// None where a decoder could not start.
pub(super) fn samples(packets: &[&[u8]], channels: i32) -> Option<i64> {
    let id = packets.first()?;
    let blocks = *id.get(ID_BLOCKS)? as u32;
    let (short, long) = (blocks & 15, blocks >> 4);
    if !BLOCK_POWERS.contains(&short) || !BLOCK_POWERS.contains(&long) || short > long {
        return None;
    }
    let setup = packets.get(HEADERS - 1)?;
    if setup.first() != Some(&5) || setup.get(1..SETUP_MAGIC) != Some(b"vorbis") {
        return None;
    }
    let modes = modes(&mut Bits { b: setup, at: SETUP_MAGIC as u64 * 8 }, channels)?;
    let (mut before, mut last, mut all) = (0i64, 0i64, 0i64);
    for p in &packets[HEADERS..] {
        // a header's or an empty one decodes to nothing
        if p.first().is_none_or(|b| b & 1 != 0) {
            continue;
        }
        let mode = Bits { b: p, at: 1 }.read(ilog(modes.len() as u64 - 1))?;
        let block = 1i64 << if modes.get(mode as usize).copied().unwrap_or(true) { long } else { short };
        // the first only fills the overlap
        last = if before == 0 { 0 } else { (before + block) / 4 };
        all += last;
        before = block;
    }
    Some(all - last)
}

struct Bits<'a> {
    b: &'a [u8],
    at: u64,
}

impl Bits<'_> {
    fn left(&self) -> u64 {
        self.b.len() as u64 * 8 - self.at
    }

    fn skip(&mut self, n: u64) -> Option<()> {
        self.at = self.at.checked_add(n)?;
        (self.at <= self.b.len() as u64 * 8).then_some(())
    }

    fn read(&mut self, n: u32) -> Option<u64> {
        let from = self.at;
        self.skip(n as u64)?;
        Some((0..n as u64).fold(0, |v, i| {
            let at = from + i;
            v | (((self.b[(at / 8) as usize] as u64 >> (at % 8)) & 1) << i)
        }))
    }

    fn flag(&mut self) -> Option<bool> {
        Some(self.read(1)? == 1)
    }
}

fn ilog(v: u64) -> u32 {
    64 - v.leading_zeros()
}

/// Whether each mode's block is the long one.
fn modes(b: &mut Bits, channels: i32) -> Option<Vec<bool>> {
    for _ in 0..=b.read(8)? {
        codebook(b)?;
    }
    let times = b.read(6)? + 1;
    b.skip(times * 16)?;
    for _ in 0..=b.read(6)? {
        floor(b)?;
    }
    for _ in 0..=b.read(6)? {
        residue(b)?;
    }
    for _ in 0..=b.read(6)? {
        mapping(b, channels as u64)?;
    }
    let mut modes = Vec::new();
    for _ in 0..=b.read(6)? {
        modes.push(b.flag()?);
        b.skip(16 + 16 + 8)?;
    }
    b.flag()?.then_some(modes)
}

fn codebook(b: &mut Bits) -> Option<()> {
    if b.read(24)? != 0x56_4342 {
        return None;
    }
    let dimensions = b.read(16)?;
    let entries = b.read(24)?;
    if b.flag()? {
        ordered(b, entries)?
    } else {
        lengths(b, entries)?
    }
    let lookup = b.read(4)?;
    if lookup == 0 {
        return Some(());
    }
    b.skip(32 + 32)?;
    let bits = b.read(4)? + 1;
    b.skip(1)?;
    let values = match lookup {
        1 => lattice(entries, dimensions, b.left())?,
        2 => entries * dimensions,
        _ => return None,
    };
    b.skip(values * bits)
}

fn ordered(b: &mut Bits, entries: u64) -> Option<()> {
    b.skip(5)?;
    let mut entry = 0;
    while entry < entries {
        entry += b.read(ilog(entries - entry))?;
    }
    (entry == entries).then_some(())
}

fn lengths(b: &mut Bits, entries: u64) -> Option<()> {
    let sparse = b.flag()?;
    for _ in 0..entries {
        if !sparse || b.flag()? {
            b.skip(5)?;
        }
    }
    Some(())
}

// the most values a side whose [dimensions]th power is within [entries]; None past [left], a bit each at least
fn lattice(entries: u64, dimensions: u64, left: u64) -> Option<u64> {
    if dimensions == 0 {
        return None;
    }
    let within = |side: u64| {
        let mut power = 1;
        (0..dimensions).all(|_| {
            power *= side;
            power <= entries
        })
    };
    let mut side = 1;
    while within(side + 1) {
        side += 1;
        if side > left {
            return None;
        }
    }
    Some(if entries == 0 { 0 } else { side })
}

fn floor(b: &mut Bits) -> Option<()> {
    match b.read(16)? {
        0 => {
            b.skip(8 + 16 + 16 + 6 + 8)?;
            let books = b.read(4)? + 1;
            b.skip(books * 8)
        }
        1 => floor1(b),
        _ => None,
    }
}

fn floor1(b: &mut Bits) -> Option<()> {
    let partitions = b.read(5)?;
    let classes = (0..partitions).map(|_| b.read(4)).collect::<Option<Vec<_>>>()?;
    let mut dimensions = Vec::new();
    for _ in 0..classes.iter().max().map_or(0, |m| m + 1) {
        dimensions.push(b.read(3)? + 1);
        let subclasses = b.read(2)?;
        b.skip(if subclasses > 0 { 8 } else { 0 } + (8 << subclasses))?;
    }
    b.skip(2)?;
    let bits = b.read(4)?;
    b.skip(classes.iter().map(|c| dimensions[*c as usize]).sum::<u64>() * bits)
}

fn residue(b: &mut Bits) -> Option<()> {
    b.skip(16 + 24 + 24 + 24)?;
    let classes = b.read(6)? + 1;
    b.skip(8)?;
    let mut books = 0;
    for _ in 0..classes {
        books += b.read(3)?.count_ones();
        if b.flag()? {
            books += b.read(5)?.count_ones();
        }
    }
    b.skip(books as u64 * 8)
}

fn mapping(b: &mut Bits, channels: u64) -> Option<()> {
    b.skip(16)?;
    let submaps = if b.flag()? { b.read(4)? + 1 } else { 1 };
    if b.flag()? {
        let steps = b.read(8)? + 1;
        b.skip(steps * 2 * ilog(channels - 1) as u64)?;
    }
    b.skip(2 + if submaps > 1 { channels * 4 } else { 0 } + submaps * 24)
}

#[cfg(test)]
mod tests {
    use super::lattice;

    #[test]
    fn a_lattice_of_more_values_than_bits_left_is_not_counted_out() {
        assert_eq!(Some(3), lattice(27, 3, 8));
        assert_eq!(Some(0), lattice(0, 3, 8));
        assert_eq!(None, lattice(27, 3, 2));
        assert_eq!(None, lattice(0xff_ffff, 1, 800));
    }
}
