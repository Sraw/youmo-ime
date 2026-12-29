// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A 双拼 scheme of the user's own through the engines: typed as the app's own are, its order learned under its id.

use crate::small::*;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::pinyin::own_schemes::{DIR, OwnSchemes, Place, file_name};
use youmo_engine::pinyin::scheme_file::{self, SchemeKeys, ready_made};
use youmo_engine::platform::UserFiles;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::im::SHUANGPIN;
use youmo_engine::runtime::keyboard::{CUSTOM_BLOCK, G14_FIRST, SHUANGPIN_14, SHUANGPIN_OWN};
use youmo_engine::runtime::settings::{EngineSettings, SCHEMES};
use youmo_engine::text::u16s;

fn body(name: &str) -> String {
    let text = SchemeKeys::built_in(name).unwrap().write("我的", "own-00000000");
    text.lines().filter(|l| !l.starts_with("编号")).map(|l| format!("{l}\n")).collect()
}

fn import(files: &dyn UserFiles, text: &str) -> String {
    OwnSchemes::new(files).keep(&scheme_file::read(text.as_bytes()).unwrap(), "", Place::New).unwrap()
}

fn edit(files: &dyn UserFiles, id: &str, from: &str, to: &str) {
    let own = OwnSchemes::new(files);
    let text = own.text(id).unwrap();
    assert!(text.contains(from), "{text}");
    own.keep(&scheme_file::read(text.replace(from, to).as_bytes()).unwrap(), "", Place::Over(id)).unwrap();
}

fn chosen(scheme: &str) -> EngineSettings {
    EngineSettings { shuangpin: scheme.into(), ..EngineSettings::default() }
}

fn grouped_codes(keyboard: &str, keys: &str) -> Vec<i32> {
    match keyboard {
        "26" => keys.encode_utf16().map(i32::from).collect(),
        "18" => codes(NineKeyLetters::g18(), keys),
        "nine" => codes(NineKeyLetters::nine_sp(), keys),
        "14" => codes(NineKeyLetters::g14(), keys).iter().map(|c| c - G14_FIRST + SHUANGPIN_14.0).collect(),
        _ => codes(&NineKeyLetters::custom(&OWN), keys).iter().map(|c| c - CUSTOM_BLOCK.0 + SHUANGPIN_OWN.0).collect(),
    }
}

const OWN: [&str; 9] = ["qwe", "rt", "yuiop", "asd", "fgh", "jkl", "zxc", "vb", "nm"];

// @Uat("SP-113")
#[test]
fn an_imported_copy_types_as_the_apps_own_on_every_keyboard() {
    for (libime, name) in SCHEMES {
        let disk = Disk::new();
        let id = import(&*disk.files(), &body(name));
        let mut w = World::of(pinyin()).on(disk.files());
        let texts = [["ni", "hao", "ni", "hao"], ["jue", "se", "ni", "hao"]];
        let typed = |e: &mut Engines<'_>| {
            let scheme = e.settings().scheme();
            let mut out = Vec::new();
            for keyboard in ["26", "18", "14", "nine", "own"] {
                if !fits(keyboard, scheme.types(b';'.into())) || libime == "Luan17" && keyboard != "26" {
                    continue;
                }
                for text in texts {
                    let id = |s: &&str| youmo_engine::pinyin::syllables().id(s);
                    let keys: String = text.iter().map(|s| scheme.encode(id(s)).unwrap()).collect();
                    e.reset(SHUANGPIN);
                    for c in grouped_codes(keyboard, &keys) {
                        let s = e.codes(SHUANGPIN, &[c]);
                        out.push((keyboard, text_of(&s.preedit), listed(&s), s.handled, s.commit.clone()));
                    }
                }
            }
            out
        };
        w.settings = EngineSettings { own_keys: Some(OWN.map(String::from).to_vec()), ..chosen(libime) };
        let apps = w.run(typed);
        w.settings.shuangpin = id;
        let own = w.run(|e| {
            assert!(!e.settings().scheme().is_luan17());
            typed(e)
        });
        if libime != "Luan17" {
            assert_eq!(apps, own, "{name}");
        }
        assert!(apps.iter().any(|a| a.2.iter().any(|c| c.starts_with("你好"))), "{name}");
    }
}

fn fits(keyboard: &str, semicolon: bool) -> bool {
    !semicolon || !["14", "own"].contains(&keyboard)
}

fn text_of(t: &[u16]) -> String {
    text(t)
}

// @Uat("SP-119")
#[test]
fn its_order_is_its_own_and_outlives_an_edit_and_a_delete() {
    let disk = Disk::new();
    let files = disk.files();
    let id = import(&*files, &body("XIAOHE"));
    let mut w = World::of(pinyin()).on(disk.files());
    w.settings = chosen(&id);
    w.run(|e| {
        assert_eq!(e.afresh(SHUANGPIN, "ni")[0], "你");
        for _ in 0..3 {
            e.reset(SHUANGPIN);
            e.keys(SHUANGPIN, "ni");
            e.pick(SHUANGPIN, "拟");
        }
        assert_eq!(e.afresh(SHUANGPIN, "ni")[0], "拟");
    });
    let kinds = format!("{:?}", disk.records());
    assert!(kinds.contains(&format!("{:?}", u16s(&format!("sp:{id}")))), "{id}");
    w.settings = chosen("Xiaohe");
    assert_eq!(w.run(|e| e.afresh(SHUANGPIN, "ni"))[0], "你", "the app's 小鹤 learned nothing of it");
    // hao moved: what ni learned is as it was
    edit(&*files, &id, "ao=C", "ao=B");
    w.settings = chosen(&id);
    w.run(|e| {
        assert_eq!(e.afresh(SHUANGPIN, "ni")[0], "拟");
        assert_eq!(e.afresh(SHUANGPIN, "hb")[0], "好");
    });
    OwnSchemes::new(&*files).delete(&id).unwrap();
    w.run(|e| {
        assert_eq!(e.settings().shuangpin, "Xiaohe");
        assert_eq!(e.afresh(SHUANGPIN, "ni")[0], "你");
    });
    let again = import(&*files, &body("XIAOHE"));
    assert_eq!(again, id);
    assert_eq!(w.run(|e| e.afresh(SHUANGPIN, "ni"))[0], "拟");
}

#[test]
fn a_key_moved_by_the_settings_app_is_typed_from_the_next_input() {
    let disk = Disk::new();
    let files = disk.files();
    let id = import(&*files, &body("XIAOHE"));
    let mut w = World::of(pinyin()).on(disk.files());
    w.put(youmo_engine::runtime::assets::files::CHAIZI_DATA, "haohao\t好\n".into());
    w.settings = chosen(&id);
    let file = disk.dir.join(DIR).join(file_name(&id));
    w.run(|e| {
        let in_18 = |e: &mut Engines<'_>, keys| {
            e.reset(SHUANGPIN);
            e.codes(SHUANGPIN, &grouped_codes("18", keys)).candidates.first().map(|c| text(c)).unwrap_or_default()
        };
        assert_eq!((e.afresh(SHUANGPIN, "hc")[0].as_str(), in_18(e, "hc").as_str()), ("好", "好"));
        assert_eq!(e.afresh(SHUANGPIN, "Uhchc")[0], "好");
        edit(&*files, &id, "ao=C", "ao=B");
        e.reset(SHUANGPIN);
        assert_eq!((e.afresh(SHUANGPIN, "hb")[0].as_str(), in_18(e, "hb").as_str()), ("好", "好"));
        assert_eq!(e.afresh(SHUANGPIN, "Uhbhb")[0], "好", "the parts' table too");
        // the file broken, then gone: 小鹤 stands in, and gives way once it reads
        for bad in [Some("junk"), None] {
            match bad {
                Some(b) => std::fs::write(&file, b).unwrap(),
                None => std::fs::remove_file(&file).unwrap(),
            }
            e.reset(SHUANGPIN);
            assert_eq!(e.settings().shuangpin, "Xiaohe");
            assert_eq!(e.afresh(SHUANGPIN, "hc")[0], "好");
        }
        assert_eq!(import(&*files, &body("XIAOHE")), id);
        e.reset(SHUANGPIN);
        assert_eq!(e.settings().shuangpin, id);
    });
}

// @Uat("SP-116")
#[test]
fn a_semicolon_scheme_and_the_ready_made_types_on_the_keys_it_has() {
    let disk = Disk::new();
    let id = import(&*disk.files(), &body("XIAOHE").replace("zh=V", "zh=;"));
    let mut w = World::of(pinyin().word("中", -2.0, "zhong")).on(disk.files());
    w.settings = chosen(&id);
    w.run(|e| {
        assert_eq!(e.afresh(SHUANGPIN, ";s")[0], "中", "a syllable's first key");
        e.reset(SHUANGPIN);
        assert_eq!(listed(&e.codes(SHUANGPIN, &grouped_codes("18", ";s")))[0], "中");
    });
    for (ready, name) in ready_made() {
        w.settings = chosen(ready);
        w.run(|e| {
            let scheme = e.settings().scheme();
            let code = |s| scheme.encode(youmo_engine::pinyin::syllables().id(s)).unwrap();
            let keys = code("zhong") + &code("hao");
            assert_eq!(e.afresh(SHUANGPIN, &keys)[0], "中好", "{name}");
        });
    }
}
