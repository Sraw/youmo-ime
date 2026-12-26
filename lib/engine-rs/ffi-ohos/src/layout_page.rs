//! 布局's page (`youmo_board::layout_page`) over the data directory's `layouts/<id>.xml`, as iOS's binding has it;
//! [crate::layout_page_door] gives it to ArkTS. The files are from anyone.

use crate::boards;
use crate::layouts::LayoutCell;
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;
use youmo_board::custom_layouts::valid_id;
use youmo_board::file_gestures;
use youmo_board::layout_page::{self as page, Ask, Change, Entry, Here, Opened, Page, Puts};
use youmo_board::panel_layouts::Panel;
use youmo_scene::layout::{pack_layouts, user};
use youmo_scene::wire::{self, ThemeText};
use youmo_themes::APP_VERSION;

const HERE: Here = Here {
    keyboard: "鸿蒙版",
    // every keyboard the app has
    has: |slot, _| boards::SLOTS.iter().any(|(_, s)| *s == slot),
    acts,
    lacks: &[
        ("backspace", "没有 ⌫：删不了字，打拼音时打错的字母去不掉"),
        ("lang", "没有地球键：换输入法要把长按空格设成切换输入法"),
        ("lang-no-space", "没有地球键：换输入法要把长按空格设成切换输入法；也没有空格，空格长按也用不了"),
    ],
};

// KeyRules.ets's `typedBy`'s sym: keys, and its keypad's names
const SYMS: [&str; 3] = ["sym:BackSpace", "sym:space", "sym:Return"];
const KEYPAD: [&str; 7] = ["Decimal", "Equal", "Add", "Subtract", "Multiply", "Divide", "Separator"];
const COMMANDS: [&str; 10] = [
    "caps",
    "caps:lock",
    "panel-lock",
    "panel-back",
    "lang",
    "sym:Clear",
    "sym:Escape",
    "layout:Text",
    "layout:Number",
    "layout:Symbol",
];

// one UTF-16 unit, or a pair, as KeyRules.ets's oneCharacter counts
fn one_character(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some() && chars.next().is_none()
}

// KeyRules.ets's typedBy: whether a key's action types something here
fn typed(action: &str) -> bool {
    let digit = ["keypad:", "sym:"]
        .iter()
        .any(|p| action.strip_prefix(p).is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit()));
    SYMS.contains(&action) || action.starts_with("commit:") || digit || one_character(action)
}

// KeyRules.ets's keypadBy
fn keypad(action: &str) -> bool {
    action
        .strip_prefix("sym:KP_")
        .is_some_and(|n| (n.len() == 1 && n.as_bytes()[0].is_ascii_digit()) || KEYPAD.contains(&n))
}

/// What the keyboard does of a key it has no name for, as KeyboardActs.ets's `act`.
fn acts(action: &str) -> bool {
    COMMANDS.contains(&action) || typed(action) || keypad(action) || youmo_board::layout_tap::of(action).is_some()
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
    let read = || -> io::Result<(String, String)> {
        let f = fs::File::open(file(home, id))?;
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

// `<id>.xml` alone: a `.xml.tmp` is a write going on, or one the page sweeps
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

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutGestures {
    pub lists: String,
    pub swipes: String,
}

/// `key_lists` and `key_swipes` with what 0.8.0 took from the user's layouts in [home] moved in, those of [used] first;
/// None where there is nothing to do, or a file does not read for now.
pub fn gestures(home: &Path, used: &[String], lists: &str, swipes: &str) -> Option<LayoutGestures> {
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

// whole or not at all, through `<id>.xml.tmp` as Settings.ets's DataFiles writes: the keyboard reads it
fn write(home: &Path, id: &str, text: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(ErrorKind::InvalidInput.into());
    }
    static SAVING: Mutex<()> = Mutex::new(());
    let _one = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
    fs::create_dir_all(dir(home))?;
    let path = file(home, id);
    let temp = dir(home).join(format!("{id}.xml.tmp"));
    let mut f = fs::File::create(&temp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    fs::rename(temp, path)
}

/// A setting to store, a text.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutPut {
    pub key: String,
    pub value: String,
}

fn puts(p: Puts) -> Vec<LayoutPut> {
    p.into_iter().map(|(key, value)| LayoutPut { key: key.into(), value }).collect()
}

/// What to store after a change, in order, and what to say.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutChange {
    pub puts: Vec<LayoutPut>,
    pub said: String,
}

impl From<Change> for LayoutChange {
    fn from(c: Change) -> Self {
        LayoutChange { puts: puts(c.puts), said: c.said }
    }
}

/// A card of the page; `panel`: `number`, `symbols`, or empty for the letters; `action` what its button says, empty for
/// none; `text` its file's text where it is drawn.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct LayoutCard {
    pub id: String,
    pub name: String,
    pub own: bool,
    pub panel: String,
    pub used: String,
    pub action: String,
    pub cells: Vec<LayoutCell>,
    pub text: Option<String>,
}

/// A slot asked about in 用在….
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutSlot {
    pub id: String,
    pub name: String,
    pub on: bool,
    /// Why it cannot be ticked, shown greyed; empty where it can.
    pub refused: String,
}

/// `slots` empty with a `title`: only said. `panel` not empty: yes or no, then `usePanel`. `one`: yes or no of the one
/// slot.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutAsk {
    pub title: String,
    pub slots: Vec<LayoutSlot>,
    pub panel: String,
    pub one: bool,
}

/// An import read: `id` empty where refused.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutOpened {
    pub id: String,
    pub title: String,
    pub said: String,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct LayoutInfo {
    pub title: String,
    pub said: String,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct KeyboardChoice {
    pub value: String,
    pub name: String,
}

/// An input method's 键盘: its choices and the one set.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct KeyboardChoices {
    pub choices: Vec<KeyboardChoice>,
    pub now: String,
    /// Typed on the nine keys, the app's or a layout of the user's.
    pub nine: bool,
}

/// A keyboard of 每个键盘单独设置: [board] its id in `board_styles`; [splits]: false for one that takes no split.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Debug, PartialEq)]
pub struct StyleBoard {
    pub board: String,
    pub name: String,
    pub splits: bool,
}

/// The files and settings as they were when it was made: one for each listing, question or change.
pub struct LayoutPage {
    home: PathBuf,
    page: Page<'static>,
}

fn panel_of(panel: &str) -> io::Result<Panel> {
    Panel::of(Some(panel)).ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "no such panel"))
}

/// What the user is told of a failed read or write: the system's words, none of the user's.
pub fn said(e: &io::Error) -> String {
    youmo_themes::said::io(e)
}

impl LayoutPage {
    /// [settings]: the stored text of `layout_page::KEYS`' and `READ`'s each; [scheme] 双拼's as stored. Fails where the
    /// files cannot be listed: nothing is then to be changed.
    pub fn new(home: &str, settings: HashMap<String, String>, scheme: &str) -> io::Result<Self> {
        let home = PathBuf::from(home);
        let set = settings
            .into_iter()
            .filter(|(k, _)| page::KEYS.iter().chain(&page::TABLE_KEYS).chain(&page::READ).any(|key| key == k))
            .collect();
        let entries = ids(&home)?.iter().filter_map(|id| entry(&home, id)).collect();
        Ok(LayoutPage { page: Page::new(entries, set, boards::scheme_in_app(scheme), APP_VERSION, &HERE), home })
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

    /// A picked file's bytes; nothing is stored. [theme]: told of the keys it leaves blank. Every scene is built.
    pub fn open(&self, bytes: &[u8], theme: Option<&ThemeText>) -> LayoutOpened {
        let refused = |said: &str| LayoutOpened { id: String::new(), title: "导入错误".into(), said: said.into() };
        if bytes.len() > pack_layouts::MAX_BYTES {
            return refused("文件超过 128 KB，布局不会这么大");
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            return refused("这个文件不是布局（不是 UTF-8 文本）");
        };
        match self.page.open(text, theme.and_then(wire::theme_of).as_ref()) {
            Opened::Refused { title, said } => LayoutOpened { id: String::new(), title: title.into(), said },
            Opened::Ok { id, title, said } => LayoutOpened { id, title, said },
        }
    }

    /// What [open] took, as the user said yes to: judged again by what is there now, then written.
    pub fn save(&self, bytes: &[u8]) -> Result<LayoutChange, String> {
        let o = self.open(bytes, None);
        let Ok(text) = std::str::from_utf8(bytes) else { return Err(o.said) };
        if o.id.is_empty() {
            return Err(o.said);
        }
        write(&self.home, &o.id, text).map_err(|e| said(&e))?;
        Ok(self.page.saved(&o.id, text).into())
    }

    /// Where to use [id]; [imported]: just now.
    pub fn ask(&self, id: &str, imported: bool) -> LayoutAsk {
        let ask = |title, slots, panel: &str, one| LayoutAsk { title, slots, panel: panel.into(), one };
        let slot = |id: &str, name: &str, on, refused: &str| LayoutSlot {
            id: id.into(),
            name: name.into(),
            on,
            refused: refused.into(),
        };
        match self.page.ask(id, imported) {
            Ask::Nothing(said) => ask(said, vec![], "", false),
            Ask::Panel { panel, said } => ask(said, vec![], panel.family(), false),
            Ask::One { slot: s, said } => ask(said, vec![slot(s, "", false, "")], "", true),
            Ask::Many { title, slots } => {
                ask(title, slots.into_iter().map(|s| slot(s.id, &s.name, s.on, &s.refused)).collect(), "", false)
            }
        }
    }

    pub fn ticked(&self, id: &str, asked: &[String], ticked: &[String], imported: bool) -> Vec<LayoutPut> {
        let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
        let ticked: Vec<&str> = ticked.iter().map(String::as_str).collect();
        puts(self.page.ticked(id, &asked, &ticked, imported))
    }

    /// [id] empty: the app's.
    pub fn use_panel(&self, panel: &str, id: &str) -> io::Result<LayoutChange> {
        Ok(self.page.use_panel(panel_of(panel)?, id).into())
    }

    pub fn info(&self, id: &str) -> LayoutInfo {
        let (title, said) = self.page.info(id);
        LayoutInfo { title, said }
    }

    pub fn export_name(&self, id: &str) -> String {
        page::export_name(self.page.entry(id).map_or(id, Entry::name))
    }

    pub fn delete_asked(&self, id: &str) -> String {
        self.page.delete_asked(id)
    }

    pub fn delete(&self, id: &str) -> Result<Vec<LayoutPut>, String> {
        if !valid_id(id) {
            return Err("没有这个布局".into());
        }
        match fs::remove_file(file(&self.home, id)) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(said(&e)),
            _ => {}
        }
        Ok(puts(self.page.deleted(id)))
    }

    /// None where there is nothing to choose.
    pub fn keyboards(&self, im: &str) -> Option<KeyboardChoices> {
        let (all, now) = self.page.keyboards(im)?;
        let choices = all.into_iter().map(|(value, name)| KeyboardChoice { value, name }).collect();
        Some(KeyboardChoices { choices, now, nine: self.page.nine_drawn(im) })
    }

    pub fn choose(&self, im: &str, value: &str) -> Vec<LayoutPut> {
        puts(self.page.choose(im, value))
    }

    pub fn style_boards(&self, methods: &[String]) -> Vec<StyleBoard> {
        let rows = self.page.style_boards(methods).into_iter();
        rows.map(|b| StyleBoard { board: b.board, name: b.name, splits: b.splits }).collect()
    }

    pub fn splitting(&self) -> Vec<String> {
        self.page.splitting().into_iter().map(String::from).collect()
    }
}

fn cell(c: user::Cell) -> LayoutCell {
    let b = c.bounds;
    LayoutCell { left: b.left, top: b.top, right: b.right, bottom: b.bottom, kind: c.kind.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn example(id: &str) -> String {
        let path = format!("{}/../../../web/theme-maker/examples/layouts/{id}.layout", env!("CARGO_MANIFEST_DIR"));
        fs::read_to_string(path).unwrap()
    }

    fn page(home: &Path, set: &[(&str, &str)]) -> LayoutPage {
        let set = set.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        LayoutPage::new(&home.to_string_lossy(), set, "XIAOHE").unwrap()
    }

    #[test]
    fn a_layout_opened_saved_used_and_deleted_is_its_file_and_its_settings() {
        let home = tempfile::tempdir().unwrap();
        let p = page(home.path(), &[]);
        assert_eq!(p.cards().iter().filter(|c| c.own).count(), 0);
        let text = example("azerty");
        let opened = p.open(text.as_bytes(), None);
        assert_eq!(opened.id, "azerty", "{opened:?}");
        let saved = p.save(text.as_bytes()).unwrap();
        assert_eq!(fs::read_to_string(home.path().join("layouts/azerty.xml")).unwrap(), text);
        assert!(!home.path().join("layouts/azerty.xml.tmp").exists());
        assert_eq!(saved.said, "已导入 AZERTY", "{saved:?}");

        // a page made anew reads it, its card drawn with its text
        let p = page(home.path(), &[]);
        let card = p.cards().into_iter().find(|c| c.id == "azerty").unwrap();
        assert!(card.own && !card.cells.is_empty() && card.text.as_deref() == Some(text.as_str()));
        let asked = p.ask("azerty", true);
        assert!(!asked.slots.is_empty(), "a letters layout just imported is offered for its slots: {asked:?}");
        let ids: Vec<String> = asked.slots.iter().map(|s| s.id.clone()).collect();
        let put = p.ticked("azerty", &ids, &ids, true);
        let kept = |u: &LayoutPut| page::KEYS.iter().chain(&page::TABLE_KEYS).any(|k| *k == u.key);
        assert!(put.iter().all(kept), "{put:?}");
        assert_eq!(p.export_name("azerty"), page::export_name(&card.name));
        assert!(!p.info("azerty").title.is_empty() && !p.delete_asked("azerty").is_empty());
        // the settings stored as ticked: the page made then offers it
        let stored: Vec<(&str, &str)> = put.iter().map(|u| (u.key.as_str(), u.value.as_str())).collect();
        let pinyin = youmo_engine::runtime::im::PINYIN;
        let choices = page(home.path(), &stored).keyboards(pinyin).unwrap();
        let mine = choices.choices.iter().find(|c| c.value.ends_with("azerty")).unwrap();
        assert!(!choices.now.is_empty() && !mine.name.is_empty());
        assert!(p.choose(pinyin, &mine.value).iter().all(|u| page::KEYS.contains(&u.key.as_str())));
        assert!(!choices.nine);
        let styles = page(home.path(), &stored).style_boards(&[pinyin.to_string()]);
        assert!(styles.iter().any(|b| b.board == "azerty" && !b.name.is_empty()), "{styles:?}");
        assert_eq!(page(home.path(), &stored).splitting(), ["azerty"]);
        let number = p.cards().into_iter().find(|c| c.id == "number").unwrap();
        assert_eq!((number.panel.as_str(), number.own, number.action.as_str()), ("number", false, "数字键盘用这个"));
        assert!(number.used.starts_with("用在："), "the app's own, none chosen: {}", number.used);

        let gone = p.delete("azerty").unwrap();
        assert!(gone.iter().all(|u| page::KEYS.contains(&u.key.as_str())), "{gone:?}");
        assert!(!home.path().join("layouts/azerty.xml").exists());
        assert!(p.delete("../x").is_err());
    }

    // @Uat("ST-600", "ST-601")
    #[test]
    fn what_a_layout_wrote_held_or_swiped_is_moved_once_and_never_from_one_unread() {
        let home = tempfile::tempdir().unwrap();
        let key = |id: &str, up: &str| {
            let head = r#"<keyboard xmlns="https://youmo-ime/layout/1" name="x" family="letters" based-on="qwerty""#;
            format!(
                r#"{head} id="{id}"><row><key id="q" label="q" send="q" shortcut="same/q" long-press="{up}"/></row></keyboard>"#
            )
        };
        let put = |id: &str, text: &str| {
            fs::create_dir_all(dir(home.path())).unwrap();
            fs::write(file(home.path(), id), text).unwrap();
        };
        put("aa", &key("aa", "A"));
        put("bb", &key("bb", "B"));
        let moved = gestures(home.path(), &["bb".into()], "", "").unwrap();
        assert!(moved.lists.contains("same/q\tset") && moved.lists.contains('B'), "{moved:?}");
        assert!(!moved.lists.contains('A'), "the one in use first: {moved:?}");
        assert_eq!(gestures(home.path(), &[], &moved.lists, &moved.swipes), None);

        // a file there but not read: not taken for one that wrote nothing
        fs::create_dir(file(home.path(), "cc")).unwrap();
        assert_eq!(gestures(home.path(), &["bb".into()], "", ""), None);
        fs::remove_dir(file(home.path(), "cc")).unwrap();
        put("cc", "no layout");
        assert_eq!(gestures(home.path(), &["bb".into()], "", ""), Some(moved), "one that is none is no reason to wait");
        let unlisted = tempfile::tempdir().unwrap();
        fs::write(dir(unlisted.path()), "no directory").unwrap();
        assert_eq!(gestures(unlisted.path(), &[], "", ""), None);
    }

    // the app stores 双拼's scheme by the engine's name, the page's rules go by the board's
    #[test]
    fn a_scheme_as_stored_is_the_one_its_keyboards_are_judged_by() {
        let home = tempfile::tempdir().unwrap();
        let set = |s: &[(&str, &str)]| s.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let on14 = [("shuangpin_keyboard", "Keys14")];
        let now = |scheme: &str| {
            let p = LayoutPage::new(home.path().to_str().unwrap(), set(&on14), scheme).unwrap();
            p.keyboards(youmo_engine::runtime::im::SHUANGPIN).map(|k| k.now)
        };
        assert_eq!(now("Xiaohe").as_deref(), Some("Keys14"));
        assert_eq!(now("MS").as_deref(), Some("Keys18"), "its ; is on none of the 14");
        assert_eq!(now("Luan17"), None, "its own keyboard alone");
    }

    // @Uat("KB-495")
    #[test]
    fn the_tables_are_told_greyed_for_a_layout_without_a_letter() {
        let home = tempfile::tempdir().unwrap();
        let text: String = example("azerty").replace("send=\"c\"", "send=\"commit:c\"");
        page(home.path(), &[]).save(text.as_bytes()).unwrap();
        let slots = page(home.path(), &[]).ask("azerty", false).slots;
        let greyed: Vec<bool> = slots.iter().map(|s| !s.refused.is_empty()).collect();
        assert_eq!(greyed, [false, false, false, true, true, true, true, true], "{slots:?}");
    }

    #[test]
    fn what_is_no_layout_is_refused_and_a_write_going_on_is_not_listed() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("layouts")).unwrap();
        fs::write(home.path().join("layouts/half.xml.tmp"), "<keyboard").unwrap();
        let p = page(home.path(), &[]);
        assert!(p.cards().iter().all(|c| !c.own));
        assert!(p.open(&[0xff, 0xfe], None).id.is_empty());
        assert!(p.open(&vec![b' '; pack_layouts::MAX_BYTES + 1], None).id.is_empty());
        assert!(p.save(b"<keyboard").is_err());
        assert!(p.use_panel("nowhere", "").is_err());
    }

    #[test]
    fn the_keys_harmony_types_are_those_key_rules_names() {
        let rows = [
            ("sym:BackSpace", true, "the engine's sym: keys the keyboard sends"),
            ("commit:hi", true, "commit: types its text as it is"),
            ("code:U+62FC", true, "a table's screen key, by its code"),
            ("keypad:1", true, "a keypad's digit"),
            ("sym:KP_Add", true, "the number board's keypad keys"),
            ("😀", true, "one character, a surrogate pair too, types itself"),
            ("layout:Symbol", true, "a command the keyboard has"),
            ("quickphrase", true, "a layout's word this keyboard runs by layout_tap"),
            ("sym:Tab", false, "a sym: key the engine has no use for here"),
            ("ab", false, "more than one character is no key's text"),
            ("code:U+62fc", false, "code: takes upper-case hex alone"),
        ];
        let wrong: Vec<_> = rows.iter().filter(|(a, yes, _)| acts(a) != *yes).collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    // contract: a slot the page offers and the keyboard does not draw is a choice that changes nothing
    #[test]
    fn the_slots_offered_are_those_the_keyboard_draws() {
        let ets = format!("{}/../../../harmony/entry/src/main/ets/common/Layouts.ets", env!("CARGO_MANIFEST_DIR"));
        let ets = fs::read_to_string(ets).unwrap();
        let named = |name: &str| -> String {
            let at = ets.find(&format!("export const {name}")).unwrap();
            ets[at..at + ets[at..].find(';').unwrap()].rsplit_once("= ").unwrap().1.replace('\'', "")
        };
        let slots = named("SLOTS:");
        let slots = slots.strip_suffix(".concat(TABLE_IMS)").unwrap().trim_matches(['[', ']']).split(", ");
        let tables = named("TABLES:").matches("engine-").count();
        assert_eq!(slots.count() + tables, boards::SLOTS.len());
        assert!(boards::SLOTS[3..].iter().all(|(n, _)| ets.contains(&format!("['{n}', '"))), "a table's");
        for key in page::TABLE_KEYS {
            let stem = key.trim_end_matches("_layout").trim_end_matches("_keyboard");
            assert!(ets.contains(&format!(", '{stem}']")), "{key}");
        }
        for key in page::KEYS {
            assert!(ets.contains(&format!("= '{key}'")), "{key} is stored by the page and not read by Layouts.ets");
        }

        let home = tempfile::tempdir().unwrap();
        page(home.path(), &[]).save(example("azerty").as_bytes()).unwrap();
        let slots: Vec<String> = page(home.path(), &[]).ask("azerty", true).slots.into_iter().map(|s| s.id).collect();
        assert_eq!(slots, boards::SLOTS.map(|(_, s)| s), "a layout every input method types on");
        // each once chosen is judged usable by what the keyboard asks
        let uses = crate::layouts::read(&example("azerty")).unwrap().uses;
        assert!(
            boards::SLOTS.iter().all(|(n, _)| uses.iter().any(|u| u.slot == *n && u.scheme.is_empty() && u.usable)),
            "{uses:?}"
        );
    }

    // contract: KeyRules.ets's SYMS, KEYPAD and typedBy's patterns, and the sends KeyboardActs.ets's act names, are what the
    // keyboard does; `acts` copies them, so a key the keyboard learns or drops changes the page's 鸿蒙版还不支持 with it
    #[test]
    fn the_rules_copied_are_key_rules_own() {
        let source = |name: &str| {
            let path = format!("{}/../../../harmony/entry/src/main/ets/ime/{name}.ets", env!("CARGO_MANIFEST_DIR"));
            fs::read_to_string(path).unwrap()
        };
        let ets = source("KeyRules");
        let quoted = |name: &str| -> Vec<String> {
            let at = ets.find(&format!("const {name}:")).unwrap();
            let end = at + ets[at..].find(';').unwrap();
            ets[at..end].split('\'').skip(1).step_by(2).map(String::from).collect()
        };
        // a Map's [key, value] pairs: the keys alone
        let keys = |name: &str| -> Vec<String> { quoted(name).into_iter().step_by(2).collect() };
        assert_eq!(keys("SYMS"), SYMS);
        assert_eq!(keys("KEYPAD"), KEYPAD);
        // the nine keys' 1 is the engine's; `layout:` comes with any board
        let acts = source("KeyboardActs");
        let act = &acts[acts.find("\n  act(key: KeyNode, send: string)").unwrap()..];
        let act = &act[..act.find("\n  }\n").unwrap()];
        let named: BTreeSet<&str> =
            act.split("send === '").skip(1).filter_map(|s| s.split('\'').next()).filter(|s| *s != "1").collect();
        assert_eq!(named, COMMANDS.into_iter().filter(|c| !c.starts_with("layout:")).collect());
        assert!(act.contains("this.showLayout(") && act.contains("send.substring('layout:'.length)"));
        for pattern in [r"/^code:U\+([0-9A-F]{4,6})$/", r"/^(keypad|sym):(\d)$/"] {
            assert!(ets.contains(pattern), "{pattern}");
        }
    }
}
