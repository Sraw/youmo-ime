//! The backup as the three bindings hand it over: one source, compiled into each (`ffi`, `ffi-ios` by `uniffi.rs`,
//! `ffi-ohos`), so Kotlin, Swift and ArkTS see the same names. Conversions only. The including module's
//! `object!`, `choice!` and `failure!` add what its binding wants on a struct, an enum and the error.

use std::path::{Path, PathBuf};
use youmo_backup as b;

macro_rules! mirrors {
    ($($(#[$doc:meta])* $name:ident of $theirs:ident { $($v:ident),* $(,)? })*) => {$(
        choice! {
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $name { $($v),* }
        }

        impl From<b::$theirs> for $name {
            fn from(x: b::$theirs) -> Self {
                match x { $(b::$theirs::$v => $name::$v),* }
            }
        }

        impl From<$name> for b::$theirs {
            fn from(x: $name) -> Self {
                match x { $($name::$v => b::$theirs::$v),* }
            }
        }
    )*};
}

mirrors! {
    BackupPlatform of Platform { Android, Ios, Ohos, Windows, Mac, Linux }
    BackupKind of ItemKind {
        Settings, InputMethods, Learning, EnglishBlocked, CustomPhrase, CommonWords, RareChars, VoiceWriting, AuxCode, Shuangpin,
        QuickPhrase, QuickPhraseState, Dictionary, FcitxConfig, Theme, Layout, Favorites, Android,
    }
    /// Replace: the phone's taken away, the backup's put in its place; Merge: the phone's others kept; Clear: the
    /// backup has none, the phone's cleared.
    BackupHow of How { Replace, Merge, Clear }
    BackupSkipReason of SkipReason {
        NotOnThisPlatform, NewerItem, BadItem, TooMany, SettingHidden, UnknownSetting, BadValue, ThemeMissing,
        NoLearningAccess,
    }
    /// Why a restore of a backup just written will lack something.
    BackupWhy of Why { Name, TooBig, BadValue, ThemeMissing }
    /// What an undo does about the learning: None: the restore brought none; Pending: not merged yet, taken away;
    /// Latest: the engine goes back to its copy from before; NotUndone: it stays.
    BackupLearningUndo of LearningUndo { None, Pending, Latest, NotUndone }
}

failure! {
    /// Why a call failed; each platform has a sentence for each.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum BackupFailure {
        NotABackup,
        NewerFormat {
            version: i64,
        },
        /// `inspect`'s alone: the backup is damaged
        Corrupt {
            item: Option<String>,
        },
        TooBig,
        TooManyEntries,
        NoRoom,
        /// the phone could not read or write: the backup may be good, to be tried again
        Io,
        BadPath,
        /// a restore or an undo committed and not yet done, or in the keyboard's process another one at work
        Busy,
        /// `prepare`'s and `commit`'s: what was read is gone or used; the backup is good, to be read again
        ReadAgain,
        /// `undo`'s: expired or dropped since it was offered
        NothingToUndo,
        CrossVolume {
            item: String,
        },
        /// the phone's directory cannot be written: the backup is good
        Unwritable {
            item: String,
        },
        Unavailable {
            item: Option<String>,
        },
        /// called wrong, or a name no backup may have
        Invalid {
            what: String,
        },
    }
}

impl std::fmt::Display for BackupFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use BackupFailure::*;
        match self {
            NotABackup => f.write_str("NotABackup"),
            NewerFormat { version } => write!(f, "NewerFormat:{version}"),
            Corrupt { item: Some(item) } => write!(f, "Corrupt:{item}"),
            ReadAgain => f.write_str("ReadAgain"),
            NothingToUndo => f.write_str("NothingToUndo"),
            Corrupt { item: None } => f.write_str("Corrupt"),
            TooBig => f.write_str("TooBig"),
            TooManyEntries => f.write_str("TooManyEntries"),
            NoRoom => f.write_str("NoRoom"),
            Io => f.write_str("Io"),
            BadPath => f.write_str("BadPath"),
            Busy => f.write_str("Busy"),
            CrossVolume { item } => write!(f, "CrossVolume:{item}"),
            Unwritable { item } => write!(f, "Unwritable:{item}"),
            Unavailable { item: Some(item) } => write!(f, "Unavailable:{item}"),
            Unavailable { item: None } => f.write_str("Unavailable"),
            Invalid { what } => write!(f, "Invalid:{what}"),
        }
    }
}

impl std::error::Error for BackupFailure {}

impl From<b::Refusal> for BackupFailure {
    fn from(r: b::Refusal) -> Self {
        match r {
            b::Refusal::NotABackup => BackupFailure::NotABackup,
            b::Refusal::NewerFormat { version } => BackupFailure::NewerFormat { version: signed(version) },
            b::Refusal::ReadAgain => BackupFailure::ReadAgain,
            b::Refusal::NothingToUndo => BackupFailure::NothingToUndo,
            b::Refusal::Corrupt { item } => BackupFailure::Corrupt { item },
            b::Refusal::TooBig => BackupFailure::TooBig,
            b::Refusal::TooManyEntries => BackupFailure::TooManyEntries,
            b::Refusal::NoRoom => BackupFailure::NoRoom,
            b::Refusal::Io => BackupFailure::Io,
            b::Refusal::BadPath => BackupFailure::BadPath,
            b::Refusal::Busy => BackupFailure::Busy,
            b::Refusal::CrossVolume { item } => BackupFailure::CrossVolume { item },
            b::Refusal::Unwritable { item } => BackupFailure::Unwritable { item },
            b::Refusal::Unavailable { item } => BackupFailure::Unavailable { item: Some(item) },
        }
    }
}

impl From<b::BackupError> for BackupFailure {
    fn from(e: b::BackupError) -> Self {
        match e {
            b::BackupError::Io(e) => e.into(),
            b::BackupError::TooBig => BackupFailure::TooBig,
            b::BackupError::TooManyEntries => BackupFailure::TooManyEntries,
            b::BackupError::Busy => BackupFailure::Busy,
            b::BackupError::Unavailable => BackupFailure::Unavailable { item: None },
            b::BackupError::Invalid(what) => BackupFailure::Invalid { what },
        }
    }
}

impl From<std::io::Error> for BackupFailure {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            _ if b::full(&e) => BackupFailure::NoRoom,
            std::io::ErrorKind::WouldBlock => BackupFailure::Busy,
            _ => BackupFailure::Io,
        }
    }
}

object! {
    /// A data directory; `volume`: the place in [BackupRoots::volumes] of the directory it renames within.
    #[derive(Clone, Debug)]
    pub struct BackupRoot {
        pub path: String,
        pub volume: u32,
    }
}

object! {
    /// Android's old entries' first directory (shared_prefs, databases, external) and where it is.
    #[derive(Clone, Debug)]
    pub struct BackupExtraRoot {
        pub prefix: String,
        pub root: BackupRoot,
    }
}

object! {
    /// `volumes`: the first is the primary; none: a volume not there now, its place kept.
    #[derive(Clone, Debug)]
    pub struct BackupRoots {
        pub engine: BackupRoot,
        pub host_data: BackupRoot,
        pub host_config: BackupRoot,
        pub themes: BackupRoot,
        pub layouts: BackupRoot,
        pub extra: Vec<BackupExtraRoot>,
        pub volumes: Vec<Option<String>>,
    }
}

object! {
    /// A built-in theme: `id` as a backup names it (`suya`), `here` as this phone's settings do (`素雅`).
    #[derive(Clone, Debug)]
    pub struct BackupBuiltIn {
        pub id: String,
        pub here: String,
        pub light: bool,
        pub dark: bool,
    }
}

object! {
    /// The bytes left on a volume, by its directory; `disk`: one number for the volumes on one partition.
    #[derive(Clone, Debug)]
    pub struct BackupRoom {
        pub volume: String,
        pub free: i64,
        pub disk: u32,
    }
}

object! {
    /// What this platform restores and owns (has an editor for), and what this phone has.
    #[derive(Clone, Debug)]
    pub struct BackupCaps {
        pub platform: BackupPlatform,
        pub app_version: String,
        pub restores: Vec<BackupKind>,
        pub owns: Vec<BackupKind>,
        pub themes: Vec<BackupBuiltIn>,
        /// every input method it has, in use or not
        pub input_methods: Vec<String>,
        pub free: Vec<BackupRoom>,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupFavorite {
        pub text: String,
        pub time: i64,
        /// not written
        pub sensitive: bool,
        /// the user's own folder it is in, "" for none
        pub folder: String,
    }
}

object! {
    /// A theme made in Android's App, written as a pack; or a file or an empty directory by its name under `android/`.
    #[derive(Clone, Debug)]
    pub struct BackupNamedPath {
        pub name: String,
        pub path: String,
    }
}

object! {
    /// What the platform hands an export, all else read from its roots.
    #[derive(Clone, Debug)]
    pub struct BackupOwn {
        pub build: i64,
        /// Android's alone
        pub package: Option<String>,
        /// UTC, in milliseconds
        pub created: i64,
        /// in the shape of a backup's, each theme as this phone writes it; one not stored is written at its default
        pub settings_json: String,
        pub input_methods_json: String,
        pub favorites: Vec<BackupFavorite>,
        /// the user's own folders of them, in their order
        pub clip_folders: Vec<String>,
        pub custom_themes: Vec<BackupNamedPath>,
        pub android: Vec<BackupNamedPath>,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupCount {
        pub kind: BackupKind,
        pub count: i64,
    }
}

object! {
    /// What a restore will lack: a file's name, a theme's or a setting's key.
    #[derive(Clone, Debug)]
    pub struct BackupLacks {
        pub kind: BackupKind,
        pub why: BackupWhy,
        pub what: String,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupSummary {
        pub items: Vec<BackupCount>,
        pub lacks: Vec<BackupLacks>,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupRestore {
        pub kind: BackupKind,
        pub count: i64,
        pub how: BackupHow,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupSkip {
        /// none: the kinds this app does not know, together
        pub kind: Option<BackupKind>,
        pub reason: BackupSkipReason,
        pub count: i64,
        /// at most three names, keys or ids, never what is in them
        pub examples: Vec<String>,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupPreview {
        /// who wrote it: `android`, `ios`, `ohos` or a later one
        pub platform: String,
        pub version: String,
        pub created: i64,
        /// Android's own on Android: its `android/` by the old restore's rules
        pub android_same: bool,
        pub restore: Vec<BackupRestore>,
        pub skip: Vec<BackupSkip>,
    }
}

object! {
    /// The phone's settings and input methods in the shape of a backup's, each theme as this phone writes it.
    #[derive(Clone, Debug)]
    pub struct BackupLocal {
        pub settings_json: String,
        pub input_methods_json: String,
    }
}

object! {
    /// A step the platform adds to a restore: `src`, under [Door::token_dirs]' directory of the place's volume, put at
    /// `rel` under the root named (`engine`, `data`, `config`, `themes`, `layouts` or an extra root's prefix); with
    /// none, what is there taken away.
    #[derive(Clone, Debug)]
    pub struct BackupStep {
        pub src: Option<String>,
        pub root: String,
        pub rel: String,
    }
}

object! {
    /// What a committed restore leaves to the platform (`youmo_backup::Pending`).
    #[derive(Clone, Debug, Default)]
    pub struct BackupPending {
        /// `settings`, `input-methods`, `learning` (the engine's revert): each written whole, then told by its done
        pub steps: Vec<String>,
        /// whose steps: told with each
        pub turn: String,
        /// what to write, where its step is one of `steps`
        pub settings_json: Option<String>,
        pub input_methods_json: Option<String>,
        pub still_pending: bool,
        /// the last failure: NoRoom, Unavailable or Io; none where only the platform's steps are left
        pub reason: Option<String>,
        /// the item Unavailable
        pub reason_item: Option<String>,
        pub did_steps: bool,
        pub fails: i64,
        pub can_abandon: bool,
        pub abandoning: bool,
        /// given up: what stays as restored
        pub not_back: Vec<String>,
        /// its journal does not read: given up, the phone stays as it is
        pub unreadable: bool,
        pub kept: Vec<String>,
    }
}

object! {
    #[derive(Clone, Debug)]
    pub struct BackupUndoInfo {
        /// epoch millis
        pub time: i64,
        pub expires: i64,
        pub learning: BackupLearningUndo,
        /// part of it is on a volume not there now: not to be undone until it is
        pub unavailable: bool,
    }
}

type Done<T> = Result<T, BackupFailure>;

fn signed(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn unsigned(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

fn invalid(what: &str) -> BackupFailure {
    BackupFailure::Invalid { what: what.to_owned() }
}

fn small(n: u32) -> Done<u8> {
    u8::try_from(n).map_err(|_| invalid("a volume's number"))
}

fn root(r: BackupRoot) -> Done<b::Root> {
    Ok(b::Root { path: r.path.into(), volume: small(r.volume)? })
}

fn token(s: &str) -> Done<b::Token> {
    b::Token::new(s).ok_or_else(|| invalid("a token"))
}

fn shown(paths: Vec<PathBuf>) -> Vec<String> {
    paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

fn caps(c: BackupCaps) -> Done<b::Caps> {
    let room = |r: BackupRoom| Ok(b::Room { volume: r.volume.into(), free: unsigned(r.free), disk: small(r.disk)? });
    let theme = |t: BackupBuiltIn| b::BuiltIn { id: t.id, here: t.here, light: t.light, dark: t.dark };
    Ok(b::Caps {
        platform: c.platform.into(),
        app_version: c.app_version,
        restores: c.restores.into_iter().map(Into::into).collect(),
        owns: c.owns.into_iter().map(Into::into).collect(),
        themes: c.themes.into_iter().map(theme).collect(),
        input_methods: c.input_methods,
        free: c.free.into_iter().map(room).collect::<Done<_>>()?,
    })
}

fn local(l: BackupLocal) -> b::LocalState {
    b::LocalState { settings_json: l.settings_json, input_methods_json: l.input_methods_json }
}

fn pending(p: b::Pending) -> BackupPending {
    let (reason, reason_item) = match p.reason {
        None => (None, None),
        Some(b::Reason::NoRoom) => (Some("NoRoom"), None),
        Some(b::Reason::Unavailable { item }) => (Some("Unavailable"), Some(item)),
        Some(b::Reason::Other) => (Some("Io"), None),
    };
    BackupPending {
        steps: p.steps,
        turn: p.turn,
        settings_json: p.settings_json,
        input_methods_json: p.input_methods_json,
        still_pending: p.still_pending,
        reason: reason.map(str::to_owned),
        reason_item,
        did_steps: p.did_steps,
        fails: signed(p.fails),
        can_abandon: p.can_abandon,
        abandoning: p.abandoning,
        not_back: p.not_back,
        unreadable: p.unreadable,
        kept: shown(p.kept),
    }
}

/// A theme's id in a backup, by its name.
pub fn theme_id(name: &str) -> String {
    b::theme_id(name)
}

/// A panic is the phone's failure: Swift ends the process for one out of a call that throws nothing, and `recover` is
/// made at each start.
fn caught<T>(f: impl FnOnce() -> Done<T>) -> Done<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(Err(BackupFailure::Io))
}

/// The backup's calls over one phone's directories, each waiting for another process's (in the keyboard's process two
/// seconds at most, then `Busy`): off the main thread, but for Android's `recover` as it starts. Nothing is kept
/// between calls but these: any thread, or another Door, may make the next.
pub struct Door {
    roots: b::Roots,
    launch: Option<b::Token>,
}

impl Door {
    /// `launch`: the App process's own random name (`[a-z0-9_-]{1,64}`), another each time it starts; none in the
    /// keyboard's process, which only recovers.
    pub fn new(roots: BackupRoots, launch: Option<String>) -> Done<Door> {
        let extra = roots.extra.into_iter().map(|e| Ok((e.prefix, root(e.root)?))).collect::<Done<_>>()?;
        let volumes = roots.volumes.into_iter().map(|v| v.map(PathBuf::from)).collect();
        let [engine, data] = [root(roots.engine)?, root(roots.host_data)?];
        let [config, themes, layouts] = [root(roots.host_config)?, root(roots.themes)?, root(roots.layouts)?];
        let roots = b::Roots::new(engine, data, config, themes, layouts, extra, volumes)?;
        let launch = launch.as_deref().map(token).transpose()?;
        Ok(Door { roots: if launch.is_some() { roots } else { roots.keyboard() }, launch })
    }

    fn launch(&self) -> Done<&b::Token> {
        self.launch.as_ref().ok_or_else(|| invalid("the App's alone"))
    }

    /// `learning`: the engine's copy of it; none where the App cannot reach the keyboard's.
    pub fn export(&self, c: BackupCaps, own: BackupOwn, learning: Option<Vec<u8>>, out: &str) -> Done<BackupSummary> {
        caught(|| {
            let favorite = |f: BackupFavorite| b::Favorite {
                text: f.text,
                time: f.time,
                sensitive: f.sensitive,
                folder: f.folder,
            };
            let custom = |t: BackupNamedPath| b::CustomTheme { name: t.name, pack: t.path.into() };
            let own = b::Own {
                build: unsigned(own.build),
                package: own.package,
                created: unsigned(own.created),
                settings_json: own.settings_json,
                input_methods_json: own.input_methods_json,
                learning,
                favorites: own.favorites.into_iter().map(favorite).collect(),
                clip_folders: own.clip_folders,
                custom_themes: own.custom_themes.into_iter().map(custom).collect(),
                android: own.android.into_iter().map(|f| (f.name, f.path.into())).collect(),
            };
            let s = b::export(&self.roots, &caps(c)?, own, Path::new(out))?;
            let lacks = |l: b::Lacks| BackupLacks { kind: l.kind.into(), why: l.why.into(), what: l.what };
            Ok(BackupSummary {
                items: s.items.into_iter().map(|(k, n)| BackupCount { kind: k.into(), count: signed(n) }).collect(),
                lacks: s.lacks.into_iter().map(lacks).collect(),
            })
        })
    }

    /// The backup read into a staging of `owner`'s (a random name) and checked; the phone's data as it was.
    pub fn inspect(&self, file: &str, c: BackupCaps, owner: &str) -> Done<BackupPreview> {
        caught(|| {
            let p = b::inspect(Path::new(file), &caps(c)?, &self.roots, &token(owner)?, self.launch()?)?;
            let restore =
                |r: b::Restore| BackupRestore { kind: r.kind.into(), count: signed(r.count), how: r.how.into() };
            let skip = |s: b::Skip| BackupSkip {
                kind: s.kind.map(Into::into),
                reason: s.reason.into(),
                count: signed(s.count),
                examples: s.examples,
            };
            Ok(BackupPreview {
                platform: p.from.platform,
                version: p.from.version,
                created: signed(p.from.created),
                android_same: p.rules == b::Rules::AndroidSame,
                restore: p.restore.into_iter().map(restore).collect(),
                skip: p.skip.into_iter().map(skip).collect(),
            })
        })
    }

    /// A staging the platform fills itself (Android's old backups), its files named by `prepare`'s extra steps.
    pub fn begin(&self, owner: &str) -> Done<()> {
        caught(|| Ok(b::begin(&self.roots, &token(owner)?, self.launch()?)?))
    }

    /// `owner`'s directory on each volume, none for one not there. What an inspect read is by its names in the backup
    /// under `staging/` of the volume it goes to: `android/external/` on the external storage's, not the first. Only
    /// all of them together tell what the backup lacks.
    pub fn token_dirs(&self, owner: &str) -> Done<Vec<Option<String>>> {
        caught(|| {
            let owner = token(owner)?;
            let dir = |v: &PathBuf| v.join(b::RESTORE_DIR).join(owner.as_str()).to_string_lossy().into_owned();
            Ok(self.roots.volumes().iter().map(|v| v.as_ref().map(dir)).collect())
        })
    }

    /// The App is still there, its preview or dialog open: each minute.
    pub fn heartbeat(&self, owner: &str) -> Done<()> {
        caught(|| {
            b::heartbeat(&self.roots, &token(owner)?);
            Ok(())
        })
    }

    /// Cancelled, or refused after the preview: `owner`'s staging let go of, unless committed.
    pub fn discard(&self, owner: &str) -> Done<()> {
        caught(|| {
            b::discard(&self.roots, &token(owner)?);
            Ok(())
        })
    }

    /// A staged theme the platform cannot open, left out before `prepare`; the keys of the settings that chose it.
    pub fn leave_theme(&self, owner: &str, id: &str) -> Done<Vec<String>> {
        caught(|| Ok(b::leave_theme(&self.roots, &token(owner)?, id)?))
    }

    pub fn prepare(&self, owner: &str, l: BackupLocal, extra: Vec<BackupStep>) -> Done<()> {
        caught(|| {
            let step = |s: BackupStep| b::Step { src: s.src, dst: b::Place { root: s.root, rel: s.rel } };
            Ok(b::prepare(&self.roots, &token(owner)?, &local(l), extra.into_iter().map(step).collect())?)
        })
    }

    /// From here the restore is done, now or at a later start.
    pub fn commit(&self, owner: &str) -> Done<BackupPending> {
        caught(|| Ok(pending(b::commit(&self.roots, &token(owner)?)?)))
    }

    /// Right before the platform writes `step`, or the engine reverts; only where true. `turn`: the `BackupPending`'s
    /// that gave the step, here and in the next two.
    pub fn platform_step_begins(&self, turn: &str, step: &str) -> Done<bool> {
        caught(|| Ok(b::platform_step_begins(&self.roots, turn, step)?))
    }

    pub fn platform_step_done(&self, turn: &str, step: &str) -> Done<BackupPending> {
        caught(|| Ok(pending(b::platform_step_done(&self.roots, turn, step)?)))
    }

    /// The platform's step could not be written; it is handed back by the next recover.
    pub fn platform_step_failed(&self, turn: &str, no_room: bool) {
        let _ = caught(|| {
            b::platform_step_failed(&self.roots, turn, no_room);
            Ok(())
        });
    }

    /// At each start, and before a restore or an undo: what was committed is done.
    pub fn recover(&self) -> BackupPending {
        let role = self.launch.clone().map_or(b::Role::Keyboard, |launch| b::Role::App { launch });
        caught(|| Ok(pending(b::recover(&self.roots, &role)))).unwrap_or_else(|_| BackupPending {
            still_pending: true,
            reason: Some("Io".into()),
            ..BackupPending::default()
        })
    }

    /// The restore given up, the phone as before it; only where `can_abandon`.
    pub fn abandon(&self) -> Done<BackupPending> {
        caught(|| Ok(pending(b::abandon(&self.roots)?)))
    }

    pub fn undo_info(&self) -> Option<BackupUndoInfo> {
        let info = caught(|| Ok(b::undo_info(&self.roots))).ok().flatten();
        info.map(|u| BackupUndoInfo {
            time: signed(u.time),
            expires: signed(u.expires),
            learning: u.learning.into(),
            unavailable: u.unavailable,
        })
    }

    /// The last restore undone; its steps as a commit's.
    pub fn undo(&self, owner: &str, l: BackupLocal) -> Done<BackupPending> {
        caught(|| Ok(pending(b::undo(&self.roots, &token(owner)?, self.launch()?, &local(l))?)))
    }

    /// The clipboard or the learning cleared by the user: no undo brings it back.
    pub fn drop_undo(&self) -> Done<()> {
        caught(|| Ok(b::drop_undo(&self.roots)?))
    }

    /// The directories of old files that restores given up unread left.
    pub fn kept_aside(&self) -> Vec<String> {
        caught(|| Ok(shown(b::kept_aside(&self.roots)))).unwrap_or_default()
    }

    pub fn drop_kept(&self) -> Done<()> {
        caught(|| Ok(b::drop_kept(&self.roots)?))
    }
}

/// What the settings' pages call [keys], a skip's examples; one with no row there has none.
pub fn setting_titles(keys: &[String], english: bool) -> Vec<String> {
    use youmo_settings::search::{index::title, words::Language};
    let language = if english { Language::English } else { Language::Chinese };
    keys.iter().filter_map(|k| title(k, language)).map(Into::into).collect()
}

#[cfg(test)]
#[test]
fn a_panic_is_a_failure() {
    assert_eq!(caught(|| -> Done<()> { panic!("in a call") }), Err(BackupFailure::Io));
}
