// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 标点换成空格 through [VoiceTalk]: each way out of a talk spaced alike, the user's writing left as written.

use youmo_voice::jtext::{lossy, u16s};
use youmo_voice::live::Heard;
use youmo_voice::talk::VoiceTalk;
use youmo_voice::writing::{Rule, VoiceWriting};

fn heard(whole: &str, settled: usize) -> Heard {
    Heard::new(u16s(whole), settled, false, 0, None)
}

#[test]
fn as_it_goes_a_piece_holds_its_space_back_for_the_next() {
    let mut talk = VoiceTalk::new(true, VoiceWriting::none()).spaced(true);
    let step = talk.heard(&heard("你好，世界", 3), true);
    // its space held back: a cancel now leaves none
    assert_eq!("你好", lossy(&step.typed));
    assert_eq!(" 世界", lossy(&step.composing));
    let step = talk.heard(&heard("你好，世界。明天见", 6), true);
    assert_eq!(" 世界", lossy(&step.typed));
    assert_eq!(" 明天见", lossy(&talk.rest(Some(&u16s("你好，世界。明天见。")), false).unwrap()));
}

#[test]
fn the_card_and_a_tapped_end_add_no_mark() {
    let talk = VoiceTalk::new(false, VoiceWriting::none()).spaced(true);
    assert_eq!("好的 我来了", lossy(&talk.shown(&heard("好的，我来了", 0))));
    let mut talk = VoiceTalk::new(false, VoiceWriting::none()).spaced(true);
    talk.heard(&heard("我来了", 0), true);
    assert_eq!("我来了", lossy(&talk.rest_shown().unwrap()));
    // off: as before, a 。 for the tap
    let mut off = VoiceTalk::new(false, VoiceWriting::none());
    off.heard(&heard("我来了", 0), true);
    assert_eq!("我来了。", lossy(&off.rest_shown().unwrap()));
}

#[test]
fn the_users_writing_keeps_its_marks() {
    let writing =
        VoiceWriting::new(false, &[Rule::new("我的邮箱", "me@a.cn", false), Rule::new("笑脸", "：）", false)]);
    let mut talk = VoiceTalk::new(false, writing).spaced(true);
    talk.heard(&heard("发到我的邮箱，笑脸。", 0), true);
    assert_eq!("发到me@a.cn ：）", lossy(&talk.rest_now().unwrap()));
}

// @Uat("VO-86")
#[test]
fn a_thousands_mark_cut_between_pieces_stays() {
    let mut talk = VoiceTalk::new(true, VoiceWriting::none()).spaced(true);
    let step = talk.heard(&heard("我有1,000元", 4), true);
    assert_eq!("我有1", lossy(&step.typed));
    let rest = talk.rest(Some(&u16s("我有1,000元。")), false).unwrap();
    assert_eq!("我有1,000元", lossy(&step.typed) + &lossy(&rest));
}

// @Uat("VO-86")
#[test]
fn the_raw_texts_rest_is_spaced_after_what_was_typed() {
    let mut talk = VoiceTalk::new(true, VoiceWriting::none()).spaced(true);
    talk.heard(&heard("你好，世界", 3), true);
    // the polish gone: the rest found after the typed part in the raw text
    assert_eq!(" 世界明天", lossy(&talk.rest(Some(&u16s("你好，世界明天")), true).unwrap()));
}
