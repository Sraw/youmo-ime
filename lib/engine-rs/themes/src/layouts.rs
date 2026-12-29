//! A theme's boards as the user's own layouts (Kotlin `CustomLayouts.fromPack`), for a platform that keeps those.

use crate::APP_VERSION;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;
use youmo_backup::PACK_LAYOUTS;
use youmo_scene::kt::{OMap, oget, oput};
use youmo_scene::layout::check::{self, Sources};
use youmo_scene::layout::key_data::LISTED;
use youmo_scene::layout::model::{Fragment, Part, Row};
use youmo_scene::layout::pack_layouts::{self, Converted};
use youmo_scene::layout::reader;
use youmo_scene::parsed::{Parsed, safely};
use youmo_scene::theme::Theme;

/// The most layouts a user keeps.
pub const MAX_USER_LAYOUTS: usize = 100;

/// The user's layouts there: each one's text by its id, and the hashes of those made of themes before.
#[derive(Clone, Debug, Default)]
pub struct Layouts {
    pub texts: BTreeMap<String, String>,
    pub made: BTreeMap<String, String>,
}

/// A board of a theme made a user's layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub id: String,
    /// the board it is of: `qwerty`
    pub board: String,
    pub name: String,
    pub text: String,
    /// `pack_layouts::hash` of `text`, to be handed back in [Layouts::made]
    pub hash: String,
    pub replaces: bool,
    pub commits: usize,
    pub lacks: usize,
}

/// The boards in `dir` by id, without a BOM; and the ids of those that are no text.
fn boards(dir: &Path) -> io::Result<(OMap<String, String>, Vec<String>)> {
    let (mut out, mut unread) = (Vec::new(), Vec::new());
    for name in crate::layout_files(dir)? {
        let Some(id) = name.strip_suffix(".xml") else { continue };
        match String::from_utf8(fs::read(dir.join(PACK_LAYOUTS).join(&name))?) {
            Ok(text) => out.push((id.to_string(), text.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(text))),
            Err(_) => unread.push(id.to_string()),
        }
    }
    Ok((out, unread))
}

/// Each under its theme's id, or a free one where the user changed that; and the names of those that cannot be one.
pub(crate) fn made(
    dir: &Path,
    theme: &Theme,
    layouts: &Layouts,
    sources: &Sources,
) -> io::Result<(Vec<Made>, Vec<String>)> {
    let (boards, unread) = boards(dir)?;
    let fragments: OMap<String, String> =
        boards.iter().filter(|(id, _)| pack_layouts::FRAGMENTS.contains(&id.as_str())).cloned().collect();
    let (mut made, mut not) = (Vec::new(), unread);
    for (board, text) in &boards {
        if !LISTED.contains(&board.as_str()) {
            if !pack_layouts::replaces(board) {
                not.push(board.clone());
            }
            continue;
        }
        let first = pack_layouts::id_of(&theme.name, board);
        let converted = |id: &str| {
            let one = safely("a pack's layout could not be converted", 0, || {
                let meta = theme.meta.as_ref();
                Parsed::ok(pack_layouts::convert(
                    &theme.name,
                    meta,
                    board,
                    text,
                    &fragments,
                    sources,
                    APP_VERSION,
                    Some(id),
                ))
            });
            one.or_null()
        };
        // one just as this import would write it is this theme's too: an import cut short wrote it and kept no hash, or a
        // backup brought it to another phone
        let free = |id: &String| match layouts.texts.get(id) {
            Some(t) => {
                layouts.made.get(id).is_some_and(|h| *h == pack_layouts::hash(t))
                    || matches!(converted(id), Some(Converted::Done { text, .. }) if text == *t)
            }
            None => true,
        };
        let id = std::iter::once(first.clone()).chain((2..).map(|n| format!("{first}-{n}"))).find(free);
        match converted(&id.unwrap_or(first)) {
            Some(Converted::Done { id, name, text, problems, commits, .. }) => made.push(Made {
                replaces: layouts.texts.contains_key(&id),
                hash: pack_layouts::hash(&text),
                name: check::plain(&name),
                commits: commits.len(),
                board: board.clone(),
                lacks: problems.iter().filter(|p| p.key == "lacks").count(),
                id,
                text,
            }),
            _ => not.push(board.clone()),
        }
    }
    Ok((made, not))
}

/// The theme's boards the user does not pick among their own ([LISTED]), drawn while it is in use.
#[derive(Debug, Default)]
pub(crate) struct Drawn {
    /// their ids, in the files' order
    pub used: Vec<String>,
    /// actions in them that type a text written there
    pub commits: usize,
    /// what they write of a key held or swiped, which is the app's to say
    pub ignored: usize,
    /// those the app's stands for, and a fragment no board includes
    pub refused: Vec<String>,
}

/// [listed]: the ids of the boards made the user's layouts.
pub(crate) fn drawn(dir: &Path, listed: &[&str]) -> io::Result<Drawn> {
    let (boards, _) = boards(dir)?;
    let own = pack_layouts::readable(&boards, pack_layouts::replaces);
    let (mut out, mut ignored) = (Drawn::default(), HashSet::new());
    // the fragments the user's layouts took in, and those of the boards drawn, as they are drawn
    let (mut taken, mut included): (Vec<String>, OMap<String, Fragment>) = Default::default();
    let is_row = |id: &str| pack_layouts::FRAGMENTS.contains(&id);
    for (id, text) in &boards {
        if listed.contains(&id.as_str()) {
            let parts = reader::layout(text).or_null().map(|l| l.parts).unwrap_or_default();
            taken.extend(parts.into_iter().filter_map(|p| if let Part::Include(i) = p { Some(i.src) } else { None }));
        }
        if LISTED.contains(&id.as_str()) || !pack_layouts::replaces(id) || is_row(id) {
            continue;
        }
        let read = safely("a pack's layout could not be read", 0, || Parsed::ok(pack_layouts::own_board(id, &own)));
        let Some(b) = read.or_null().flatten() else {
            out.refused.push(id.clone());
            continue;
        };
        let rows: Vec<&Row> =
            b.layout.parts.iter().filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None }).collect();
        out.commits += pack_layouts::commits(&b.layout.defaults, &rows);
        b.fragments.into_iter().for_each(|(id, f)| oput(&mut included, id, f));
        ignored.extend(b.ignored);
        out.used.push(id.clone());
    }
    for (id, _) in own.iter().filter(|(id, _)| is_row(id)) {
        match oget(&included, id.as_str()) {
            Some(f) => out.commits += pack_layouts::commits(&f.defaults, &f.rows.iter().collect::<Vec<_>>()),
            None if taken.contains(id) => {}
            None => out.refused.push(id.clone()),
        }
    }
    out.ignored = ignored.len();
    Ok(out)
}

/// `made` without the new ones past the user's room.
pub(crate) fn fitting(mut made: Vec<Made>, layouts: &Layouts) -> Vec<Made> {
    let room = MAX_USER_LAYOUTS.saturating_sub(layouts.texts.len());
    let mut new = 0;
    made.retain(|m| {
        new += usize::from(!m.replaces);
        m.replaces || new <= room
    });
    made
}
