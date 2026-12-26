//! The user's layouts for Swift: 布局's page (`youmo_board::layout_page`) over the App Group's `layouts/<id>.xml`, and
//! those the keyboard draws. The files are from anyone.

use crate::boards_door::{LetterKeys, scheme_name};
use crate::panics::calm;
use crate::scene::{SceneLayout, SceneTheme};
use crate::settings_door::SettingValue;
use crate::{TypingError, failed};
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;
use youmo_board::custom_layouts::valid_id;
use youmo_board::file_gestures;
use youmo_board::im_keyboards::{self, Chosen, Layout};
use youmo_board::key_slots::now_of;
use youmo_board::layout_page::{self as page, Ask, Change, Entry, Here, Opened, Page, Puts, Settings};
use youmo_board::number_pad::NumberPad;
use youmo_board::panel_layouts::{self, Panel};
use youmo_board::scroll_list_store::{self, ScrollListStore};
use youmo_board::shortcut::KeyCommand;
use youmo_engine::runtime::im;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::scroll_lists::{self, Typed};
use youmo_scene::keys::slot_defaults::icon;
use youmo_scene::layout::model::OnSplit;
use youmo_scene::layout::{pack_layouts, table_keys, user};
use youmo_scene::wire::{self, LayoutText};
use youmo_themes::APP_VERSION;
use youmo_themes::guard::{self, Guard};

/// The guard's files' name: a layout that ended the keyboard twice in a row is not drawn until the user was told.
const GUARD: &str = "layout";

const HERE: Here = Here {
    keyboard: "iPhone 键盘",
    // every keyboard the app has: the letter keyboards through `boards_door`
    has: |_, _| true,
    acts,
    lacks: &[
        ("backspace", "没有 ⌫：删不了字，打拼音时打错的字母去不掉"),
        ("lang", "没有地球键：换输入法要把长按空格设成切换输入法"),
        ("lang-no-space", "没有地球键：换输入法要把长按空格设成切换输入法；也没有空格，空格长按也用不了"),
    ],
};

/// What SceneView does of a key it has no name for.
fn acts(action: &str) -> bool {
    let text = action.starts_with("commit:") || action.chars().count() == 1;
    text || youmo_board::layout_tap::of(action).is_some()
        || action.starts_with("layout:")
        || action.starts_with("sym:KP_")
        || ["lang", "caps", "caps:lock", "panel-lock", "panel-back", "sym:BackSpace", "sym:space", "sym:Return"]
            .contains(&action)
}

fn set_of(stored: &HashMap<String, SettingValue>) -> (Settings, String) {
    let text = |k: &str| match stored.get(k) {
        Some(SettingValue::Text { text }) => Some(text.clone()),
        _ => None,
    };
    let set = page::KEYS
        .iter()
        .chain(&page::TABLE_KEYS)
        .chain(&page::READ)
        .filter_map(|k| Some((k.to_string(), text(k)?)))
        .collect();
    let scheme = scheme_name(&text("ShuangpinProfile").unwrap_or_default()).to_string();
    (set, scheme)
}

fn dir(home: &Path) -> PathBuf {
    home.join("layouts")
}

fn file(home: &Path, id: &str) -> PathBuf {
    dir(home).join(format!("{id}.xml"))
}

fn stamp(m: &fs::Metadata) -> String {
    let at = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    format!("{at}-{}", m.len())
}

/// None: not there. One too big or not text reads as a file with nothing in it.
fn entry(home: &Path, id: &str) -> Option<Entry> {
    let path = file(home, id);
    let read = || -> io::Result<(String, String)> {
        let f = fs::File::open(&path)?;
        let stamp = stamp(&f.metadata()?);
        let mut bytes = Vec::new();
        f.take(pack_layouts::MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > pack_layouts::MAX_BYTES {
            bytes.clear();
        }
        Ok((String::from_utf8(bytes).unwrap_or_default(), stamp))
    };
    match read() {
        Ok((text, stamp)) => Some(Entry::of(id, Some(text), &stamp, APP_VERSION)),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(_) => Some(Entry::of(id, None, "", APP_VERSION)),
    }
}

fn ids(home: &Path) -> io::Result<Vec<String>> {
    let files = match fs::read_dir(dir(home)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        files => files?,
    };
    let mut out = Vec::new();
    for f in files {
        let name = f?.file_name().to_string_lossy().into_owned();
        out.extend(name.strip_suffix(".xml").filter(|id| valid_id(id)).map(String::from));
    }
    Ok(out)
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LayoutGestures {
    pub lists: String,
    pub swipes: String,
}

/// `key_lists` and `key_swipes` with what 0.8.0 took from the user's layouts in [home] moved in, those of [used] first;
/// None where there is nothing to do, or a file does not read for now.
fn gestures(home: &Path, used: &[String], lists: &str, swipes: &str) -> Option<LayoutGestures> {
    if file_gestures::done(lists, swipes) {
        return None;
    }
    let mut ids = ids(home).ok()?;
    ids.sort_by_key(|id| (!used.contains(id), id.clone()));
    let texts = ids
        .iter()
        .filter_map(|id| entry(home, id))
        .map(|e| (!e.waits).then_some(e.text))
        .collect::<Option<Vec<_>>>()?;
    file_gestures::moved(lists, swipes, &texts).map(|(lists, swipes)| LayoutGestures { lists, swipes })
}

// whole or not at all: the keyboard reads it
fn write(home: &Path, id: &str, text: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(ErrorKind::InvalidInput.into());
    }
    // one at a time: a save and a theme's import on two threads would share the file
    static SAVING: Mutex<()> = Mutex::new(());
    let _one = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
    fs::create_dir_all(dir(home))?;
    // the app and the keyboard both save: each its own file, or one's text could be renamed under the other's id
    let new = dir(home).join(format!(".saving-{}", std::process::id()));
    let mut f = fs::File::create(&new)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    fs::rename(new, file(home, id))
}

fn io(e: io::Error) -> TypingError {
    failed(youmo_themes::said::io(&e))
}

/// A setting to store.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutPut {
    pub key: String,
    pub value: String,
}

fn puts(p: Puts) -> Vec<LayoutPut> {
    p.into_iter().map(|(key, value)| LayoutPut { key: key.into(), value }).collect()
}

/// What to store after a change, in order, and what to say.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutChange {
    pub puts: Vec<LayoutPut>,
    pub said: String,
}

impl From<Change> for LayoutChange {
    fn from(c: Change) -> Self {
        LayoutChange { puts: puts(c.puts), said: c.said }
    }
}

/// A thumbnail's key: its sides as shares of the board.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutCell {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// letter, space, enter or function
    pub kind: String,
}

/// A card of the page; [panel]: `number`, `symbols`, or empty for the letters.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutCard {
    pub id: String,
    pub name: String,
    pub own: bool,
    pub panel: String,
    pub used: String,
    /// what its button says; empty for none
    pub action: String,
    pub cells: Vec<LayoutCell>,
    /// its file's text where it reads
    pub text: Option<String>,
}

/// A slot asked about in 用在….
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutSlot {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// Why it cannot be ticked, shown greyed; empty where it can.
    pub refused: String,
}

/// [slots] empty with a [title]: only said. [panel] not empty: yes or no, then [LayoutPage::use_panel]. [one]: yes or no
/// of the one slot.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutAsk {
    pub title: String,
    pub slots: Vec<LayoutSlot>,
    pub panel: String,
    pub one: bool,
}

/// An import read: [id] empty where refused.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutOpened {
    pub id: String,
    pub title: String,
    pub said: String,
}

#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutInfo {
    pub title: String,
    pub said: String,
}

#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutChoice {
    pub value: String,
    pub name: String,
}

/// An input method's 键盘: its choices and the one set.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct LayoutChoices {
    pub choices: Vec<LayoutChoice>,
    pub now: String,
    /// typed on the nine keys, the app's or a layout of the user's
    pub nine: bool,
    /// The keyboard it is typed on, as `Layout` names it.
    pub drawn: String,
}

/// The files and settings as they were when it was made: one for each listing, question or change, off the main thread.
#[derive(uniffi::Object)]
pub struct LayoutPage {
    home: PathBuf,
    page: Page<'static>,
}

fn panel_of(panel: &str) -> Result<Panel, TypingError> {
    Panel::of(Some(panel)).ok_or_else(|| failed("no such panel".into()))
}

#[uniffi::export]
impl LayoutPage {
    /// [stored]: the settings. Fails where the files cannot be listed: nothing is then to be changed.
    #[uniffi::constructor]
    pub fn new(home: String, stored: HashMap<String, SettingValue>) -> Result<Arc<Self>, TypingError> {
        let home = PathBuf::from(home);
        let (set, scheme) = set_of(&stored);
        let entries = ids(&home).map_err(io)?.iter().filter_map(|id| entry(&home, id)).collect();
        let page = Page::new(entries, set, &scheme, APP_VERSION, &HERE);
        Ok(Arc::new(LayoutPage { home, page }))
    }

    pub fn cards(&self) -> Vec<LayoutCard> {
        let card =
            |c: page::Card, layout: Option<&youmo_scene::layout::model::Layout>, text: Option<String>| LayoutCard {
                cells: layout.map(user::cells).unwrap_or_default().into_iter().map(cell).collect(),
                panel: c.panel.map_or("", Panel::family).into(),
                id: c.id,
                name: c.name,
                own: c.own,
                used: c.used,
                action: c.action.into(),
                text,
            };
        // the keyboard's own
        let app =
            ["qwerty", "nine", "luan17", "zhuyin", "zhuyin-nine", "number", "symbols"].into_iter().filter_map(|b| {
                let l = user::sources().layout(b)?;
                Some(card(self.page.built_in(b, &l.name), Some(l), None))
            });
        let own = self.page.entries.iter().map(|e| {
            let drawn = e.layout.as_ref().filter(|_| e.problems.is_empty());
            card(self.page.card(e), drawn, drawn.map(|_| e.text.clone()))
        });
        app.chain(own).collect()
    }

    /// A picked file's bytes; nothing is stored. [theme]: told of the keys it leaves blank.
    pub fn open(&self, bytes: Vec<u8>, theme: Option<Arc<SceneTheme>>) -> LayoutOpened {
        let refused = |said: &str| LayoutOpened { id: String::new(), title: "导入错误".into(), said: said.into() };
        if bytes.len() > pack_layouts::MAX_BYTES {
            return refused("文件超过 128 KB，布局不会这么大");
        }
        let Ok(text) = String::from_utf8(bytes) else {
            return refused("这个文件不是布局（不是 UTF-8 文本）");
        };
        match self.page.open(&text, theme.and_then(|t| wire::theme_of(&t.0)).as_ref()) {
            Opened::Refused { title, said } => LayoutOpened { id: String::new(), title: title.into(), said },
            Opened::Ok { id, title, said } => LayoutOpened { id, title, said },
        }
    }

    /// What [open] took, as the user said yes to: judged again by what is there now.
    pub fn save(&self, bytes: Vec<u8>) -> Result<LayoutChange, TypingError> {
        let o = self.open(bytes.clone(), None);
        let text = String::from_utf8(bytes).map_err(|_| failed(o.said.clone()))?;
        if o.id.is_empty() {
            return Err(failed(o.said));
        }
        write(&self.home, &o.id, &text).map_err(io)?;
        Ok(self.page.saved(&o.id, &text).into())
    }

    /// Where to use [id]; [imported]: just now.
    pub fn ask(&self, id: String, imported: bool) -> LayoutAsk {
        let ask = |title, slots, panel: &str, one| LayoutAsk { title, slots, panel: panel.into(), one };
        let slot = |id: &str, name: &str, on, refused: &str| LayoutSlot {
            id: id.into(),
            name: name.into(),
            on,
            refused: refused.into(),
        };
        match self.page.ask(&id, imported) {
            Ask::Nothing(said) => ask(said, vec![], "", false),
            Ask::Panel { panel, said } => ask(said, vec![], panel.family(), false),
            Ask::One { slot: s, said } => ask(said, vec![slot(s, "", false, "")], "", true),
            Ask::Many { title, slots } => {
                ask(title, slots.into_iter().map(|s| slot(s.id, &s.name, s.on, &s.refused)).collect(), "", false)
            }
        }
    }

    pub fn ticked(&self, id: String, asked: Vec<String>, ticked: Vec<String>, imported: bool) -> Vec<LayoutPut> {
        let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
        let ticked: Vec<&str> = ticked.iter().map(String::as_str).collect();
        puts(self.page.ticked(&id, &asked, &ticked, imported))
    }

    /// [id] empty: the app's.
    pub fn use_panel(&self, panel: String, id: String) -> Result<LayoutChange, TypingError> {
        Ok(self.page.use_panel(panel_of(&panel)?, &id).into())
    }

    pub fn info(&self, id: String) -> LayoutInfo {
        let (title, said) = self.page.info(&id);
        LayoutInfo { title, said }
    }

    pub fn export_name(&self, id: String) -> String {
        page::export_name(self.page.entry(&id).map_or(&id, Entry::name))
    }

    pub fn delete_asked(&self, id: String) -> String {
        self.page.delete_asked(&id)
    }

    pub fn delete(&self, id: String) -> Result<Vec<LayoutPut>, TypingError> {
        if !valid_id(&id) {
            return Err(failed("没有这个布局".into()));
        }
        match fs::remove_file(file(&self.home, &id)) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(io(e)),
            _ => {}
        }
        Ok(puts(self.page.deleted(&id)))
    }

    /// Nil where there is nothing to choose.
    pub fn keyboards(&self, im: String) -> Option<LayoutChoices> {
        calm(
            || None,
            || {
                let (all, now) = self.page.keyboards(&im)?;
                let choices = all.into_iter().map(|(value, name)| LayoutChoice { value, name }).collect();
                let drawn = format!("{:?}", self.page.drawn(&im));
                Some(LayoutChoices { choices, now, nine: self.page.nine_drawn(&im), drawn })
            },
        )
    }

    pub fn choose(&self, im: String, value: String) -> Vec<LayoutPut> {
        calm(Vec::new, || puts(self.page.choose(&im, &value)))
    }

    /// 每个键盘单独设置's keyboards, those the input methods [methods] are typed on marked.
    pub fn style_boards(&self, methods: Vec<String>) -> Vec<BoardStyleRow> {
        calm(Vec::new, || {
            let rows = self.page.style_boards(&methods).into_iter();
            rows.map(|b| BoardStyleRow { board: b.board, name: b.name, splits: b.splits }).collect()
        })
    }

    /// The ids of the user's layouts that take a split.
    pub fn splitting(&self) -> Vec<String> {
        calm(Vec::new, || self.page.splitting().into_iter().map(String::from).collect())
    }

    /// The layouts the keyboard ended drawing, twice in a row each; none for those imported anew or deleted since.
    pub fn ended(&self) -> Option<LayoutsEnded> {
        let now = |k: &String| {
            let id = guard::name_of(k);
            fs::metadata(file(&self.home, id)).map_or_else(|e| e.kind() != ErrorKind::NotFound, |m| *k == key(id, &m))
        };
        let (keys, gone): (Vec<String>, Vec<String>) = guard::stopped(&self.home, GUARD).into_iter().partition(now);
        if !gone.is_empty() {
            _ = guard::settle(&self.home, GUARD, &gone);
        }
        if keys.is_empty() {
            return None;
        }
        let name = |k: &String| page::short(self.page.entry(guard::name_of(k)).map_or(guard::name_of(k), Entry::name));
        let names = keys.iter().map(name).collect::<Vec<_>>().join("、");
        Some(LayoutsEnded { said: format!("布局 {names} 上次显示时出错，已换回内置的"), keys })
    }

    /// The user was told of [keys]: the settings go back, and the layouts may be chosen again once they are stored.
    pub fn settle(&self, keys: Vec<String>) -> Vec<LayoutPut> {
        keys.iter().flat_map(|k| puts(self.page.left(guard::name_of(k)))).collect()
    }
}

/// What to say of the layouts [keys] name.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct LayoutsEnded {
    pub said: String,
    pub keys: Vec<String>,
}

/// Whether the keyboard ended drawing any: [LayoutPage::ended] without reading the layouts.
#[uniffi::export]
pub fn layouts_stopped(home: String) -> bool {
    !guard::stopped(Path::new(&home), GUARD).is_empty()
}

/// `key_lists` ([lists], "" where not stored) and `key_swipes` with what 0.8.0 took from the user's layouts in [home]
/// moved in, those of [used] first; nil where there is nothing to store.
#[uniffi::export]
pub fn layout_gestures(home: String, used: Vec<String>, lists: String, swipes: String) -> Option<LayoutGestures> {
    calm(|| None, || gestures(Path::new(&home), &used, &lists, &swipes))
}

/// The user's layouts chosen in [set], as their files are.
fn used(home: &str, set: &Settings) -> (Vec<Entry>, Chosen) {
    let ids = page::chosen(set, |_| None).layouts.into_iter().map(|(_, id)| id).filter(|id| valid_id(id));
    let entries: Vec<Entry> = ids.filter_map(|id| entry(Path::new(home), &id)).collect();
    let chosen = page::chosen(set, |id| entries.iter().find(|e| e.id == id)?.choice.clone());
    (entries, chosen)
}

/// The app's own boards whose keys are theirs alone, tabs of 按键字符和快捷键 only while typed on: 乱序17's while 双拼 is
/// one of [methods] with that scheme, 笔画's while it is one.
#[uniffi::export]
pub fn own_boards(methods: Vec<String>, stored: HashMap<String, SettingValue>) -> Vec<String> {
    calm(Vec::new, || {
        let on = |im: &str| methods.iter().any(|m| m == im);
        let luan17 = im_keyboards::own_keyboard(&set_of(&stored).1) && on(im::SHUANGPIN);
        [("luan17", luan17), ("stroke", on(im::STROKE))].into_iter().filter(|b| b.1).map(|b| b.0.into()).collect()
    })
}

/// The keyboard an input method shows, for the swipes its keys have no room for: [text] a layout of the user's, called
/// [name]; else the app's [board].
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct MethodKeyboard {
    pub im: String,
    /// As `letters` takes it.
    pub letters: String,
    pub board: String,
    pub name: String,
    pub text: Option<String>,
    pub own: Option<OwnLayout>,
}

/// A layout of the user's as 分体 has it: its [id] in `board_styles`; [stays]: a split leaves it in place, where others
/// dock.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct OwnLayout {
    pub id: String,
    pub stays: bool,
}

fn stays(e: &Entry) -> bool {
    e.layout.as_ref().is_some_and(|l| l.on_split != OnSplit::Side)
}

/// The app's letter keyboard [letters] (as `letters` names it) by its id in `board_styles`.
#[uniffi::export]
pub fn board_id(letters: String) -> String {
    let of = || Layout::ALL.into_iter().find(|l| format!("{l:?}") == letters).unwrap_or(Layout::Text).board().into();
    calm(|| "qwerty".into(), of)
}

/// A letter keyboard of 每个键盘单独设置: [board] its id in `board_styles`; not [splits]: one that takes no split.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct BoardStyleRow {
    pub board: String,
    pub name: String,
    pub splits: bool,
}

#[uniffi::export]
pub fn method_keyboards(
    home: String,
    methods: Vec<String>,
    stored: HashMap<String, SettingValue>,
) -> Vec<MethodKeyboard> {
    calm(Vec::new, || {
        let (set, scheme) = set_of(&stored);
        let (entries, chosen) = used(&home, &set);
        let of = |im: String| {
            let shown = im_keyboards::shown(&im, &chosen, &scheme, false);
            let own = shown.custom.and_then(|c| entries.iter().find(|e| e.id == c.id));
            MethodKeyboard {
                letters: format!("{:?}", shown.layout),
                board: shown.layout.board().into(),
                own: own.map(|e| OwnLayout { id: e.id.clone(), stays: stays(e) }),
                name: own.and_then(|e| Some(user::name(&user::read(&e.text)?))).unwrap_or_default(),
                text: own.map(|e| e.text.clone()),
                im,
            }
        };
        methods.into_iter().map(of).collect()
    })
}

/// The texts of the user's layouts the input methods type on, 按键字符和快捷键's tabs.
#[uniffi::export]
pub fn layouts_typed_on(home: String, stored: HashMap<String, SettingValue>) -> Vec<String> {
    calm(Vec::new, || {
        let (set, scheme) = set_of(&stored);
        let (entries, chosen) = used(&home, &set);
        let ims = [im::PINYIN, im::SHUANGPIN, im::ENGLISH].into_iter().chain(table_keys::TABLES.map(|(im, _)| im));
        let mut out: Vec<String> = Vec::new();
        for c in ims.filter_map(|im| im_keyboards::shown(im, &chosen, &scheme, false).custom) {
            let text = entries.iter().find(|e| e.id == c.id).map(|e| e.text.clone());
            out.extend(text.filter(|t| !out.contains(t)));
        }
        out
    })
}

/// After [LayoutPage::settle]'s are stored.
#[uniffi::export]
pub fn layouts_settled(home: String, keys: Vec<String>) {
    _ = guard::settle(Path::new(&home), GUARD, &keys);
}

// [id]'s file as it is now
fn key(id: &str, m: &fs::Metadata) -> String {
    format!("{id}@{}", stamp(m))
}

fn cell(c: user::Cell) -> LayoutCell {
    let b = c.bounds;
    LayoutCell { left: b.left, top: b.top, right: b.right, bottom: b.bottom, kind: c.kind.into() }
}

/// A file of the user's, to draw as the keyboard does.
#[uniffi::export]
pub fn user_scene_layout(text: String) -> Arc<SceneLayout> {
    Arc::new(SceneLayout(LayoutText::user(text)))
}

/// What a tap on a scroll column's item does.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnTap {
    /// A mark's key, through the engine.
    Key,
    /// Text put in as it is.
    Text,
    /// A command, by its key.
    Command,
}

#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct ColumnItem {
    /// As drawn; a command's is its [icon].
    pub label: String,
    pub icon: Option<String>,
    pub tap: ColumnTap,
    /// The key, the text or the command.
    pub sent: String,
    /// A command not run in a password, which the editor will not give.
    pub reads_field: bool,
    /// The variables text [label] and [sent] were filled in from: what a tap types is filled in then.
    pub template: Option<String>,
}

/// The list of `scroll_lists` a column of [list] shows in [field]: an address's or an email's own there.
#[uniffi::export]
pub fn column_list(list: Option<String>, field: String) -> String {
    calm(String::new, || {
        let own = [scroll_defaults::URL, scroll_defaults::EMAIL].contains(&field.as_str());
        let list = if own { Some(field) } else { list }.unwrap_or_else(|| scroll_defaults::NINE.into());
        if scroll_defaults::MERGED.contains(&list.as_str()) { scroll_defaults::NUMBER.into() } else { list }
    })
}

/// A scroll column's items as the user's `scroll_lists` ([lists]) has them, else the built-in ones; an address's or an
/// email's field's own. [marks]: the punctuation keys as the input method types them, but where an item is kept as it is.
#[uniffi::export]
pub fn scroll_items(
    list: Option<String>,
    field: String,
    lists: String,
    english: bool,
    marks: HashMap<String, String>,
    clock: i64,
) -> Vec<ColumnItem> {
    let list = &column_list(list, field);
    let (ime, marks) = (english.then_some("english"), marks.into_iter().collect());
    let shown = |(i, stored): (ScrollItem, ScrollItem)| {
        let template = match stored {
            ScrollItem::Variables(t) => Some(t),
            _ => None,
        };
        let label = scroll_lists::label(list, &i, ime, &marks).unwrap_or_default();
        let (tap, sent) = match (scroll_lists::typed(list, &i, ime, &marks), i) {
            (Typed::Command(key), _) => (ColumnTap::Command, key),
            (Typed::English(text), _) | (Typed::Commit { punctuation: true, .. }, ScrollItem::Text { text, .. }) => {
                (ColumnTap::Key, text)
            }
            (Typed::Commit { text, .. }, _) | (Typed::Keypad(_), ScrollItem::Text { text, .. }) => {
                (ColumnTap::Text, text)
            }
            (Typed::Keypad(key), _) => (ColumnTap::Command, key),
        };
        let icon = (tap == ColumnTap::Command).then(|| icon(&sent));
        let reads_field = icon.is_some() && KeyCommand::of_key(&sent).is_some_and(KeyCommand::reads_field);
        ColumnItem { label, icon, tap, sent, reads_field, template }
    };
    calm(Vec::new, || {
        let items = ScrollListStore::parse(&lists).get(list);
        scroll_list_store::filled(&items, &now_of(clock)).into_iter().zip(items).map(shown).collect()
    })
}

/// A layout drawn in place of the app's [board]; [key] another once its file is.
#[derive(uniffi::Record, Clone)]
pub struct DrawnLayout {
    pub key: String,
    pub layout: Arc<SceneLayout>,
    pub own: OwnLayout,
}

struct Kept {
    entry: Entry,
    drawn: DrawnLayout,
}

struct Shown {
    guard: Guard,
    // by id, each file read once while it is as it was
    kept: HashMap<String, Kept>,
    chosen: Chosen,
    panels: Vec<(Panel, String)>,
    scheme: String,
}

/// The layouts the keyboard draws as chosen, one for its process.
#[derive(uniffi::Object)]
pub struct ChosenLayouts {
    home: PathBuf,
    own: PathBuf,
    inner: Mutex<Shown>,
}

impl Shown {
    // a file not readable for now: as last read
    fn read(&mut self, home: &Path, id: &str, stopped: &[String]) {
        let now = match fs::metadata(file(home, id)) {
            Ok(m) => key(id, &m),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                self.kept.remove(id);
                return;
            }
            Err(_) => return,
        };
        if stopped.contains(&now) {
            self.kept.remove(id);
            return;
        }
        if self.kept.get(id).is_some_and(|k| k.drawn.key == now) {
            return;
        }
        // an end from here on is its doing
        // a layout is trusted both ways at once, not each way of the screen apart as a theme is
        self.guard.begin(&now, false);
        if let Some(entry) = entry(home, id).filter(|e| !e.waits) {
            let layout = Arc::new(SceneLayout(LayoutText::user(entry.text.clone())));
            let own = OwnLayout { id: id.into(), stays: stays(&entry) };
            self.kept.insert(id.into(), Kept { entry, drawn: DrawnLayout { key: now, layout, own } });
        }
        self.guard.hidden();
    }

    fn drawn(&self, id: &str) -> Option<DrawnLayout> {
        self.kept.get(id).map(|k| k.drawn.clone())
    }
}

impl ChosenLayouts {
    fn held<T>(&self, f: impl FnOnce(&mut Shown) -> T) -> T {
        f(&mut self.inner.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[uniffi::export]
impl ChosenLayouts {
    /// As the keyboard's process starts; its [own] directory has the marks while it may not write in [home].
    #[uniffi::constructor]
    pub fn new(home: String, own: String) -> Arc<Self> {
        let (home, own) = (PathBuf::from(home), PathBuf::from(own));
        let inner = Shown {
            guard: Guard::new(&guard::marks(&home, &own, GUARD), GUARD, guard::KEYBOARD_MOST),
            kept: HashMap::new(),
            chosen: Chosen::default(),
            panels: Vec::new(),
            scheme: String::new(),
        };
        Arc::new(ChosenLayouts { home, own, inner: Mutex::new(inner) })
    }

    /// A field starts: the settings and the files as they are now. With no layout chosen no file is touched.
    pub fn choose(&self, stored: HashMap<String, SettingValue>) {
        calm(
            || {},
            || {
                let (set, scheme) = set_of(&stored);
                self.held(|s| {
                    let panels = page::panels(&set);
                    let mut ids: Vec<String> = page::chosen(&set, |_| None)
                        .layouts
                        .into_iter()
                        .map(|(_, id)| id)
                        .chain(panels.iter().map(|(_, id)| id.clone()))
                        .filter(|id| valid_id(id))
                        .collect();
                    ids.sort();
                    ids.dedup();
                    s.kept.retain(|id, _| ids.contains(id));
                    let chosen = |id: &str| ids.iter().any(|i| i == id);
                    let stopped = if ids.is_empty() {
                        Vec::new()
                    } else {
                        guard::stopped_here(&self.home, &self.own, GUARD, chosen)
                    };
                    for id in &ids {
                        s.read(&self.home, id, &stopped);
                    }
                    s.chosen = page::chosen(&set, |id| s.kept.get(id)?.entry.choice.clone());
                    (s.panels, s.scheme) = (panels, scheme);
                });
            },
        )
    }

    /// Whether pinyin is typed by the nine keys, the app's or the user's.
    pub fn nine(&self) -> bool {
        calm(
            || false,
            || self.held(|s| im_keyboards::shown(im::PINYIN, &s.chosen, &s.scheme, false).layout == Layout::PinyinNine),
        )
    }

    /// The letters' keyboard [im] is typed on, as `Layout` names it; [password]: English's nine keys fall to the full one.
    pub fn letters(&self, im: String, password: bool) -> String {
        calm(
            || "Text".into(),
            || self.held(|s| format!("{:?}", im_keyboards::shown(&im, &s.chosen, &s.scheme, password).layout)),
        )
    }

    /// The keys of [letters](Self::letters)' keyboard, by the groups of the user's layout drawn for it; nil for one
    /// whose keys type themselves. [multi_tap]: `t9_multi_tap`.
    pub fn letter_keys(&self, im: String, password: bool, multi_tap: String) -> Option<Arc<LetterKeys>> {
        crate::panics::calm(
            || None,
            || {
                self.held(|s| {
                    let shown = im_keyboards::shown(&im, &s.chosen, &s.scheme, password);
                    let text = shown.custom.and_then(|c| s.kept.get(&c.id)).map(|k| k.entry.text.as_str());
                    LetterKeys::of(shown.layout, &s.scheme, &multi_tap, text)
                })
            },
        )
    }

    /// The user's layout for [board] (`Text`, `Nine`, a letter keyboard by `Layout`'s name, `Number`, `Symbol`) typed on
    /// by [im]; nil: the app's.
    pub fn drawn(&self, board: String, im: String) -> Option<DrawnLayout> {
        crate::panics::calm(
            || None,
            || {
                self.held(|s| {
                    let panel = match board.as_str() {
                        "Number" => Some(Panel::Number),
                        "Symbol" => Some(Panel::Symbols),
                        _ => None,
                    };
                    if let Some(p) = panel {
                        let id = &s.panels.iter().find(|(q, _)| *q == p)?.1;
                        let c = panel_layouts::drawn(p, s.kept.get(id)?.entry.choice.as_ref())?;
                        return s
                            .drawn(id)
                            .filter(|_| p != Panel::Number || panel_layouts::draws(Some(c), NumberPad::Full));
                    }
                    let c = im_keyboards::shown(&im, &s.chosen, &s.scheme, false).custom?;
                    let family = match board.as_str() {
                        "Nine" | "ShuangpinNine" | "EnglishNine" | "TableNine" => "nine",
                        "Pinyin14" | "Pinyin18" | "Shuangpin14" | "Shuangpin18" | "Table14" | "Table18" => "grouped",
                        "ZhuyinFull" => "zhuyin",
                        "ZhuyinNine" => "zhuyin-nine",
                        "Luan17" => "luan17",
                        "Text" => "letters",
                        _ => return None,
                    };
                    s.drawn(&c.id).filter(|_| c.family == family && HERE.types(&im, c, &s.scheme))
                })
            },
        )
    }

    /// Before the layout [key] is drawn; whether its first frame is to be waited for, then [drew].
    pub fn begin(&self, key: String) -> bool {
        calm(|| false, || self.held(|s| s.guard.begin(&key, false)))
    }

    pub fn drew(&self) {
        calm(
            || {},
            || {
                self.held(|s| s.guard.drew());
            },
        )
    }

    /// The keyboard hidden, or the app's board shown, before that.
    pub fn hidden(&self) -> bool {
        calm(|| false, || self.held(|s| s.guard.hidden()))
    }
}

// the hashes of the layouts made of themes, by id: a theme imported again replaces its own, not one the user changed
const THEME_MADE: &str = "theme-layouts.json";

/// The user's layouts in [home] for a theme's boards to join: each one's text, and those made of themes before.
pub(crate) fn theme_layouts(home: &Path) -> io::Result<youmo_themes::Layouts> {
    // one that does not read, or too big for the keyboard to, is still the user's: there, never matching a theme's hash
    let text = |id: &str| -> String {
        let mut bytes = Vec::new();
        let read = fs::File::open(file(home, id))
            .and_then(|f| f.take(pack_layouts::MAX_BYTES as u64 + 1).read_to_end(&mut bytes));
        if read.is_err() || bytes.len() > pack_layouts::MAX_BYTES {
            bytes.clear();
        }
        String::from_utf8(bytes).unwrap_or_default()
    };
    let texts = ids(home)?.into_iter().map(|id| (id.clone(), text(&id))).collect();
    let made = fs::read(home.join(THEME_MADE))
        .ok()
        .and_then(|b| serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&b).ok())
        .unwrap_or_default();
    Ok(youmo_themes::Layouts { texts, made })
}

/// A theme's boards written as the user's layouts, and the hashes kept of those written, all or not; the ids written.
pub(crate) fn keep_theme_layouts(
    home: &Path,
    mut was: youmo_themes::Layouts,
    made: Vec<youmo_themes::Made>,
) -> io::Result<Vec<String>> {
    let mut ids = Vec::new();
    let mut all = Ok(());
    for m in made {
        all = write(home, &m.id, &m.text);
        if all.is_err() {
            break;
        }
        was.made.insert(m.id.clone(), m.hash);
        ids.push(m.id);
    }
    if !ids.is_empty() {
        let json = serde_json::to_vec(&was.made).map_err(io::Error::other)?;
        let new = home.join(format!(".theme-layouts.saving-{}", std::process::id()));
        // empty after a power loss, it would make the user's layouts the theme's own at the next import
        let mut f = fs::File::create(&new)?;
        f.write_all(&json)?;
        f.sync_all()?;
        fs::rename(new, home.join(THEME_MADE))?;
    }
    all.map(|()| ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: i64 = 20_261_225_140_559;

    fn example(id: &str) -> Vec<u8> {
        fs::read(format!("{}/../../../web/theme-maker/examples/layouts/{id}.layout", env!("CARGO_MANIFEST_DIR")))
            .unwrap()
    }

    #[test]
    fn a_layout_that_does_not_read_is_never_a_themes_own() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir(d.path())).unwrap();
        fs::write(file(d.path(), "bytes"), b"\xff\xfe").unwrap();
        fs::create_dir(file(d.path(), "unread")).unwrap();
        let texts = theme_layouts(d.path()).unwrap().texts;
        assert_eq!(texts, [("bytes".into(), String::new()), ("unread".into(), String::new())].into());
        fs::remove_dir_all(dir(d.path())).unwrap();
        fs::write(dir(d.path()), "").unwrap();
        assert!(theme_layouts(d.path()).is_err(), "not told what is there, nothing is written over");
    }

    #[test]
    fn a_themes_boards_written_before_one_that_was_not_keep_their_hashes() {
        let d = tempfile::tempdir().unwrap();
        let made = |id: &str| youmo_themes::Made {
            board: "qwerty".into(),
            id: id.into(),
            name: id.into(),
            text: "<keyboard/>".into(),
            hash: "h".into(),
            replaces: false,
            commits: 0,
            lacks: 0,
        };
        let was = theme_layouts(d.path()).unwrap();
        assert!(keep_theme_layouts(d.path(), was, vec![made("one"), made("not/an/id"), made("two")]).is_err());
        let now = theme_layouts(d.path()).unwrap();
        assert_eq!(now.made, [("one".into(), "h".into())].into());
        assert_eq!(now.texts.len(), 1);
    }

    type Stored = HashMap<String, SettingValue>;

    fn put(stored: &mut Stored, puts: Vec<LayoutPut>) {
        stored.extend(puts.into_iter().map(|p| (p.key, SettingValue::Text { text: p.value })));
    }

    // @Uat("SP-112")
    #[test]
    fn a_layouts_own_groups_are_typed_by_pinyin_and_shuangpin() {
        let d = tempfile::tempdir().unwrap();
        let home = || d.path().to_string_lossy().into_owned();
        let mut stored = Stored::new();
        let page = |s: &Stored| LayoutPage::new(home(), s.clone()).unwrap();
        let saved = page(&stored).save(example("k17")).unwrap().puts;
        put(&mut stored, saved);
        let asked: Vec<String> = page(&stored).ask("k17".into(), true).slots.into_iter().map(|s| s.id).collect();
        assert_eq!(asked, [&[im::PINYIN, im::SHUANGPIN][..], &im::TABLES].concat());
        let more = page(&stored).ticked("k17".into(), asked.clone(), asked, true);
        put(&mut stored, more);
        let k = ChosenLayouts::new(home(), format!("{}/own", home()));
        k.choose(stored);

        fs::create_dir_all(d.path().join("data/engine")).unwrap();
        let fixture = format!("{}/../parity/fixture.data", env!("CARGO_MANIFEST_DIR"));
        fs::copy(fixture, d.path().join("data/engine/pinyin.data")).unwrap();
        let engine = crate::Keyboard::new(format!("{}/data", home()), None, 0, 0).unwrap();
        let now = || crate::boards_door::BoardNow {
            time: 0,
            composing: true,
            marks: HashMap::new(),
            nine_one: Vec::new(),
            upper: false,
            spells: false,
        };
        for im in [im::PINYIN, im::SHUANGPIN] {
            let letters = k.letter_keys(im.into(), false, "Off".into()).unwrap();
            let groups = letters.own_groups();
            assert_eq!(groups.len(), 17, "{im}");
            engine.set_own_keys(groups.clone()).unwrap();
            engine.set_method(im.into(), false).unwrap();
            engine.key("n".into(), false).unwrap();
            let plain = engine.key("i".into(), false).unwrap().candidates.remove(0);
            engine.reset().unwrap();
            let mut first = Vec::new();
            for c in "ni".chars() {
                let group = groups.iter().map(|g| g.replace(' ', "")).find(|g| g.contains(c)).unwrap();
                let key = crate::boards_door::BoardKey {
                    id: String::new(),
                    send: String::new(),
                    label: String::new(),
                    letters: group,
                };
                let sent = letters.press(key, 0.5, 0.5, now()).unwrap().key;
                first = engine.key(sent, false).unwrap().candidates;
            }
            assert!(first.contains(&plain), "{im}: {plain} {first:?}");
            engine.reset().unwrap();
        }
    }

    // @Uat("KB-495")
    #[test]
    fn the_tables_are_told_greyed_for_a_layout_without_a_letter() {
        let d = tempfile::tempdir().unwrap();
        let page = || LayoutPage::new(d.path().to_string_lossy().into_owned(), Stored::new()).unwrap();
        let text = String::from_utf8(example("azerty")).unwrap();
        let text: String = text.replace("send=\"c\"", "send=\"commit:c\"");
        page().save(text.into_bytes()).unwrap();
        let slots = page().ask("azerty".into(), false).slots;
        let greyed: Vec<bool> = slots.iter().map(|s| !s.refused.is_empty()).collect();
        assert_eq!(greyed, [false, false, false, true, true, true, true, true]);
    }

    #[test]
    fn a_layout_imported_is_drawn_once_chosen_and_the_apps_once_it_does_not_read() {
        let d = tempfile::tempdir().unwrap();
        let home = || d.path().to_string_lossy().into_owned();
        let mut stored = Stored::new();
        let page = |s: &Stored| LayoutPage::new(home(), s.clone()).unwrap();
        assert_eq!(page(&stored).open(example("azerty"), None).id, "azerty");
        assert_eq!(page(&stored).open(vec![0xff; 9], None).said, "这个文件不是布局（不是 UTF-8 文本）");
        assert_eq!(page(&stored).open(vec![b' '; (128 << 10) + 1], None).said, "文件超过 128 KB，布局不会这么大");
        for (id, panel) in [("azerty", false), ("big-number", true)] {
            let saved = page(&stored).save(example(id)).unwrap().puts;
            put(&mut stored, saved);
            let p = page(&stored);
            let more = if panel {
                p.use_panel("number".into(), id.into()).unwrap().puts
            } else {
                let asked: Vec<String> = p.ask(id.into(), true).slots.into_iter().map(|s| s.id).collect();
                p.ticked(id.into(), asked, vec![im::PINYIN.into()], true)
            };
            put(&mut stored, more);
        }
        assert!(page(&stored).save(b"<keyboard".to_vec()).is_err());

        let k = ChosenLayouts::new(home(), format!("{}/own", home()));
        let drawn = |board: &str, im: &str| k.drawn(board.into(), im.into()).map(|d| d.key);
        k.choose(stored.clone());
        let first = drawn("Text", im::PINYIN).unwrap();
        assert!(first.starts_with("azerty@") && drawn("Number", im::ENGLISH).is_some() && !k.nine());
        assert!(drawn("Text", im::ENGLISH).is_none() && drawn("Symbol", im::PINYIN).is_none());
        let own = OwnLayout { id: "azerty".into(), stays: true };
        assert_eq!(k.drawn("Text".into(), im::PINYIN.into()).map(|d| d.own), Some(own), "its own on-split");
        // over the letters, not in their place: a page drawn as them could not be used
        for page in ["Expanded", "ExpandedTop", "ExpandedPlain", "ExpandedTopPlain", "Emoji", "Emoticon", "EmojiSearch"]
        {
            assert!(drawn(page, im::PINYIN).is_none(), "{page}");
        }
        k.choose(stored.clone());
        assert_eq!(drawn("Text", im::PINYIN), Some(first.clone()));

        // ended twice as it was drawn
        for _ in 0..2 {
            let dies = ChosenLayouts::new(home(), format!("{}/own", home()));
            dies.choose(stored.clone());
            assert!(dies.begin(first.clone()));
        }
        let k = ChosenLayouts::new(home(), format!("{}/own", home()));
        k.choose(stored.clone());
        assert!(k.drawn("Text".into(), im::PINYIN.into()).is_none());
        let ended = page(&stored).ended().unwrap();
        assert!(ended.said.contains("上次显示时出错") && ended.keys == [first.clone()] && layouts_stopped(home()));
        // one imported anew is not the one that ended
        let stopped = d.path().join("layout-stopped");
        fs::write(&stopped, format!("azerty@0\n{first}\n")).unwrap();
        assert_eq!(page(&stored).ended(), Some(ended.clone()));
        assert_eq!(fs::read_to_string(&stopped).unwrap().trim(), first);
        let back = page(&stored).settle(ended.keys.clone());
        assert_eq!(back, [LayoutPut { key: "pinyin_keyboard".into(), value: "Full".into() }]);
        layouts_settled(home(), ended.keys);
        assert!(page(&stored).ended().is_none() && !layouts_stopped(home()));
        k.choose(stored.clone());
        assert!(k.drawn("Text".into(), im::PINYIN.into()).is_some());

        fs::write(d.path().join("layouts/azerty.xml"), "<keyboard").unwrap();
        k.choose(stored.clone());
        assert!(k.drawn("Text".into(), im::PINYIN.into()).is_none() && !k.nine());
        let cards = page(&stored).cards();
        assert_eq!(cards.iter().filter(|c| c.own).map(|c| c.text.is_some()).collect::<Vec<_>>(), [false, true]);
        let gone = page(&stored).delete("azerty".into()).unwrap();
        put(&mut stored, gone);
        assert!(!d.path().join("layouts/azerty.xml").exists());
        assert!(page(&stored).delete("../azerty".into()).is_err());
    }

    // contract: a slot the page offers and the keyboard does not draw is a choice that changes nothing
    // @Uat("TBL-135")
    #[test]
    fn a_layout_is_drawn_in_every_slot_the_page_offers() {
        let d = tempfile::tempdir().unwrap();
        let home = || d.path().to_string_lossy().into_owned();
        LayoutPage::new(home(), Stored::new()).unwrap().save(example("azerty")).unwrap();
        let page = LayoutPage::new(home(), Stored::new()).unwrap();
        let asked: Vec<String> = page.ask("azerty".into(), true).slots.into_iter().map(|s| s.id).collect();
        assert_eq!(asked, im_keyboards::SLOTS);
        for slot in &asked {
            let mut stored = Stored::new();
            put(&mut stored, page.ticked("azerty".into(), asked.clone(), vec![slot.clone()], true));
            let k = ChosenLayouts::new(home(), format!("{}/own", home()));
            k.choose(stored.clone());
            for im in [im::PINYIN, im::SHUANGPIN, im::ENGLISH].iter().chain(im::TABLES.iter()) {
                let drawn = k.drawn("Text".into(), im.to_string()).is_some();
                assert_eq!(drawn, im == slot, "{im} with {slot}'s chosen");
            }
        }
    }

    #[test]
    fn a_columns_items_are_the_lists_or_the_fields() {
        let items = |list: Option<&str>, field: &str, lists: &str| -> Vec<String> {
            let of = scroll_items(list.map(Into::into), field.into(), lists.into(), false, HashMap::new(), CLOCK);
            of.into_iter().map(|i| i.sent).collect()
        };
        assert_eq!(items(Some("phone"), "text", "")[0], "+");
        assert_eq!(items(None, "text", "")[0], ",");
        assert_eq!(items(Some("number"), "email", "")[0], "@");
        let lists = "@1\nnumber\tt|%\tr|+\tc|copy\nnine\tt|。";
        assert_eq!(items(Some("phone"), "text", lists), ["%", "+", "copy"]);
        assert_eq!(items(None, "text", lists), ["。"]);
        assert_eq!(items(None, "email", lists)[0], "@");
    }

    #[test]
    fn a_columns_item_is_a_key_its_text_or_a_command() {
        let marks: HashMap<String, String> =
            [(".", "。"), (",", "，")].map(|(k, v)| (k.to_string(), v.to_string())).into();
        let items = |english: bool| -> Vec<(String, ColumnTap, String)> {
            let lists = "@1\nnine\tt|.\tr|,\tt|https://\tc|paste";
            let of = scroll_items(None, "text".into(), lists.into(), english, marks.clone(), CLOCK);
            assert_eq!(of[3].icon.as_deref(), Some("content-paste"));
            assert!(!of[3].reads_field);
            of.into_iter().map(|i| (i.label, i.tap, i.sent)).collect()
        };
        let is = |label: &str, tap, sent: &str| (label.to_string(), tap, sent.to_string());
        let (key, text, command) = (ColumnTap::Key, ColumnTap::Text, ColumnTap::Command);
        let rest = [is("https://", text, "https://"), is("", command, "paste")];
        assert_eq!(items(false)[..2], [is("。", key, "."), is(",", text, ",")]);
        assert_eq!(items(true)[..2], [is(".", key, "."), is(",", key, ",")]);
        assert_eq!(items(false)[2..], rest);
        assert_eq!(items(true)[2..], rest);
    }
}
