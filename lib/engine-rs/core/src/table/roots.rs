// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::text::{Text, u16s};
use std::collections::HashMap;
use std::sync::OnceLock;

/// A table's roots (字根) per letter key (`table/TableRoots.kt`): their [names] and [all] of them; [in_preedit]: the
/// code shows as roots too (仓颉's one root a key); 五笔's keys hold many, so its code stays letters.
#[derive(Debug, PartialEq)]
pub struct TableRoots {
    pub names: HashMap<u16, Text>,
    pub all: HashMap<u16, Vec<Text>>,
    pub in_preedit: bool,
}

/// `KeyLabels`: what of the roots the keys show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyLabels {
    None,
    Names,
    Roots,
}

impl KeyLabels {
    /// By its Kotlin name.
    pub fn named(name: &str) -> Option<KeyLabels> {
        match name {
            "NONE" => Some(KeyLabels::None),
            "NAMES" => Some(KeyLabels::Names),
            "ROOTS" => Some(KeyLabels::Roots),
            _ => None,
        }
    }
}

// `roots`: "a日 b月" as key to name
fn roots(pairs: &str) -> HashMap<u16, Text> {
    pairs
        .split(' ')
        .map(|p| {
            let u = u16s(p);
            (u[0], u[1..].to_vec())
        })
        .collect()
}

const CANGJIE: &str =
    "a日 b月 c金 d木 e水 f火 g土 h竹 i戈 j十 k大 l中 m一 n弓 o人 p心 q手 r口 s尸 t廿 u山 v女 w田 x難 y卜 z重";

const WUBI86_NAMES: &str =
    "g王 f土 d大 s木 a工 h目 j日 k口 l田 m山 t禾 r白 e月 w人 q金 y言 u立 i水 o火 p之 n已 b子 v女 c又 x纟";

const WUBI86_ALL: [(char, &str); 25] = [
    ('g', "王 龶 戋 五 一"),
    ('f', "土 士 二 干 十 寸 雨"),
    ('d', "大 犬 三 古 石 厂 丆 ナ 镸"),
    ('s', "木 丁 西 覀"),
    ('a', "工 戈 艹 廾 廿 匚 七 弋"),
    ('h', "目 上 止 卜 ⺊ 虍 丨"),
    ('j', "日 曰 早 刂 虫"),
    ('k', "口 川"),
    ('l', "田 甲 囗 四 罒 皿 车 力"),
    ('m', "山 由 贝 冂 几"),
    ('t', "禾 竹 ⺮ 丿 彳 攵 夂"),
    ('r', "白 手 扌 龵 斤"),
    ('e', "月 彡 乃 用 豕 爫"),
    ('w', "人 亻 八 癶"),
    ('q', "金 钅 勹 ⺈ 乂 儿 夕"),
    ('y', "言 讠 文 方 广 亠 丶"),
    ('u', "立 辛 六 门 疒 丬 冫 丷"),
    ('i', "水 氵 氺 小 ⺌"),
    ('o', "火 灬 米"),
    ('p', "之 辶 廴 冖 宀 礻 衤"),
    ('n', "已 巳 己 尸 心 忄 羽 乙"),
    ('b', "子 孑 耳 了 也 卩 阝 凵"),
    ('v', "女 刀 九 臼 彐 巛"),
    ('c', "又 巴 马 厶"),
    ('x', "纟 弓 匕 幺"),
];

const WUBI98_NAMES: &str =
    "g王 f土 d大 s木 a工 h目 j日 k口 l田 m山 t禾 r白 e月 w人 q金 y言 u立 i水 o火 p之 n已 b子 v女 c又 x幺";

const WUBI98_ALL: [(char, &str); 25] = [
    ('g', "王 一 五 夫 龶"),
    ('f', "土 士 干 二 十 寸 甘 雨 未"),
    ('d', "大 犬 戊 三 古 石 厂 丆 ナ 镸"),
    ('s', "木 丁 西 覀"),
    ('a', "工 匚 戈 弋 七 艹 廾 廿"),
    ('h', "目 丨 上 卜 ⺊ 止 虍"),
    ('j', "日 曰 早 刂 虫"),
    ('k', "口 川"),
    ('l', "田 甲 囗 四 罒 皿 车"),
    ('m', "山 由 贝 冂"),
    ('t', "禾 丿 竹 ⺮ 彳 攵 夂"),
    ('r', "白 斤 丘 气 乂 手 扌 龵"),
    ('e', "月 彡 用 力 豸 毛 臼 爫"),
    ('w', "人 亻 八 几 癶"),
    ('q', "金 钅 勹 夕 ⺈ 鸟 儿 犭"),
    ('y', "言 讠 丶 文 方 亠"),
    ('u', "立 辛 六 门 疒 丬 冫 丷 羊 䒑"),
    ('i', "水 氵 氺 小 ⺌"),
    ('o', "火 灬 业 广 米"),
    ('p', "之 辶 廴 冖 宀 礻 衤"),
    ('n', "已 巳 己 乙 尸 心 忄 羽"),
    ('b', "子 孑 了 耳 卩 阝 也 乃 凵 皮"),
    ('v', "女 刀 九 艮 彐 巛"),
    ('c', "又 厶 巴 马"),
    ('x', "幺 弓 匕 母"),
];

impl TableRoots {
    /// `TableRoots.CANGJIE`: roots on the keys and in the preedit (日月, not ab).
    pub fn cangjie() -> &'static TableRoots {
        static ROOTS: OnceLock<TableRoots> = OnceLock::new();
        ROOTS.get_or_init(|| {
            let names = roots(CANGJIE);
            let all = names.iter().map(|(k, v)| (*k, vec![v.clone()])).collect();
            TableRoots { names, all, in_preedit: true }
        })
    }

    /// `TableRoots.WUBI86`: 王码五笔 86's 键名 and roots per key; its code stays letters.
    pub fn wubi86() -> &'static TableRoots {
        static ROOTS: OnceLock<TableRoots> = OnceLock::new();
        ROOTS.get_or_init(|| TableRoots {
            names: roots(WUBI86_NAMES),
            all: WUBI86_ALL.iter().map(|(k, v)| (*k as u16, v.split(' ').map(u16s).collect())).collect(),
            in_preedit: false,
        })
    }

    /// `TableRoots.WUBI98`: 98 五笔's 键名 and 码元 per key, those that are characters the table codes under their key.
    pub fn wubi98() -> &'static TableRoots {
        static ROOTS: OnceLock<TableRoots> = OnceLock::new();
        ROOTS.get_or_init(|| TableRoots {
            names: roots(WUBI98_NAMES),
            all: WUBI98_ALL.iter().map(|(k, v)| (*k as u16, v.split(' ').map(u16s).collect())).collect(),
            in_preedit: false,
        })
    }

    /// `spell`: [code] in roots, one character per letter (so the cursor counts the same), the rest as typed.
    pub fn spell(&self, code: &[u16]) -> Text {
        if !self.in_preedit {
            return code.to_vec();
        }
        code.iter()
            .map(|c| match self.names.get(c) {
                Some(n) if n.len() == 1 => n[0],
                _ => *c,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::factory::table_options;
    use crate::runtime::im;
    use crate::runtime::settings::{EngineSettings, TableSettings};
    use crate::runtime::shelf::table_method;
    use crate::table::TableOptions;

    // @Uat("TBL-80")
    #[test]
    fn wubi98_has_its_own_key_names_and_roots() {
        let roots = TableRoots::wubi98();
        let name = |k: u8| String::from_utf16(&roots.names[&(k as u16)]).unwrap();
        // 86's but for X: 幺, not 纟
        assert_eq!((b'a'..=b'y').map(name).collect::<String>(), "工子又大月土王目水日口田山已火之金白木禾立女人幺言");
        assert_eq!((roots.names.len(), roots.all.len()), (25, 25));
        let of = |k: u8| &roots.all[&(k as u16)];
        assert!((b'a'..=b'y').all(|k| of(k)[0] == roots.names[&(k as u16)]));
        let mut all: Vec<&Text> = roots.all.values().flatten().collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
        // where 98 moved a root: 力 to E, 几 to W, 广 to O, 乃 to B
        for (k, root) in [(b'e', "力"), (b'w', "几"), (b'o', "广"), (b'b', "乃")] {
            assert!(of(k).contains(&u16s(root)), "{root}");
        }
        assert_eq!(TableOptions::wubi98().roots, Some(roots));
        assert_eq!(TableOptions::wubi_pinyin98().roots, Some(roots));
        assert_eq!(
            TableOptions { roots: None, ..TableOptions::wubi98() },
            TableOptions { roots: None, ..TableOptions::wubi() }
        );
    }

    #[test]
    fn wubi86_has_a_name_and_roots_on_each_key_and_no_root_on_two() {
        let roots = TableRoots::wubi86();
        let names: Vec<Text> = (b'a'..=b'y').map(|k| roots.names[&(k as u16)].clone()).collect();
        assert_eq!(names.concat(), u16s("工子又大月土王目水日口田山已火之金白木禾立女人纟言"));
        assert!((b'a'..=b'y').zip(&names).all(|(k, n)| roots.all[&(k as u16)][0] == *n));
        let mut all: Vec<&Text> = roots.all.values().flatten().collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!((all.len(), roots.names.len(), roots.all.len()), (n, 25, 25));
    }

    #[test]
    fn the_key_labels_set_hold_only_where_the_table_has_roots() {
        let labels = |im: &str, set: &str| {
            let method = table_method(im).expect("a table");
            let mut s = EngineSettings::default();
            let own = TableSettings { key_labels: Some(set.into()), ..TableSettings::default() };
            s.tables.insert(method.group.into(), own);
            table_options(method, &s).key_labels
        };
        assert_eq!(labels(im::WUBI, "Roots"), KeyLabels::Roots);
        assert_eq!(labels(im::CANGJIE, "None"), KeyLabels::None);
        assert_eq!(labels(im::WUBI, "Big"), TableOptions::wubi().key_labels);
        assert_eq!(labels(im::ERBI, "Roots"), KeyLabels::None);
    }
}
