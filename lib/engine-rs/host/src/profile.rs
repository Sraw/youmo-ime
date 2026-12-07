// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Profile`: fcitx's `profile` file, the input method groups, read and written as fcitx's `InputMethodManager`
//! does.

use crate::handwriting_retire;
use crate::im_group::{ImGroup, KEYBOARD_US};
use crate::ini::{self, ConfigTree};
use std::collections::HashMap;
use youmo_engine::runtime::im;

const GROUPS: &str = "Groups";
const ITEMS: &str = "Items";
const NAME: &str = "Name";
const LAYOUT: &str = "Layout";
const DEFAULT_LAYOUT: &str = "Default Layout";
const DEFAULT_IM: &str = "DefaultIM";
const GROUP_ORDER: &str = "GroupOrder";

/// `Profile.DEFAULT_LAYOUT_US`: `native-lib`'s layout for every group it makes, and fcitx's default group's.
pub const DEFAULT_LAYOUT_US: &str = "us";

// InputMethodCatalog.UPSTREAM: libime's names for the tables, as upstream Fcitx5's backups have them
const UPSTREAM: [(&str, &str); 7] = [
    ("pinyin", im::PINYIN),
    ("shuangpin", im::SHUANGPIN),
    ("wbx", im::WUBI),
    ("cangjie", im::CANGJIE),
    ("zrm", im::ZIRANMA),
    ("erbi", im::ERBI),
    ("wbpy", im::WUBI_PINYIN),
];

/// `InputMethodCatalog.fromUpstream`: upstream Fcitx5's name for an input method this replaces as its own.
pub fn from_upstream(name: &str) -> &str {
    UPSTREAM.iter().find(|(n, _)| *n == name).map_or(name, |(_, ours)| ours)
}

/// `Profile.Item`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub layout: String,
}

/// `Profile.Group`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: String,
    pub default_layout: String,
    pub default_input_method: String,
    pub items: Vec<Item>,
}

/// `Profile.Retired`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retired {
    pub profile: Profile,
    pub changed: bool,
    pub moved: bool,
}

/// `Profile`: the groups, and their order, the first the current one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub groups: Vec<Group>,
    pub order: Vec<String>,
}

fn items_of(names: &[String], layouts: &[Item]) -> Vec<Item> {
    let layout = |n: &str| layouts.iter().find(|i| i.name == n).map_or("", |i| i.layout.as_str()).to_string();
    names.iter().map(|n| Item { name: n.clone(), layout: layout(n) }).collect()
}

impl Profile {
    /// `current`.
    pub fn current(&self) -> &Group {
        self.groups.iter().find(|g| g.name == self.order[0]).expect("the order names a group")
    }

    /// `currentGroup`.
    pub fn current_group(&self) -> ImGroup {
        let c = self.current();
        ImGroup::of(&c.name, c.items.iter().map(|i| i.name.clone()).collect(), &c.default_input_method)
    }

    /// `with`, as fcitx's `setGroup` keeps a group: its items' layouts, by name; its default layout.
    pub fn with(&self, group: &ImGroup) -> Profile {
        let old = self.current();
        let updated = Group {
            name: old.name.clone(),
            default_layout: old.default_layout.clone(),
            default_input_method: group.default_input_method.clone(),
            items: items_of(&group.input_methods, &old.items),
        };
        let groups = self.groups.iter().map(|g| if g.name == old.name { updated.clone() } else { g.clone() }).collect();
        Profile { groups, order: self.order.clone() }
    }

    /// `retireHandwriting`: 0.6.0's handwriting gone from every group, pinyin first where it was first; [load] must
    /// keep [handwriting_retire::OLD] for this to see it.
    pub fn retire_handwriting(&self) -> Retired {
        let mut changed = false;
        let mut moved = false;
        let groups = self
            .groups
            .iter()
            .map(|group| {
                let names: Vec<String> = group.items.iter().map(|i| i.name.clone()).collect();
                let Some(out) = handwriting_retire::group(&names, &group.default_input_method) else {
                    return group.clone();
                };
                changed = true;
                moved = moved || out.moved;
                Group {
                    default_input_method: out.default_im,
                    items: items_of(&out.items, &group.items),
                    ..group.clone()
                }
            })
            .collect();
        Retired { profile: Profile { groups, order: self.order.clone() }, changed, moved }
    }

    /// `text`, `writeAsIni`: a value equal to its default ("" for all) is implicit, written as a comment
    /// (`# Layout=`); descriptions left out.
    pub fn text(&self) -> String {
        fn put(node: &mut ConfigTree, key: &str, value: &str) {
            let n = node.at(key);
            n.value = value.to_string();
            n.implicit = value.is_empty();
        }
        let mut tree = ConfigTree::new();
        for (g, name) in self.order.iter().enumerate() {
            let group = self.groups.iter().find(|x| &x.name == name).expect("the order names a group");
            let node = tree.at(&format!("{GROUPS}/{g}"));
            put(node, NAME, &group.name);
            put(node, DEFAULT_LAYOUT, &group.default_layout);
            put(node, DEFAULT_IM, &group.default_input_method);
            for (i, item) in group.items.iter().enumerate() {
                let it = node.at(&format!("{ITEMS}/{i}"));
                put(it, NAME, &item.name);
                put(it, LAYOUT, &item.layout);
            }
        }
        let group_order = tree.at(GROUP_ORDER);
        for (i, name) in self.order.iter().enumerate() {
            put(group_order, &i.to_string(), name);
        }
        ini::write(&tree)
    }

    /// `Profile.load`, `loadConfig`: invalid groups and unavailable items dropped, empty groups removed; no valid
    /// group: [default_name] holding `keyboard-us`.
    pub fn load(text: Option<&str>, available: &[String], default_name: &str) -> Profile {
        let values: HashMap<String, String> = text.map(read).unwrap_or_default().into_iter().collect();
        let value = |path: &str| values.get(path).map_or("", String::as_str);
        // a LinkedHashMap's order: put over a name keeps its place, one removed and put again goes last
        let mut groups: Vec<Group> = Vec::new();
        for g in indexes(&values, GROUPS) {
            let path = format!("{GROUPS}/{g}");
            let name = value(&format!("{path}/{NAME}"));
            let layout = value(&format!("{path}/{DEFAULT_LAYOUT}"));
            if name.is_empty() || layout.is_empty() {
                continue;
            }
            let read: Vec<(Item, bool)> = indexes(&values, &format!("{path}/{ITEMS}"))
                .into_iter()
                .map(|i| {
                    let im = value(&format!("{path}/{ITEMS}/{i}/{NAME}"));
                    let ours = from_upstream(im);
                    let item =
                        Item { name: ours.to_string(), layout: value(&format!("{path}/{ITEMS}/{i}/{LAYOUT}")).into() };
                    (item, ours != im)
                })
                .collect();
            // a second group of the name is the first's: `groups_.emplace` keeps the first, the second's items
            // appended, its layout and default over
            let at = groups.iter().position(|x| x.name == name);
            let mut merged: Vec<Item> = at.map(|i| groups[i].items.clone()).unwrap_or_default();
            // upstream's name beside the engine's own (a list half moved over), either first: listed once
            let renamed: Vec<&str> = read.iter().filter(|(_, r)| *r).map(|(i, _)| i.name.as_str()).collect();
            for (item, _) in &read {
                let listed = renamed.contains(&item.name.as_str()) && merged.iter().any(|m| m.name == item.name);
                if available.contains(&item.name) && !listed {
                    merged.push(item.clone());
                }
            }
            if merged.is_empty() {
                if let Some(i) = at {
                    groups.remove(i);
                }
                continue;
            }
            let names: Vec<String> = merged.iter().map(|i| i.name.clone()).collect();
            let default =
                ImGroup::of(name, names, from_upstream(value(&format!("{path}/{DEFAULT_IM}")))).default_input_method;
            let group = Group {
                name: name.to_string(),
                default_layout: layout.to_string(),
                default_input_method: default,
                items: merged,
            };
            match at {
                Some(i) => groups[i] = group,
                None => groups.push(group),
            }
        }
        if groups.is_empty() {
            return Profile::default(default_name);
        }
        let mut order: Vec<String> = Vec::new();
        for i in indexes(&values, GROUP_ORDER) {
            if let Some(n) = values.get(&format!("{GROUP_ORDER}/{i}"))
                && groups.iter().any(|g| &g.name == n)
                && !order.contains(n)
            {
                order.push(n.clone());
            }
        }
        for g in &groups {
            if !order.contains(&g.name) {
                order.push(g.name.clone());
            }
        }
        Profile { groups, order }
    }

    /// `Profile.default`, `buildDefaultGroup`.
    pub fn default(name: &str) -> Profile {
        let group = Group {
            name: name.to_string(),
            default_layout: DEFAULT_LAYOUT_US.to_string(),
            default_input_method: String::new(),
            items: vec![Item { name: KEYBOARD_US.to_string(), layout: String::new() }],
        };
        Profile { groups: vec![group], order: vec![name.to_string()] }
    }
}

// a vector option's items, `0`, `1`, … till the first missing
fn indexes(values: &HashMap<String, String>, path: &str) -> Vec<usize> {
    (0..)
        .take_while(|i| {
            let at = format!("{path}/{i}");
            let under = format!("{at}/");
            values.keys().any(|k| k.starts_with(&under) || *k == at)
        })
        .collect()
}

/// `Profile.read`, `readFromIni`: values by path.
pub fn read(text: &str) -> Vec<(String, String)> {
    ini::read(text).leaves()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handwriting_retire::OLD;
    use youmo_engine::runtime::im::{ENGLISH, PINYIN, WUBI};

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    fn available() -> Vec<String> {
        v(&["engine-pinyin", "engine-wubi", "keyboard-us"])
    }

    // as fcitx 5 writes it, descriptions and all
    const FCITX_WRITTEN: &str = "[Groups/0]\n# Group Name\nName=默认\n# Layout\nDefault Layout=us\n\
        # Default Input Method\nDefaultIM=keyboard-us\n\n[Groups/0/Items/0]\n# Name\nName=engine-pinyin\n# Layout\n\
        # Layout=\n\n[Groups/0/Items/1]\n# Name\nName=gone-im\n# Layout\n# Layout=\n\n[Groups/0/Items/2]\n# Name\n\
        Name=keyboard-us\n# Layout\n# Layout=\n\n[GroupOrder]\n0=默认\n\n";

    fn names(p: &Profile, group: &str) -> Vec<String> {
        p.groups.iter().find(|g| g.name == group).unwrap().items.iter().map(|i| i.name.clone()).collect()
    }

    #[test]
    fn fcitxs_file_reads_as_fcitx_reads_it_unknown_items_dropped() {
        let g = Profile::load(Some(FCITX_WRITTEN), &available(), "Default").current_group();
        assert_eq!(g.name, "默认");
        assert_eq!(g.input_methods, v(&["engine-pinyin", "keyboard-us"]));
        assert_eq!(g.default_input_method, "keyboard-us");
    }

    #[test]
    fn upstream_fcitx5s_names_read_as_the_engines_each_listed_once() {
        let upstream = "[Groups/0]\nName=默认\nDefault Layout=us\nDefaultIM=shuangpin\n\
            [Groups/0/Items/0]\nName=keyboard-us\n[Groups/0/Items/1]\nName=pinyin\n[Groups/0/Items/2]\nName=shuangpin\n\
            [Groups/0/Items/3]\nName=engine-pinyin\n[Groups/0/Items/4]\nName=wbx\n";
        let mut avail = available();
        avail.push("engine-shuangpin".into());
        let g = Profile::load(Some(upstream), &avail, "Default").current_group();
        assert_eq!(g.input_methods, v(&["keyboard-us", "engine-pinyin", "engine-shuangpin", "engine-wubi"]));
        assert_eq!(g.default_input_method, "engine-shuangpin");
    }

    #[test]
    fn what_it_writes_reads_back_the_same() {
        let g = ImGroup::of("默认", v(&["engine-wubi", "engine-pinyin", "keyboard-us"]), "engine-pinyin");
        let p = Profile::load(Some(FCITX_WRITTEN), &available(), "Default").with(&g);
        let again = Profile::load(Some(&p.text()), &available(), "Default");
        assert_eq!(again.text(), p.text());
        assert_eq!(again.current_group().input_methods, v(&["engine-wubi", "engine-pinyin", "keyboard-us"]));
        assert_eq!(again.current_group().default_input_method, "engine-pinyin");
    }

    #[test]
    fn no_file_or_no_valid_group_is_the_default_group() {
        assert_eq!(Profile::load(None, &available(), "Default").current_group().input_methods, v(&["keyboard-us"]));
        let bad = "[Groups/0]\nName=x\n[Groups/0/Items/0]\nName=engine-pinyin\n[Groups/1]\nDefault Layout=us\nName=y\n\
            [Groups/1/Items/0]\nName=nope\n";
        assert_eq!(Profile::load(Some(bad), &available(), "D").current_group().name, "D");
    }

    #[test]
    fn the_order_picks_the_current_group_unknown_names_dropped_the_rest_after() {
        let two = "[Groups/0]\nName=a\nDefault Layout=us\n[Groups/0/Items/0]\nName=keyboard-us\n\
            [Groups/1]\nName=b\nDefault Layout=us\n[Groups/1/Items/0]\nName=engine-pinyin\n[GroupOrder]\n0=zz\n1=b\n";
        let p = Profile::load(Some(two), &available(), "D");
        assert_eq!(p.order, v(&["b", "a"]));
        assert_eq!(p.current_group().name, "b");
        // a change to the current group keeps the other
        let changed = p.with(&ImGroup::of("b", v(&["engine-wubi"]), ""));
        assert_eq!(names(&Profile::load(Some(&changed.text()), &available(), "D"), "a"), v(&["keyboard-us"]));
    }

    #[test]
    fn a_second_group_of_the_name_is_the_firsts() {
        let twice = "[Groups/0]\nName=a\nDefault Layout=us\n[Groups/0/Items/0]\nName=keyboard-us\n\
            [Groups/1]\nName=b\nDefault Layout=us\n[Groups/1/Items/0]\nName=engine-wubi\n\
            [Groups/2]\nName=a\nDefault Layout=xx\nDefaultIM=engine-pinyin\n[Groups/2/Items/0]\nName=engine-pinyin\n";
        let p = Profile::load(Some(twice), &available(), "D");
        assert_eq!(p.order, v(&["a", "b"]));
        assert_eq!(names(&p, "a"), v(&["keyboard-us", "engine-pinyin"]));
        assert_eq!(p.current().default_layout, "xx");
        assert_eq!(p.current().default_input_method, "engine-pinyin");
    }

    #[test]
    fn values_are_read_by_fcitxs_rules() {
        let values: HashMap<String, String> =
            read("  [S]  \nKey = v\n#Skip=1\nQ=\"a b\\\"c\"\nBad=\"a\"b\"\n").into_iter().collect();
        assert_eq!(values["S/Key "], " v");
        assert_eq!(values["S/Q"], "a b\"c");
        assert!(!values.contains_key("S/Bad"));
        assert!(!values.contains_key("S/#Skip"));
        // written through IniFile: a value with a space quoted, read back the same
        let written = Profile::default("a b\\c").text();
        assert!(written.contains("Name=\"a b\\\\c\""));
        assert_eq!(Profile::load(Some(&written), &v(&[KEYBOARD_US]), "x").current().name, "a b\\c");
    }

    #[test]
    fn defaults_are_written_as_comments() {
        let text = Profile::default("Default").text();
        assert!(text.contains("# DefaultIM=\n"));
        assert!(text.contains("# Layout=\n"));
        assert!(text.contains("Name=keyboard-us\n"));
    }

    #[test]
    fn a_profile_retires_handwriting_in_every_group_and_reads_back_the_same() {
        let avail = v(&[PINYIN, ENGLISH, WUBI, OLD]);
        let text = format!(
            "[Groups/0]\nName=a\nDefault Layout=us\nDefaultIM={ENGLISH}\n\
            [Groups/0/Items/0]\nName={OLD}\n[Groups/0/Items/1]\nName={ENGLISH}\n\
            [Groups/1]\nName=b\nDefault Layout=us\nDefaultIM={OLD}\n\
            [Groups/1/Items/0]\nName={WUBI}\n[Groups/1/Items/1]\nName={OLD}\n\
            [GroupOrder]\n0=a\n1=b\n"
        );
        let retired = Profile::load(Some(&text), &avail, "D").retire_handwriting();
        assert!(retired.changed);
        assert!(retired.moved);
        assert_eq!(names(&retired.profile, "a"), v(&[PINYIN, ENGLISH]));
        assert_eq!(names(&retired.profile, "b"), v(&[WUBI]));
        assert_eq!(retired.profile.groups.iter().find(|g| g.name == "b").unwrap().default_input_method, WUBI);
        let again = Profile::load(Some(&retired.profile.text()), &avail, "D");
        assert_eq!(again.text(), retired.profile.text());
        assert!(!again.retire_handwriting().changed);
    }
}
