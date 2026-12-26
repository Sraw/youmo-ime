// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which keyboards each input method offers and which layout the screen shows for it (ime-core's `ImKeyboards`); the
//! platform passes the settings in. A 双拼 `scheme` goes by its name (`MICROSOFT`, the engine settings' `scheme_name`).

use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{NineKeyLetters, ShuangpinScheme};
use youmo_engine::runtime::im;
use youmo_engine::text::u16s;
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::table_keys;

/// An on-screen keyboard an input method is typed on. [Custom](ImKeyboard::Custom): a user's own layout, stored beside
/// it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImKeyboard {
    #[default]
    Full,
    Keys18,
    Keys14,
    NineKeys,
    ZhuyinNine,
    ZhuyinFull,
    Custom,
}

/// A user's layout as the keyboard options see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomChoice {
    pub id: String,
    pub name: String,
    pub family: String,
    /// The board it is drawn as where it cannot be.
    pub based_on: Option<String>,
    pub groups: Vec<String>,
    /// False: its base is drawn instead.
    pub drawn: bool,
    /// Those of a table's code keys it has ([table_keys::typed]).
    pub table_keys: String,
    /// Changes with its file.
    pub stamp: String,
    /// Only a number board's.
    pub pads: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Text,
    Pinyin14,
    Pinyin18,
    PinyinNine,
    Shuangpin18,
    Shuangpin14,
    ShuangpinNine,
    Shuangpin17,
    ZhuyinNine,
    ZhuyinFull,
    EnglishNine,
    /// 笔画's own: no choice of keyboard.
    Stroke,
    Table18,
    Table14,
    TableNine,
}

impl Layout {
    /// In Kotlin's order, which has the tables' not yet.
    pub const ALL: [Self; 15] = [
        Self::Text,
        Self::Pinyin14,
        Self::Pinyin18,
        Self::PinyinNine,
        Self::Shuangpin18,
        Self::Shuangpin14,
        Self::ShuangpinNine,
        Self::Shuangpin17,
        Self::ZhuyinNine,
        Self::ZhuyinFull,
        Self::EnglishNine,
        Self::Stroke,
        Self::Table18,
        Self::Table14,
        Self::TableNine,
    ];

    /// The keyboard shown while 快速输入 is open: its keywords are letters, which the 注音 and 笔画 ones send none of and
    /// 乱序17 only 17 of. The app's 26 keys then, no layout of the user's.
    pub fn in_quick_input(self) -> Self {
        match self {
            Self::ZhuyinNine | Self::ZhuyinFull | Self::Stroke | Self::Shuangpin17 => Self::Text,
            other => other,
        }
    }
}

/// [ImKeyboard::Full] where never chosen; a custom id missing from `customs` does not read.
#[derive(Clone, Debug, Default)]
pub struct Chosen {
    pub pinyin: ImKeyboard,
    pub shuangpin: ImKeyboard,
    pub english: ImKeyboard,
    /// The tables' one choice, all they had before each had its own.
    pub table: ImKeyboard,
    /// Each table's own by its input method, one not in it still typed on [table](Self::table); None where the platform
    /// has them choose alike.
    pub tables: Option<OMap<String, ImKeyboard>>,
    /// By the slot, or the table that has its own.
    pub layouts: OMap<String, String>,
    pub customs: OMap<String, CustomChoice>,
}

impl Chosen {
    pub fn of(&self, im: &str) -> ImKeyboard {
        match im {
            im::PINYIN => self.pinyin,
            im::SHUANGPIN => self.shuangpin,
            im::ENGLISH => self.english,
            TABLE => self.table,
            _ if im::is_table(im) => self.own(im).unwrap_or(self.table),
            _ => ImKeyboard::Full,
        }
    }

    fn own(&self, table: &str) -> Option<ImKeyboard> {
        oget(self.tables.as_ref()?, table).copied()
    }

    /// Whose keyboards are chosen here: [SLOTS], or [EACH].
    pub fn slots(&self) -> &'static [&'static str] {
        if self.tables.is_some() { &EACH } else { &SLOTS }
    }

    pub fn slot<'a>(&self, im: &'a str) -> &'a str {
        if self.tables.is_some() { im } else { slot(im) }
    }

    pub fn layout_of(&self, im: &str) -> Option<&str> {
        let whose = if self.own(im).is_some() { im } else { slot(im) };
        oget(&self.layouts, whose).filter(|_| self.of(im) == ImKeyboard::Custom).map(String::as_str)
    }

    pub fn custom_of(&self, im: &str) -> Option<&CustomChoice> {
        oget(&self.customs, self.layout_of(im)?)
    }

    // the tables choosing alike have the full keyboard, and the user's layouts for letters
    fn alike(&self, im: &str) -> bool {
        self.tables.is_none() && im::is_table(im)
    }

    /// [choices], as this platform has them.
    pub fn choices(&self, im: &str, scheme: &str) -> &'static [ImKeyboard] {
        if self.alike(im) { &[] } else { choices(im, scheme) }
    }

    /// [usable], as this platform has it.
    pub fn usable(&self, im: &str, layout: &CustomChoice, scheme: &str) -> bool {
        (!self.alike(im) || layout.family == LETTERS) && usable(im, layout, scheme)
    }

    /// [effective], as this platform has it.
    pub fn effective(&self, im: &str, chosen: ImKeyboard, scheme: &str, custom: Option<&CustomChoice>) -> ImKeyboard {
        match effective(im, chosen, scheme, custom.filter(|c| self.usable(im, c, scheme) || !self.alike(im))) {
            k if self.alike(im) && k != ImKeyboard::Custom => ImKeyboard::Full,
            k => k,
        }
    }

    pub fn customs<'a>(&self, im: &str, scheme: &str, all: &'a [CustomChoice]) -> Vec<&'a CustomChoice> {
        all.iter().filter(|c| self.usable(im, c, scheme)).collect()
    }

    /// Whether there is anything to choose.
    pub fn offers(&self, im: &str, scheme: &str, all: &[CustomChoice]) -> bool {
        !self.choices(im, scheme).is_empty() || !self.customs(im, scheme, all).is_empty()
    }
}

/// The layout of [customs] with the groups that what is filed under [kind] was typed on, by name; None where none has
/// them now, or [kind] is of no keyboard of several letters.
pub fn typed_on<'c>(kind: &str, customs: &'c OMap<String, CustomChoice>) -> Option<&'c str> {
    let tag = kinds::keys_tag(&u16s(kind))?;
    let of = |c: &CustomChoice| {
        let groups: Vec<&str> = c.groups.iter().map(String::as_str).collect();
        !groups.is_empty() && u16s(&NineKeyLetters::custom(&groups).tag()) == tag
    };
    customs.iter().map(|(_, c)| c).find(|c| of(c)).map(|c| c.name.as_str())
}

pub const TABLE: &str = "table";

/// Where the tables choose alike.
pub const SLOTS: [&str; 4] = [im::PINYIN, im::SHUANGPIN, im::ENGLISH, TABLE];

/// Where each table chooses for itself.
pub const EACH: [&str; 8] =
    [im::PINYIN, im::SHUANGPIN, im::ENGLISH, im::WUBI, im::CANGJIE, im::ZIRANMA, im::ERBI, im::WUBI_PINYIN];

const LETTERS: &str = "letters";
const NINE: &str = "nine";
const GROUPED: &str = "grouped";
const ZHUYIN: &str = "zhuyin";
const ZHUYIN_NINE: &str = "zhuyin-nine";
const LUAN17: &str = "luan17";
const OWN_17: &str = "LUAN17";

pub fn slot(im: &str) -> &str {
    if im::is_table(im) { TABLE } else { im }
}

/// The tables choose alike; the first stands for them, as a layout with its keys missing types none of them.
pub fn im_of(slot: &str) -> &str {
    if slot == TABLE { im::TABLES[0] } else { slot }
}

pub(crate) fn types_semicolon(scheme: &str) -> bool {
    ShuangpinScheme::named(scheme).is_some_and(|s| s.types(u16::from(b';')))
}

/// Every table's the same. None for 双拼 under a scheme with a keyboard of its own. 双拼's 14 keys not under a scheme that types
/// `;` (微软: ing), which no key of theirs has; its nine keys not where `;` starts a syllable, for their 1 key parts them.
pub fn choices(im: &str, scheme: &str) -> &'static [ImKeyboard] {
    use ImKeyboard::{Full, Keys14, Keys18, NineKeys, ZhuyinFull, ZhuyinNine};
    match im {
        // pinyin typed in zhuyin too: two keyboards of its own
        im::PINYIN => &[Full, Keys18, Keys14, NineKeys, ZhuyinNine, ZhuyinFull],
        im::SHUANGPIN if own_keyboard(scheme) => &[],
        im::SHUANGPIN if has_14(scheme) => &[Full, Keys18, Keys14, NineKeys],
        im::SHUANGPIN if !has_nine(scheme) => &[Full, Keys18],
        im::SHUANGPIN => &[Full, Keys18, NineKeys],
        im::ENGLISH => &[Full, NineKeys],
        _ if im::is_table(im) => &[Full, Keys18, Keys14, NineKeys],
        _ => &[],
    }
}

pub fn has_14(scheme: &str) -> bool {
    !types_semicolon(scheme)
}

fn has_nine(scheme: &str) -> bool {
    !ShuangpinScheme::named(scheme).is_some_and(|s| s.types_initial(';'))
}

/// 乱序17's keys are its own 17, no grouping of the 26: no other keyboard is offered under it, only a user's layout made
/// from it.
pub fn own_keyboard(scheme: &str) -> bool {
    scheme == OWN_17
}

// 双拼 under 乱序17, which offers nothing to judge another layout by
fn unjudged(slot: &str, scheme: &str) -> bool {
    slot == im::SHUANGPIN && own_keyboard(scheme)
}

/// The keys of the table `im` a layout a table could be typed on lacks, for 用在… to say; empty where it has them or is no
/// such layout.
pub fn table_lacks(im: &str, layout: &CustomChoice) -> String {
    let judged = layout.drawn && table_keys::FAMILIES.contains(&layout.family.as_str());
    if judged { table_keys::missing(im, &layout.table_keys) } else { String::new() }
}

/// Whether `im` may be typed on a user's layout: a table on `letters`, `grouped` and `nine` if it has that table's code
/// keys, and the others `letters` by all; `nine` by pinyin, 双拼, English; `grouped` by pinyin, and 双拼 if every key its scheme
/// types is on it; the two 注音 ones by pinyin; 乱序17's by 双拼 under 乱序17, which takes no other.
pub fn usable(im: &str, layout: &CustomChoice, scheme: &str) -> bool {
    if !layout.drawn || unjudged(im, scheme) {
        return layout.drawn && layout.family == LUAN17;
    }
    if im::is_table(im) {
        return table_keys::FAMILIES.contains(&layout.family.as_str()) && table_lacks(im, layout).is_empty();
    }
    let typed = [im::PINYIN, im::SHUANGPIN, im::ENGLISH].contains(&im);
    match layout.family.as_str() {
        LETTERS => typed,
        NINE => typed && (im != im::SHUANGPIN || has_nine(scheme)),
        GROUPED | ZHUYIN | ZHUYIN_NINE if im == im::PINYIN => true,
        GROUPED if im == im::SHUANGPIN => letters_of(layout).is_some_and(|l| l.types_all(types_semicolon(scheme))),
        _ => false,
    }
}

// a grouped layout's, None where its groups make no keyboard
fn letters_of(layout: &CustomChoice) -> Option<NineKeyLetters> {
    let groups: Vec<&str> = layout.groups.iter().map(String::as_str).collect();
    (layout.family == GROUPED && NineKeyLetters::fits(&groups)).then(|| NineKeyLetters::custom(&groups))
}

/// The built-in keyboard the engine reads a grouped layout as, None for groups of its own.
pub fn grouped_as(layout: &CustomChoice) -> Option<ImKeyboard> {
    let letters = letters_of(layout)?;
    if letters == *NineKeyLetters::g14() {
        Some(ImKeyboard::Keys14)
    } else {
        (letters == *NineKeyLetters::g18()).then_some(ImKeyboard::Keys18)
    }
}

/// What is drawn in a layout's place where it cannot be, or once deleted; full for none.
pub fn base_of(layout: Option<&CustomChoice>) -> ImKeyboard {
    match layout.and_then(|l| l.based_on.as_deref()) {
        Some("k18") => ImKeyboard::Keys18,
        Some("k14") => ImKeyboard::Keys14,
        Some("nine") => ImKeyboard::NineKeys,
        Some("zhuyin") => ImKeyboard::ZhuyinFull,
        Some("zhuyin-nine") => ImKeyboard::ZhuyinNine,
        _ => ImKeyboard::Full,
    }
}

/// The keyboard `im` is typed on: an unoffered choice falls to the nearest (the 14 keys under 微软 to the 18); a user's
/// layout if [usable], else its base where `im` has it, else full (the setting left as it is).
pub fn effective(im: &str, chosen: ImKeyboard, scheme: &str, custom: Option<&CustomChoice>) -> ImKeyboard {
    let chosen = match chosen {
        ImKeyboard::Custom if custom.is_some_and(|c| usable(im, c, scheme)) => return chosen,
        ImKeyboard::Custom => base_of(custom),
        _ => chosen,
    };
    let offered = choices(im, scheme);
    if offered.contains(&chosen) {
        chosen
    } else if chosen == ImKeyboard::Keys14 && offered.contains(&ImKeyboard::Keys18) {
        ImKeyboard::Keys18
    } else {
        ImKeyboard::Full
    }
}

/// What to store once `scheme` no longer offers `chosen` (so it stays after switching back), None while it does.
pub fn fallback(im: &str, chosen: ImKeyboard, scheme: &str, custom: Option<&CustomChoice>) -> Option<ImKeyboard> {
    // a table's layout lacking its keys now waits to have them again
    if im::is_table(im) {
        return None;
    }
    // 乱序17's waits for 乱序17, as another waits under it
    if chosen == ImKeyboard::Custom && !custom.is_some_and(|c| c.drawn && c.family != LUAN17) {
        return None;
    }
    Some(effective(im, chosen, scheme, custom)).filter(|k| *k != chosen && !choices(im, scheme).is_empty())
}

/// Each slot that chose layout `id`, once it is deleted: its base where the input method has it, else full.
pub fn after_delete(
    chosen: &Chosen,
    id: &str,
    layout: Option<&CustomChoice>,
    scheme: &str,
) -> Vec<(&'static str, ImKeyboard)> {
    let base = base_of(layout);
    // unjudged: the base as it is, judged by the scheme back
    let back = |slot| if unjudged(slot, scheme) { base } else { chosen.effective(im_of(slot), base, scheme, None) };
    used_by(chosen, id).into_iter().map(|slot| (slot, back(slot))).collect()
}

/// Each slot that chose layout `id` and cannot type on `layout` replacing it (a letter fewer, say): back as after a
/// delete.
pub fn after_replace(
    chosen: &Chosen,
    id: &str,
    layout: &CustomChoice,
    scheme: &str,
) -> Vec<(&'static str, ImKeyboard)> {
    let mut back = after_delete(chosen, id, Some(layout), scheme);
    // 乱序17's under another scheme waits for 乱序17
    let waits = |slot: &str| slot == im::SHUANGPIN && layout.drawn && layout.family == LUAN17;
    back.retain(|(slot, _)| !unjudged(slot, scheme) && !waits(slot) && !chosen.usable(im_of(slot), layout, scheme));
    back
}

/// 用在：… under its card.
pub fn used_by(chosen: &Chosen, id: &str) -> Vec<&'static str> {
    chosen.slots().iter().copied().filter(|s| chosen.layout_of(im_of(s)) == Some(id)).collect()
}

/// Each once in [Chosen::slots]' order: those 按键字符和快捷键 has a tab for.
pub fn in_use<'a>(chosen: &'a Chosen, scheme: &str) -> Vec<&'a CustomChoice> {
    let mut out: Vec<&CustomChoice> = Vec::new();
    for custom in chosen.slots().iter().filter_map(|s| shown(im_of(s), chosen, scheme, false).custom) {
        if out.iter().all(|c| c.id != custom.id) {
            out.push(custom);
        }
    }
    out
}

/// 用在… of its card, and the question after its import, where the tables choose alike.
pub fn usable_by(layout: &CustomChoice, scheme: &str) -> Vec<&'static str> {
    SLOTS.into_iter().filter(|s| Chosen::default().usable(im_of(s), layout, scheme)).collect()
}

/// `on`: it; else, where it was its keyboard, as [after_delete]; None to leave as it is.
pub fn ticked(chosen: &Chosen, slot: &str, layout: &CustomChoice, on: bool, scheme: &str) -> Option<ImKeyboard> {
    let im = im_of(slot);
    if on {
        return Some(ImKeyboard::Custom);
    }
    (chosen.layout_of(im) == Some(&layout.id)).then(|| chosen.effective(im, base_of(Some(layout)), scheme, None))
}

/// What an input method's keys were typed on, for retyping.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedWith {
    pub layout: Layout,
    /// 双拼's.
    pub scheme: Option<String>,
    /// Only a grouped layout's of its own groups (others type the built-in codes).
    pub groups: Option<Vec<String>>,
}

/// What was typed is typed again on the same alone (清除's 恢复): another's keys mean other keys or syllables.
pub fn typed_with(im: &str, chosen: &Chosen, scheme: &str) -> TypedWith {
    let shown = shown(im, chosen, scheme, false);
    let own = shown.custom.filter(|c| c.family == GROUPED && grouped_as(c).is_none());
    TypedWith {
        layout: shown.layout,
        scheme: (im == im::SHUANGPIN).then(|| scheme.into()),
        groups: own.map(|c| c.groups.clone()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown<'a> {
    /// The built-in one it is typed as.
    pub layout: Layout,
    /// The user's drawn in its place.
    pub custom: Option<&'a CustomChoice>,
}

/// A user's layout drawn where `im` chose one and may type on it; in a `password` field English's nine keys fall to
/// full, the app's.
pub fn shown<'a>(im: &str, chosen: &'a Chosen, scheme: &str, password: bool) -> Shown<'a> {
    if unjudged(im, scheme) {
        let custom = chosen.custom_of(im).filter(|c| usable(im, c, scheme));
        return Shown { layout: Layout::Shuangpin17, custom };
    }
    let custom = chosen.custom_of(im);
    let keyboard = chosen.effective(im, chosen.of(im), scheme, custom);
    let Some(custom) = custom.filter(|_| keyboard == ImKeyboard::Custom) else {
        return Shown { layout: built_in(im, keyboard, password), custom: None };
    };
    let layout = built_in(im, typed_as(custom), password);
    Shown { layout, custom: Some(custom).filter(|c| layout != Layout::Text || c.family == LETTERS) }
}

/// The app's keyboard a user's layout is typed as; one of its own groups as the 14 keys.
pub fn typed_as(custom: &CustomChoice) -> ImKeyboard {
    match custom.family.as_str() {
        LETTERS => ImKeyboard::Full,
        NINE => ImKeyboard::NineKeys,
        ZHUYIN => ImKeyboard::ZhuyinFull,
        ZHUYIN_NINE => ImKeyboard::ZhuyinNine,
        // its keys send the full keyboard's letters
        LUAN17 => ImKeyboard::Full,
        _ => grouped_as(custom).unwrap_or(ImKeyboard::Keys14),
    }
}

fn built_in(im: &str, keyboard: ImKeyboard, password: bool) -> Layout {
    match (im, keyboard) {
        (im::PINYIN, ImKeyboard::Keys18) => Layout::Pinyin18,
        (im::PINYIN, ImKeyboard::Keys14) => Layout::Pinyin14,
        (im::PINYIN, ImKeyboard::NineKeys) => Layout::PinyinNine,
        (im::PINYIN, ImKeyboard::ZhuyinNine) => Layout::ZhuyinNine,
        (im::PINYIN, ImKeyboard::ZhuyinFull) => Layout::ZhuyinFull,
        (im::SHUANGPIN, ImKeyboard::Keys18) => Layout::Shuangpin18,
        (im::SHUANGPIN, ImKeyboard::Keys14) => Layout::Shuangpin14,
        (im::SHUANGPIN, ImKeyboard::NineKeys) => Layout::ShuangpinNine,
        (im::ENGLISH, ImKeyboard::NineKeys) if !password => Layout::EnglishNine,
        (im::STROKE, _) => Layout::Stroke,
        (_, ImKeyboard::Keys18) if im::is_table(im) => Layout::Table18,
        (_, ImKeyboard::Keys14) if im::is_table(im) => Layout::Table14,
        (_, ImKeyboard::NineKeys) if im::is_table(im) => Layout::TableNine,
        _ => Layout::Text,
    }
}

/// Only where English suggests at all: setting on, not a `code` field ([is_code](crate::english_field::is_code)), where
/// the host leaves the keys as they are and a nine-key code types nothing.
pub fn spells_words(predictive: bool, suggests: bool, code: bool) -> bool {
    predictive && suggests && !code
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("QU-342")
    #[test]
    fn quick_input_is_typed_on_letters() {
        let to_letters = [Layout::ZhuyinNine, Layout::ZhuyinFull, Layout::Stroke, Layout::Shuangpin17];
        for l in Layout::ALL {
            let shown = if to_letters.contains(&l) { Layout::Text } else { l };
            assert_eq!(l.in_quick_input(), shown, "{l:?}");
        }
    }

    #[test]
    fn what_was_typed_on_a_layouts_own_groups_goes_by_its_name_while_it_has_them() {
        let layout = |id: &str, groups: &[&str]| CustomChoice {
            id: id.into(),
            name: format!("我的{id}"),
            family: "grouped".into(),
            based_on: None,
            groups: groups.iter().map(|g| (*g).to_string()).collect(),
            drawn: true,
            table_keys: String::new(),
            stamp: String::new(),
            pads: Vec::new(),
        };
        let customs = vec![("a".to_string(), layout("a", &[])), ("b".into(), layout("b", &["ab cd", "ef"]))];
        assert_eq!(typed_on("tb:engine-wubi:abcd,ef", &customs), Some("我的b"));
        assert_eq!(typed_on("spk:Xiaohe:abcd,ef", &customs), Some("我的b"));
        assert_eq!(typed_on("tb:engine-wubi:abcd,efg", &customs), None);
        assert_eq!(typed_on("tb:engine-wubi", &customs), None);
    }
}
