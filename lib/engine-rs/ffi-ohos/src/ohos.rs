//! The N-API surface ArkTS imports (`import { Engine } from 'libyoumo_ohos.so'`): [Engine] over a [Typist] and
//! [scene_build] over youmo-scene, every call on the thread that made it (the extension's ArkTS thread). Conversions
//! only; the logic is the typist's and the scene's.

use crate::scene::{self, SceneSize};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::ArrayBuffer;
use napi_ohos::{Env, Error, Result, Status};
use std::collections::HashMap;
use std::ffi::{CString, c_char, c_int, c_uint};
use std::fs::File;
use std::os::fd::BorrowedFd;
use std::path::Path;
use std::time::Duration;
use youmo_scene::wire::{LayoutText, PopupAsk, Sizes, ThemeText};
use youmo_typist::opener::Opener as Policy;
use youmo_typist::typist::{self, Key, Level, PhraseLine, Reply, Typist, WordKind, WordPut, WordRow};

#[link(name = "hilog_ndk.z")]
unsafe extern "C" {
    fn OH_LOG_Print(kind: c_int, level: c_int, domain: c_uint, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
}

// the ArkTS side's domain and tag, so `hilog | grep youmo` shows both
const DOMAIN: c_uint = 0x5970;
const LOG_APP: c_int = 0;

// the class is public; the message private, since an engine's message can quote what was typed
fn hilog(level: Level, class: &str, message: &str) {
    let level = match level {
        Level::Debug => 3,
        Level::Info => 4,
        Level::Warn => 5,
        Level::Error => 6,
    };
    let text = |s: &str| CString::new(s.replace('\0', " ")).unwrap_or_default();
    let (class, message) = (text(class), text(message));
    // SAFETY: NUL-terminated strings that outlive the call, two `%s` for two of them
    unsafe {
        OH_LOG_Print(
            LOG_APP,
            level,
            DOMAIN,
            c"youmo".as_ptr(),
            c"%{public}s: %{private}s".as_ptr(),
            class.as_ptr(),
            message.as_ptr(),
        );
    }
}

fn opening() {
    typist::set_sink(hilog);
}

/// What one key or pick does to the field and the bar (`Reply`), with JS's names.
#[napi(object)]
pub struct KeyReply {
    pub commit: String,
    pub delete_before: i32,
    pub preedit: String,
    pub candidates: Vec<String>,
    pub predicting: bool,
    pub has_previous_page: bool,
    pub has_next_page: bool,
    pub handed_back: bool,
    pub syllables: Vec<String>,
    pub syllables_id: i32,
}

impl From<Reply> for KeyReply {
    fn from(r: Reply) -> Self {
        KeyReply {
            commit: r.commit,
            delete_before: r.delete_before,
            preedit: r.preedit,
            candidates: r.candidates,
            predicting: r.predicting,
            has_previous_page: r.has_previous_page,
            has_next_page: r.has_next_page,
            handed_back: r.handed_back,
            syllables: r.syllables,
            syllables_id: r.syllables_id,
        }
    }
}

fn failed(e: String) -> Error {
    Error::new(Status::GenericFailure, e)
}

/// A file the text pack lacks, lying in [fd] as `getRawFdSync` gives a HAP's rawfile: the app's own assets.
#[napi(object)]
pub struct LentFile {
    pub name: String,
    pub fd: i32,
    pub offset: i64,
    pub length: i64,
}

fn borrowed(fd: i32) -> Result<File> {
    // SAFETY: the caller holds fd open for this call; only a duplicate of it is kept
    let file = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().map_err(|e| failed(e.to_string()))?;
    Ok(File::from(file))
}

/// Opens engines by one policy (`youmo-typist`'s): a pack that failed is not tried again until it changes; a learning
/// directory that is busy or cannot be written yet gives an engine that learns in memory ([Engine::keeps] false).
#[napi]
pub struct Opener {
    policy: Policy,
}

fn engine(opened: std::result::Result<Option<Typist>, String>) -> Result<Option<Engine>> {
    Ok(opened.map_err(failed)?.map(|typist| Engine { typist }))
}

#[napi]
impl Opener {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        opening();
        Opener { policy: Policy::new() }
    }

    /// [data]: the text pack's `.youmopack` or a directory of its files; [userDir]: where learning is kept, none for
    /// memory alone; [offsetMs]: the time zone's offset now. Null when this same pack failed before; throws when it
    /// does not open now.
    #[napi(catch_unwind)]
    pub fn open(&self, data: String, user_dir: Option<String>, offset_ms: i32) -> Result<Option<Engine>> {
        engine(self.policy.open(Path::new(&data), user_dir.as_deref().map(Path::new), offset_ms, Duration::ZERO))
    }

    /// The same over a pack lying in [fd] from [offset] for [length] bytes, as `getRawFdSync` gives a HAP's rawfile,
    /// with the files it lacks [lent]; every fd is the caller's to close.
    #[napi(catch_unwind)]
    pub fn within(
        &self,
        fd: i32,
        offset: i64,
        length: i64,
        lent: Vec<LentFile>,
        user_dir: Option<String>,
        offset_ms: i32,
    ) -> Result<Option<Engine>> {
        let bad = |fd: i32, offset: i64, length: i64| fd < 0 || offset < 0 || length < 0;
        if bad(fd, offset, length) || lent.iter().any(|l| bad(l.fd, l.offset, l.length)) {
            return Err(failed("no such region".to_string()));
        }
        let lent = lent
            .into_iter()
            .map(|l| Ok((l.name, borrowed(l.fd)?, l.offset as u64, l.length as u64)))
            .collect::<Result<Vec<_>>>()?;
        engine(self.policy.open_within(
            borrowed(fd)?,
            offset as u64,
            length as u64,
            "rawfile/text.youmopack",
            lent,
            user_dir.as_deref().map(Path::new),
            offset_ms,
            Duration::ZERO,
        ))
    }
}

#[napi]
pub struct Engine {
    typist: Typist,
}

#[napi]
impl Engine {
    /// Whether what it learns is kept (false: in memory, the learning directory not writable yet).
    #[napi(catch_unwind)]
    pub fn keeps(&self) -> bool {
        self.typist.keeps()
    }

    /// Each punctuation key's first mark, as the keys and their long presses show it.
    #[napi(catch_unwind)]
    pub fn punctuation_keys(&self) -> HashMap<String, String> {
        self.typist.punctuation_keys().into_iter().collect()
    }

    /// [key]: a character as typed, or `space`, `backspace`, `enter`, `pageUp`, `pageDown`.
    #[napi(catch_unwind)]
    pub fn key(&mut self, key: String, learning: bool) -> Result<KeyReply> {
        // the key's name is not in the message: the log is public, a name is what was typed
        let k = Key::named(&key).ok_or_else(|| failed("no such key".to_string()))?;
        self.typist.key(k, learning).map(Into::into).map_err(failed)
    }

    /// The [index]th candidate of the page shown.
    #[napi(catch_unwind)]
    pub fn pick(&mut self, index: i32, learning: bool) -> Result<KeyReply> {
        self.typist.pick(index, learning).map(Into::into).map_err(failed)
    }

    /// Pinyin by the nine keys or by letters; what is typed is dropped.
    #[napi(catch_unwind)]
    pub fn set_nine(&mut self, nine: bool) -> Result<KeyReply> {
        self.typist.set_nine(nine).map(Into::into).map_err(failed)
    }

    /// [count] candidates of the whole list from the [from]th, fewer at its end.
    #[napi(catch_unwind)]
    pub fn candidates(&self, from: i32, count: i32) -> Result<Vec<String>> {
        self.typist.candidates(from, count).map_err(failed)
    }

    /// The [index]th candidate of the whole list, as [candidates] counts.
    #[napi(catch_unwind)]
    pub fn pick_at(&mut self, index: i32, learning: bool) -> Result<KeyReply> {
        self.typist.pick_at(index, learning).map(Into::into).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn reset(&mut self) -> Result<KeyReply> {
        self.typist.reset().map(Into::into).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn set_offset(&self, offset_ms: i32) {
        self.typist.set_offset(offset_ms);
    }

    /// [level] `LOW`, `MEDIUM` or `HIGH` (which sentence models run) and [fuzzy] the 模糊音 pairs by the engine's names
    /// (`Z_ZH`, `AN_ANG`, …); every other setting the engine's default. Throws on a name it does not know.
    #[napi(catch_unwind)]
    pub fn set_settings(&self, level: String, fuzzy: Vec<String>) -> Result<()> {
        self.typist.set_settings(&level, &fuzzy).map_err(failed)
    }

    /// Android's 清空学到的: what was learned and the habits with it; with [all], the user's words, pins and blocks
    /// too (back to as installed). False if nothing was cleared.
    #[napi(catch_unwind)]
    pub fn clear_learned(&self, all: bool) -> Result<bool> {
        self.typist.clear_learned(all).map_err(failed)
    }

    /// The user's custom phrases as [formatPhrases] wrote them (empty: none, the built-in ones alone).
    #[napi(catch_unwind)]
    pub fn set_phrases(&self, text: String) -> Result<()> {
        self.typist.set_phrases(&text).map_err(failed)
    }

    /// The user's words of [kind] (`added`, `learned`, `blocked`) as the word page lists them.
    #[napi(catch_unwind)]
    pub fn user_words(&self, kind: String) -> Result<Vec<UserWord>> {
        let rows = self.typist.user_words(word_kind(&kind)?).map_err(failed)?;
        Ok(rows.into_iter().map(UserWord::from).collect())
    }

    /// The reading the dictionary gives [text], null when it has none (Android's `pinyinOf`, for the word page to fill
    /// in and the user to check).
    #[napi(catch_unwind)]
    pub fn pinyin_of(&self, text: String) -> Result<Option<String>> {
        self.typist.pinyin_of(&text).map_err(failed)
    }

    /// 添加词, or with [block] 屏蔽一个词; [pinyin] blank reads the word's own. `put` with the pinyin used, `unknown`
    /// (no reading found) or `invalid` (the pinyin does not read it).
    #[napi(catch_unwind)]
    pub fn put_word(&self, text: String, pinyin: String, block: bool) -> Result<WordPutting> {
        Ok(match self.typist.put_word(&text, &pinyin, block).map_err(failed)? {
            WordPut::Put(p) => WordPutting { outcome: "put".into(), pinyin: Some(p) },
            WordPut::Unknown => WordPutting { outcome: "unknown".into(), pinyin: None },
            WordPut::Invalid => WordPutting { outcome: "invalid".into(), pinyin: None },
        })
    }

    /// Deletes [words] as listed of [kind]: added ones untypeable, learned forgotten, blocked shown again. How many
    /// were there.
    #[napi(catch_unwind)]
    pub fn remove_words(&self, kind: String, words: Vec<UserWord>) -> Result<u32> {
        let rows: Vec<WordRow> = words.into_iter().map(WordRow::from).collect();
        let n = self.typist.remove_words(word_kind(&kind)?, &rows).map_err(failed)?;
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
    /// can be written: close it and open another, which reads the learning there.
    #[napi(catch_unwind)]
    pub fn user_dir_ready(&self) -> bool {
        self.typist.user_dir_ready()
    }

    /// The messages since the last take, oldest first; each went to hilog as it came.
    #[napi(catch_unwind)]
    pub fn take_logs(&self) -> Vec<String> {
        self.typist.take_logs()
    }

    /// Closes the engine, waiting up to [timeoutMs] for its writes; false if they outlast it.
    #[napi(catch_unwind)]
    pub fn close(&mut self, timeout_ms: u32) -> Result<bool> {
        self.typist.close(u64::from(timeout_ms)).map_err(failed)
    }
}

/// A theme's picture: its cuts' files (each in `filesIn`), its blur in dp and brightness in percent.
#[napi(object)]
pub struct ScenePicture {
    pub portrait: Option<String>,
    pub landscape: Option<String>,
    pub blur_dp: f64,
    pub brightness: f64,
}

/// The bar's ground: [color] alone, or, [picture] set, the picture's part (blur in dp, brightness in %, [over] laid on
/// it) with [color] where there is no picture.
#[napi(object)]
pub struct SceneBarBase {
    pub picture: bool,
    pub color: u32,
    pub blur_dp: f64,
    pub brightness: f64,
    pub over: Option<u32>,
}

/// A path of a theme's SVG icon: its outline, its own colour (0xAARRGGBB; none: the icon's tint), its rule, its alpha.
#[napi(object)]
pub struct SvgPath {
    pub d: String,
    pub fill: Option<u32>,
    pub rule: String,
    pub alpha: f64,
}

/// A theme's SVG icon: its view box (vx, vy, vw, vh) and paths, fitted alike in a key's box.
#[napi(object)]
pub struct SvgIcon {
    pub vw: f64,
    pub vh: f64,
    pub vx: f64,
    pub vy: f64,
    pub paths: Vec<SvgPath>,
}

/// [text] read as a theme's SVG icon; null when it is not one a theme may give, and the app's own is drawn.
#[napi(catch_unwind)]
pub fn svg_icon(text: String) -> Option<SvgIcon> {
    scene::svg(&text).map(|s| SvgIcon {
        vw: s.width,
        vh: s.height,
        vx: s.x,
        vy: s.y,
        paths: s
            .paths
            .into_iter()
            .map(|(d, fill, even_odd, alpha)| SvgPath {
                d,
                fill,
                rule: if even_odd { "evenodd" } else { "nonzero" }.to_string(),
                alpha,
            })
            .collect(),
    })
}

/// A custom phrase: [order] its place among the candidates from 1, negative while turned off.
#[napi(object)]
pub struct CustomPhrase {
    pub key: String,
    pub order: i32,
    pub value: String,
}

/// The user's phrase file read as the engine reads it, turned-off ones too.
#[napi(catch_unwind)]
pub fn custom_phrases(text: String) -> Vec<CustomPhrase> {
    typist::phrases_of(&text).into_iter().map(|p| CustomPhrase { key: p.key, order: p.order, value: p.value }).collect()
}

/// [phrases] as the phrase file, for [custom_phrases] and `Engine.setPhrases`.
#[napi(catch_unwind)]
pub fn format_phrases(phrases: Vec<CustomPhrase>) -> String {
    let lines: Vec<PhraseLine> =
        phrases.into_iter().map(|p| PhraseLine { key: p.key, order: p.order, value: p.value }).collect();
    typist::phrases_text(&lines)
}

/// Whether [key] may be a phrase's key: letters alone.
#[napi(catch_unwind)]
pub fn is_phrase_key(key: String) -> bool {
    typist::is_phrase_key(&key)
}

/// A word as the word page lists it: lastUsed local days since the epoch and idle typing days since (-2147483648
/// when unknown), order larger for later learned, table the input method of a table's word (empty for pinyin's).
#[napi(object)]
pub struct UserWord {
    pub text: String,
    pub pinyin: String,
    pub count: f64,
    pub last_used: i32,
    pub idle: i32,
    pub order: f64,
    pub table: String,
}

impl From<WordRow> for UserWord {
    fn from(w: WordRow) -> Self {
        UserWord {
            text: w.text,
            pinyin: w.pinyin,
            count: f64::from(w.count),
            last_used: w.last_used,
            idle: w.idle,
            order: w.order as f64,
            table: w.table,
        }
    }
}

impl From<UserWord> for WordRow {
    fn from(w: UserWord) -> Self {
        WordRow {
            text: w.text,
            pinyin: w.pinyin,
            count: w.count as f32,
            last_used: w.last_used,
            idle: w.idle,
            order: w.order as i64,
            table: w.table,
        }
    }
}

/// What `Engine.putWord` did: outcome `put` (pinyin the one used), `unknown` or `invalid`.
#[napi(object)]
pub struct WordPutting {
    pub outcome: String,
    pub pinyin: Option<String>,
}

fn word_kind(name: &str) -> Result<WordKind> {
    WordKind::named(name).ok_or_else(|| failed(format!("no such word list: {name}")))
}

/// Whether [pinyin] reads [text], a syllable a character.
#[napi(catch_unwind)]
pub fn word_reads(text: String, pinyin: String) -> bool {
    typist::word_reads(&text, &pinyin)
}

/// The scene calls that panicked so far, caught and answered as refusals; each went to hilog with its place and trace.
#[napi(catch_unwind)]
pub fn scene_panics() -> u32 {
    scene::panics()
}

// the app's library carries this text, the test library not: harmony/hvigorfile.ts refuses a HAP without it
#[cfg(not(feature = "replay"))]
const NO_REPLAY: &str = "! replay needs the replay feature\n";

/// youmo-replay's [layer] [script] over the files under [root]: its transcript.
#[napi(catch_unwind)]
pub fn replay(layer: String, script: String, root: String) -> String {
    #[cfg(feature = "replay")]
    return youmo_replay::replay(&layer, &script, Path::new(&root));
    #[cfg(not(feature = "replay"))]
    {
        let _ = (layer, script, root);
        NO_REPLAY.into()
    }
}

/// Every replay case against its golden file under [root]; the report's last line counts those that failed.
#[napi(catch_unwind)]
pub fn replay_check(root: String) -> String {
    #[cfg(feature = "replay")]
    return youmo_replay::check(Path::new(&root));
    #[cfg(not(feature = "replay"))]
    {
        let _ = root;
        NO_REPLAY.into()
    }
}

/// Reads the pack at [path] through as Android's import does (signature, manifest, every file's hash) and writes it to
/// [out] STORED, to be mapped in place, whatever zip it came as: its version, for the app's import before it renames
/// the pack into place. Trusts the release key alone.
#[napi(catch_unwind)]
pub fn check_pack(path: String, out: String) -> Result<i32> {
    let m = youmo_pack::built::checker()
        .begin(Path::new(&path))
        .and_then(|c| c.write_to(Path::new(&out)))
        .map_err(|r| failed(format!("{r:?}")))?;
    Ok(m.version)
}

/// A theme as its file's text, the version drawn and the system's colours (ARGB by name); [filesIn] a pack's directory.
/// Read once, on the first scene built with it.
#[napi]
pub struct SceneTheme(ThemeText);

#[napi]
impl SceneTheme {
    #[napi(constructor, catch_unwind)]
    pub fn new(
        text: String,
        dark: bool,
        system_light: HashMap<String, i32>,
        system_dark: HashMap<String, i32>,
        files_in: Option<String>,
    ) -> Self {
        // the sink for the scene's caught panics, before any engine opens
        opening();
        SceneTheme(scene::theme(text, dark, system_light, system_dark, files_in))
    }

    /// The theme's fonts by name, each a file in `filesIn`: a text op names its font.
    #[napi(catch_unwind)]
    pub fn fonts(&self) -> HashMap<String, String> {
        scene::fonts(&self.0)
    }

    /// The theme's icons by name, each a file in `filesIn`: an icon op names its icon.
    #[napi(catch_unwind)]
    pub fn icons(&self) -> HashMap<String, String> {
        scene::icons(&self.0)
    }

    /// The theme's picture for this light or dark; null with none.
    #[napi(catch_unwind)]
    pub fn picture(&self) -> Option<ScenePicture> {
        scene::picture(&self.0).map(|(portrait, landscape, blur_dp, brightness)| ScenePicture {
            portrait,
            landscape,
            blur_dp,
            brightness,
        })
    }

    /// The bar's own ground; null where the keyboard's shows through. [scenes]: the window's, as Android's
    /// SceneWindow.scenes (compact, landscape, floating, one-handed, split, flat); `dark` comes from the theme, so
    /// leaving them out still gives the `@dark bar` styles.
    #[napi(catch_unwind)]
    pub fn bar_base(&self, scenes: Option<Vec<String>>) -> Option<SceneBarBase> {
        scene::bar_base(&self.0, scenes.unwrap_or_default()).map(|b| match b {
            scene::BarBase::Solid(color) => {
                SceneBarBase { picture: false, color, blur_dp: 0.0, brightness: 0.0, over: None }
            }
            scene::BarBase::Picture { blur_dp, brightness, over, fallback } => {
                SceneBarBase { picture: true, color: fallback, blur_dp, brightness, over }
            }
        })
    }

    /// The theme's colours by name as 0xAARRGGBB, for this light or dark: the bar and panels drawn beside the scene.
    #[napi(catch_unwind)]
    pub fn colors(&self) -> HashMap<String, u32> {
        scene::colors(&self.0)
    }
}

/// A layout and the fragments it includes (by id), each as its file's text.
#[napi]
pub struct SceneLayout(LayoutText);

#[napi]
impl SceneLayout {
    #[napi(constructor, catch_unwind)]
    pub fn new(layout: String, fragments: HashMap<String, String>) -> Self {
        SceneLayout(LayoutText::new(layout, fragments))
    }

    /// Its named keys' built-in long-press lists, the letters' as [caps] has them; none for a layout not read.
    #[napi(catch_unwind)]
    pub fn key_lists(&self, caps: bool) -> Vec<scene::KeyList> {
        scene::key_lists(&self.0, caps)
    }

    /// Its keys' corners with no setting of the user's, as the env's `marks`; null for a layout not read.
    #[napi(catch_unwind)]
    pub fn marks(&self, punctuation: HashMap<String, String>) -> Option<String> {
        scene::marks(&self.0, punctuation)
    }
}

/// The platform's text sizes, told in batches: what [scene_build] answers it lacks, measured and told at once.
#[napi]
pub struct SceneMeasurer(Sizes);

#[napi]
impl SceneMeasurer {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        SceneMeasurer(Sizes::default())
    }

    #[napi(catch_unwind)]
    pub fn tell(&self, sizes: Vec<SceneSize>) {
        scene::tell(&self.0, sizes);
    }
}

/// The scene of [layout] in [theme] for [envJson] (EnvJson's) as bytes, the encoding Android's SceneBytes reads: tag
/// 0 and the scene, 1 and the problems that refused it, 2 and the texts [measurer] is to be told before asking again.
#[napi(catch_unwind)]
pub fn scene_build<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    layout: &SceneLayout,
    env_json: String,
    measurer: &SceneMeasurer,
) -> Result<ArrayBuffer<'e>> {
    ArrayBuffer::from_data(env, scene::build(&theme.0, &layout.0, &env_json, &measurer.0))
}

/// The key preview bubble of [text] over a key [keyWidth] wide ([size]: the text's px, null for a symbol's), as
/// [scene_build]'s bytes with the answer's own tag first (0: a scene).
#[napi(catch_unwind)]
pub fn scene_preview<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    text: String,
    key_width: f64,
    size: Option<f64>,
) -> Result<ArrayBuffer<'e>> {
    ArrayBuffer::from_data(
        env,
        scene::popup(&theme.0, &env_json, &measurer.0, PopupAsk::Preview { text, key_width, size }),
    )
}

/// A long press's keys' width, height and text size (2: numbers) for [labels] in [columns], within [room] px.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scene_popup_keys<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    labels: Vec<String>,
    columns: i32,
    room: Option<f64>,
    min_width: f64,
    height: f64,
) -> Result<ArrayBuffer<'e>> {
    let ask = PopupAsk::Keys { labels, columns, room, min_width, height };
    ArrayBuffer::from_data(env, scene::popup(&theme.0, &env_json, &measurer.0, ask))
}

/// A long press's keys: [rows] bottom first, each the labels' indices by column (-1: none), [selected] in focus.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scene_popup<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    labels: Vec<String>,
    rows: Vec<Vec<i32>>,
    width: f64,
    height: f64,
    size: f64,
    selected: i32,
) -> Result<ArrayBuffer<'e>> {
    let ask = PopupAsk::Popup { labels, rows, width, height, size, selected };
    ArrayBuffer::from_data(env, scene::popup(&theme.0, &env_json, &measurer.0, ask))
}

/// The nine keys' [digit] as a key while typing pinyin by them; null for no digit.
#[napi(catch_unwind)]
pub fn nine_key(digit: u32) -> Option<String> {
    typist::nine_key(digit).map(String::from)
}

/// The [index]th of the syllables a reply offered in list [id], as a key; null for none.
#[napi(catch_unwind)]
pub fn syllable_key(index: i32, id: i32) -> Option<String> {
    typist::syllable(index, id).map(String::from)
}
