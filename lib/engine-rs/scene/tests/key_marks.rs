//! Where a key's two marks are, by their settings, and how one yields to the other.
use youmo_scene::rules::key_marks::{
    At, Placed, Slot, low_order, on_keys, place, place_function, settled, shortcut_slot, symbol_slot,
};

const SYMBOL: &str = "，";
const SHORTCUT: &str = "全选";
// left and right are a character key's side swipes'
const UP_DOWN: [At; 7] = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom, At::None];
const PORTRAIT: (bool, bool) = (false, false);
const LANDSCAPE: (bool, bool) = (true, false);
const COMPACT: (bool, bool) = (false, true);

fn of<const N: usize>(at: [(Slot, &'static str); N]) -> Placed<&'static str> {
    Placed { at: at.into() }
}

fn both(symbol_at: At, shortcut_at: At, form: (bool, bool)) -> Placed<&'static str> {
    place(Some(SYMBOL), Some(SHORTCUT), symbol_at, shortcut_at, form.0, form.1)
}

fn function(up_at: At, down_at: At, form: (bool, bool)) -> Placed<&'static str> {
    place_function(Some("清除"), Some("恢复"), true, true, up_at, down_at, form.0, form.1)
}

#[test]
fn each_where_its_setting_says() {
    let rows = [
        (At::SYMBOL_DEFAULT, At::SHORTCUT_DEFAULT, of([(Slot::TopLeft, SHORTCUT), (Slot::TopRight, SYMBOL)])),
        (At::BottomLeft, At::TopRight, of([(Slot::TopRight, SHORTCUT), (Slot::BottomLeft, SYMBOL)])),
        (At::TopLeft, At::Bottom, of([(Slot::Bottom, SHORTCUT), (Slot::TopLeft, SYMBOL)])),
        (At::Bottom, At::BottomLeft, of([(Slot::BottomLeft, SHORTCUT), (Slot::Below, SYMBOL)])),
        (At::None, At::TopLeft, of([(Slot::TopLeft, SHORTCUT)])),
        (At::TopRight, At::None, of([(Slot::TopRight, SYMBOL)])),
        (At::None, At::None, of([])),
    ];
    for (symbol, shortcut, want) in rows {
        assert_eq!(want, both(symbol, shortcut, PORTRAIT), "{symbol:?} {shortcut:?}");
    }
    // either alone on a key where it would be
    let alone = |symbol, shortcut| place(symbol, shortcut, At::BottomRight, At::TopLeft, PORTRAIT.0, PORTRAIT.1);
    assert_eq!(of([(Slot::BottomRight, SYMBOL)]), alone(Some(SYMBOL), None));
    assert_eq!(of([(Slot::TopLeft, SHORTCUT)]), alone(None, Some(SHORTCUT)));
}

// on low keys the first of its order's corners the other is not in, else its edge's right corner
// @Uat("KB-89")
#[test]
fn the_top_is_the_top_edges_middle_for_either_way() {
    let rows = [
        (At::Top, At::TopLeft, PORTRAIT, Slot::TopLeft, Slot::Top),
        (At::TopRight, At::Top, PORTRAIT, Slot::Top, Slot::TopRight),
        (At::Top, At::Bottom, PORTRAIT, Slot::Bottom, Slot::Top),
        (At::Bottom, At::Top, PORTRAIT, Slot::Top, Slot::Below),
        (At::Top, At::Top, PORTRAIT, Slot::Top, Slot::TopRight),
        (At::Top, At::TopRight, LANDSCAPE, Slot::TopRight, Slot::TopLeft),
        (At::Bottom, At::TopRight, LANDSCAPE, Slot::TopRight, Slot::BottomRight),
        (At::TopLeft, At::Top, COMPACT, Slot::TopRight, Slot::TopLeft),
        (At::Bottom, At::Top, LANDSCAPE, Slot::TopRight, Slot::BottomRight),
        (At::Top, At::Bottom, COMPACT, Slot::BottomRight, Slot::TopRight),
    ];
    for (symbol, shortcut, form, shortcut_in, symbol_in) in rows {
        let want = of([(shortcut_in, SHORTCUT), (symbol_in, SYMBOL)]);
        assert_eq!(want, both(symbol, shortcut, form), "{symbol:?} {shortcut:?} {form:?}");
    }
    let functions = [
        (At::Top, At::TopRight, LANDSCAPE, Slot::TopLeft, Slot::TopRight),
        (At::Top, At::BottomLeft, PORTRAIT, Slot::Top, Slot::BottomLeft),
        (At::Top, At::Bottom, LANDSCAPE, Slot::TopRight, Slot::BottomRight),
        (At::Bottom, At::Top, COMPACT, Slot::BottomRight, Slot::TopRight),
    ];
    for (up, down, form, up_in, down_in) in functions {
        assert_eq!(of([(up_in, "清除"), (down_in, "恢复")]), function(up, down, form), "{up:?} {down:?} {form:?}");
    }
}

#[test]
fn on_low_keys_each_bottom_is_the_first_corner_free() {
    let rows = [
        (At::Bottom, At::TopLeft, Slot::TopLeft, Slot::TopRight),
        (At::Bottom, At::TopRight, Slot::TopRight, Slot::BottomRight),
        (At::Bottom, At::BottomLeft, Slot::BottomLeft, Slot::TopRight),
        (At::Bottom, At::BottomRight, Slot::BottomRight, Slot::TopRight),
        (At::TopRight, At::Bottom, Slot::BottomRight, Slot::TopRight),
        (At::TopLeft, At::Bottom, Slot::TopRight, Slot::TopLeft),
        (At::BottomLeft, At::Bottom, Slot::TopRight, Slot::BottomLeft),
        // both there, which the settings page does not offer
        (At::Bottom, At::Bottom, Slot::BottomRight, Slot::TopRight),
    ];
    for form in [LANDSCAPE, COMPACT] {
        for (symbol, shortcut, shortcut_in, symbol_in) in rows {
            let want = of([(shortcut_in, SHORTCUT), (symbol_in, SYMBOL)]);
            assert_eq!(want, both(symbol, shortcut, form), "{symbol:?} {shortcut:?} {form:?}");
        }
        assert_eq!(of([(Slot::TopRight, SYMBOL)]), both(At::Bottom, At::None, form));
        assert_eq!(of([(Slot::TopRight, SHORTCUT)]), both(At::None, At::Bottom, form));
    }
}

// an import or a backup can write both in one place; the settings page offers none
#[test]
fn one_place_in_both_the_symbol_yields() {
    let rows = [
        (At::TopRight, At::BottomRight),
        (At::BottomRight, At::TopRight),
        (At::TopLeft, At::BottomLeft),
        (At::BottomLeft, At::TopLeft),
        (At::Bottom, At::TopRight),
        (At::None, At::None),
    ];
    for (at, symbol) in rows {
        let s = settled(at, at);
        assert_eq!((symbol, at), (s.symbol, s.shortcut));
    }
    for a in UP_DOWN {
        for b in UP_DOWN.into_iter().filter(|b| *b != a) {
            let s = settled(a, b);
            assert_eq!((a, b), (s.symbol, s.shortcut));
        }
    }
    assert_eq!(
        of([(Slot::TopRight, SHORTCUT), (Slot::BottomRight, SYMBOL)]),
        both(At::TopRight, At::TopRight, PORTRAIT)
    );
    assert_eq!(of([(Slot::Bottom, SHORTCUT), (Slot::TopRight, SYMBOL)]), both(At::Bottom, At::Bottom, PORTRAIT));
}

// never two in one place, nor the bottom edge's middle under a symbol there
#[test]
fn every_combination_one_mark_a_slot() {
    for symbol_at in UP_DOWN {
        for shortcut_at in UP_DOWN {
            for (landscape, compact) in [PORTRAIT, LANDSCAPE, COMPACT, (true, true)] {
                let what = format!("{symbol_at:?} {shortcut_at:?} {landscape} {compact}");
                let low = landscape || compact;
                let shortcut_in = shortcut_slot(on_keys(symbol_at, shortcut_at, landscape, compact).shortcut);
                let symbol_in = symbol_slot(symbol_at, shortcut_at, landscape, compact);
                for (symbol, shortcut) in [(true, true), (true, false), (false, true), (false, false)]
                    .map(|(a, b)| (a.then_some(SYMBOL), b.then_some(SHORTCUT)))
                {
                    let placed = place(symbol, shortcut, symbol_at, shortcut_at, landscape, compact);
                    assert_eq!(shortcut.and(shortcut_in), placed.slot_of(&SHORTCUT), "{what}");
                    assert_eq!(symbol.and(symbol_in), placed.slot_of(&SYMBOL), "{what}");
                }
                if low {
                    assert!(!matches!(shortcut_in, Some(Slot::Top | Slot::Bottom)), "{what}");
                    assert!(!matches!(symbol_in, Some(Slot::Top | Slot::Below)), "{what}");
                } else {
                    assert_eq!(shortcut_slot(shortcut_at), shortcut_in, "{what}");
                }
                assert_eq!(symbol_in.is_none(), symbol_at == At::None, "{what}");
                assert!(symbol_in.is_none() || symbol_in != shortcut_in, "{what}");
                assert!(!(symbol_in == Some(Slot::Below) && shortcut_in == Some(Slot::Bottom)), "{what}");
                if symbol_at != shortcut_at && !symbol_at.middle() {
                    assert_eq!(symbol_at.corner(), symbol_in, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_function_keys_marks_each_at_its_own_ways_setting() {
    // a middle on a low key: the first corner the other is not in, or its own edge's right corner
    fn low(at: At, other: At) -> Option<Slot> {
        match (at.middle(), other.middle()) {
            (false, _) => at.corner(),
            (_, true) => Some(if at == At::Top { Slot::TopRight } else { Slot::BottomRight }),
            _ => low_order(at).into_iter().find(|x| *x != other).unwrap().corner(),
        }
    }
    for up in UP_DOWN {
        // the settings page keeps them apart
        for down in UP_DOWN.into_iter().filter(|d| *d != up || up == At::None) {
            let p = function(up, down, PORTRAIT);
            assert_eq!((shortcut_slot(up), shortcut_slot(down)), (p.slot_of(&"清除"), p.slot_of(&"恢复")));
            let up_off = place_function(Some("清除"), Some("恢复"), false, true, up, down, false, false);
            assert_eq!((None, shortcut_slot(down)), (up_off.slot_of(&"清除"), up_off.slot_of(&"恢复")));
            let no_down = place_function(Some("清除"), None, true, true, up, down, false, false);
            assert_eq!((shortcut_slot(up), None), (no_down.slot_of(&"清除"), no_down.slot_of(&"恢复")));
            for form in [LANDSCAPE, COMPACT] {
                let p = function(up, down, form);
                assert_eq!((low(up, down), low(down, up)), (p.slot_of(&"清除"), p.slot_of(&"恢复")), "{up:?} {down:?}");
            }
        }
    }
    // one place in both: settled first, the up one yields
    let apart = of([(Slot::TopRight, "清除"), (Slot::BottomRight, "恢复")]);
    for (at, form) in [(At::Bottom, LANDSCAPE), (At::Bottom, COMPACT), (At::BottomRight, PORTRAIT)] {
        assert_eq!(apart, function(at, at, form), "{at:?} {form:?}");
    }
}
