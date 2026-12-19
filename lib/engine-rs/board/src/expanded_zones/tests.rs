use super::*;

#[test]
fn the_left_seven_tenths_draw_the_rest_scrolls() {
    assert_eq!(zone(0.0, 1000.0), Zone::Draw);
    assert_eq!(zone(699.0, 1000.0), Zone::Draw);
    assert_eq!(zone(700.0, 1000.0), Zone::Scroll);
    assert_eq!(zone(999.0, 1000.0), Zone::Scroll);
}

#[test]
fn split_only_while_strokes_or_tones_filter_what_is_typed() {
    assert!(split(FilterBar::Tones, true, true, false));
    assert!(split(FilterBar::Strokes, true, true, false));
    // English, 联想, a glide's user, a screen reader
    assert!(!split(FilterBar::None, true, true, false));
    assert!(!split(FilterBar::Singles, true, true, false));
    assert!(!split(FilterBar::Tones, false, true, false));
    assert!(!split(FilterBar::Tones, true, false, false));
    assert!(!split(FilterBar::Tones, true, true, true));
}

#[test]
fn a_line_on_the_left_is_the_bars_key_of_its_filter() {
    // 丿 down to the left, ˋ down to the right
    let pie = [100.0, 0.0, 80.0, 30.0, 60.0, 60.0];
    assert_eq!(drawn(FilterKind::Strokes, &pie).as_deref(), Some("stroke-p"));
    let fourth = [0.0, 0.0, 30.0, 30.0, 60.0, 60.0];
    assert_eq!(drawn(FilterKind::Tones, &fourth).as_deref(), Some("tone-4"));
    // up: neither
    assert_eq!(drawn(FilterKind::Strokes, &[0.0, 60.0, 0.0, 0.0]), None);
}

#[test]
fn the_mask_shows_once_or_twice_where_touched_away_at_once() {
    let never = ZonesHint::parse(UNSEEN);
    assert!(never.due());
    let read = never.shown(None);
    assert_eq!(read.serialize(), "1");
    assert!(!ZonesHint::parse(&read.serialize()).due());
    assert!(!never.shown(Some(800)).due());
    let early = never.shown(Some(200));
    assert_eq!(early.serialize(), "1-early");
    assert!(ZonesHint::parse(&early.serialize()).due());
    // the second, touched away early again: no third
    assert!(!early.shown(Some(100)).due());
    assert!(!ZonesHint::parse("later version").due());
}

#[test]
fn the_masks_text_reads_on_any_theme() {
    for (accent, key, under) in [
        (0xFF1A73E8, 0xFFFFFFFF, 0xFFF1F3F4),
        (0xFF8AB4F8, 0xFF3C4043, 0xFF202124),
        (0xFFFFEB3B, 0xFFFFF59D, 0xFFFFFFFF),
        (0xFF808080, 0xFF7F7F7F, 0xFF808080),
    ] {
        let [left, left_text, right, right_text] = hint_colors(accent, key, under);
        assert!(contrast(left_text, over(left, under)) >= 4.5, "{accent:x}");
        assert!(contrast(right_text, over(right, under)) >= 4.5, "{key:x}");
        assert_eq!(left >> 24, MASK_ALPHA);
    }
}
