// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! ChineseModules' composition: the commit filters' order, the converter read only once it converts, the toggles a
//! Chinese input method puts up and the files the modules keep. The modules' own cases are chinese_addons.rs.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use youmo_engine::text::u16s;
use youmo_host::ModuleEvent;
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};
use youmo_host::chinese_modules::{ChineseModules, ModuleInputs};
use youmo_host::chttrans::CurrentIm;
use youmo_host::key_router::HostStrings;
use youmo_host::module_configs;
use youmo_host::punctuation::PunctuationProfile;

const IC: i32 = 1;
const PINYIN: CurrentIm = CurrentIm { name: Some("pinyin"), language: Some("zh_CN") };

fn modules(loads: Arc<AtomicUsize>) -> ChineseModules {
    let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n"));
    inputs.converter = Box::new(move || {
        loads.fetch_add(1, Ordering::SeqCst);
        let d = |m: &[(&str, &str)]| m.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
        let data = OpenCcData::write(&[d(&[]), d(&[("发", "發"), ("Ａ", "Ａ")]), d(&[])]).unwrap();
        ChineseConverter::s2tw(&OpenCcData::read(data).unwrap()).ok()
    });
    let mut m = ChineseModules::new(inputs, &HostStrings::english());
    m.activated(IC, true, &mut Vec::new());
    m
}

fn commit(m: &mut ChineseModules, text: &str) -> String {
    String::from_utf16(&m.commit_filter(IC, PINYIN, u16s(text), &mut Vec::new())).unwrap()
}

#[test]
fn full_width_then_traditional_and_the_converter_read_once_it_converts() {
    let loads = Arc::new(AtomicUsize::new(0));
    let mut m = modules(loads.clone());
    assert_eq!("发a", commit(&mut m, "发a"));
    assert_eq!(0, loads.load(Ordering::SeqCst), "not converting: not read");
    let full_width = m.full_width.action_id();
    m.activate(IC, PINYIN, full_width, &mut Vec::new());
    let chttrans = m.chttrans.action_id();
    let mut out = Vec::new();
    m.activate(IC, PINYIN, chttrans, &mut out);
    assert_eq!(
        vec![
            ModuleEvent::SaveChttrans(vec!["pinyin".into()]),
            ModuleEvent::StatusChanged(IC),
            ModuleEvent::PanelChanged(IC)
        ],
        out
    );
    assert_eq!("發ａ", commit(&mut m, "发a"));
    assert_eq!("發", commit(&mut m, "发"));
    assert_eq!(1, loads.load(Ordering::SeqCst));
}

#[test]
fn chinese_puts_the_three_toggles_up_in_activate_order_and_english_none() {
    let mut m = modules(Arc::default());
    let names: Vec<String> = m.entries(IC, PINYIN).into_iter().map(|e| e.name).collect();
    assert_eq!(vec!["chttrans", "punctuation", "fullwidth"], names);
    let mut out = Vec::new();
    m.activated(IC, false, &mut out);
    assert!(m.entries(IC, PINYIN).is_empty());
    assert_eq!(vec![ModuleEvent::StatusChanged(IC)], out);
}

#[test]
fn the_modules_keep_two_files_and_a_context_made_anew_forgets_its_toggles() {
    let mut m = modules(Arc::default());
    let chttrans = m.chttrans.action_id();
    m.activate(IC, PINYIN, chttrans, &mut Vec::new());
    assert_eq!(Some(module_configs::chttrans_text(None, &["pinyin".into()])), m.conf(module_configs::CHTTRANS, None));
    assert!(m.conf(module_configs::PUNCTUATION, None).is_some());
    assert_eq!(None, m.conf("conf/other.conf", None));
    m.forget(IC);
    assert!(m.entries(IC, PINYIN).is_empty());
}

// @Uat("SET-23b")
#[test]
fn a_converter_that_did_not_load_is_read_again_once_the_files_are() {
    let loads = Arc::new(AtomicUsize::new(0));
    let mut inputs = ModuleInputs::new(PunctuationProfile::parse(". 。\n"));
    let counted = loads.clone();
    inputs.converter = Box::new(move || {
        // none the first time, as before HarmonyOS's first unlock
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            return None;
        }
        let d = |m: &[(&str, &str)]| m.iter().map(|(k, v)| (u16s(k), u16s(v))).collect::<Vec<_>>();
        let data = OpenCcData::write(&[d(&[]), d(&[("发", "發")]), d(&[])]).unwrap();
        ChineseConverter::s2tw(&OpenCcData::read(data).unwrap()).ok()
    });
    let mut m = ChineseModules::new(inputs, &HostStrings::english());
    m.activated(IC, true, &mut Vec::new());
    let chttrans = m.chttrans.action_id();
    m.activate(IC, PINYIN, chttrans, &mut Vec::new());
    assert_eq!("发", commit(&mut m, "发"));
    assert_eq!("发", commit(&mut m, "发"));
    assert_eq!(1, loads.load(Ordering::SeqCst), "not read at every key");
    m.retry_converter();
    assert_eq!("發", commit(&mut m, "发"));
    m.retry_converter();
    assert_eq!("發", commit(&mut m, "发"));
    assert_eq!(2, loads.load(Ordering::SeqCst), "one that loaded is kept");
}
