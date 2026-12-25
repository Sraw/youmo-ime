// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A word page's list (the typist's [word_rows]) for HarmonyOS, made off the calling thread.

use crate::ohos::{Lent, LentFile, PACK_NAME, UserWord, close_after, failed, regions, word_kind};
use crate::word_rows::waiting;
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{AsyncTask, Task};
use napi_ohos::{Env, Result};
use std::collections::HashSet;
use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use youmo_typist::opener::Opener;
use youmo_typist::typist::WordKind;
use youmo_typist::word_rows::{self as rows, Ask};

#[napi(object)]
pub struct WordListing {
    pub places: Vec<u32>,
    pub said: String,
}

pub struct Held {
    rows: rows::WordRows,
    at: f64,
    table_blocks: HashSet<String>,
}

/// The words of one kind, told apart by their place among them.
#[napi]
pub struct WordRows {
    held: Arc<Mutex<Held>>,
}

fn locked(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct WordsOpening {
    lists: String,
    ops: String,
    done: f64,
    kind: WordKind,
}

impl Task for WordsOpening {
    type Output = Held;
    type JsValue = WordRows;

    fn compute(&mut self) -> Result<Held> {
        let made = || {
            let read = waiting(&self.lists, &self.ops, self.done, self.kind);
            Held { rows: rows::WordRows::new(self.kind, read.rows), at: read.at, table_blocks: read.table_blocks }
        };
        catch_unwind(AssertUnwindSafe(made)).map_err(|_| failed("the word lists panicked".into()))
    }

    fn resolve(&mut self, _env: Env, held: Held) -> Result<WordRows> {
        Ok(WordRows { held: Arc::new(Mutex::new(held)) })
    }
}

/// The words of [kind] in the keyboard's [lists], the app's [ops] past [done] as if done.
#[napi(catch_unwind)]
pub fn open_word_rows(lists: String, ops: String, done: f64, kind: String) -> Result<AsyncTask<WordsOpening>> {
    Ok(AsyncTask::new(WordsOpening { lists, ops, done, kind: word_kind(&kind)? }))
}

#[napi]
impl WordRows {
    /// When the keyboard listed them, 0 for never.
    #[napi(catch_unwind)]
    pub fn at(&self) -> f64 {
        locked(&self.held).at
    }

    #[napi(catch_unwind)]
    pub fn listed(&self, query: String, recent_first: bool, unused_only: bool) -> WordListing {
        let rows::Listing { places, said } =
            locked(&self.held).rows.listed(Ask { query: &query, recent_first, unused_only });
        WordListing { places, said }
    }

    #[napi(catch_unwind)]
    pub fn row(&self, place: u32) -> Option<UserWord> {
        locked(&self.held).rows.row(place).cloned().map(Into::into)
    }

    /// Its lines, [held] the characters of it 生僻字屏蔽 holds back ([RareChars.heldIn]).
    #[napi(catch_unwind)]
    pub fn detail(&self, place: u32, held: Vec<String>) -> String {
        locked(&self.held).rows.detail(place, &held)
    }

    #[napi(catch_unwind)]
    pub fn editable(&self, place: u32) -> bool {
        locked(&self.held).rows.editable(place)
    }

    #[napi(catch_unwind)]
    pub fn picked(&self, places: Vec<u32>) -> Vec<UserWord> {
        locked(&self.held).rows.picked(&places).into_iter().map(Into::into).collect()
    }

    /// Where the words at [places] of [before] are here.
    #[napi(catch_unwind)]
    pub fn followed(&self, before: &WordRows, places: Vec<u32>) -> Vec<u32> {
        if Arc::ptr_eq(&self.held, &before.held) {
            return places;
        }
        locked(&self.held).rows.followed(&locked(&before.held).rows, &places)
    }

    /// Finds, off the calling thread, the words the tables among [ims] cannot type, for [detail]; [options] and
    /// [rare_chars] the engine's as the keyboard has them. The fds are the caller's to close once this returns.
    #[napi(catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn find_cut_short(
        &self,
        fd: i32,
        offset: i64,
        length: i64,
        lent: Vec<LentFile>,
        ims: Vec<String>,
        options: Vec<Vec<String>>,
        rare_chars: String,
    ) -> Result<AsyncTask<CutsFinding>> {
        let pack = Some(regions(fd, offset, length, lent)?);
        let options = options.into_iter().filter_map(|o| <[String; 2]>::try_from(o).ok()).map(Into::into).collect();
        let held = self.held.clone();
        Ok(AsyncTask::new(CutsFinding { held, pack, at: (offset as u64, length as u64), ims, options, rare_chars }))
    }
}

pub struct CutsFinding {
    held: Arc<Mutex<Held>>,
    pack: Option<(File, Lent)>,
    at: (u64, u64),
    ims: Vec<String>,
    options: Vec<(String, String)>,
    rare_chars: String,
}

impl Task for CutsFinding {
    type Output = ();
    type JsValue = ();

    fn compute(&mut self) -> Result<()> {
        let Some((pack, lent)) = self.pack.take() else { return Ok(()) };
        let texts: Vec<String> = locked(&self.held).rows.texts().into_iter().map(str::to_string).collect();
        let find = || {
            let opened =
                Opener::new().open_within(pack, self.at.0, self.at.1, PACK_NAME, lent, None, 0, Duration::ZERO)?;
            let Some(mut typist) = opened else { return Err("the text pack did not open".to_string()) };
            // the sentence models are not asked
            typist.set_options("LOW", &self.options)?;
            typist.set_additions("", "", &self.rare_chars)?;
            let found = typist.same_codes(&texts.iter().map(String::as_str).collect::<Vec<_>>(), &self.ims);
            close_after(typist);
            found
        };
        let mut found = catch_unwind(AssertUnwindSafe(find))
            .unwrap_or_else(|_| Err("the engine panicked".into()))
            .map_err(failed)?;
        let mut held = locked(&self.held);
        for (_, by) in &mut found {
            by.retain(|(_, word)| !held.table_blocks.contains(word));
        }
        found.retain(|(_, by)| !by.is_empty());
        held.rows.set_cut_short(found);
        Ok(())
    }

    fn resolve(&mut self, _env: Env, _: ()) -> Result<()> {
        Ok(())
    }
}

/// What the form says under the word while it has the [held] characters; empty for none.
#[napi(catch_unwind)]
pub fn held_said(held: Vec<String>) -> String {
    rows::held_said(&held)
}
