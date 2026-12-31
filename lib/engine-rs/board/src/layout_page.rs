// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 布局's page (the app's `LayoutListFragment`, `AppPrefs.imKeyboards`) and an input method's 键盘 choice, for a platform
//! without Android's: what is stored, said and asked. The platform gives the files and the settings as they are now, and
//! stores what it is answered.

use std::collections::BTreeMap;

use youmo_engine::runtime::im;
use youmo_engine::text::picked::whole_text;
use youmo_scene::layout::check::{self, Finding, Report};
use youmo_scene::layout::model::{Layout, OnSplit};
use youmo_scene::layout::pack_layouts::MAX_BYTES;
use youmo_scene::layout::user;
use youmo_scene::theme::Theme;

use crate::board_styles::BOARDS;
use crate::custom_layouts::{self, Installed, MAX_LAYOUTS, SHOWN, Verdict, valid_id};
use crate::file_gestures;
use crate::im_keyboards::{self, Chosen, CustomChoice, ImKeyboard, SLOTS, TABLE};
use crate::layout_texts::{self as texts, OwnLacks};
use crate::offered_layouts::OfferedLayouts;
use crate::panel_layouts::{self, Panel};

/// The settings read and stored here, the schema's keys.
pub const KEYS: [&str; 10] = [
    "pinyin_keyboard",
    "shuangpin_keyboard",
    "english_keyboard",
    "pinyin_keyboard_layout",
    "shuangpin_keyboard_layout",
    "english_keyboard_layout",
    "table_keyboard_layout",
    OFFERED,
    "number_keyboard_layout",
    "symbols_panel_layout",
];
/// As [KEYS], of each table's own keyboard.
pub const TABLE_KEYS: [&str; 10] = [
    "wubi_keyboard",
    "cangjie_keyboard",
    "ziranma_keyboard",
    "erbi_keyboard",
    "wubipinyin_keyboard",
    "wubi_keyboard_layout",
    "cangjie_keyboard_layout",
    "ziranma_keyboard_layout",
    "erbi_keyboard_layout",
    "wubipinyin_keyboard_layout",
];
/// Read alone, not stored here: whether the layouts' gestures wait to be moved ([file_gestures::done]).
pub const READ: [&str; 2] = ["key_lists", "key_swipes"];
const OFFERED: &str = "keyboard_layouts_offered";
const LUAN17: &str = "luan17";

pub type Settings = BTreeMap<String, String>;
/// To be stored, in order.
pub type Puts = Vec<(&'static str, String)>;

const KEYBOARDS: [(ImKeyboard, &str); 7] = [
    (ImKeyboard::Full, "Full"),
    (ImKeyboard::Keys18, "Keys18"),
    (ImKeyboard::Keys14, "Keys14"),
    (ImKeyboard::NineKeys, "NineKeys"),
    (ImKeyboard::ZhuyinNine, "ZhuyinNine"),
    (ImKeyboard::ZhuyinFull, "ZhuyinFull"),
    (ImKeyboard::Custom, "Custom"),
];

/// A choice of 键盘 that is a layout of the user's: this and its id.
pub const CUSTOM: &str = "custom:";

/// What the platform's keyboard does, where that is less than Android's.
pub struct Here {
    /// 「iPhone 键盘」
    pub keyboard: &'static str,
    /// Whether it has the board `slot`'s input method is typed on by the app's `keyboard`.
    pub has: fn(slot: &str, keyboard: ImKeyboard) -> bool,
    /// Whether a tap does `action` ([user::KeyAct]).
    pub acts: fn(action: &str) -> bool,
    pub lacks: &'static OwnLacks,
}

impl Here {
    /// [im_keyboards::usable], and the board it is typed as is there.
    pub fn types(&self, slot: &str, c: &CustomChoice, scheme: &str) -> bool {
        im_keyboards::usable(slot, c, scheme) && self.board(slot, c)
    }

    fn board(&self, slot: &str, c: &CustomChoice) -> bool {
        (self.has)(slot, im_keyboards::typed_as(c))
    }
}

fn layout_key(slot: &str) -> &'static str {
    match slot {
        im::PINYIN => "pinyin_keyboard_layout",
        im::SHUANGPIN => "shuangpin_keyboard_layout",
        im::ENGLISH => "english_keyboard_layout",
        im::WUBI => "wubi_keyboard_layout",
        im::CANGJIE => "cangjie_keyboard_layout",
        im::ZIRANMA => "ziranma_keyboard_layout",
        im::ERBI => "erbi_keyboard_layout",
        im::WUBI_PINYIN => "wubipinyin_keyboard_layout",
        _ => "table_keyboard_layout",
    }
}

fn keyboard_key(slot: &str) -> Option<&'static str> {
    match slot {
        im::PINYIN => Some("pinyin_keyboard"),
        im::SHUANGPIN => Some("shuangpin_keyboard"),
        im::ENGLISH => Some("english_keyboard"),
        im::WUBI => Some("wubi_keyboard"),
        im::CANGJIE => Some("cangjie_keyboard"),
        im::ZIRANMA => Some("ziranma_keyboard"),
        im::ERBI => Some("erbi_keyboard"),
        im::WUBI_PINYIN => Some("wubipinyin_keyboard"),
        _ => None,
    }
}

fn panel_key(panel: Panel) -> &'static str {
    match panel {
        Panel::Number => "number_keyboard_layout",
        Panel::Symbols => "symbols_panel_layout",
    }
}

/// A table's own keyboard as stored, None where it never chose: it is typed on the tables' one then. One not known here,
/// or a layout of no id, is the full keyboard.
fn own_keyboard(set: &Settings, table: &str) -> Option<ImKeyboard> {
    let name = set.get(keyboard_key(table)?).filter(|name| !name.is_empty())?;
    let keyboard = KEYBOARDS.iter().find(|(_, n)| n == name).map_or(ImKeyboard::Full, |(k, _)| *k);
    let whole = keyboard != ImKeyboard::Custom || set.get(layout_key(table)).is_some_and(|id| valid_id(id));
    let offered = im_keyboards::choices(table, "").contains(&keyboard) || keyboard == ImKeyboard::Custom;
    Some(if whole && offered { keyboard } else { ImKeyboard::Full })
}

/// `custom`: a layout as its file reads now; None for one that does not.
pub fn chosen(set: &Settings, custom: impl Fn(&str) -> Option<CustomChoice>) -> Chosen {
    let keyboard = |slot: &str| {
        let name = keyboard_key(slot).and_then(|k| set.get(k));
        KEYBOARDS.iter().find(|(_, n)| name.is_some_and(|s| s == n)).map_or(ImKeyboard::Full, |(k, _)| *k)
    };
    let layout = |s: &str| Some((s.to_string(), set.get(layout_key(s)).filter(|id| !id.is_empty())?.clone()));
    let mut layouts: Vec<(String, String)> =
        [im::PINYIN, im::SHUANGPIN, im::ENGLISH, TABLE].into_iter().filter_map(layout).collect();
    let table = layouts.iter().any(|(s, _)| s == TABLE);
    let own = |t: &&str| Some((t.to_string(), own_keyboard(set, t)?));
    let tables: Vec<_> = im::TABLES.iter().filter_map(own).collect();
    layouts.extend(tables.iter().filter_map(|(t, _)| layout(t)));
    let mut out = Chosen {
        pinyin: keyboard(im::PINYIN),
        shuangpin: keyboard(im::SHUANGPIN),
        english: keyboard(im::ENGLISH),
        table: if table { ImKeyboard::Custom } else { ImKeyboard::Full },
        tables,
        layouts,
        customs: Vec::new(),
    };
    let used: Vec<String> = SLOTS.iter().filter_map(|s| out.layout_of(s)).map(String::from).collect();
    for id in used {
        if !out.customs.iter().any(|(i, _)| *i == id)
            && let Some(c) = custom(&id)
        {
            out.customs.push((id, c));
        }
    }
    out
}

/// Each panel's id as set, empty for the app's.
pub fn panels(set: &Settings) -> Vec<(Panel, String)> {
    Panel::ALL.into_iter().map(|p| (p, set.get(panel_key(p)).cloned().unwrap_or_default())).collect()
}

// a layout's id before the choice of it, which is never there without
fn put_keyboard(slot: &str, keyboard: ImKeyboard, id: &str, out: &mut Puts) {
    if keyboard == ImKeyboard::Custom {
        out.push((layout_key(slot), id.into()));
    }
    let name = KEYBOARDS.iter().find(|(k, _)| *k == keyboard).map_or("Full", |(_, n)| *n);
    match keyboard_key(slot) {
        Some(key) => out.push((key, name.into())),
        None if keyboard != ImKeyboard::Custom => out.push((layout_key(slot), String::new())),
        None => {}
    }
}

/// A file of the user's: `layout` None where it does not read, then only to be deleted; `waits`: the file itself could
/// not be read for now, and what is in it may be good.
pub struct Entry {
    pub id: String,
    pub text: String,
    pub layout: Option<Layout>,
    pub choice: Option<CustomChoice>,
    pub problems: Vec<Finding>,
    pub waits: bool,
}

impl Entry {
    /// `text` None: not readable for now.
    pub fn of(id: &str, text: Option<String>, stamp: &str, app_version: &str) -> Entry {
        let waits = text.is_none();
        let text = text.unwrap_or_default();
        // a file of another id is not this layout
        let layout = safely(|| custom_layouts::layout(&text)).flatten().filter(|l| l.id == id);
        let read =
            layout.as_ref().and_then(|l| safely(|| custom_layouts::read(l, user::sources(), app_version, stamp)));
        let (choice, problems) = read.map_or((None, Vec::new()), |r| (Some(r.choice), r.problems));
        let layout = layout.filter(|_| choice.is_some());
        Entry { id: id.into(), text, layout, choice, problems, waits }
    }

    pub fn name(&self) -> &str {
        self.choice.as_ref().map_or(&self.id, |c| &c.name)
    }
}

// a crafted file may throw the reader or the engine: read as nothing then
fn safely<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    /// Empty for one of the app's boards with no choice to make.
    pub id: String,
    pub name: String,
    /// The user's.
    pub own: bool,
    pub panel: Option<Panel>,
    /// The line under it; empty for none.
    pub used: String,
    /// What it can be used for; empty for nothing.
    pub action: &'static str,
}

/// After a change: what is stored, and what is said.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub puts: Puts,
    pub said: String,
}

/// Where a layout is to be used.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    /// Nothing to ask; what is said of it, if anything.
    Nothing(String),
    /// Yes: [Page::use_panel].
    Panel { panel: Panel, said: String },
    /// Yes: [Page::ticked] with it.
    One { slot: &'static str, said: String },
    /// [Page::ticked].
    Many { title: String, slots: Vec<Slot> },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Slot {
    pub id: &'static str,
    pub name: String,
    pub on: bool,
    /// Why it cannot be ticked, shown greyed; empty where it can.
    pub refused: String,
}

pub enum Opened {
    Refused {
        title: &'static str,
        said: String,
    },
    /// `text`: the layout's, to be stored as it is.
    Ok {
        id: String,
        title: String,
        said: String,
        text: String,
    },
}

pub struct Page<'a> {
    pub entries: Vec<Entry>,
    set: Settings,
    chosen: Chosen,
    offered: OfferedLayouts,
    panels: Vec<(Panel, String)>,
    scheme: String,
    app_version: &'a str,
    here: &'a Here,
}

// one not read holds the move of every layout's (file_gestures.rs)
const UNREAD_HOLDS: &str = "这个布局的文件暂时读不出，稍后再打开这一页。它一直读不出的话，别的布局里写的长按和滑动也存不进 App 的设置；删掉它就能存。";

fn slot_name(slot: &str) -> &str {
    match slot {
        im::PINYIN => "拼音",
        im::SHUANGPIN => "双拼",
        im::ENGLISH => "英文",
        TABLE => "五笔等码表",
        table => texts::table_name(table),
    }
}

fn slot_names(slots: &[&str]) -> String {
    slots.iter().map(|s| slot_name(s)).collect::<Vec<_>>().join("、")
}

fn panel_name(panel: Panel) -> &'static str {
    match panel {
        Panel::Number => "数字键盘",
        Panel::Symbols => "符号面板",
    }
}

// KeyboardLabels.shortName: a layout's is bounded by the import, not by a restore
pub fn short(name: &str) -> String {
    const MOST: usize = 24;
    if name.chars().count() <= MOST { name.into() } else { name.chars().take(MOST).collect::<String>() + "…" }
}

/// A picked file's text as it is kept, in UTF-8 and saying so; None for one that is no text.
pub fn picked(bytes: &[u8]) -> Option<String> {
    let mut text = whole_text(bytes)?;
    if let Some(named) = declared(&text)
        && !text[named.clone()].eq_ignore_ascii_case("utf-8")
    {
        text.replace_range(named, "UTF-8");
    }
    Some(text)
}

// where the XML declaration, if there is one, names an encoding
fn declared(text: &str) -> Option<std::ops::Range<usize>> {
    let of = text.starts_with("<?xml").then(|| text.split_once("?>"))??.0;
    let at = of.find("encoding")? + "encoding".len();
    let value = of[at..].trim_start().strip_prefix('=')?.trim_start();
    let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let from = of.len() - value.len() + 1;
    Some(from..from + of[from..].find(quote)?)
}

/// What a file name may not hold made `_`.
pub fn export_name(name: &str) -> String {
    let safe: String = check::plain(name).chars().map(|c| if "/\\:".contains(c) { '_' } else { c }).collect();
    let safe = safe.trim().trim_matches('.');
    format!("{}.layout", if safe.is_empty() { "layout" } else { safe })
}

impl<'a> Page<'a> {
    /// `scheme`: 双拼's, by its name.
    pub fn new(mut entries: Vec<Entry>, set: Settings, scheme: &str, app_version: &'a str, here: &'a Here) -> Page<'a> {
        entries.sort_by(|a, b| (a.name(), &a.id).cmp(&(b.name(), &b.id)));
        let choice = |id: &str| entries.iter().find(|e| e.id == id).and_then(|e| e.choice.clone());
        let chosen = chosen(&set, choice);
        let offered = OfferedLayouts::read(set.get(OFFERED).map_or("", String::as_str), &chosen);
        Page { panels: panels(&set), entries, set, chosen, offered, scheme: scheme.into(), app_version, here }
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn panel(&self, p: Panel) -> &str {
        self.panels.iter().find(|(q, _)| *q == p).map_or("", |(_, id)| id)
    }

    fn can(&self, c: &CustomChoice) -> Vec<&'static str> {
        SLOTS.into_iter().filter(|s| self.here.types(s, c, &self.scheme)).collect()
    }

    // the tables, where the keys it lacks alone keep them off
    fn tables_refused(&self, c: &CustomChoice) -> Vec<Slot> {
        let refused = im::TABLES.into_iter().filter(|t| self.here.board(t, c)).filter_map(|t| {
            let lacks = im_keyboards::table_lacks(t, c);
            (!lacks.is_empty()).then(|| Slot {
                id: t,
                name: slot_name(t).into(),
                on: false,
                refused: texts::table_lacks(&lacks),
            })
        });
        refused.collect()
    }

    fn used_by(&self, id: &str, c: Option<&CustomChoice>) -> Vec<&'static str> {
        let mut used = self.offered.used_by(&self.chosen, id, c, &self.scheme);
        // turned on there, but not typed on here: on as stored, for the platform that has it
        used.retain(|s| self.chosen.layout_of(s) == Some(id) || c.is_some_and(|c| self.here.board(s, c)));
        used
    }

    fn listed_under(&self, e: &Entry) -> Option<Panel> {
        panel_layouts::listed_under(e.layout.as_ref().map(|l| l.family.as_str()), &e.id, &self.panels)
    }

    // the app's keyboard drawn for it
    fn keyboard_name(&self, slot: &str, k: ImKeyboard) -> &'static str {
        let name = match k {
            ImKeyboard::Keys18 => "18 键",
            ImKeyboard::Keys14 => "14 键",
            ImKeyboard::NineKeys => "九键",
            ImKeyboard::ZhuyinNine => "注音九键",
            ImKeyboard::ZhuyinFull => "注音全键盘",
            ImKeyboard::Full | ImKeyboard::Custom => "全键盘",
        };
        match () {
            () if slot == im::SHUANGPIN && im_keyboards::own_keyboard(&self.scheme) => "乱序17",
            () if (self.here.has)(slot, k) => name,
            () => "全键盘",
        }
    }

    /// `panel`'s app board's, or the user's layout's.
    fn used_said(&self, e: &Entry) -> String {
        if let Some(p) = self.listed_under(e) {
            return match () {
                () if self.panel(p) != e.id => String::new(),
                () if panel_layouts::drawn(p, e.choice.as_ref()).is_some() => format!("用在：{}", panel_name(p)),
                () => format!("用在：{}（读不出，暂用内置的）", panel_name(p)),
            };
        }
        let slots = self.used_by(&e.id, e.choice.as_ref());
        if slots.is_empty() {
            return String::new();
        }
        let typed = |s: &&str| e.choice.as_ref().is_some_and(|c| self.here.types(s, c, &self.scheme));
        let drawn = slots.iter().all(typed);
        format!("用在：{}{}", slot_names(&slots), if drawn { "" } else { "（读不出，暂用内置的）" })
    }

    /// The app's `board` of `name`.
    pub fn built_in(&self, board: &str, name: &str) -> Card {
        let panel = Panel::of(Some(board));
        let used = panel.map_or(String::new(), |p| {
            let listed: Vec<_> = self.entries.iter().map(|e| (e.id.clone(), self.listed_under(e))).collect();
            if self.panel(p).is_empty() {
                format!("用在：{}", panel_name(p))
            } else if panel_layouts::missing(p, &self.panels, &listed) {
                format!("用在：{}（选的布局不见了，暂用内置的）", panel_name(p))
            } else {
                String::new()
            }
        });
        Card { id: board.into(), name: name.into(), own: false, panel, used, action: action(panel, false) }
    }

    pub fn card(&self, e: &Entry) -> Card {
        let panel = self.listed_under(e);
        let reads = e.layout.is_some();
        Card {
            id: e.id.clone(),
            name: if reads { e.name().into() } else { format!("{}（读不出）", e.name()) },
            own: true,
            panel,
            used: self.used_said(e),
            action: if reads { action(panel, true) } else { "" },
        }
    }

    /// The app's own, then the user's; with each what its thumbnail is drawn of, and a file's text where it reads.
    pub fn cards(&self) -> Vec<(Card, Option<&Layout>, Option<String>)> {
        const APP: [&str; 7] = ["qwerty", "nine", "luan17", "zhuyin", "zhuyin-nine", "number", "symbols"];
        let app = APP.iter().filter_map(|b| {
            let l = user::sources().layout(b)?;
            Some((self.built_in(b, &l.name), Some(l), None))
        });
        let own = self.entries.iter().map(|e| {
            let drawn = e.layout.as_ref().filter(|_| e.problems.is_empty());
            (self.card(e), drawn, drawn.map(|_| e.text.clone()))
        });
        app.chain(own).collect()
    }

    fn installed(&self) -> Vec<Installed> {
        let none = |e: &Entry| Installed { id: e.id.clone(), name: e.id.clone(), version: None };
        self.entries.iter().map(|e| e.layout.as_ref().map_or_else(|| none(e), custom_layouts::installed)).collect()
    }

    fn report(&self, text: &str, theme: Option<&std::rc::Rc<Theme>>, strict: bool) -> Report {
        safely(|| check::check(text, user::sources(), self.app_version, theme, strict)).unwrap_or_else(|| Report {
            errors: vec![Finding::new(0, "read", vec!["panic".into()])],
            warnings: Vec::new(),
            family: None,
            ims: Vec::new(),
            tables: Vec::new(),
            pads: Vec::new(),
            commits: Vec::new(),
            min_app: String::new(),
        })
    }

    /// A picked file's bytes, as [Self::open].
    pub fn open_file(&self, bytes: &[u8], theme: Option<&std::rc::Rc<Theme>>) -> Opened {
        let refused = |said: &str| Opened::Refused { title: "导入错误", said: said.into() };
        if bytes.len() > MAX_BYTES {
            return refused("文件超过 128 KB，布局不会这么大");
        }
        match picked(bytes) {
            // one that grows past the limit in UTF-8 is refused there
            Some(text) => self.open(&text, theme),
            None => refused("这个文件不是布局（不是文本文件）"),
        }
    }

    /// An import asked about, nothing changed. Off the main thread: it builds every scene.
    pub fn open(&self, text: &str, theme: Option<&std::rc::Rc<Theme>>) -> Opened {
        const REFUSED: &str = "这个布局导入不了";
        let own = self.here.lacks;
        let refused =
            |errors: &[Finding], more| Opened::Refused { title: REFUSED, said: texts::refused(errors, more, own) };
        let ok = match custom_layouts::judge(text, self.report(text, theme, true), &self.installed()) {
            Verdict::Refused { errors, more } => return refused(&errors, more),
            Verdict::TooMany => {
                let said = format!("已经有 {MAX_LAYOUTS} 个自己的布局，先删掉一个再导入");
                return Opened::Refused { title: "导入错误", said };
            }
            Verdict::Ok(ok) => ok,
        };
        // read as the keyboard will read it, before it is the user's
        let e = Entry::of(&ok.layout.id, Some(text.into()), "", self.app_version);
        let Some(c) = e.choice.as_ref().filter(|c| c.drawn) else {
            return refused(&e.problems[..e.problems.len().min(SHOWN)], e.problems.len().saturating_sub(SHOWN));
        };
        let back = ok.replaces.as_ref().and_then(|_| self.goes_back(c));
        let said = texts::confirm(&ok, back, self.uses(&ok.layout, &ok.report, c), own);
        Opened::Ok { title: format!("导入布局 {}？", c.name), id: e.id, said, text: text.into() }
    }

    fn uses(&self, l: &Layout, report: &Report, c: &CustomChoice) -> Vec<String> {
        let mut out = Vec::new();
        match Panel::of(report.family.as_deref()) {
            Some(p) => out.push(format!("能用在：{}", panel_name(p))),
            None => {
                const IMS: [(&str, &str); 3] =
                    [("pinyin", im::PINYIN), ("shuangpin", im::SHUANGPIN), ("english", im::ENGLISH)];
                let here = |i: &String| IMS.iter().find(|(n, s)| n == i && self.here.board(s, c)).map(|(_, s)| *s);
                let mut slots: Vec<&str> = report.ims.iter().filter_map(here).collect();
                let typed = report.tables.iter().filter(|(t, lacks)| lacks.is_empty() && self.here.board(t, c));
                slots.extend(typed.map(|(t, _)| *t));
                out.push(match slots.is_empty() {
                    true => format!("{}还没有它的这种键盘，现在用不了", self.here.keyboard),
                    false => format!("能用在：{}的键盘", slot_names(&slots)),
                });
            }
        }
        out.extend(self.undone(l));
        out
    }

    // the keys of which something is not done here
    fn undone(&self, l: &Layout) -> Option<String> {
        let mut each: Vec<String> = Vec::new();
        for a in safely(|| user::new_acts(l)).unwrap_or_default() {
            let said = format!("「{}」", a.key);
            if !(self.here.acts)(&a.action) && !each.contains(&said) {
                each.push(said);
            }
        }
        if each.is_empty() {
            return None;
        }
        let more = if each.len() > SHOWN { format!("，还有 {} 个", each.len() - SHOWN) } else { String::new() };
        each.truncate(SHOWN);
        Some(format!("{}还不支持这些键的动作：{}{more}", self.here.keyboard, each.concat()))
    }

    // the slots on the layout `by` replaces that cannot type on it, each with what it goes back to
    fn back(&self, by: &CustomChoice) -> Vec<(&'static str, ImKeyboard)> {
        let mut out = im_keyboards::after_replace(&self.chosen, &by.id, by, &self.scheme);
        for (slot, k) in im_keyboards::after_delete(&self.chosen, &by.id, Some(by), &self.scheme) {
            let usable = im_keyboards::usable(slot, by, &self.scheme);
            if usable && !self.here.board(slot, by) {
                out.push((slot, k));
            }
        }
        out
    }

    // the panels on it that it is no board of now
    fn panels_left(&self, by: &CustomChoice) -> Vec<Panel> {
        let left = |p: &Panel| panel_layouts::drawn(*p, Some(by)).is_none();
        panel_layouts::used_by(&self.panels, &by.id).into_iter().filter(left).collect()
    }

    fn back_said(&self, back: &[(&'static str, ImKeyboard)]) -> Vec<String> {
        back.iter().map(|(s, k)| format!("{}换回 {}", slot_name(s), self.keyboard_name(s, *k))).collect()
    }

    fn goes_back(&self, by: &CustomChoice) -> Option<String> {
        let (back, left) = (self.back(by), self.panels_left(by));
        if back.is_empty() && left.is_empty() {
            return None;
        }
        let who: Vec<&str> =
            back.iter().map(|(s, _)| slot_name(s)).chain(left.iter().map(|p| panel_name(*p))).collect();
        let mut to = self.back_said(&back);
        to.extend(left.iter().map(|p| format!("{}换回内置的", panel_name(*p))));
        Some(format!("这一版{}用不了，导入后{}。", who.join("、"), to.join("、")))
    }

    /// Once `text` is a file of `id`, this page as it was before.
    pub fn saved(&self, id: &str, text: &str) -> Change {
        let e = Entry::of(id, Some(text.into()), "", self.app_version);
        let anew = self.entry(id).is_none();
        let mut puts = Puts::new();
        let mut users = im_keyboards::used_by(&self.chosen, id);
        if let Some(c) = &e.choice {
            for (slot, k) in self.back(c) {
                put_keyboard(slot, k, "", &mut puts);
                users.retain(|s| *s != slot);
            }
            puts.extend(self.panels_left(c).into_iter().map(|p| (panel_key(p), String::new())));
        }
        // new under an id a restore left on without its file: asked of anew like any other
        if anew {
            let mut offered = self.offered.clone();
            offered.remove_anywhere(id);
            puts.push((OFFERED, offered.serialize()));
        }
        let said = match (anew, users.is_empty()) {
            (true, _) => format!("已导入 {}", e.name()),
            (_, true) => format!("已更新 {}", e.name()),
            _ => format!("已更新 {}，{} 照常用它", e.name(), slot_names(&users)),
        };
        Change { puts, said }
    }

    /// `imported`: asked only where it is not on yet, none ticked.
    pub fn ask(&self, id: &str, imported: bool) -> Ask {
        let Some((e, c)) = self.entry(id).and_then(|e| Some((e, e.choice.as_ref()?))) else {
            return Ask::Nothing(self.unread_said(id));
        };
        if !c.drawn {
            return Ask::Nothing(self.refusal(e));
        }
        if let Some(p) = Panel::of(Some(&c.family)) {
            return if self.panel(p) == id {
                Ask::Nothing(format!("{}现在用「{}」", panel_name(p), c.name))
            } else {
                Ask::Panel { panel: p, said: format!("现在就用作{}吗？", panel_name(p)) }
            };
        }
        let (can, on) = (self.can(c), self.used_by(id, Some(c)));
        let slots: Vec<_> = can.iter().copied().filter(|s| !imported || !on.contains(s)).collect();
        match slots[..] {
            [] if c.family == LUAN17 && can.is_empty() => {
                Ask::Nothing(format!("双拼方案是乱序17 时才能用「{}」", c.name))
            }
            [] if imported => Ask::Nothing(String::new()),
            [] => Ask::Nothing(format!("没有输入法能用「{}」", c.name)),
            [slot] if imported => Ask::One { slot, said: format!("现在就用在 {} 上吗？", slot_name(slot)) },
            _ => Ask::Many {
                title: if imported { "现在就用在".into() } else { format!("「{}」用在", c.name) },
                slots: slots
                    .into_iter()
                    .map(|s| Slot {
                        id: s,
                        name: slot_name(s).into(),
                        on: !imported && on.contains(&s),
                        refused: String::new(),
                    })
                    .chain(self.tables_refused(c))
                    .collect(),
            },
        }
    }

    /// [Ask::One]'s or [Ask::Many]'s answer, of the `asked` slots.
    pub fn ticked(&self, id: &str, asked: &[&str], ticked: &[&str], imported: bool) -> Puts {
        let Some(c) = self.entry(id).and_then(|e| e.choice.as_ref()) else { return Puts::new() };
        let can = self.can(c);
        let asked: Vec<&str> = can.into_iter().filter(|s| asked.contains(s)).collect();
        let mut offered = self.offered.clone();
        let keyboards = offered.after_ticks(&self.chosen, c, &self.scheme, &asked, ticked, imported);
        let mut puts = vec![(OFFERED, offered.serialize())];
        for (slot, k) in keyboards {
            put_keyboard(slot, k, id, &mut puts);
        }
        puts
    }

    /// `id` empty: the app's.
    pub fn use_panel(&self, panel: Panel, id: &str) -> Change {
        let e = self.entry(id);
        let refused = |said| Change { puts: Puts::new(), said };
        let name = match e {
            None if id.is_empty() => user::sources().layout(panel.family()).map_or("", |l| &l.name),
            None => return refused(self.unread_said(id)),
            Some(e) if e.choice.is_none() => return refused(self.unread_said(id)),
            Some(e) if panel_layouts::drawn(panel, e.choice.as_ref()).is_none() => return refused(self.refusal(e)),
            Some(e) => e.name(),
        };
        let said = format!("{}现在用「{name}」", panel_name(panel));
        Change { puts: vec![(panel_key(panel), id.into())], said }
    }

    fn refusal(&self, e: &Entry) -> String {
        let why = e.problems.first().map_or(String::new(), |f| texts::finding(f, self.here.lacks));
        format!("这个版本读不了「{}」：{why}", e.name())
    }

    fn unread_said(&self, id: &str) -> String {
        if self.entry(id).is_some_and(|e| e.waits) {
            let text = |k: &str| self.set.get(k).map_or("", String::as_str);
            if !file_gestures::done(text(READ[0]), text(READ[1])) {
                return UNREAD_HOLDS.into();
            }
            "这个布局的文件暂时读不出，稍后再打开这一页。"
        } else {
            "这个布局的文件读不出，只能删除。"
        }
        .into()
    }

    /// 信息's title and text.
    pub fn info(&self, id: &str) -> (String, String) {
        let Some((e, l, c)) = self.entry(id).and_then(|e| Some((e, e.layout.as_ref()?, e.choice.as_ref()?))) else {
            return (id.into(), self.unread_said(id));
        };
        let report = self.report(&e.text, None, false);
        (e.name().into(), texts::info(l, &report, self.uses(l, &report, c), self.here.lacks))
    }

    pub fn delete_asked(&self, id: &str) -> String {
        let name = self.entry(id).map_or(id, Entry::name);
        let panels = panel_layouts::used_by(&self.panels, id);
        let after = im_keyboards::after_delete(&self.chosen, id, self.choice(id), &self.scheme);
        let kept = "给它的键设的长按、上下滑留着，再导入同一个布局就回来。";
        if !panels.is_empty() {
            let panels = panels.into_iter().map(panel_name).collect::<Vec<_>>().join("、");
            format!("删除「{name}」吗？{panels}正在用它，删掉后换回内置的。")
        } else if after.is_empty() {
            format!("删除「{name}」吗？{kept}")
        } else {
            let users: Vec<&str> = after.iter().map(|(s, _)| *s).collect();
            let back = self.back_said(&after).join("、");
            format!("删除「{name}」吗？{}正在用它，删掉后{back}。{kept}", slot_names(&users))
        }
    }

    fn choice(&self, id: &str) -> Option<&CustomChoice> {
        self.entry(id)?.choice.as_ref()
    }

    /// No keyboard and no panel on it any more.
    pub fn left(&self, id: &str) -> Puts {
        let mut puts = Puts::new();
        for (slot, k) in im_keyboards::after_delete(&self.chosen, id, self.choice(id), &self.scheme) {
            put_keyboard(slot, k, "", &mut puts);
        }
        puts.extend(panel_layouts::used_by(&self.panels, id).into_iter().map(|p| (panel_key(p), String::new())));
        puts
    }

    /// Once its file is gone, this page as it was before.
    pub fn deleted(&self, id: &str) -> Puts {
        let mut offered = self.offered.clone();
        offered.remove_anywhere(id);
        let mut puts = self.left(id);
        puts.push((OFFERED, offered.serialize()));
        puts
    }

    /// An input method's 键盘: each choice's value and name, and the one set. None where there is nothing to choose.
    pub fn keyboards(&self, im: &str) -> Option<(Vec<(String, String)>, String)> {
        let own = im_keyboards::choices(im, &self.scheme);
        // 乱序17's own keyboard, then the user's made from it
        let own_17 = im == im::SHUANGPIN && im_keyboards::own_keyboard(&self.scheme);
        if own.is_empty() && !im::is_table(im) && !own_17 {
            return None;
        }
        let mut out: Vec<(String, String)> = KEYBOARDS
            .iter()
            .filter(|(k, _)| (own.contains(k) || *k == ImKeyboard::Full) && (self.here.has)(im, *k))
            .map(|(k, n)| (n.to_string(), self.keyboard_name(im, *k).to_string()))
            .collect();
        let all: Vec<CustomChoice> = self.entries.iter().filter_map(|e| e.choice.clone()).collect();
        let typed = |c: &&CustomChoice| im_keyboards::usable(im, c, &self.scheme) && self.here.board(im, c);
        let listed: Vec<&CustomChoice> =
            self.offered.listed(im, &self.chosen, &all).into_iter().filter(typed).collect();
        // 乱序17's own keyboard alone is no choice, a layout waiting for another scheme kept as it is
        if own_17 && listed.is_empty() {
            return None;
        }
        out.extend(listed.iter().map(|c| (format!("{CUSTOM}{}", c.id), format!("{}（自定义）", short(&c.name)))));
        let effective = im_keyboards::effective(im, self.chosen.of(im), &self.scheme, self.chosen.custom_of(im));
        // under 乱序17 one waiting for another scheme is not listed: 乱序17's own stands for it
        let Some(id) = self.chosen.layout_of(im).filter(|id| !own_17 || listed.iter().any(|c| c.id == *id)) else {
            // one this keyboard has not (a backup's) is typed as the full one
            let name = KEYBOARDS.iter().find(|(k, _)| *k == effective).map_or("Full", |(_, n)| *n);
            let now = if out.iter().any(|(v, _)| v == name) { name } else { "Full" };
            return (out.len() > 1).then(|| (out, now.to_string()));
        };
        if listed.iter().all(|c| c.id != id) {
            let c = self.chosen.custom_of(im);
            let name = short(c.map_or(id, |c| &c.name));
            let instead = im_keyboards::effective(im, im_keyboards::base_of(c), &self.scheme, None);
            let instead = self.keyboard_name(im, instead);
            let why = if c.is_some_and(|c| c.drawn) { "这里用不了" } else { "读不出" };
            out.push((format!("{CUSTOM}{id}"), format!("{name}（{why}，暂用 {instead}）")));
        }
        Some((out, format!("{CUSTOM}{id}")))
    }

    /// Whether [im] is typed on the nine keys now, its own or a user's layout of them: 九键's settings are its too.
    pub fn nine_drawn(&self, im: &str) -> bool {
        use im_keyboards::Layout::{EnglishNine, PinyinNine, ShuangpinNine, TableNine};
        matches!(self.drawn(im), PinyinNine | ShuangpinNine | EnglishNine | TableNine)
    }

    /// The keyboard [im] is typed on now, a user's layout by what it stands on.
    pub fn drawn(&self, im: &str) -> im_keyboards::Layout {
        im_keyboards::shown(im, &self.chosen, &self.scheme, false).layout
    }

    /// A choice of [Page::keyboards] made.
    pub fn choose(&self, im: &str, value: &str) -> Puts {
        let mut puts = Puts::new();
        if let Some(id) = value.strip_prefix(CUSTOM).filter(|id| valid_id(id)) {
            let mut offered = self.offered.clone();
            offered.add(im, id);
            puts.push((OFFERED, offered.serialize()));
            put_keyboard(im, ImKeyboard::Custom, id, &mut puts);
        } else if let Some((k, _)) = KEYBOARDS.iter().find(|(k, n)| *n == value && *k != ImKeyboard::Custom) {
            // 乱序17's own over what it stands for changes nothing: one of the app's keyboards, or a layout waiting for
            // another scheme, stays for the other schemes
            let own_17 = im == im::SHUANGPIN && im_keyboards::own_keyboard(&self.scheme);
            if own_17 && !self.chosen.custom_of(im).is_some_and(|c| self.here.types(im, c, &self.scheme)) {
                return puts;
            }
            // where none is stored yet, the one it replaces stays listed
            if self.set.get(OFFERED).is_none_or(String::is_empty) {
                puts.push((OFFERED, self.offered.serialize()));
            }
            put_keyboard(im, *k, "", &mut puts);
        }
        puts
    }
}

/// A letter keyboard of 每个键盘单独设置: `board` its id in `board_styles`; `splits`: false for one that takes no split.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleBoard {
    pub board: String,
    pub name: String,
    pub splits: bool,
}

/// [BOARDS] as the page names them.
const BOARD_NAMES: [&str; 8] = ["26 键", "九键", "14 键", "18 键", "乱序17", "笔画", "注音全键盘", "注音九键"];

impl Page<'_> {
    /// The app's boards, then the user's layouts an input method has, those typed on by [methods] marked. One that does
    /// not read is drawn as its base, by whose own style it goes meanwhile.
    pub fn style_boards(&self, methods: &[String]) -> Vec<StyleBoard> {
        let used: Vec<String> = methods.iter().map(|im| self.style_board(im)).collect();
        let named =
            |id: &str, name: String| if used.iter().any(|u| u == id) { format!("{name}（在用）") } else { name };
        let app = BOARDS.iter().zip(BOARD_NAMES);
        let app = app.map(|(id, n)| StyleBoard { board: id.to_string(), name: named(id, n.into()), splits: true });
        let has = |id: &String| {
            used.contains(id)
                || SLOTS.iter().any(|s| self.offered.of(s).contains(id) || self.chosen.layout_of(s) == Some(id))
        };
        let own = self.entries.iter().filter(|e| has(&e.id)).filter_map(|e| {
            let splits = drawn(e)?.on_split != OnSplit::None;
            let name = named(&e.id, format!("{}（自定义）", e.name()));
            Some(StyleBoard { board: e.id.clone(), name, splits })
        });
        app.chain(own).collect()
    }

    // [im]'s keyboard by its id in `board_styles`
    fn style_board(&self, im: &str) -> String {
        let shown = im_keyboards::shown(im, &self.chosen, &self.scheme, false);
        let own = shown.custom.filter(|c| self.here.types(im, c, &self.scheme));
        own.map_or_else(|| shown.layout.board().into(), |c| c.id.clone())
    }

    /// The ids of the user's layouts that take a split.
    pub fn splitting(&self) -> Vec<&str> {
        let splits = |e: &&Entry| drawn(e).is_some_and(|l| l.on_split != OnSplit::None);
        self.entries.iter().filter(splits).map(|e| e.id.as_str()).collect()
    }
}

fn drawn(e: &Entry) -> Option<&Layout> {
    e.layout.as_ref().filter(|_| e.problems.is_empty())
}

fn action(panel: Option<Panel>, own: bool) -> &'static str {
    match panel {
        Some(Panel::Number) => "数字键盘用这个",
        Some(Panel::Symbols) => "符号面板用这个",
        None if own => "用在…",
        None => "",
    }
}
