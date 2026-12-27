//! `SkinConverter.kt`: another input method's skin made a theme 4.0 pack: the skin's files, unpacked in memory by the
//! platform, to `theme.xml` and its files, which the import then checks as any pack's.

use super::files::{Entries, SkinFiles, SkinPlatform};
use super::look::{Reason, SkinError, SkinSource, format, limits};
use super::theme::{SkinConversion, SkinTheme};
use super::{baidu, baidu_bda, floris, sogou, sogou_container, sogou_diy, trime, xunfei, xunfei_own};
use crate::scene_text::cmp16;
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

type R<T> = Result<T, SkinError>;
type Accepts = fn(&[&str]) -> bool;
type Reader = for<'f> fn(&'f SkinFiles<'f>) -> R<Box<dyn SkinSource + 'f>>;

/// The formats read, the first that takes a skin's file names reading it. A new format is one more line.
pub const READERS: [(Accepts, Reader); 8] = [
    (sogou::accepts, |f| Ok(Box::new(sogou::SogouSkin::new(f)?))),
    (sogou_diy::accepts, |f| Ok(Box::new(sogou_diy::SogouDiySkin::new(f)?))),
    (baidu::accepts, |f| Ok(Box::new(baidu::BaiduSkin::new(f)?))),
    (baidu_bda::accepts, |f| Ok(Box::new(baidu_bda::BaiduBdaSkin::new(f)?))),
    (floris::accepts, |f| Ok(Box::new(floris::FlorisSkin::new(f)?))),
    (trime::accepts, |f| Ok(Box::new(trime::TrimeSkin::new(f)?))),
    (xunfei::accepts, |f| Ok(Box::new(xunfei::XunfeiSkin::new(f)?))),
    (xunfei_own::accepts, |f| Ok(Box::new(xunfei_own::XunfeiOwnSkin::new(f)?))),
];

fn read_by(names: &[&str]) -> Option<Reader> {
    READERS.iter().find(|(accepts, _)| accepts(names)).map(|(_, r)| *r)
}

/// [entries] (a skin's files by name, `/`-separated, none leading out of it) as a theme named as the skin is, or as
/// [file_name] (the file's own name, its extension too) where it has no name: [convert_opened] of [open].
pub fn convert(entries: &Entries, platform: &dyn SkinPlatform, file_name: &str) -> R<SkinConversion> {
    // the door a skin comes in by: no panic past it, whatever a later change to [open] lets through
    guarded(|| convert_opened(&open(entries, platform)?, platform, file_name))
}

/// [entries] as a reader takes them: without macOS's files, a Sogou container (the one file, or the one `.ssf`) opened in
/// its place, and the [folder] a skin is in taken for the whole (a repository's), else the one they are all in.
pub fn open(entries: &Entries, platform: &dyn SkinPlatform) -> R<Entries> {
    let own = without_mac_files(entries);
    let opened = match container(&own) {
        // the files, the container too, are held while it is open: what they take is not left for it
        Some(b) => {
            let held: i64 = own.iter().map(|(_, b)| b.len() as i64).sum();
            without_mac_files(&sogou_container::open(b, platform, limits::MAX_TOTAL_BYTES - held)?)
        }
        None => own,
    };
    let names: Vec<&str> = opened.names().collect();
    let at = folder(&names);
    Ok(match at.as_deref() {
        Some("") => opened,
        Some(at) => opened.renamed(|n| n.strip_prefix(at)),
        None if read_by(&names).is_some() => opened,
        None => unwrapped(&opened),
    })
}

const MAX_DEPTH: usize = 4;

// a YAML that is only perhaps a theme's is not enough
fn is_skin(names: &[&str]) -> bool {
    READERS.iter().any(|(accepts, _)| {
        accepts(names) && (!std::ptr::fn_addr_eq(*accepts, trime::accepts as Accepts) || trime::is_theme(names))
    })
}

/// The folder of [names] (`""` or ending in `/`) a skin is in: the nearest the top, then by name. A YAML that is only
/// perhaps a theme's makes none. None: in none of them.
pub fn folder(names: &[&str]) -> Option<String> {
    if is_skin(names) {
        return Some(String::new());
    }
    let mut inside: HashMap<&str, Vec<&str>> = HashMap::new();
    for n in names {
        for (at, _) in n.match_indices('/').take(MAX_DEPTH) {
            inside.entry(&n[..=at]).or_default().push(&n[at + 1..]);
        }
    }
    let depth = |p: &str| p.matches('/').count();
    let skins = inside.iter().filter(|(_, names)| is_skin(names)).map(|(p, _)| *p);
    skins.min_by(|a, b| depth(a).cmp(&depth(b)).then_with(|| cmp16(a, b))).map(str::to_string)
}

/// [entries] as [open] gave them (not opened again: a folder is taken off once), converted.
pub fn convert_opened(entries: &Entries, platform: &dyn SkinPlatform, file_name: &str) -> R<SkinConversion> {
    let names: Vec<&str> = entries.names().collect();
    if let Some(f) = unsupported(file_name, &names) {
        return Err(SkinError::with(Reason::Unsupported, f));
    }
    let files = SkinFiles::new(entries, platform);
    // a computer skin said so only where no reader takes it (a skin of another format may hold a skin.ini)
    let Some(reader) = read_by(&names) else {
        return Err(SkinError::new(if is_computer_skin(&names) { Reason::SogouPc } else { Reason::Unknown }));
    };
    let converted = guarded(|| {
        let source = reader(&files)?;
        let decode = |b: &[u8]| files.decode(Some(b));
        SkinTheme::new(source.as_ref(), &decode, file_name, platform).write()
    });
    // whatever came of a look without the pictures it asked for
    if files.too_big() { Err(SkinError::new(Reason::UnpackedTooBig)) } else { converted }
}

/// Whether [names], which no reader takes, are a Sogou computer skin's (`skin.ini`): said so, not just unknown.
pub fn is_computer_skin(names: &[&str]) -> bool {
    names.iter().any(|n| leaf(n).to_lowercase() == "skin.ini")
}

// Rboard's packs: each theme a `<name>.zip` beside its `<name>` picture at the top; a skin's own pictures may be zipped too
fn rboard(names: &[&str]) -> bool {
    names.iter().any(|n| !n.contains('/') && n.strip_suffix(".zip").is_some_and(|b| names.contains(&b)))
        && read_by(names).is_none()
}

// a 仓 skin's sources, which a Trime theme's repository may keep in `jsonnet/` too
fn cang(names: &[&str]) -> bool {
    names.iter().any(|n| n.starts_with("jsonnet/") || n.contains("/jsonnet/")) && !super::trime::is_theme(names)
}

pub(super) fn leaf(n: &str) -> &str {
    n.rsplit('/').next().unwrap_or(n)
}

/// The format of a skin told apart and not converted, by [file_name], the one file's name in it and [names] only;
/// checked before the readers, as some of these hold files a reader would take (a 仓 skin's YAML).
pub fn unsupported(file_name: &str, names: &[&str]) -> Option<&'static str> {
    let single = if names.len() == 1 { Some(names[0]) } else { None };
    let ext: Vec<String> = std::iter::once(file_name)
        .chain(single)
        .map(|n| {
            let l = leaf(n);
            l.rfind('.').map_or(String::new(), |i| l[i + 1..].to_lowercase())
        })
        .collect();
    let has_ext = |e: &str| ext.iter().any(|x| x == e);
    let leaves: Vec<&str> = names.iter().map(|n| leaf(n)).collect();
    let has = |test: &dyn Fn(&str) -> bool| names.iter().any(|n| test(n));
    if has_ext("sxi") || (leaves.contains(&"skin.json") && has(&|n| n.ends_with("/res/skin.proto"))) {
        Some(format::SHOUXIN)
    } else if leaves.contains(&"metadata.json")
        && has(&|n| leaf(n).starts_with("style_sheet") && leaf(n).ends_with(".css"))
        || has_ext("pack")
        || rboard(names)
    {
        Some(format::GBOARD)
    } else if has_ext("cskin") || has_ext("hskin") || cang(names) {
        Some(format::CANG)
    } else if has_ext("apk") || (names.contains(&"AndroidManifest.xml") && names.contains(&"resources.arsc")) {
        Some(format::APK)
    } else {
        None
    }
}

// the one file, or the one `.ssf` among them, where it is a Sogou container
fn container(entries: &Entries) -> Option<&[u8]> {
    let one = entries.single().or_else(|| {
        let mut ssf = entries.iter().filter(|(n, _)| n.to_lowercase().ends_with(".ssf"));
        match (ssf.next(), ssf.next()) {
            (Some(x), None) => Some(x),
            _ => None,
        }
    });
    one.map(|(_, b)| b).filter(|b| sogou_container::is_container(b))
}

/// [entries] without what macOS's Finder adds to a ZIP it makes (`__MACOSX/`, `._name`): no file of the skin's.
pub fn without_mac_files(entries: &Entries) -> Entries {
    entries.renamed(|n| (!n.starts_with("__MACOSX/") && !leaf(n).starts_with("._")).then_some(n))
}

/// [entries] with the one folder they are all in taken off their names (a download of a theme's repository); else as they are.
pub fn unwrapped(entries: &Entries) -> Entries {
    let mut top: Vec<&str> = Vec::new();
    for n in entries.names() {
        let t = n.find('/').map_or("", |i| &n[..i]);
        if !top.contains(&t) {
            top.push(t);
        }
    }
    let folder = match top.as_slice() {
        [f] if !f.is_empty() => *f,
        _ => return entries.clone(),
    };
    let prefix = format!("{folder}/");
    entries.renamed(|n| n.strip_prefix(&prefix).filter(|n| !n.is_empty()))
}

// a skin's numbers past what the readers hold them to (Kotlin's runtime exceptions): no skin, not a crash of the import
fn guarded<T>(block: impl FnOnce() -> R<T>) -> R<T> {
    match catch_unwind(AssertUnwindSafe(block)) {
        Ok(r) => r,
        Err(p) => {
            let why = p
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            Err(SkinError::with(Reason::Broken, why))
        }
    }
}
