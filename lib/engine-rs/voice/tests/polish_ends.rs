// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The marks at a talk's end and where its blocks meet, with the recognizer's own written back.

mod common;

use common::{golden, tags};
use youmo_voice::end::{self, Field, Mode};
use youmo_voice::jtext::{Text, contains};
use youmo_voice::live::VoiceLive;
use youmo_voice::marks::SEAM;
use youmo_voice::polish::{Labels, NoTagger, Tagger, VoicePolishStream, VoicePolishTags};
use youmo_voice::text;

fn t(s: &str) -> Text {
    s.encode_utf16().collect()
}

fn s(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

// the label of each character by it and whether it is the last
struct By<F>(F);

impl<F: FnMut(char, bool) -> (i32, i32)> Tagger for By<F> {
    fn labels(&mut self, w: &[u32]) -> Option<Labels> {
        let (op, after): (Vec<i32>, Vec<i32>) =
            w.iter().enumerate().map(|(i, &c)| (self.0)(char::from_u32(c).unwrap(), i + 1 == w.len())).unzip();
        Some(Labels { num: vec![0; op.len()], op, after })
    }
}

const DEL: i32 = 1;

fn mark(tags: &VoicePolishTags, m: &str) -> i32 {
    tags.afters.iter().position(|a| *a == t(m)).unwrap() as i32
}

fn stream(tags: &VoicePolishTags) -> VoicePolishStream {
    VoicePolishStream::new(tags.clone(), true, false)
}

fn keep(tags: &VoicePolishTags, raw: &str, tagger: &mut dyn Tagger) -> String {
    s(&stream(tags).finish(&t(raw), &[], tagger).unwrap())
}

// @Uat("VO-69")
#[test]
fn a_talk_fun_left_unmarked_ends_with_the_taggers_stop() {
    let tags = tags(&golden());
    let (stop, comma) = (mark(&tags, "。"), mark(&tags, "，"));
    // a stop after every 的 and 啊, a comma after 块
    let mut tagger = By(|c, _| match c {
        '啊' => (DEL, stop),
        '的' => (0, stop),
        '块' => (0, comma),
        _ => (0, 0),
    });
    let long = "需要改正的也就是通顺和标点符号的正确位置大概就应该是最后的整句处理的";
    for (raw, typed) in [
        (long, format!("{long}。").as_str()),
        ("好的啊", "好的。"),
        ("好的？", "好的？"),
        ("第一块", "第一块"),
        ("我说的对，你说的", "我说的对，你说的。"),
    ] {
        assert_eq!(typed, keep(&tags, raw, &mut tagger), "{raw}");
    }
    // a block's end inside the talk is not the talk's end
    let mut live = VoiceLive::new(Some(stream(&tags)));
    live.closed(&t("我们去的"), false, &mut tagger).unwrap();
    live.closed(&t("地方"), false, &mut tagger).unwrap();
    assert_eq!("我们去的地方", s(&live.finished(&mut tagger).unwrap()));
    // the field's end rules come after: a short whole talk drops it by the field, keeps it as said
    let said = t(&keep(&tags, "好的", &mut tagger));
    assert_eq!("好的", s(&end::apply(&said, Field::Other, Mode::Auto, true)));
    assert_eq!("好的。", s(&end::apply(&said, Field::Other, Mode::Keep, true)));
    // English alone ends as English does, after Chinese as Chinese
    let mut at_end = By(|_, last| (0, if last { stop } else { 0 }));
    assert_eq!("see you tomorrow.", keep(&tags, "see you tomorrow", &mut at_end));
    assert_eq!("我用的是iPhone。", keep(&tags, "我用的是iPhone", &mut at_end));
}

// @Uat("VO-70")
#[test]
fn a_seams_taken_out_stop_is_the_taggers_mark_there_and_never_typed() {
    let tags = tags(&golden());
    let (stop, comma) = (mark(&tags, "。"), mark(&tags, "，"));
    let mut tagger = By(|c, _| match c {
        '去' | '行' => (0, comma),
        '步' => (0, stop),
        _ => (0, 0),
    });
    let seam = char::from_u32(u32::from(SEAM)).unwrap();
    for (raw, typed) in [
        (format!("我们去{seam}公园散步。"), "我们去，公园散步。"),
        (format!("你好{seam}我们"), "你好我们"),
        (format!("他说“行”{seam}公园"), "他说“行”，公园"),
    ] {
        assert_eq!(typed, keep(&tags, &raw, &mut tagger));
    }
    let mut live = VoiceLive::new(Some(stream(&tags)));
    live.closed(&t(&format!("我们去{seam}")), false, &mut tagger).unwrap();
    assert!(!contains(&live.heard(&t("公园"), &mut tagger).unwrap().whole, &[SEAM]));
    // no polish: the recognizer's 。 again, as it wrote it
    let raw = t(&format!("我们去{seam}公园。"));
    let mut plain = VoiceLive::new(None);
    plain.closed(&raw, false, &mut NoTagger).unwrap();
    assert_eq!("我们去。公园。", s(&plain.finished(&mut NoTagger).unwrap()));
    assert_eq!("我们去。公园。", s(&plain.raw()));
    assert_eq!("我们去。公园。", s(&text::clean(&raw).unwrap()));
}
