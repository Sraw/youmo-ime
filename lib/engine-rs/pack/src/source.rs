//! Where the engine's files are: a `.youmopack` read in place, or a directory. A pack is a zip whose entries are all
//! STORED (specs/data-and-build.md, resource packs), so each file is a region of the pack the engine maps as it is,
//! with nothing unpacked; the zip's central directory says where each region starts.

use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// A file's place: the file holding it, and where in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub file: PathBuf,
    pub offset: u64,
    pub length: u64,
}

/// The engine's files by their names in the text pack (`engine/pinyin.data`). A pack's file is held open: its regions
/// are read from the file its directory was read from, even after a new import is renamed over the path.
#[derive(Debug)]
pub enum DataSource {
    Pack {
        path: PathBuf,
        file: File,
        entries: HashMap<String, (u64, u64)>,
    },
    Dir(PathBuf),
    /// A file the pack lacks lent from elsewhere (the app's own asset, as Android's APK holds it), over the rest.
    Lent {
        name: String,
        file: File,
        offset: u64,
        length: u64,
        rest: Box<DataSource>,
    },
}

impl DataSource {
    /// Another handle on the same files (the pack's open file shared), for a second engine over them.
    pub fn try_clone(&self) -> io::Result<DataSource> {
        Ok(match self {
            DataSource::Pack { path, file, entries } => {
                DataSource::Pack { path: path.clone(), file: file.try_clone()?, entries: entries.clone() }
            }
            DataSource::Dir(d) => DataSource::Dir(d.clone()),
            DataSource::Lent { name, file, offset, length, rest } => DataSource::Lent {
                name: name.clone(),
                file: file.try_clone()?,
                offset: *offset,
                length: *length,
                rest: Box::new(rest.try_clone()?),
            },
        })
    }

    /// The same with [name] read from [file], from [offset] for [length] bytes, where the pack lacks it; refused
    /// past [file]'s end as [open_within] is, since a mapped page past it is a SIGBUS no panic catches.
    pub fn lend(self, name: &str, file: File, offset: u64, length: u64) -> io::Result<DataSource> {
        let whole = file.metadata()?.len();
        if offset.checked_add(length).is_none_or(|end| end > whole) {
            return Err(bad(&format!("{name}: past the file's end")));
        }
        Ok(DataSource::Lent { name: name.to_string(), file, offset, length, rest: Box::new(self) })
    }

    /// A `.youmopack` file, or a directory holding the pack's files under their names.
    pub fn open(path: &Path) -> io::Result<DataSource> {
        if path.is_dir() {
            return Ok(DataSource::Dir(path.to_path_buf()));
        }
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let entries = stored_entries(&file, 0, size)?;
        Ok(DataSource::Pack { path: path.to_path_buf(), file, entries })
    }

    /// A pack lying in [file] from [base] for [size] bytes, as a HAP's rawfile does; [name] tells it in messages.
    pub fn open_within(file: File, base: u64, size: u64, name: &str) -> io::Result<DataSource> {
        let whole = file.metadata()?.len();
        if base.checked_add(size).is_none_or(|end| end > whole) {
            return Err(bad("past the file's end"));
        }
        let entries = stored_entries(&file, base, size)?;
        Ok(DataSource::Pack { path: PathBuf::from(name), file, entries })
    }

    /// [name]'s region; an absolute path is itself, whole.
    pub fn find(&self, name: &str) -> io::Result<Region> {
        let whole = |p: PathBuf| -> io::Result<Region> {
            let length = std::fs::metadata(&p)?.len();
            Ok(Region { file: p, offset: 0, length })
        };
        // absolute: a file of the engine's own (its user directory), never a pack's
        if Path::new(name).is_absolute() {
            return whole(PathBuf::from(name));
        }
        if name.split('/').any(|step| step.is_empty() || step == "." || step == "..") {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{name}: not a name within the pack")));
        }
        match self {
            DataSource::Lent { name: lent, offset, length, rest, .. } => match rest.find(name) {
                Err(e) if e.kind() == io::ErrorKind::NotFound && lent == name => {
                    Ok(Region { file: PathBuf::from(format!("lent/{name}")), offset: *offset, length: *length })
                }
                found => found,
            },
            DataSource::Dir(d) => whole(d.join(name)),
            DataSource::Pack { path, entries, .. } => match entries.get(name) {
                Some(&(offset, length)) => Ok(Region { file: path.clone(), offset, length }),
                None => Err(io::Error::new(io::ErrorKind::NotFound, format!("{name}: not in the pack"))),
            },
        }
    }

    /// [name]'s region and a descriptor of its own on the file holding it: for a pack's entry the pack held open,
    /// for the rest the path opened now.
    pub fn open_region(&self, name: &str) -> io::Result<(File, Region)> {
        if let DataSource::Lent { name: lent, file, rest, .. } = self {
            return match rest.open_region(name) {
                Err(e) if e.kind() == io::ErrorKind::NotFound && lent == name => {
                    let region = self.find(name)?;
                    Ok((file.try_clone().map_err(|e| io::Error::new(e.kind(), format!("{name}: {e}")))?, region))
                }
                found => found,
            };
        }
        let region = self.find(name)?;
        let file = match self {
            DataSource::Pack { file, .. } if !Path::new(name).is_absolute() => file.try_clone(),
            _ => File::open(&region.file),
        }
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", region.file.display())))?;
        Ok((file, region))
    }
}

pub(crate) const END: u32 = 0x0605_4b50;
pub(crate) const CENTRAL: u32 = 0x0201_4b50;
pub(crate) const LOCAL: u32 = 0x0403_4b50;
const END_LEN: u64 = 22;
// the end record's comment is at most this long, so the record is within the file's last END_LEN + this bytes
const MAX_COMMENT: u64 = 0xFFFF;
const STORED: u16 = 0;

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("not a resource pack: {why}"))
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Reads [buf] from [f] at [offset], leaving any shared position alone where the system can: Windows' positional
/// read moves the handle's position, which no reader here relies on.
#[cfg(unix)]
pub fn read_exact_at(f: &File, buf: &mut [u8], offset: u64) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(f, buf, offset)
}

#[cfg(windows)]
pub fn read_exact_at(f: &File, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        match f.seek_read(buf, offset) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                buf = &mut buf[n..];
                offset += n as u64;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Each STORED entry's data as (offset in [f], length) by its name, the zip lying in [f] from [base] for [size]
/// bytes; a compressed entry, zip64 or a region past the zip's end is refused, since the engine maps the bytes as
/// they lie. Read at offsets: [f] may share its position with a descriptor it was duplicated from.
pub fn stored_entries(f: &File, base: u64, size: u64) -> io::Result<HashMap<String, (u64, u64)>> {
    if size < END_LEN {
        return Err(bad("too short"));
    }
    let tail_len = size.min(END_LEN + MAX_COMMENT);
    let mut tail = vec![0u8; tail_len as usize];
    read_exact_at(f, &mut tail, base + size - tail_len)?;
    let end = (0..=tail.len() - END_LEN as usize)
        .rev()
        .find(|&i| u32_at(&tail, i) == END)
        .ok_or_else(|| bad("no end record"))?;
    let count = u16_at(&tail, end + 10) as usize;
    let dir_len = u32_at(&tail, end + 12) as u64;
    let dir_at = u32_at(&tail, end + 16) as u64;
    if dir_at == 0xFFFF_FFFF || count == 0xFFFF || dir_at + dir_len > size {
        return Err(bad("zip64 or a directory past the end"));
    }
    let mut dir = vec![0u8; dir_len as usize];
    read_exact_at(f, &mut dir, base + dir_at)?;
    let mut entries = HashMap::with_capacity(count);
    let mut spans = Vec::with_capacity(count);
    let mut at = 0usize;
    for _ in 0..count {
        if at + 46 > dir.len() || u32_at(&dir, at) != CENTRAL {
            return Err(bad("a directory entry cut short"));
        }
        let method = u16_at(&dir, at + 10);
        let compressed = u32_at(&dir, at + 20) as u64;
        let length = u32_at(&dir, at + 24) as u64;
        let name_len = u16_at(&dir, at + 28) as usize;
        let extra_len = u16_at(&dir, at + 30) as usize;
        let comment_len = u16_at(&dir, at + 32) as usize;
        let local_at = u32_at(&dir, at + 42) as u64;
        let name_end = at + 46 + name_len;
        if name_end > dir.len() {
            return Err(bad("a name cut short"));
        }
        let at_name = at + 46;
        let name = String::from_utf8_lossy(&dir[at_name..name_end]).into_owned();
        at = name_end + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        if method != STORED || compressed != length {
            return Err(bad(&format!("{name} is compressed")));
        }
        // the data follows the local header, whose extra field may differ in length from the directory's; the
        // header must say what the directory says, so the bytes mapped are the bytes a check read through
        let mut local = [0u8; 30];
        read_exact_at(f, &mut local, base + local_at)?;
        let local_name_len = u16_at(&local, 26) as usize;
        let mut local_name = vec![0u8; local_name_len];
        read_exact_at(f, &mut local_name, base + local_at + 30)?;
        if u32_at(&local, 0) != LOCAL
            || local_name != dir[at_name..name_end]
            || u16_at(&local, 8) != STORED
            || u16_at(&local, 6) & 0x8 != 0
            || u32_at(&local, 18) as u64 != length
            || u32_at(&local, 22) as u64 != length
        {
            return Err(bad(&format!("{name}'s header")));
        }
        let offset = local_at + 30 + local_name_len as u64 + u16_at(&local, 28) as u64;
        if offset + length > dir_at {
            return Err(bad(&format!("{name} past the directory")));
        }
        spans.push((local_at, offset + length));
        if entries.insert(name.clone(), (base + offset, length)).is_some() {
            return Err(bad(&format!("{name} twice")));
        }
    }
    spans.sort_unstable();
    if spans.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err(bad("entries that overlap"));
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{scratch, stored_zip};

    #[test]
    fn each_entry_is_found_where_its_bytes_lie() {
        let d = scratch("pack");
        let p = d.join("t.youmopack");
        std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/a.data", b"abcdef"), ("b", b"")])).unwrap();
        let src = DataSource::open(&p).unwrap();
        let all = std::fs::read(&p).unwrap();
        let r = src.find("engine/a.data").unwrap();
        assert_eq!(&all[r.offset as usize..(r.offset + r.length) as usize], b"abcdef");
        assert_eq!(src.find("b").unwrap().length, 0);
        assert_eq!(src.find("engine/none").unwrap_err().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_pack_renamed_over_after_the_open_is_not_read_at_the_old_offsets() {
        let d = scratch("renamed");
        let p = d.join("t.youmopack");
        std::fs::write(&p, stored_zip(&[("engine/a.data", b"abcdef")])).unwrap();
        let src = DataSource::open(&p).unwrap();
        // the next import: as long, its entry elsewhere, renamed over the path as the app's page does
        let part = d.join("t.youmopack.part");
        std::fs::write(&part, stored_zip(&[("x", b"123456789"), ("engine/a.data", b"uvwxyz")])).unwrap();
        std::fs::rename(&part, &p).unwrap();
        let (f, r) = src.open_region("engine/a.data").unwrap();
        let mut got = vec![0u8; r.length as usize];
        read_exact_at(&f, &mut got, r.offset).unwrap();
        assert_eq!(got, b"abcdef");
    }

    #[test]
    fn a_pack_within_a_larger_file_is_read_at_its_place() {
        use std::io::{Seek, SeekFrom};
        let d = scratch("within");
        let p = d.join("entry.hap");
        let mut hap = b"a header before".to_vec();
        let base = hap.len() as u64;
        let pack = stored_zip(&[("engine/a.data", b"abcdef")]);
        hap.extend_from_slice(&pack);
        hap.extend_from_slice(b"and more after");
        std::fs::write(&p, &hap).unwrap();
        // the HAP's descriptor, whose position a duplicate shares, is left where it was
        let mut hap_fd = File::open(&p).unwrap();
        hap_fd.seek(SeekFrom::Start(3)).unwrap();
        let src = DataSource::open_within(hap_fd.try_clone().unwrap(), base, pack.len() as u64, "rawfile").unwrap();
        // HarmonyOS's HAP descriptor is the one shared: Windows' positional read moves a position, and no Windows
        // caller shares one
        #[cfg(unix)]
        assert_eq!(hap_fd.stream_position().unwrap(), 3);
        let (f, r) = src.open_region("engine/a.data").unwrap();
        let mut got = vec![0u8; r.length as usize];
        read_exact_at(&f, &mut got, r.offset).unwrap();
        assert_eq!(got, b"abcdef");
        assert!(DataSource::open_within(File::open(&p).unwrap(), base, hap.len() as u64, "rawfile").is_err());
        // a file the pack lacks, lent from the HAP's header; the pack's own still read from the pack
        let lent = src.lend("engine/b.data", File::open(&p).unwrap(), 2, 6).unwrap().try_clone().unwrap();
        let (f, r) = lent.open_region("engine/b.data").unwrap();
        let mut got = vec![0u8; r.length as usize];
        read_exact_at(&f, &mut got, r.offset).unwrap();
        assert_eq!(got, b"header");
        let (f, r) = lent.open_region("engine/a.data").unwrap();
        let mut got = vec![0u8; r.length as usize];
        read_exact_at(&f, &mut got, r.offset).unwrap();
        assert_eq!(got, b"abcdef");
        assert!(lent.open_region("engine/c.data").is_err());
        // a file the pack has: the pack's, not the lent one
        let both = lent.lend("engine/a.data", File::open(&p).unwrap(), 2, 6).unwrap();
        let (f, r) = both.open_region("engine/a.data").unwrap();
        let mut got = vec![0u8; r.length as usize];
        read_exact_at(&f, &mut got, r.offset).unwrap();
        assert_eq!(got, b"abcdef");
        assert_eq!(both.find("engine/a.data").unwrap().length, 6);
        assert_ne!(both.find("engine/a.data").unwrap().file, Path::new("lent/engine/a.data"));
        // a region running past the file's end is refused, as open_within's own is
        let src = DataSource::open_within(File::open(&p).unwrap(), base, pack.len() as u64, "rawfile").unwrap();
        let past = src.lend("engine/b.data", File::open(&p).unwrap(), hap.len() as u64 - 2, 6);
        assert!(past.is_err_and(|e| e.to_string().contains("past the file's end")));
    }

    #[test]
    fn a_compressed_entry_or_a_file_not_a_zip_is_refused() {
        let d = scratch("bad");
        let p = d.join("t.youmopack");
        let mut z = stored_zip(&[("x", b"123")]);
        // the directory entry's method set to deflate
        let central = z.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        z[central + 10] = 8;
        std::fs::write(&p, &z).unwrap();
        assert!(DataSource::open(&p).unwrap_err().to_string().contains("compressed"));
        std::fs::write(&p, b"just some text, longer than an end record").unwrap();
        assert!(DataSource::open(&p).unwrap_err().to_string().contains("no end record"));
    }

    #[test]
    fn a_directory_and_an_absolute_path_give_whole_files() {
        let d = scratch("dir");
        std::fs::create_dir_all(d.join("engine")).unwrap();
        std::fs::write(d.join("engine/p.data"), b"xyz").unwrap();
        let src = DataSource::open(&d).unwrap();
        assert_eq!(src.find("engine/p.data").unwrap(), Region { file: d.join("engine/p.data"), offset: 0, length: 3 });
        let abs = d.join("engine/p.data");
        assert_eq!(src.find(abs.to_str().unwrap()).unwrap().length, 3);
        assert!(src.find("engine/../engine/p.data").is_err() && src.find("engine//p.data").is_err());
    }
}
