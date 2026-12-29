//! 悬浮语音键盘's rules (`voice_board.rs`), a test a rule.

use youmo_board::field::EditorTraits;
use youmo_board::floating;
use youmo_board::shortcut::KeyCommand;
use youmo_board::voice_board::*;
use youmo_scene::keys::scroll_defaults::ScrollItem;

fn text(s: &str) -> ScrollItem {
    ScrollItem::Text { text: s.into(), as_is: true }
}

fn command(s: &str) -> ScrollItem {
    ScrollItem::Command(s.into())
}

fn held() -> Talk {
    let mut t = Talk::default();
    assert_eq!(t.down(0), Some(Act::Start));
    t.tick(TAP_MS);
    assert_eq!(t.state(), State::Held);
    t
}

fn tapped() -> Talk {
    let mut t = Talk::default();
    t.down(0);
    assert_eq!(t.up(TAP_MS - 1), Some(Act::GoesOn));
    assert_eq!(t.state(), State::Tapped);
    t
}

// @Uat("VO-123", "VO-125")
#[test]
fn it_shows_where_it_can_be_talked_into_and_is_wanted() {
    let all = Situation { on: true, aside: false, voice_pack: true, text_pack: true, on_screen: true };
    let plain = EditorTraits::default();
    assert!(shown(all, &plain));
    for lacking in [
        Situation { on: false, ..all },
        Situation { aside: true, ..all },
        Situation { voice_pack: false, ..all },
        Situation { text_pack: false, ..all },
        Situation { on_screen: false, ..all },
    ] {
        assert!(!shown(lacking, &plain), "{lacking:?}");
    }
    assert!(!shown(all, &EditorTraits { is_password: true, ..plain.clone() }));
    assert!(!shown(all, &EditorTraits { is_number: true, ..plain.clone() }));
    assert!(
        shown(all, &EditorTraits { is_raw_key_input: true, is_sensitive: true, ..plain }),
        "a terminal, a private one"
    );
}

// @Uat("VO-127")
#[test]
fn let_go_of_within_300_ms_it_goes_on_with_no_finger() {
    assert_eq!(tapped().state(), State::Tapped);
    let mut t = Talk::default();
    t.down(0);
    assert_eq!(t.up(TAP_MS), Some(Act::Finish), "300 ms is held");
    assert_eq!(t.state(), State::Ending);
}

// @Uat("VO-126")
#[test]
fn seventy_two_dp_up_or_down_cancels_and_back_goes_on() {
    for way in [-1.0, 1.0] {
        let mut t = held();
        assert_eq!(t.moved(way * (CANCEL_DP - 0.5), 400), None);
        assert_eq!(t.moved(way * CANCEL_DP, 400), Some(Act::Zone(true)));
        assert_eq!(t.moved(way * CANCEL_DP, 410), None, "said once");
        assert_eq!(t.moved(way * 10.0, 420), Some(Act::Zone(false)));
        assert_eq!(t.up(500), Some(Act::Finish));
    }
    let mut t = held();
    t.moved(-CANCEL_DP, 400);
    assert_eq!(t.up(500), Some(Act::Drop));
    // a quick flick away is no tap
    let mut t = Talk::default();
    t.down(0);
    assert_eq!(t.moved(-CANCEL_DP, 50), Some(Act::Zone(true)));
    assert_eq!(t.up(100), Some(Act::Drop));
}

#[test]
fn the_touch_taken_leaves_no_microphone_on() {
    let mut t = Talk::default();
    t.down(0);
    assert_eq!(t.let_go(), Some(Act::Finish), "not a tap, however short");
    assert_eq!(tapped().let_go(), None);
}

#[test]
fn a_tapped_talk_ends_by_a_tap_by_quiet_or_by_another_apps_sound() {
    let mut t = tapped();
    assert_eq!((t.down(1000), t.state()), (Some(Act::TypeShown), State::Ending));
    assert_eq!(t.up(1100), None);
    assert_eq!(t.down(1200), Some(Act::Cut), "again: the tail ends now");
    assert_eq!(tapped().quiet(), Some(Act::Finish));
    assert_eq!(held().quiet(), None);
    assert_eq!(tapped().interrupted(), Some(Act::StopNow));
    assert_eq!(held().interrupted(), Some(Act::StopNow));
    let mut t = held();
    t.moved(-CANCEL_DP, 400);
    assert_eq!(t.interrupted(), Some(Act::Drop));
    assert_eq!(t.interrupted(), Some(Act::Cut));
    assert_eq!(Talk::default().interrupted(), None);
}

// @Uat("VO-139")
#[test]
fn a_screen_readers_double_tap_starts_and_ends_it() {
    let mut t = Talk::default();
    assert_eq!(t.tapped(5), [Act::Start, Act::GoesOn]);
    assert_eq!(t.tapped(9), [Act::TypeShown]);
}

// @Uat("VO-128")
#[test]
fn keys_wait_for_what_was_said_and_keep_their_order() {
    let mut t = Talk::default();
    assert_eq!(t.key(7), Some(Act::Key(7)), "no talk: at once");
    assert_eq!(held().key(1), None, "a second finger");
    let mut t = tapped();
    assert_eq!(t.key(1), Some(Act::TypeShown));
    assert_eq!(t.key(2), Some(Act::Cut));
    assert_eq!(t.ended(), [Act::Key(1), Act::Key(2)]);
    assert_eq!((t.state(), t.ended()), (State::Idle, vec![]));
    let mut t = held();
    t.up(900);
    assert_eq!(t.key(3), Some(Act::Cut), "the tail not waited for");
    assert_eq!(t.ended(), [Act::Key(3)]);
}

// @Uat("VO-135")
#[test]
fn the_field_left_drops_the_keys_that_waited_and_only_a_cancelled_talk() {
    let mut t = tapped();
    t.key(1);
    assert!(!t.left());
    assert_eq!(t.ended(), []);
    let mut t = held();
    t.moved(CANCEL_DP, 400);
    assert!(t.left());
}

fn said(parts: &[&str], over: &str) -> Said {
    let mut s = Said::default();
    s.began(over);
    parts.iter().for_each(|p| s.told(p));
    s
}

// @Uat("VO-128")
#[test]
fn a_mark_goes_in_place_of_the_talks_own_only_right_after_it() {
    let s = said(&["明天", "见。"], "");
    for mark in ["？", "。", "！", "，", "?"] {
        assert!(s.mark(mark, "好。明天见。"), "{mark}");
    }
    assert!(!s.mark("收到", "明天见。") && !s.mark("、", "明天见。") && !s.mark("？！", "明天见。"));
    assert!(!s.mark("？", "明天见。了"), "the cursor moved");
    assert!(!said(&["明天见"], "").mark("？", "明天见"));
    assert!(!said(&["真的？"], "").mark("。", "真的？"), "a question's was meant");
    let mut gone = said(&["明天见。"], "");
    gone.forget();
    assert!(!gone.mark("？", "明天见。"), "something else done since");
}

// @Uat("VO-129", "VO-138")
#[test]
fn undo_takes_the_whole_talk_back_and_puts_back_what_was_selected() {
    let mut s = said(&["今天", "天气好。😀"], "旧的");
    assert_eq!((s.count(), s.units()), (Some(5), 8));
    assert_eq!(s.undo("你说今天天气好。😀"), Some(Undone { delete: 8, put: "旧的".into() }));
    assert_eq!(s.undo("你说今天天气好。😀"), None, "once");
    assert_eq!(said(&["今天"], "").undo("今天的"), None, "the cursor moved");
    assert_eq!(said(&[], "旧的").count(), None);
    let long = "字".repeat(10_001);
    let mut s = said(&[&long, "完"], "");
    assert_eq!((s.count(), s.undo(&(long + "完"))), (None, None));
}

// @Uat("VO-130")
#[test]
fn the_slots_are_kept_as_written_and_an_unknown_command_too() {
    let four = [text("，"), text("。"), text("？"), command("clipboard")];
    assert_eq!(slots(""), four);
    assert_eq!(slots("@9\nt|a\nt|b\nt|c\nt|d"), four, "a later version's");
    assert_eq!(slots("@1\nt|a"), four);
    let raw = with_slot("", 1, text("收到\n好"));
    let raw = with_slot(&raw, 3, command("later_thing"));
    assert_eq!(slots(&raw), [text("，"), text("收到\n好"), text("？"), command("later_thing")]);
    let raw = with_slot(&raw, 0, ScrollItem::Variables("$year年".into()));
    assert_eq!(slots(&raw)[0], ScrollItem::Variables("$year年".into()));
    let back = four.iter().enumerate().fold(raw, |r, (i, item)| with_slot(&r, i, item.clone()));
    assert_eq!(back, "", "the defaults are no setting");
    assert_eq!(with_slot("", 4, text("a")), "");
}

#[test]
fn a_slot_is_not_offered_what_means_nothing_here() {
    let not = ["voice", "voice_board", "swipe_select", "stroke_h", "tone_1", "filter_kind", "singles", "toolbar"];
    for key in not.into_iter().chain(["handwriting", "chaizi", "candidate_2"]) {
        assert!(!offered(KeyCommand::of_key(key).unwrap()), "{key}");
    }
    for key in ["select_all", "paste", "emoji", "undo", "new_line", "switch_input_method"] {
        assert!(offered(KeyCommand::of_key(key).unwrap()), "{key}");
    }
    assert!(stands_aside(KeyCommand::Clipboard) && stands_aside(KeyCommand::Emoji) && !stands_aside(KeyCommand::Paste));
}

// @Uat("VO-132")
#[test]
fn it_stays_within_every_screen() {
    assert_eq!([320, 360, 411, 480, 900, 280].map(width_dp), [300, 300, 328, 360, 360, 280]);
    let d = 2.0;
    for (w, h) in [(720.0, 1400.0), (1400.0, 600.0), (640.0, 150.0)] {
        let size = (600.0, HEIGHT_DP as f32 * d);
        for caret in [None, Some((h - 60.0, h - 20.0)), Some((0.0, 40.0)), Some((h / 2.0, h / 2.0 + 40.0))] {
            let (left, top) = floating::place(first_spot(size, (w, h), d, caret), size, (w, h));
            let most = (h - size.1).max(0.0) + 0.5;
            assert!(
                left >= 0.0 && left + size.0 <= w + 0.5 && (0.0..=most).contains(&top),
                "{w}x{h} {caret:?} {left} {top}"
            );
        }
    }
}

#[test]
fn first_it_stands_clear_of_a_chats_box_and_of_the_cursor() {
    let (size, room) = ((600.0, 208.0), (720.0, 1408.0));
    let at = |caret| floating::place(first_spot(size, room, 2.0, caret), size, room).1.round();
    assert_eq!(at(None), 1408.0 - 208.0 - 144.0);
    assert_eq!(at(Some((1360.0, 1400.0))), 1056.0, "under it: not covered");
    assert_eq!(at(Some((1100.0, 1140.0))), 1100.0 - 16.0 - 208.0);
    let s = stepped(floating::Spot { x: 0.5, y: 0.95 }, -1, 1);
    assert!((s.x - 0.4).abs() < 1e-6 && s.y == 1.0);
}
