// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A user layout's file (ime-core's `CustomLayoutChoices` and `LayoutImport`): read to draw, or to bring in.

use std::panic::{AssertUnwindSafe, catch_unwind};

use youmo_scene::kt::is_whitespace;
use youmo_scene::layout::check::{self, Finding, MAX_ID, Report, Sources, base_fragments};
use youmo_scene::layout::model::{Cell, Key, Layout, Part};
use youmo_scene::layout::reader;
use youmo_scene::pat;

use crate::im_keyboards::CustomChoice;
use crate::panel_layouts;

/// As many as a user has theme packs.
pub const MAX_LAYOUTS: usize = 100;

/// Errors and typed texts listed, the rest only counted.
pub const SHOWN: usize = 5;

// the keys a table types beside the letters, the full keyboard's: `;` and `*`
const TABLE_EXTRAS: [&str; 2] = ["semicolon", "star"];

/// An id a file may be named by.
pub fn valid_id(id: &str) -> bool {
    id.len() <= MAX_ID && pat::kebab(id)
}

/// `problems` empty: drawn.
pub struct Read {
    pub choice: CustomChoice,
    pub problems: Vec<Finding>,
}

/// Read to draw: untrusted, held again to [check::loaded]; one that fails is not drawn, its base in its place (读不出，暂用
/// …), the choices left.
pub fn read(layout: &Layout, sources: &Sources, app_version: &str, stamp: &str) -> Read {
    let problems = catch_unwind(AssertUnwindSafe(|| check::loaded(layout, sources, app_version)))
        .unwrap_or_else(|_| vec![Finding::new(0, "read", vec!["panic".into()])]);
    let fragments = base_fragments(layout, sources);
    let included = |src: &str| fragments.iter().find(|(id, _)| id == src).map_or(&[][..], |(_, f)| &f.rows);
    let rows = layout.parts.iter().flat_map(|part| match part {
        Part::Row(row) => std::slice::from_ref(row),
        Part::Include(include) => included(&include.src),
    });
    let keys: Vec<&Key> = rows
        .flat_map(|row| &row.cells)
        .filter_map(|cell| match cell {
            Cell::Key(key) => Some(key),
            _ => None,
        })
        .collect();
    let name = check::plain(&layout.name);
    let choice = CustomChoice {
        id: layout.id.clone(),
        name: if name.chars().all(is_whitespace) { layout.id.clone() } else { name },
        family: layout.family.clone(),
        // the board it is drawn as where it cannot be: of its own family, whatever based-on= says
        based_on: check::base_id(layout, sources),
        groups: keys.iter().filter_map(|k| k.letters.as_ref()).map(|l| l.group()).collect(),
        drawn: problems.is_empty(),
        table_extras: TABLE_EXTRAS.iter().all(|extra| keys.iter().any(|k| table_extra(k, extra))),
        stamp: stamp.into(),
        pads: panel_layouts::pads(layout),
    };
    Read { choice, problems }
}

// one whose when= or a variant's asks table-extra=`extra`
fn table_extra(key: &Key, extra: &str) -> bool {
    key.condition.iter().chain(key.variants.iter().map(|v| &v.condition)).flat_map(|c| &c.any_of).flatten().any(|t| {
        t.name == "table-extra" && !t.negated && t.values.as_ref().is_none_or(|v| v.iter().any(|v| v == extra))
    })
}

/// As the import compares with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub name: String,
    /// `<meta version>`.
    pub version: Option<String>,
}

/// Its name as shown.
pub fn installed(layout: &Layout) -> Installed {
    Installed {
        id: layout.id.clone(),
        name: check::plain(&layout.name),
        version: layout.meta.as_ref().and_then(|m| m.version.clone()),
    }
}

/// A read and strictly checked `.layout` import.
pub enum Verdict {
    /// With its first [SHOWN] errors.
    Refused {
        errors: Vec<Finding>,
        more: usize,
    },
    /// [MAX_LAYOUTS] there, and this is none of them.
    TooMany,
    Ok(Box<Import>),
}

/// One to confirm.
pub struct Import {
    pub layout: Layout,
    pub report: Report,
    pub replaces: Option<Installed>,
    /// The texts its keys type that its base's do not, the first [SHOWN].
    pub commits: Vec<String>,
    pub more_commits: usize,
}

/// `report` is `text`'s strict check.
pub fn judge(text: &str, report: Report, installed: &[Installed]) -> Verdict {
    if !report.ok() {
        let more = report.errors.len().saturating_sub(SHOWN);
        return Verdict::Refused { errors: report.errors.into_iter().take(SHOWN).collect(), more };
    }
    // a report without errors is of a layout that reads
    let Some(layout) = layout(text) else {
        return Verdict::Refused { errors: vec![Finding::new(0, "read", vec!["no layout".into()])], more: 0 };
    };
    let replaces = installed.iter().find(|i| i.id == layout.id).cloned();
    if replaces.is_none() && installed.len() >= MAX_LAYOUTS {
        return Verdict::TooMany;
    }
    let commits = report.commits.iter().take(SHOWN).cloned().collect();
    let more_commits = report.commits.len().saturating_sub(SHOWN);
    Verdict::Ok(Box::new(Import { layout, report, replaces, commits, more_commits }))
}

/// Its byte-order mark aside, as the check reads it.
pub fn layout(text: &str) -> Option<Layout> {
    reader::layout(text.strip_prefix('\u{FEFF}').unwrap_or(text)).or_null()
}

/// The check's `min-app`: a dev build (no release version) takes all.
pub fn app_version(version_name: Option<&str>) -> &str {
    version_name.unwrap_or("999999")
}
