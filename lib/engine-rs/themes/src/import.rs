//! A picked file opened as a theme into a staging directory, checked whole before it is taken (Kotlin
//! `ThemeFilesManager.openTheme`, `openSkin`, `ThemePackFiles.check`).

use crate::layouts::{self, Layouts, MAX_USER_LAYOUTS, Made};
use crate::store::{self, WITH_LAYOUTS};
use crate::{APP_VERSION, BUILT_IN, Codec, names, said, skins};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use youmo_backup::{
    Checked, Checks, PACK_LAYOUTS, PACKS, THEME_BYTES, THEME_FILE_BYTES, THEME_FILES, THEME_XML, THEME_XML_BYTES,
    ThemeFault, listed, theme_id,
};
use youmo_scene::engine::bar_look::over;
use youmo_scene::layout::pack_layouts;
use youmo_scene::skin::look::SkinNote;
use youmo_scene::skin::{Reason, SkinError, converter, layout_writer, limits};
use youmo_scene::theme::sound_key::SoundKey;
use youmo_scene::theme::values::{Fill, Value};
use youmo_scene::theme::{Theme, animated_webp, pack_check};
use youmo_zip::{ZipError, ZipStream};

/// Why a file is not imported; [said::refused] has Android's sentence for it.
#[derive(Debug)]
pub enum Refused {
    Io(io::Error),
    /// neither a theme nor a skin by its name
    Name,
    Skin(SkinError),
    NotZip,
    Entries(u64),
    FileSize(u64),
    TotalSize(u64),
    /// a directory other than `layouts/`
    Folder(String),
    /// theme.xml not at the top
    XmlInFolder,
    XmlSize(u64),
    /// not a layout, in `layouts/`
    Layout(String),
    LayoutSize(u64),
    Theme(ThemeFault),
    /// one the system does not open
    Font(String),
    /// a name no theme may have here
    ThemeName(String),
    /// a built-in's name, or one a setting would read as another's
    NameTaken,
    TooMany(usize),
}

impl Refused {
    /// For the log, what [said::refused] keeps from the user: the reason a skin is refused for, and its detail, which
    /// may hold names of the user's.
    pub fn logged(&self) -> Option<(&'static str, &str)> {
        match self {
            Refused::Skin(e) => Some((e.reason.name(), &e.detail)),
            _ => None,
        }
    }
}

impl From<io::Error> for Refused {
    fn from(e: io::Error) -> Self {
        Refused::Io(e)
    }
}

impl From<ThemeFault> for Refused {
    fn from(f: ThemeFault) -> Self {
        match f {
            ThemeFault::Io(e) => Refused::Io(e),
            f => Refused::Theme(f),
        }
    }
}

/// What an import is told of the platform's.
#[derive(Clone, Copy, Debug, Default)]
pub struct Import<'a> {
    /// the user's layouts, where the platform keeps some: the theme's boards may become ones ([store::place])
    pub layouts: Option<&'a Layouts>,
    /// one of the app's own packs, which has a built-in's name
    pub built_in: bool,
}

/// A theme checked, in `dir`, not yet one of the user's: to be placed, or given up.
#[derive(Clone, Debug)]
pub struct Opened {
    pub dir: PathBuf,
    pub id: String,
    pub name: String,
    pub light: bool,
    pub dark: bool,
    /// author, version, licence and format, a line each
    pub info: String,
    pub preview: Option<String>,
    /// the user has one of this name
    pub replaces: bool,
    pub picture: bool,
    /// one that is to move is past the limits, or does not read
    pub drawn_still: bool,
    pub sounds: Vec<SoundKey>,
    /// single keys have their own
    pub key_sounds: bool,
    pub pet: bool,
    pub effects: bool,
    /// the names of its boards' files
    pub layouts: Vec<String>,
    /// with [Import::layouts]: the boards that may be the user's layouts, the names of those that may not, and how many
    /// have no room there
    pub made: Vec<Made>,
    pub not_made: Vec<String>,
    pub no_room: usize,
    /// the boards drawn as they are while the theme is in use, how many of their actions type a text written there, and
    /// how much they write of what is the app's to say
    pub used: Vec<String>,
    pub commits: usize,
    pub ignored: usize,
    pub warnings: Vec<String>,
    /// the versions (dark?) whose keys are hard to read
    pub low_contrast: Vec<bool>,
    /// those hard to read where the picture is not shown
    pub low_unpictured: Vec<bool>,
    /// of a skin: what did not carry over, each with its arguments
    pub notes: Option<Vec<(SkinNote, Vec<String>)>>,
}

/// The file at `file`, named `file_name` by who gave it, unpacked beside `themes`' own and checked. On a thread with the
/// stack for it, which `codec` is called on.
pub fn open(
    file: &Path,
    file_name: &str,
    themes: &Path,
    how: Import,
    codec: &(dyn Codec + Sync),
) -> Result<Opened, Refused> {
    std::thread::scope(|s| {
        // the readers go as deep as a file nests, up to their limits: more than a dispatch queue's half megabyte
        let run = std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn_scoped(s, || open_here(file, file_name, themes, how, codec))?;
        run.join().unwrap_or_else(|_| Err(Refused::Skin(SkinError::new(Reason::Broken))))
    })
}

/// [open] on the caller's thread, for callbacks that may be called on no other.
pub fn open_here(
    file: &Path,
    file_name: &str,
    themes: &Path,
    how: Import,
    codec: &dyn Codec,
) -> Result<Opened, Refused> {
    // what its name alone refuses is not read
    if !names::is_theme(file_name) {
        if !names::is_skin(file_name) {
            return Err(Refused::Name);
        }
        if let Some(f) = converter::unsupported(file_name, &[]) {
            return Err(Refused::Skin(SkinError::with(Reason::Unsupported, f)));
        }
    }
    let dir = Staged { dir: store::staging(themes)?, keep: false };
    let opened = opened(file, file_name, themes, &dir.dir, how, codec);
    let opened = if names::is_theme(file_name) { opened? } else { opened.map_err(of_skin)? };
    Ok(dir.kept(opened))
}

// what a theme is refused for says nothing to one who gave a skin
fn of_skin(r: Refused) -> Refused {
    use Refused::*;
    match r {
        Theme(_) | XmlSize(_) | FileSize(_) | TotalSize(_) | Entries(_) | Layout(_) | LayoutSize(_) | Font(_)
        | ThemeName(_) => Skin(SkinError::with(Reason::Unusable, said::refused(&r, ""))),
        _ => r,
    }
}

// gone with a refusal or a panic
struct Staged {
    dir: PathBuf,
    keep: bool,
}

impl Staged {
    fn kept(mut self, o: Opened) -> Opened {
        self.keep = true;
        o
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        if !self.keep {
            _ = fs::remove_dir_all(&self.dir);
        }
    }
}

fn opened(
    file: &Path,
    file_name: &str,
    themes: &Path,
    staged: &Path,
    how: Import,
    codec: &dyn Codec,
) -> Result<Opened, Refused> {
    let notes = if names::is_theme(file_name) {
        unpack(file, staged)?;
        None
    } else {
        Some(convert(file, file_name, staged, how.layouts.is_some(), codec)?)
    };
    let mut files = BTreeMap::new();
    for f in fs::read_dir(staged)? {
        let f = f?;
        let n = f.file_name().to_string_lossy().into_owned();
        if f.file_type()?.is_file() && n != WITH_LAYOUTS {
            files.insert(n, f.metadata()?.len());
        }
    }
    let layouts = store::layout_files(staged)?;
    for l in &layouts {
        files.insert(format!("{PACK_LAYOUTS}{l}"), fs::metadata(staged.join(PACK_LAYOUTS).join(l))?.len());
    }
    if files.get(THEME_XML).is_some_and(|l| *l > THEME_XML_BYTES) {
        return Err(Refused::XmlSize(THEME_XML_BYTES));
    }
    if let Some(l) = layouts.iter().find(|l| !l.ends_with(".xml")) {
        return Err(Refused::Layout(l.clone()));
    }
    let most = pack_layouts::MAX_BYTES as u64;
    if files.iter().any(|(n, l)| n.starts_with(PACK_LAYOUTS) && *l > most) {
        return Err(Refused::LayoutSize(most));
    }
    let checks = Checks::new(APP_VERSION);
    let Checked { theme, warnings } = checks.theme(staged, &mut files)?;
    // what the theme does not name is not kept
    for f in fs::read_dir(staged)? {
        let f = f?;
        let n = f.file_name();
        if f.file_type()?.is_file() && n != WITH_LAYOUTS && !files.contains_key(n.to_string_lossy().as_ref()) {
            fs::remove_file(f.path())?;
        }
    }
    let name = theme.name.clone();
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(Refused::ThemeName(name));
    }
    if !how.built_in && (!listed(&name) || taken(&name)) {
        return Err(Refused::NameTaken);
    }
    let id = theme_id(&name);
    if !how.built_in && store::full(themes, &id)? {
        return Err(Refused::TooMany(PACKS));
    }
    let named = store::names_of(&theme);
    let no_image = |f: &&String| codec.image_size(&staged.join(f)).is_none_or(|(w, h)| w == 0 || h == 0);
    if let Some(f) = named.images.iter().find(no_image) {
        return Err(Refused::Theme(ThemeFault::Image(f.clone())));
    }
    if let Some(f) = named.fonts.iter().find(|f| !codec.font_reads(&staged.join(f))) {
        return Err(Refused::Font(f.clone()));
    }

    let (made, mut not_made) = match how.layouts {
        Some(l) => layouts::made(staged, &theme, l, checks.sources())?,
        None => Default::default(),
    };
    let of: Vec<&str> = made.iter().map(|m| m.board.as_str()).collect();
    let drawn = layouts::drawn(staged, &of)?;
    not_made.extend(drawn.refused);
    let there = how.layouts.map_or(0, |l| l.texts.len()) + made.iter().filter(|m| !m.replaces).count();
    let pictures = [&theme.picture, &theme.dark_picture];
    let sounds = theme.sounds();
    Ok(Opened {
        dir: staged.into(),
        replaces: themes.join(&id).is_dir(),
        id,
        light: theme.variants.0,
        dark: theme.variants.1,
        info: said::info(&theme),
        preview: theme.meta.as_ref().and_then(|m| m.preview.clone()),
        picture: pictures.iter().any(|p| p.is_some()),
        drawn_still: pictures.into_iter().flatten().any(|p| p.animated && !plays(&staged.join(&p.src))),
        sounds: SoundKey::ALL.into_iter().filter(|k| sounds.iter().any(|(s, _)| s == k)).collect(),
        key_sounds: !theme.key_sounds.is_empty(),
        pet: theme.pet.is_some(),
        effects: !pack_check::files(&theme).effects.is_empty(),
        layouts,
        no_room: if made.is_empty() { 0 } else { there.saturating_sub(MAX_USER_LAYOUTS) },
        made,
        not_made,
        used: drawn.used,
        commits: drawn.commits,
        ignored: drawn.ignored,
        warnings,
        low_contrast: pack_check::low_contrast(&theme),
        low_unpictured: low_unpictured(&theme),
        notes,
        name,
    })
}

fn plays(file: &Path) -> bool {
    File::open(file).is_ok_and(|mut f| animated_webp::plays(&mut f).is_some())
}

/// The versions with a picture whose keys, see-through over the colours left without it, are hard to read.
fn low_unpictured(theme: &Theme) -> Vec<bool> {
    let low = |dark: bool| {
        let t = theme.variant(dark);
        let color = |n: &str| t.colors.iter().find(|(k, _)| k == n).map(|(_, c)| *c);
        let (Some(text), Some(key), Some(mut ground)) = (color("keyText"), color("key"), color("background")) else {
            return false;
        };
        let fills = t.styles.iter().filter(|s| s.selectors.iter().any(|s| s.widget == "keyboard"));
        for v in fills.flat_map(|s| &s.values) {
            if let (_, Value::OfFill(Fill::Picture { over: Some(c), .. })) = v {
                ground = over(t.color(c), ground);
            }
        }
        pack_check::contrast_ratio(text.0, over(key, ground).0) < pack_check::MIN_CONTRAST
    };
    let pictured = |dark: bool| theme.picture.is_some() || (dark && theme.dark_picture.is_some());
    [false, true].into_iter().filter(|&d| theme.has_variant(d) && pictured(d) && low(d)).collect()
}

fn unpack(file: &Path, to: &Path) -> Result<(), Refused> {
    let zip = |e| match e {
        ZipError::Io(e) if e.kind() != io::ErrorKind::UnexpectedEof => Refused::Io(e),
        _ => Refused::NotZip,
    };
    let mut z = ZipStream::new(BufReader::new(File::open(file)?));
    let (mut count, mut total) = (0, 0u64);
    let (mut deeper, mut here, mut foreign) = (false, false, None);
    let mut buf = vec![0; 64 << 10];
    while let Some(h) = z.next_entry().map_err(zip)? {
        count += 1;
        if count > THEME_FILES {
            return Err(Refused::Entries(THEME_FILES));
        }
        let name = names::inside(&h.name).ok_or(Refused::NotZip)?;
        let parts: Vec<&str> = name.trim_end_matches('/').split('/').collect();
        let mac = parts[0] == "__MACOSX" || parts.last().is_some_and(|p| p.starts_with('.'));
        let folder = h.is_dir() || parts.len() > 1;
        deeper |= !mac && parts.len() > 1 && parts.last() == Some(&THEME_XML);
        if !mac && folder && (format!("{}/", parts[0]) != PACK_LAYOUTS || parts.len() > 2) {
            foreign.get_or_insert(parts[0].to_string());
        }
        let mut out = None;
        if !mac && !h.is_dir() && foreign.is_none() {
            let at = to.join(&name);
            fs::create_dir_all(at.parent().unwrap_or(to))?;
            // never over one it already gave: the first of a name, where Android's storage may fold their case
            out = Some(File::create_new(at).map_err(|e| match e.kind() {
                io::ErrorKind::AlreadyExists => Refused::NotZip,
                _ => Refused::Io(e),
            })?);
        }
        here |= !mac && name == THEME_XML;
        let mut size = 0u64;
        loop {
            let n = z.read(&mut buf).map_err(zip)?;
            if n == 0 {
                break;
            }
            size += n as u64;
            total += n as u64;
            if size > THEME_FILE_BYTES {
                return Err(Refused::FileSize(THEME_FILE_BYTES));
            }
            if total > THEME_BYTES {
                return Err(Refused::TotalSize(THEME_BYTES));
            }
            if let Some(f) = &mut out {
                f.write_all(&buf[..n])?;
            }
        }
    }
    match foreign {
        _ if deeper && !here => Err(Refused::XmlInFolder),
        _ if count == 0 => Err(Refused::NotZip),
        Some(f) => Err(Refused::Folder(f)),
        None => Ok(()),
    }
}

fn taken(name: &str) -> bool {
    BUILT_IN.iter().any(|b| b.name == name || b.id == name)
}

fn convert(
    file: &Path,
    file_name: &str,
    to: &Path,
    boards: bool,
    codec: &dyn Codec,
) -> Result<Vec<(SkinNote, Vec<String>)>, Refused> {
    let mut bytes = Vec::new();
    File::open(file)?.take(limits::MAX_ARCHIVE_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    let until = Instant::now() + skins::MOST;
    let mut c = skins::convert(&bytes, file_name, codec, until, to).map_err(Refused::Skin)?;
    drop(bytes);
    // its name is in the file, out of the user's reach
    if !listed(&c.name) || taken(&c.name) {
        c = c.told_apart();
    }
    fs::write(to.join(THEME_XML), &c.theme_xml)?;
    for f in c.files {
        let name = f.name().to_string();
        let name = name.as_str();
        if name.contains('/') || name.starts_with('.') || name == THEME_XML {
            return Err(Refused::Skin(SkinError::with(Reason::Broken, name)));
        }
        if Instant::now() > until || codec.let_go() {
            return Err(Refused::Skin(SkinError::with(Reason::Broken, "timed out")));
        }
        File::create_new(to.join(name))?.write_all(&skins::bytes_of(f))?;
    }
    let mut notes = c.notes.0;
    if boards {
        let boards = c.layouts.iter().filter(|(id, _)| layout_writer::IDS.contains(&id.as_str()));
        for (id, text) in boards {
            fs::create_dir_all(to.join(PACK_LAYOUTS))?;
            fs::write(to.join(WITH_LAYOUTS), &c.theme_xml_with_layouts)?;
            fs::write(to.join(PACK_LAYOUTS).join(format!("{id}.xml")), text)?;
        }
        return Ok(notes);
    }
    // only the skin's look is taken
    if !c.layouts.is_empty() && !notes.iter().any(|(n, _)| *n == SkinNote::Layout) {
        notes.retain(|(n, _)| !matches!(n, SkinNote::LayoutSome | SkinNote::LayoutExtra | SkinNote::LayoutLacks));
        notes.insert(0, (SkinNote::Layout, Vec::new()));
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skins_unusable_theme_is_told_to_the_log() {
        let r = of_skin(Refused::Font("a.ttf".into()));
        assert!(!said::refused(&r, "x.bds").contains("a.ttf"));
        assert!(r.logged().is_some_and(|(why, detail)| why == "UNUSABLE" && detail.contains("a.ttf")));
        assert_eq!(Refused::Skin(SkinError::new(Reason::NotZip)).logged(), Some(("NOT_ZIP", "")));
        assert_eq!(Refused::NotZip.logged(), None);
    }
}
