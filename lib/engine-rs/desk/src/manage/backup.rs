//! The portable backup made, read and put back, and the last one undone: the order a phone's app does it in, with no
//! engine on the learning while files are put in place.

use super::{Answered, Done, Fail, Here, LEARNING_WAIT, Manager, What, answer, fail, is_file, now_ms, random, text};
use crate::home::Home;
use crate::settings::{HINTS, HINTS_OFF, METHODS, METHODS_AWAY, Settings, take_back_hints, value};
use serde_json::{Map, Value as Json, json};
use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use youmo_backup::{
    BackupError, BuiltIn, COMPUTER_BUILD, Caps, INPUT_METHODS, ItemKind, LEARNING_REVERT, Lacks, LearningUndo,
    LocalState, Own, Pending, Preview, RESTORE_DIR, Reason, Refusal, Role, Room, Root, Roots, SETTINGS, SkipReason,
    StandIn, UNDO_DIR, Why, sent_home,
};
use youmo_settings::schema::{SETTINGS_V, SettingDef, schema};
use youmo_themes::BUILT_IN;
use youmo_typist::typist::{OpenError, lock_user_dir};

/// An undo's alone: the lines as they were, those not there then none again.
const WAS: &str = "was";

/// What was there is a clipboard's, and what only Android reads.
const NOT_HERE: [ItemKind; 2] = [ItemKind::Favorites, ItemKind::Android];

fn carried() -> impl Iterator<Item = &'static str> {
    schema().into_iter().filter(|d| d.carried()).map(|d| d.key)
}

/// settings.json's lines as a backup's, for an export and for an undo: a phone's that this desktop only keeps too.
fn saved(stored: &Map<String, Json>) -> String {
    let defs = schema();
    let (mut values, mut was) = (Map::new(), Map::new());
    for d in defs.iter().filter(|d| d.carried()) {
        let Some(v) = stored.get(d.key) else { continue };
        was.insert(d.key.into(), v.clone());
        if let Some(v) = value(v).and_then(|v| d.kind.accept(&v)) {
            values.insert(d.key.into(), super::json_of(&v));
        }
    }
    json!({"v": SETTINGS_V, "values": values, WAS: was}).to_string()
}

/// The lines of it no backup takes: written by hand, and not what the setting takes.
fn left_out(stored: &Map<String, Json>) -> Vec<Json> {
    let defs = schema();
    let wrong = |d: &&SettingDef| {
        stored.get(d.key).is_some_and(|v| value(v).and_then(|v| d.kind.accept(&v)).is_none()) && d.carried()
    };
    let lacks = Lacks { kind: ItemKind::Settings, why: Why::BadValue, what: String::new() };
    defs.iter().filter(wrong).map(|d| lacking(&Lacks { what: d.key.into(), ..lacks.clone() })).collect()
}

/// What a `settings` step's `json` makes of `stored`: the lines it does not know stay.
fn put_back(json: &str, stored: &mut Map<String, Json>) -> Option<()> {
    let root: Json = serde_json::from_str(json).ok()?;
    let undo = root.get(WAS).is_some();
    let values = root[if undo { WAS } else { "values" }].as_object()?;
    for key in carried() {
        match values.get(key) {
            Some(v) => _ = stored.insert(key.into(), v.clone()),
            None if undo => _ = stored.remove(key),
            None => {}
        }
    }
    Some(())
}

/// `chosen`: the settings of the restore do not turn 单词提示 on, so on here is the user's own choice.
fn put_methods(json: &str, chosen: bool, stored: &mut Map<String, Json>) -> Option<()> {
    let root: Json = serde_json::from_str(json).ok()?;
    if let Some(was) = root.get(WAS) {
        for key in [METHODS, METHODS_AWAY] {
            match &was[key] {
                Json::Null => _ = stored.remove(key),
                v => _ = stored.insert(key.into(), v.clone()),
            }
        }
    } else {
        let on = root["enabled"].is_array().then(|| root["enabled"].clone())?;
        let mut away = json!({"all": root["all"], "took": on});
        // not said by a build before, whose restore this goes on with
        if chosen || root[HINTS_OFF] == json!(true) {
            away[HINTS_OFF] = json!(true);
        }
        stored.insert(METHODS_AWAY.into(), away);
        stored.insert(METHODS.into(), on);
    }
    take_back_hints(stored);
    Some(())
}

fn names(list: &Json) -> Option<Vec<String>> {
    list.as_array()?.iter().map(|i| i.as_str().map(str::to_owned)).collect()
}

fn refused(r: Refusal) -> Fail {
    let item = |name, item: String| Fail::with(name, json!({"item": item}));
    match r {
        Refusal::NotABackup => fail("backup.not_a_backup"),
        Refusal::NewerFormat { .. } => fail("backup.newer"),
        Refusal::Corrupt { item } => Fail::with("backup.damaged", json!({"item": item})),
        Refusal::TooBig => fail("backup.too_big"),
        Refusal::TooManyEntries => fail("backup.too_many"),
        Refusal::NoRoom => fail("no_room"),
        Refusal::Io => fail("backup.unread"),
        Refusal::BadPath => fail("backup.bad_path"),
        Refusal::Busy => fail("backup.busy"),
        Refusal::ReadAgain => fail("gone"),
        Refusal::NothingToUndo => fail("backup.nothing"),
        Refusal::CrossVolume { item: i } | Refusal::Unwritable { item: i } | Refusal::Unavailable { item: i } => {
            item("backup.unwritable", i)
        }
    }
}

fn not_written(e: BackupError) -> Fail {
    match e {
        BackupError::Io(e) => e.into(),
        BackupError::TooBig | BackupError::TooManyEntries => fail("backup.export_too_big"),
        BackupError::Busy => fail("backup.busy"),
        BackupError::Unavailable => fail("backup.unread"),
        BackupError::Invalid(why) => Fail::with("failed", json!({"why": why})),
    }
}

fn skip_name(r: SkipReason) -> &'static str {
    match r {
        SkipReason::NotOnThisPlatform => "elsewhere",
        SkipReason::NewerItem => "newer",
        SkipReason::BadItem => "bad",
        SkipReason::TooMany => "too_many",
        SkipReason::SettingHidden => "hidden",
        SkipReason::UnknownSetting => "unknown",
        SkipReason::BadValue => "value",
        SkipReason::ThemeMissing => "theme",
        SkipReason::NoLearningAccess => "learning",
    }
}

fn shown(p: &Preview) -> Json {
    let restore: Vec<Json> = (p.restore.iter())
        .map(|r| json!({"kind": r.kind.name(), "count": r.count, "how": format!("{:?}", r.how).to_lowercase()}))
        .collect();
    let skip: Vec<Json> = (p.skip.iter())
        .map(|s| {
            let kind = s.kind.map(ItemKind::name);
            json!({"kind": kind, "reason": skip_name(s.reason), "count": s.count, "examples": s.examples})
        })
        .collect();
    let from = &p.from;
    let stand_in = p.stand_in.map(|s| match s {
        StandIn::Pinyin => "pinyin",
        StandIn::Own => "own",
    });
    json!({
        "platform": from.platform, "version": from.version, "created": from.created, "restore": restore, "skip": skip,
        "stand_in": stand_in
    })
}

fn lacking(l: &Lacks) -> Json {
    let why = match l.why {
        Why::Name => "name",
        Why::TooBig => "too_big",
        Why::BadValue => "value",
        Why::ThemeMissing => "theme",
    };
    json!({"kind": l.kind.name(), "why": why, "what": l.what})
}

// `out` written whole or left as it was
fn export(roots: &Roots, caps: &Caps, own: Own, out: &Path) -> Done {
    let folder = youmo_os_file::folder_beside(out)?;
    let beside = folder.join("backup");
    let made = || {
        let summary = youmo_backup::export(roots, caps, own, &beside).map_err(not_written)?;
        // read through as a restore reads it
        let owner = random();
        let read = youmo_backup::inspect(&beside, caps, roots, &owner, &random());
        youmo_backup::discard(roots, &owner);
        read.map_err(|_| fail("backup.not_checked"))?;
        youmo_os_file::rename(&beside, out)?;
        Ok(summary)
    };
    let made: Result<_, Fail> = made();
    let _ = fs::remove_file(&beside);
    let _ = fs::remove_dir(&folder);
    let summary = made?;
    Ok(json!({"lacks": summary.lacks.iter().map(lacking).collect::<Vec<_>>()}))
}

// The learning from any engine while it lives. 快速输入's lock is not taken: Windows moves no folder with a file open in it.
fn held(home: &Home) -> Result<File, Fail> {
    match lock_user_dir(&home.learning(), LEARNING_WAIT) {
        Ok(Some(lock)) => Ok(lock),
        Ok(None) => Err(fail("words.closed")),
        Err(OpenError::Busy) => Err(fail("words.elsewhere")),
        Err(OpenError::Failed(why)) => Err(Fail::from(why)),
    }
}

impl Manager {
    pub(super) fn roots(&self, at: &Here) -> Result<Roots, Fail> {
        roots(at.home)
    }

    fn caps(&self, at: &Here) -> Caps {
        let root = at.home.root().to_owned();
        let themes = BUILT_IN
            .iter()
            .map(|b| BuiltIn { id: b.id.into(), here: b.id.into(), light: b.light, dark: b.dark })
            .collect();
        Caps {
            platform: at.home.computer().platform(),
            app_version: self.about.version.clone(),
            restores: youmo_backup::ALL.iter().copied().filter(|k| !NOT_HERE.contains(k)).collect(),
            owns: Vec::new(),
            themes,
            input_methods: at.desk.as_ref().map_or_else(super::known, crate::Desk::all_methods),
            // where it cannot be told the writes say so themselves
            free: vec![Room { free: (self.about.free)(&root).unwrap_or(u64::MAX), volume: root, disk: 0 }],
        }
    }

    fn local(&self, home: &Home, offered: &[String]) -> Result<LocalState, Fail> {
        let mut stored = home.stored().map_err(|why| Fail::with("settings.unread", json!({"why": why})))?;
        // where the start could not write it: a backup or an undo would bring it back as the user's
        take_back_hints(&mut stored);
        let on = serde_json::to_vec(&stored).ok().and_then(|b| Settings::read(&b).ok()).unwrap_or_default().methods;
        Ok(LocalState {
            settings_json: saved(&stored),
            input_methods_json: json!({"v": 1, "enabled": on, "offered": offered, HINTS_OFF: true,
                WAS: {METHODS: stored.get(METHODS), METHODS_AWAY: stored.get(METHODS_AWAY)}})
            .to_string(),
        })
    }

    // Those in use here as a backup has them: with the phone's that this computer has not, in their places.
    fn sent_home(&self, home: &Home, offered: &[String]) -> Option<String> {
        let stored = home.stored().ok()?;
        let on = Settings::read(&serde_json::to_vec(&stored).ok()?).ok()?.methods;
        let away = stored.get(METHODS_AWAY)?;
        let all = sent_home(&on, &names(&away["took"])?, &names(&away["all"])?);
        Some(json!({"v": 1, "enabled": all, "offered": offered}).to_string())
    }

    pub(super) fn export(&mut self, at: &mut Here, ask: &Json) -> Answered {
        let mut ready = || {
            let out = PathBuf::from(text(ask, "path")?);
            let (roots, caps) = (self.roots(at)?, self.caps(at));
            let mut local = self.local(at.home, &caps.input_methods)?;
            if let Some(json) = self.sent_home(at.home, &caps.input_methods) {
                local.input_methods_json = json;
            }
            let learning = match at.desk.as_ref().map(crate::Desk::typist) {
                Some(t) if t.keeps() && t.record_saved()? => {
                    let copy = self.passing(at, "learning")?;
                    t.export_words(&copy)?;
                    let bytes = fs::read(&copy);
                    let _ = fs::remove_file(&copy);
                    Some(bytes?)
                }
                _ => None,
            };
            if let Some(desk) = at.desk.as_ref() {
                let _ = at.home.keep(desk.typist(), std::time::Instant::now());
            }
            let own = Own {
                build: COMPUTER_BUILD,
                created: now_ms(),
                settings_json: local.settings_json,
                input_methods_json: local.input_methods_json,
                learning,
                ..Own::default()
            };
            Ok((out, roots, caps, own, left_out(&at.home.stored()?)))
        };
        match ready() {
            Err(f) => Answered::Now(Fail::json(f)),
            Ok((out, roots, caps, own, wrong)) => Answered::Later(Box::new(move || {
                let words = own.learning.is_some();
                let mut said = answer(export(&roots, &caps, own, &out));
                if said.get("error").is_none() {
                    said["words"] = json!(words);
                    said["lacks"].as_array_mut().into_iter().for_each(|l| l.extend(wrong.iter().cloned()));
                }
                said
            })),
        }
    }

    pub(super) fn backup_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let ready = || Ok((PathBuf::from(text(ask, "path")?), self.roots(at)?));
        let (path, roots) = match ready() {
            Ok(r) => r,
            Err(f) => return Answered::Now(Fail::json(f)),
        };
        if self.pending.is_some() {
            return Answered::Now(fail("backup.busy").json());
        }
        let (caps, launch, owner) = (self.caps(at), self.launch.clone(), random());
        self.stage(move || {
            is_file(&path)?;
            let preview = youmo_backup::inspect(&path, &caps, &roots, &owner, &launch).map_err(refused)?;
            Ok((What::Backup { roots: Box::new(roots), owner }, shown(&preview)))
        })
    }

    pub(super) fn restore(&mut self, at: &mut Here, ask: &Json) -> Done {
        let What::Backup { roots, owner } = self.take(ask)? else { return Err(fail("gone")) };
        youmo_backup::heartbeat(&roots, &owner);
        let done = self.turn(at, |roots, local| {
            youmo_backup::prepare(roots, &owner, local, Vec::new())?;
            youmo_backup::commit(roots, &owner)
        });
        if done.is_err() {
            youmo_backup::discard(&roots, &owner);
        }
        done
    }

    pub(super) fn undo(&mut self, at: &mut Here) -> Done {
        let launch = self.launch.clone();
        self.turn(at, |roots, local| youmo_backup::undo(roots, &random(), &launch, local))
    }

    pub(super) fn abandon(&mut self, at: &mut Here) -> Done {
        // not gone on with first: it may go through by now, and there would be nothing left to give up
        self.turned_after(at, |m, home| {
            let roots = roots(home)?;
            let _held = held(home)?;
            // done since the page was made, by an engine that opened: nothing is taken back then
            if !youmo_backup::waits(&roots) {
                m.pending = None;
                return Err(fail("backup.nothing_left"));
            }
            let p = youmo_backup::abandon(&roots).map_err(refused)?;
            // the files are as before the restore, whatever was turned since
            home.forget_unkept();
            Ok(settle(home, &roots, p, &random()))
        })
    }

    pub(super) fn go_on_asked(&mut self, at: &mut Here) -> Done {
        // the engine's opening goes on with it
        self.turned(at, |m, _| Ok(m.pending.take().unwrap_or_default()))
    }

    pub(super) fn drop_kept(&self, at: &Here) -> Done {
        youmo_backup::drop_kept(&self.roots(at)?)?;
        Ok(json!({}))
    }

    /// A restore begun by this process or one before gone on with. Not where an engine has the learning.
    pub(super) fn go_on(&mut self, home: &mut Home) {
        let there = |dir: &str| home.root().join(dir).exists();
        if !there(RESTORE_DIR) && !there(UNDO_DIR) {
            self.pending = None;
            return;
        }
        let Ok(roots) = roots(home) else { return };
        let launch = self.launch.clone();
        // where another engine has the learning this is tried as this one is opened again
        let Ok(_held) = held(home) else { return };
        let p = youmo_backup::recover(&roots, &Role::App { launch: launch.clone() });
        let p = settle(home, &roots, p, &launch);
        self.pending = p.still_pending.then_some(p);
    }

    // `commit` and all that follows, the engine opened again after.
    fn turn(&mut self, at: &mut Here, commit: impl FnOnce(&Roots, &LocalState) -> Result<Pending, Refusal>) -> Done {
        let offered = self.caps(at).input_methods;
        // for the undo to have it
        let _ = at.home.keep_last(at.desk.as_ref().map(crate::Desk::typist));
        self.turned(at, |m, home| m.committed(home, &offered, commit))
    }

    pub(super) fn committed(
        &mut self,
        home: &mut Home,
        offered: &[String],
        commit: impl FnOnce(&Roots, &LocalState) -> Result<Pending, Refusal>,
    ) -> Result<Pending, Fail> {
        if self.pending.is_some() {
            return Err(fail("backup.busy"));
        }
        let (roots, local) = (roots(home)?, self.local(home, offered)?);
        let _held = held(home)?;
        let p = commit(&roots, &local).map_err(refused)?;
        // what the user turned before it is not to win over it
        home.forget_unkept();
        Ok(settle(home, &roots, p, &self.launch))
    }

    pub(super) fn turned(
        &mut self,
        at: &mut Here,
        work: impl FnOnce(&mut Manager, &mut Home) -> Result<Pending, Fail>,
    ) -> Done {
        self.turned_after(at, |m, home| {
            m.go_on(home);
            work(m, home)
        })
    }

    // As [Manager::turned], a restore begun gone on with only where `work` does.
    fn turned_after(
        &mut self,
        at: &mut Here,
        work: impl FnOnce(&mut Manager, &mut Home) -> Result<Pending, Fail>,
    ) -> Done {
        if self.busy() {
            return Err(fail("busy"));
        }
        let mut done = Err(fail("failed"));
        let work = |m: &mut Manager, home: &mut Home| {
            let p = work(m, home);
            if let Ok(p) = &p {
                m.pending = p.still_pending.then(|| p.clone());
            }
            done = p;
        };
        if at.desk.is_some() {
            if self.again_after(at, None, work).is_err() {
                *at.desk = None;
            }
        } else {
            work(self, at.home);
        }
        done?;
        Ok(json!({"restore": self.restores(at)}))
    }

    /// The engine's own step of an undo, once one is open.
    pub(super) fn revert(&mut self, at: &Here) {
        let Some(p) = self.pending.as_ref().filter(|p| p.steps.iter().any(|s| s == LEARNING_REVERT)) else { return };
        let (Some(desk), Ok(roots)) = (at.desk.as_ref(), self.roots(at)) else { return };
        let turn = p.turn.clone();
        let step = || match youmo_backup::platform_step_begins(&roots, &turn, LEARNING_REVERT) {
            Ok(true) if !desk.typist().keeps() => None,
            Ok(true) => desk.typist().revert_words().ok(),
            Ok(false) => Some(()),
            Err(_) => None,
        };
        let done = step().and_then(|()| youmo_backup::platform_step_done(&roots, &turn, LEARNING_REVERT).ok());
        let p = done.unwrap_or_else(|| {
            youmo_backup::platform_step_failed(&roots, &turn, false);
            youmo_backup::recover(&roots, &Role::App { launch: self.launch.clone() })
        });
        self.pending = p.still_pending.then_some(p);
    }

    /// The last restore, for a page.
    pub(super) fn restores(&self, at: &Here) -> Json {
        let Ok(roots) = self.roots(at) else { return json!({}) };
        // shown to the user still, so not to be swept as left behind
        if let Some(What::Backup { owner, .. }) = &self.staged().what {
            youmo_backup::heartbeat(&roots, owner);
        }
        let pending = self.pending.as_ref().map(|p| {
            let reason = match &p.reason {
                Some(Reason::NoRoom) => "no_room",
                Some(Reason::Unavailable { .. }) => "unavailable",
                Some(Reason::Other) | None => "other",
            };
            json!({
                "reason": reason, "can_abandon": p.can_abandon, "abandoning": p.abandoning, "unreadable": p.unreadable
            })
        });
        let undo = youmo_backup::undo_info(&roots)
            .filter(|_| self.pending.is_none())
            .map(|u| json!({"time": u.time, "expires": u.expires, "learning": u.learning != LearningUndo::NotUndone}));
        json!({"pending": pending, "undo": undo, "kept": !youmo_backup::kept_aside(&roots).is_empty()})
    }
}

fn roots(home: &Home) -> Result<Roots, Fail> {
    let root = home.root();
    let at = |name: &str| Root { path: root.join(name), volume: 0 };
    let (engine, data, config) = (at("engine"), at("host-data"), at("host-config"));
    Roots::new(engine, data, config, at("themes"), at("layouts"), Vec::new(), vec![Some(root.to_owned())])
        .map_err(not_written)
}

// the steps that are this program's: settings.json and the input methods in it
fn settle(home: &mut Home, roots: &Roots, mut p: Pending, launch: &youmo_backup::Token) -> Pending {
    // told only while that step is still to do
    let restored = p.settings_json.as_deref().and_then(|j| serde_json::from_str::<Json>(j).ok());
    let chosen = restored.is_some_and(|s| s["values"][HINTS] != json!(true));
    while let Some(step) = p.steps.iter().find(|s| *s != LEARNING_REVERT).cloned() {
        let mut write = || {
            let json = match step.as_str() {
                SETTINGS => p.settings_json.as_deref(),
                INPUT_METHODS => p.input_methods_json.as_deref(),
                _ => None,
            };
            let mut stored = home.stored().map_err(|_| ErrorKind::InvalidData)?;
            // before the step puts in what is the user's
            take_back_hints(&mut stored);
            let put = |j| if step == SETTINGS { put_back(j, &mut stored) } else { put_methods(j, chosen, &mut stored) };
            json.and_then(put).ok_or(ErrorKind::InvalidData)?;
            home.store(&stored)
        };
        let begun = youmo_backup::platform_step_begins(roots, &p.turn, &step);
        let wrote = match begun {
            Ok(true) => write(),
            Ok(false) => Ok(()),
            Err(_) => Err(ErrorKind::Other.into()),
        };
        let next = wrote.as_ref().ok().and_then(|()| youmo_backup::platform_step_done(roots, &p.turn, &step).ok());
        match next {
            Some(next) => p = next,
            None => {
                let full = wrote.is_err_and(|e| youmo_backup::full(&e));
                youmo_backup::platform_step_failed(roots, &p.turn, full);
                return youmo_backup::recover(roots, &Role::App { launch: launch.clone() });
            }
        }
    }
    p
}
