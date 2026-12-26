//! Kotlin `PackLayouts`: a theme pack's layouts, read as the app reads them and made the user's own.
use super::check::{self, AppKeys, Finding, Report, Sources};
use super::key_data::{self, KeyDataResult, Mode};
use super::model::*;
use super::reader;
use super::writer;
use crate::built_in;
use crate::keys::key_defaults::NodeFacts;
use crate::kt::{OMap, len16, oget, oput, trim};
use crate::theme::blank_keys::Board;
use crate::theme::model::Meta;
use crate::theme::reader::newer;
use std::collections::HashSet;
use std::fmt::{Debug, Write};

const BOM: char = '\u{FEFF}';

pub const FRAGMENTS: [&str; 1] = ["grouped-bottom"];

/// A board the user picks among their own layouts (`key_data::LISTED`) is not stood for: its file becomes a user layout.
pub fn replaces(id: &str) -> bool {
    (key_data::built_in_boards().iter().any(|(b, _)| b == id) && !key_data::LISTED.contains(&id))
        || FRAGMENTS.contains(&id)
}

/// A layout file's most bytes.
pub const MAX_BYTES: usize = 128 * 1024;

// what a board in the app's place may hold, its fragment's rows counted at each include: a theme is a stranger's, and iOS
// ends a keyboard at 60 to 70 MB
/// A board's or a fragment's most bytes; the app's longest has 5613 (zhuyin).
pub const MAX_BOARD_BYTES: usize = 64 * 1024;
/// The most `<` of a board or a fragment, counted before it is read, which takes 40 times its text: what
/// [MAX_BOARD_CELLS] written with closing tags have, twice over.
const MAX_BOARD_TAGS: usize = 2000;
/// The most keys, gaps, places and variants; the app's have 53 at most (zhuyin).
pub const MAX_BOARD_CELLS: usize = 500;
/// The most of [size] with each key's defaults written out and each `when=` of an include met with its rows'; the app's
/// come to 70,000 at most.
pub const MAX_BOARD_SIZE: usize = 512 * 1024;

/// Any other is not the pack's: the app's own is drawn in its place.
pub fn readable(files: &OMap<String, String>, has: impl Fn(&str) -> bool) -> OMap<String, String> {
    files
        .iter()
        .filter(|(id, text)| has(id) && text.len() <= MAX_BYTES)
        .map(|(id, text)| (id.clone(), aliased(id, text.strip_prefix(BOM).unwrap_or(text))))
        .collect()
}

// Java regex's \s, ASCII only
fn java_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}

/// A pack's 乱序17 made before its keys had their own lists names them as the full keyboard's: read as 乱序17's, or the
/// app's would not match. Kotlin's `(shortcut\s*=\s*["'])full/`.
pub fn aliased(id: &str, text: &str) -> String {
    if id != "luan17" {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("shortcut") {
        let after = &rest[i + "shortcut".len()..];
        let eq = after.trim_start_matches(java_space);
        let quoted = eq.strip_prefix('=').map(|v| v.trim_start_matches(java_space));
        let head_len = match quoted {
            Some(v) if (v.starts_with('"') || v.starts_with('\'')) && v[1..].starts_with("full/") => {
                Some(rest.len() - v.len() + 1)
            }
            _ => None,
        };
        match head_len {
            Some(n) => {
                out += &rest[..n];
                out += "luan17/";
                rest = &rest[n + "full/".len()..];
            }
            None => {
                out += &rest[..i + "shortcut".len()];
                rest = after;
            }
        }
    }
    out + rest
}

/// `typable`: as typable as the app's, for one drawn in its place; else only whether it is the app's board.
pub fn judge(
    id: &str,
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    app: Option<&Layout>,
    app_fragments: &OMap<String, Fragment>,
    typable: bool,
) -> Option<String> {
    if layout.id != id {
        return Some(format!("its id is {}", layout.id));
    }
    let Some(app) = app else { return Some(format!("the app's {id} does not read")) };
    if layout.family != app.family {
        return Some(format!("its family is {}, the app's {}", layout.family, app.family));
    }
    if !typable {
        return None;
    }
    // as many letters as the app's: 乱序17's 17 keys need no other nine
    if layout.family == "letters" {
        let app_lacking = check::letters_lacking(app, app_fragments);
        let lacking: Vec<String> = check::letters_lacking(layout, fragments)
            .chars()
            .filter(|c| !app_lacking.contains(*c))
            .map(String::from)
            .collect();
        if !lacking.is_empty() {
            return Some(format!("it has no key [{}]", lacking.join(", ")));
        }
    }
    check::kept(layout, fragments, app, app_fragments, true)
}

/// `own` must hold only [readable] files: any other would be asked here and not drawn there.
pub fn drawn(app: &[Board], own: &OMap<String, String>, app_text: impl Fn(&str) -> Option<String>) -> Vec<Board> {
    app.iter()
        .map(|a| oget(own, a.id.as_str()).and_then(|t| pack_board(a, t, own, &app_text)).unwrap_or_else(|| a.clone()))
        .collect()
}

/// The pack's board drawn in place of `app`'s; None where the app's is.
pub fn pack_board(
    app: &Board,
    text: &str,
    own: &OMap<String, String>,
    app_text: &dyn Fn(&str) -> Option<String>,
) -> Option<Board> {
    let (layout, fragments) = pack_read(text, own, app_text)?;
    pack_judged(app, layout, fragments)
}

type Read = (Layout, OMap<String, Fragment>);

fn pack_read(text: &str, own: &OMap<String, String>, app_text: &dyn Fn(&str) -> Option<String>) -> Option<Read> {
    let layout = reader::layout(text).or_null()?;
    let mut fragments: OMap<String, Fragment> = Vec::new();
    for src in include_srcs(&layout) {
        let t = oget(own, src.as_str()).cloned().or_else(|| app_text(&src))?;
        oput(&mut fragments, src, reader::fragment(&t).or_null()?);
    }
    Some((layout, fragments))
}

fn pack_judged(app: &Board, layout: Layout, fragments: OMap<String, Fragment>) -> Option<Board> {
    judge(&app.id, &layout, &fragments, Some(&app.layout), &app.fragments, true).is_none().then(|| Board {
        layout,
        fragments,
        id: app.id.clone(),
        base: None,
    })
}

/// How many cells and what size a board comes to; None past [MAX_BOARD_CELLS] or [MAX_BOARD_SIZE], counted no further.
pub fn cost(layout: &Layout, fragments: &OMap<String, Fragment>) -> Option<(usize, usize)> {
    let alternatives = |c: Option<&Condition>| c.map_or(1, |c| c.any_of.len());
    let (mut cells, mut all) = (0, 0);
    for part in &layout.parts {
        let (rows, when, defaults) = match part {
            Part::Row(r) => (std::slice::from_ref(r), None, 0),
            Part::Include(i) => {
                let f = oget(fragments, i.src.as_str())?;
                (&f.rows[..], i.condition.as_ref(), size(&f.defaults))
            }
        };
        for r in rows {
            let of = |c: &Cell| if let Cell::Key(k) = c { 1 + k.variants.len() } else { 1 };
            let own: usize = r.cells.iter().map(of).sum();
            cells += own;
            all += size(r)
                + (own + 1) * (size(&layout.defaults) + defaults + size(&r.defaults))
                + alternatives(when) * size(&r.condition)
                + alternatives(r.condition.as_ref()) * size(&when);
            if cells > MAX_BOARD_CELLS || all > MAX_BOARD_SIZE {
                return None;
            }
        }
    }
    Some((cells, all))
}

/// About the bytes [of] takes held in memory: as long as it is written out with its fields' names.
fn size(of: &impl Debug) -> usize {
    struct Count(usize);
    impl Write for Count {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0 += s.len();
            Ok(())
        }
    }
    let mut n = Count(0);
    _ = write!(n, "{of:?}");
    n.0
}

/// The app's own board [id], read.
pub fn app_board(id: &str) -> Option<Board> {
    let layout = reader::layout(built_in::layout(id)?).or_null()?;
    let mut all: OMap<String, Fragment> = Vec::new();
    for id in FRAGMENTS {
        all.push((id.to_string(), reader::fragment(built_in::layout(id)?).or_null()?));
    }
    let fragments = key_data::includes(&layout, &all);
    // its file may be of another's id: emoticon.xml is a board `emoji`
    Some(Board { id: id.into(), fragments, layout, base: None })
}

/// The pack's board [id] as it is drawn, what its keys do held or swiped the app's (主题只管外观); None where the app's
/// stands for it, as for one that would cost too much ([MAX_BOARD_BYTES], [cost]; Android draws that too). [own]: the
/// pack's [readable] files.
pub fn own_board(id: &str, own: &OMap<String, String>) -> Option<KeyDataResult> {
    let fits = |t: &str| t.len() <= MAX_BOARD_BYTES && t.matches('<').count() <= MAX_BOARD_TAGS;
    let light: OMap<String, String> = own.iter().filter(|(_, t)| fits(t)).cloned().collect();
    // one of the pack's too large is not the app's instead
    let app = |src: &str| oget(own, src).is_none().then(|| built_in::layout(src).map(Into::into)).flatten();
    let (layout, fragments) = pack_read(oget(&light, id)?, &light, &app)?;
    cost(&layout, &fragments)?;
    let b = pack_judged(&app_board(id)?, layout, fragments)?;
    Some(key_data::of(id, &b.layout, &b.fragments, Mode::Pack, None, None))
}

/// How many actions on a board, or in a fragment it includes, type a text written there.
pub fn commits(defaults: &KeyAttrs, rows: &[&Row]) -> usize {
    let typed = |does: &str| does.starts_with("commit:");
    let of = |a: &KeyAttrs| a.actions.iter().filter(|(_, does)| typed(does)).count();
    let key = |k: &Key| {
        of(&k.attrs)
            + k.variants.iter().map(|v| of(&v.attrs)).sum::<usize>()
            + k.menu.iter().filter(|m| typed(&m.action)).count()
            + k.popup.iter().flat_map(|p| &p.items).filter(|(_, c)| c.as_deref().is_some_and(typed)).count()
    };
    let row = |r: &&Row| {
        let keys = r.cells.iter().filter_map(|c| if let Cell::Key(k) = c { Some(key(k)) } else { None });
        of(&r.defaults) + keys.sum::<usize>()
    };
    of(defaults) + rows.iter().map(row).sum::<usize>()
}

fn include_srcs(layout: &Layout) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in &layout.parts {
        if let Part::Include(i) = p
            && !out.contains(&i.src)
        {
            out.push(i.src.clone());
        }
    }
    out
}

#[derive(Clone, Debug)]
pub enum Converted {
    Done {
        id: String,
        name: String,
        text: String,
        renames: OMap<String, String>,
        problems: Vec<Finding>,
        own: String,
        commits: Vec<String>,
        /// Lacking what 0.6.0 refused it for (`check::refused_by_060`): its user drew the app's, so it is not switched in for them.
        refused_by_060: bool,
    },
    Not(String),
}

/// A pack's file of a board the user picks among their own made one of those, shared by the import, upgrade, restore and
/// the layout maker; the same pack imported again gives the same id (an update). Renamed key names are returned so the
/// caller copies the settings under them. Made the user's own, it is judged as one they import: what it lacks of the
/// app's board is a warning, not a reason to leave it out. `new_id`: [id_of] where None.
pub fn convert(
    theme: &str,
    meta: Option<&Meta>,
    id: &str,
    text: &str,
    pack_fragments: &OMap<String, String>,
    sources: &Sources,
    app_version: &str,
    new_id: Option<&str>,
) -> Converted {
    let not = |why: &str| Converted::Not(why.to_string());
    if !key_data::LISTED.contains(&id) {
        return not("not a keyboard listed");
    }
    if text.len() > MAX_BYTES {
        return not("too big");
    }
    let Some(layout) = reader::layout(text.strip_prefix(BOM).unwrap_or(text)).or_null() else {
        return not("does not read");
    };
    if let Some(m) = layout.meta.as_ref().and_then(|m| m.min_app.as_ref())
        && newer(m, app_version)
    {
        return Converted::Not(format!("for a newer app ({m})"));
    }
    let new_id = new_id.map_or_else(|| id_of(theme, id), str::to_string);
    let mut own: OMap<String, Fragment> = Vec::new();
    let mut fragments: OMap<String, Fragment> = Vec::new();
    for src in include_srcs(&layout) {
        let packs = oget(pack_fragments, src.as_str()).filter(|_| FRAGMENTS.contains(&src.as_str()));
        let f = packs.and_then(|p| reader::fragment(p.strip_prefix(BOM).unwrap_or(p)).or_null());
        let does_not_read = Converted::Not(format!("its fragment {src} does not read"));
        if packs.is_some() && f.is_none() {
            return does_not_read;
        }
        if let Some(f) = &f {
            oput(&mut own, src.clone(), f.clone());
        }
        match f.or_else(|| sources.fragment(&src).cloned()) {
            Some(f) => oput(&mut fragments, src, f),
            None => return does_not_read,
        }
    }
    if let Some(why) = refused(id, &layout, &fragments, &own, sources) {
        return Converted::Not(why);
    }
    let app = AppKeys::new(sources, Some(id));
    let renamed = rename_keys(&layout.defaults, convert_rows(&layout.parts, &own), &new_id, sources, &|n| app.get(n));
    let name = name(theme, &layout.name, id);
    let made = |pads: Option<Vec<String>>| -> (String, Report) {
        let author = shown(meta.and_then(|m| m.author.as_deref()));
        let license = shown(meta.and_then(|m| m.license.as_deref()));
        let converted = Layout {
            id: new_id.clone(),
            name: name.clone(),
            family: layout.family.clone(),
            columns: layout.columns,
            on_split: layout.on_split,
            defaults: renamed.defaults.clone(),
            parts: renamed.parts.clone(),
            preview: layout.preview,
            popups: layout.popups,
            based_on: Some(id.to_string()),
            meta: (author.is_some() || license.is_some()).then_some(LayoutMeta {
                author,
                version: None,
                license,
                min_app: None,
                description: None,
            }),
            pads,
        };
        let out = writer::write(&converted);
        let report = check::check(&out, sources, app_version, None, false);
        (out, report)
    };
    // the pads written, lacking keys or not, as a user's own; 0.6.0's (none written) the one there is
    let pads = if layout.family != NUMBER || layout.pads.is_some() {
        layout.pads.clone()
    } else {
        Some(reader::PADS.iter().map(|p| p.to_string()).collect())
    };
    let (out, report) = made(pads);
    if let Some(e) = report.errors.first() {
        return Converted::Not(format!("made one that does not take: {e}"));
    }
    let refused_by_060 = report.warnings.iter().any(|w| check::refused_by_060(&layout.family, w));
    Converted::Done {
        id: new_id,
        name,
        text: out,
        renames: renamed.renames,
        problems: report.warnings,
        own: own_name(&layout.name, id),
        commits: report.commits,
        refused_by_060,
    }
}

pub fn id_of(theme: &str, id: &str) -> String {
    format!("t{}-{id}", hash(theme))
}

const NUMBER: &str = "number";

struct Renamed {
    defaults: KeyAttrs,
    parts: Vec<Part>,
    renames: OMap<String, String>,
}

struct Namer<'a> {
    new_id: &'a str,
    sources: &'a Sources,
    named: HashSet<String>,
    renames: OMap<String, String>,
    own_letters: OMap<(String, String), String>,
}

impl Namer<'_> {
    fn free(&mut self, base: &str) -> String {
        let mut name = format!("{}/{base}", self.new_id);
        let mut n = 2;
        while self.named.contains(&name) {
            let keep = MAX_KEY_ID.saturating_sub(1 + n.to_string().len());
            name = format!("{}/{}-{n}", self.new_id, crate::kt::take16(base, keep));
            n += 1;
        }
        self.named.insert(name.clone());
        name
    }

    fn renamed(&mut self, base: &str, name: Option<&String>) -> Option<String> {
        let name = name?;
        if check::name_problem(name, self.sources).is_none() {
            return Some(name.clone());
        }
        if let Some(r) = oget(&self.renames, name.as_str()) {
            return Some(r.clone());
        }
        let r = self.free(base);
        self.renames.push((name.clone(), r.clone()));
        Some(r)
    }

    fn lettered(
        &mut self,
        name: Option<&String>,
        letters: Option<&Letters>,
        app: &dyn Fn(&str) -> Option<NodeFacts>,
    ) -> Option<String> {
        let group = letters?.group();
        let name = name?;
        let theirs = app(name)?.letters?;
        if theirs == group {
            return None;
        }
        let k = (name.clone(), group.clone());
        if let Some(r) = oget(&self.own_letters, &k) {
            return Some(r.clone());
        }
        let az: String = group.chars().filter(char::is_ascii_lowercase).collect();
        let r = self.free(if az.is_empty() { "keys" } else { &az });
        if oget(&self.renames, name.as_str()).is_none() {
            self.renames.push((name.clone(), r.clone()));
        }
        self.own_letters.push((k, r.clone()));
        Some(r)
    }
}

fn rename_keys(
    defaults: &KeyAttrs,
    parts: Vec<Part>,
    new_id: &str,
    sources: &Sources,
    app: &dyn Fn(&str) -> Option<NodeFacts>,
) -> Renamed {
    let mut named: HashSet<String> = HashSet::new();
    for p in &parts {
        if let Part::Row(r) = p {
            for c in &r.cells {
                if let Cell::Key(k) = c {
                    named.extend(
                        std::iter::once(&k.attrs)
                            .chain(k.variants.iter().map(|v| &v.attrs))
                            .filter_map(|a| a.shortcut.clone()),
                    );
                }
            }
        }
    }
    named.extend(defaults.shortcut.clone());
    for p in &parts {
        if let Part::Row(r) = p {
            named.extend(r.defaults.shortcut.clone());
        }
    }
    let mut namer = Namer { new_id, sources, named, renames: Vec::new(), own_letters: Vec::new() };
    let mut row = 0;
    let mut out = Vec::new();
    for part in parts {
        let Part::Row(r) = part else {
            out.push(part);
            continue;
        };
        row += 1;
        let base = r.id.clone().unwrap_or_else(|| format!("row{row}"));
        let mut row_defaults = r.defaults.clone();
        row_defaults.shortcut = namer.renamed(&base, r.defaults.shortcut.as_ref());
        let mut cells = Vec::new();
        for c in &r.cells {
            let Cell::Key(k) = c else {
                cells.push(c.clone());
                continue;
            };
            let under = k.attrs.shortcut.as_ref().or(r.defaults.shortcut.as_ref()).or(defaults.shortcut.as_ref());
            let own = namer.lettered(under, k.letters.as_ref(), app);
            let mut key = k.clone();
            key.attrs.shortcut = match own {
                Some(o) => Some(o),
                None => namer.renamed(&k.id, k.attrs.shortcut.as_ref()),
            };
            for v in &mut key.variants {
                if let Some(s) = v.attrs.shortcut.clone() {
                    v.attrs.shortcut = match namer.lettered(Some(&s), k.letters.as_ref(), app) {
                        Some(o) => Some(o),
                        None => namer.renamed(&k.id, Some(&s)),
                    };
                }
            }
            cells.push(Cell::Key(key));
        }
        out.push(Part::Row(Row { defaults: row_defaults, cells, ..r }));
    }
    let mut d = defaults.clone();
    d.shortcut = namer.renamed(LAYOUT_DEFAULTS, defaults.shortcut.as_ref());
    Renamed { defaults: d, parts: out, renames: namer.renames }
}

const LAYOUT_DEFAULTS: &str = "keys";

/// The pack's own fragments' rows in place of their includes.
pub fn convert_rows(parts: &[Part], own: &OMap<String, Fragment>) -> Vec<Part> {
    let mut out = Vec::new();
    for part in parts {
        if let Part::Include(inc) = part
            && let Some(f) = oget(own, inc.src.as_str())
        {
            out.extend(f.rows.iter().map(|r| {
                Part::Row(Row {
                    condition: both(inc.condition.as_ref(), r.condition.as_ref()),
                    defaults: r.defaults.over(&f.defaults),
                    ..r.clone()
                })
            }));
        } else {
            out.push(part.clone());
        }
    }
    out
}

/// Two files of [MAX_BYTES] could make millions of alternatives before any size is checked.
pub const MAX_ALTERNATIVES: usize = 256;

fn refused(
    id: &str,
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    own: &OMap<String, Fragment>,
    sources: &Sources,
) -> Option<String> {
    if too_many_alternatives(&layout.parts, own) {
        return Some(format!("over {MAX_ALTERNATIVES} when= alternatives an include's and its rows' make"));
    }
    // what it lacks is told by LayoutCheck's lacks warnings, as for a layout the user made
    judge(id, layout, fragments, sources.layout(id), &Vec::new(), false)
}

fn too_many_alternatives(parts: &[Part], own: &OMap<String, Fragment>) -> bool {
    parts.iter().any(|part| {
        let Part::Include(inc) = part else { return false };
        let Some(f) = oget(own, inc.src.as_str()) else { return false };
        let Some(c) = &inc.condition else { return false };
        let n = c.any_of.len();
        f.rows.iter().any(|r| n * r.condition.as_ref().map_or(1, |c| c.any_of.len()) > MAX_ALTERNATIVES)
    })
}

const MAX_KEY_ID: usize = 32;

const MAX_META: usize = 64;

fn shown(text: Option<&str>) -> Option<String> {
    let plain = check::plain(text?);
    let t = clip(trim(&plain), MAX_META);
    (!t.chars().all(crate::kt::is_whitespace)).then(|| t.to_string())
}

fn name(theme: &str, own: &str, id: &str) -> String {
    let mine = own_name(own, id);
    let plain = check::plain(theme);
    let themes = trim(&plain);
    let room = check::MAX_NAME as i64 - len16(SEPARATOR) as i64 - len16(&mine) as i64;
    if themes.is_empty() || room < 1 {
        clip(&mine, check::MAX_NAME).to_string()
    } else {
        format!("{}{SEPARATOR}{mine}", trim(clip(themes, room as usize)))
    }
}

fn own_name(own: &str, id: &str) -> String {
    let plain = check::plain(own);
    let t = trim(&plain);
    if t.is_empty() { id.to_string() } else { t.to_string() }
}

const SEPARATOR: &str = " · ";

// at most [max] UTF-16 units, never cutting a surrogate pair
fn clip(text: &str, max: usize) -> &str {
    let mut units = 0;
    for (i, c) in text.char_indices() {
        units += c.len_utf16();
        if units > max {
            return &text[..i];
        }
    }
    text
}

/// `when=`s that must both hold, as one.
pub fn both(a: Option<&Condition>, b: Option<&Condition>) -> Option<Condition> {
    match (a, b) {
        (None, b) => b.cloned(),
        (a, None) => a.cloned(),
        (Some(a), Some(b)) => Some(Condition {
            any_of: a
                .any_of
                .iter()
                .flat_map(|x| b.any_of.iter().map(move |y| x.iter().chain(y).cloned().collect()))
                .collect(),
        }),
    }
}

/// FNV-1a over the UTF-8 bytes: the same on the JVM, in JS and here.
pub fn hash(text: &str) -> String {
    let mut h: u32 = 2_166_136_261;
    for b in text.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    format!("{h:08x}")
}
