//! Kotlin KeyMarkYieldTest: a mark gives way in its own corner only, never smaller; a class of glyphs one size; what
//! still meets left out.
use youmo_scene::rules::key_mark_yield::{
    self as kmy, DROP_DOWN_SHORTCUT, DROP_LEFT, DROP_RIGHT, DROP_SHORTCUT, DROP_SYMBOL, Edge, FIT_SLACK, Group,
    HOPELESS_BAND, Ink, MAX_CLASS_SHRINK, MIN_MARK_SCALE, Mark, Member, Settled,
};
use youmo_scene::rules::key_marks::Slot;

#[derive(Clone)]
struct Key {
    w: f64,
    h: f64,
    d: f64,
    radii: [f64; 4],
    room: Ink,
    edge: Edge,
    size: f64,
}

impl Key {
    fn new(w: f64, h: f64, d: f64) -> Key {
        Key::radii(w, h, d, [0.0; 4])
    }

    fn round(w: f64, h: f64, d: f64, r: f64) -> Key {
        Key::radii(w, h, d, [r; 4])
    }

    fn radii(w: f64, h: f64, d: f64, radii: [f64; 4]) -> Key {
        Key {
            w,
            h,
            d,
            radii,
            room: Ink::new(2.0 * d, d, w - 2.0 * d, h - d),
            edge: Edge { face: Ink::new(0.0, 0.0, w, h), radii: radii.map(|r| r * d), floor: 0.25 * d, line: 0.0 },
            size: 8.0 * d,
        }
    }

    fn mark(&self, slot: Slot) -> Mark<'static> {
        self.mark_drop(slot, DROP_SHORTCUT)
    }

    fn mark_drop(&self, slot: Slot, drop: i32) -> Mark<'static> {
        Mark { drop, ..Mark::new(self.at(slot), slot) }
    }

    fn at(&self, slot: Slot) -> Ink {
        let d = self.d;
        let x = if slot.left() { 2.0 * d } else { self.w - 2.0 * d - self.size };
        let y = if slot.bottom() { self.h - d - self.size } else { d };
        Ink::new(x, y, x + self.size, y + self.size)
    }

    fn glyph(&self, gw: f64, gh: f64) -> Ink {
        Ink::new((self.w - gw) / 2.0, (self.h - gh) / 2.0, (self.w + gw) / 2.0, (self.h + gh) / 2.0)
    }

    fn letter(&self, glyph: Ink, marks: Vec<Mark<'static>>) -> Member<'static> {
        Member {
            edge: self.edge.clone(),
            moves: false,
            ..Member::new(glyph, (glyph.left + glyph.right) / 2.0, glyph.bottom, marks, self.room)
        }
    }

    /// Kotlin's `Member(glyph, x, y, marks, room, edge)`.
    fn member(&self, glyph: Ink, marks: Vec<Mark<'static>>) -> Member<'static> {
        Member {
            edge: self.edge.clone(),
            ..Member::new(glyph, (glyph.left + glyph.right) / 2.0, (glyph.top + glyph.bottom) / 2.0, marks, self.room)
        }
    }
}

const LEAST: f64 = 1.0 - MAX_CLASS_SHRINK;
const DENSITIES: [f64; 5] = [2.0, 2.625, 2.75, 3.0, 3.5];
const CORNERS: [Slot; 4] = [Slot::TopRight, Slot::TopLeft, Slot::BottomRight, Slot::BottomLeft];

fn near(e: f64, a: f64, what: &str) {
    assert!((e - a).abs() < 0.02, "{what}: expected {e}, was {a}");
}

fn tall(k: &Key, over: f64) -> Ink {
    Ink::new(k.room.left, -k.h / 8.0, k.room.right - k.size - k.d + over * k.d, k.h * 9.0 / 8.0)
}

fn inks(marks: &[Mark<'_>]) -> Vec<Option<Ink>> {
    marks.iter().map(|m| Some(m.ink)).collect()
}

fn key(glyph: Ink, marks: Vec<Mark<'static>>, k: &Key, gap: f64) -> Settled {
    kmy::key(glyph, marks, k.room, gap, Some(k.edge.clone()))
}

fn board(keys: Vec<Member<'_>>, gap: f64) -> kmy::Board {
    kmy::board(keys, gap, MIN_MARK_SCALE)
}

// a glyph moved back within its room after the yield: its marks as they were where none meets it there
#[test]
fn a_glyph_moved_back_into_its_room_has_its_marks_placed_again() {
    for d in DENSITIES {
        let k = Key::round(30.0 * d, 40.0 * d, d, 4.0);
        let marks = vec![k.mark_drop(Slot::TopRight, DROP_SYMBOL), k.mark(Slot::BottomLeft)];
        let member = k.letter(k.glyph(10.0 * d, 10.0 * d), marks.clone());
        let b = board(vec![member.clone()], d);
        assert_eq!(1, b.keys.len());
        let settled = &b.keys[0];
        assert_eq!(inks(&marks), settled.marks, "kept at {d}");
        let little = settled.glyph.moved(d, 0.0);
        assert_eq!(
            Settled { glyph: little, ..settled.clone() },
            kmy::again(&member, little, &b, settled, d),
            "a little at {d}"
        );
        let far = Ink::new(k.room.right - 14.0 * d, k.room.top, k.room.right, k.room.top + 10.0 * d);
        let again = kmy::again(&member, far, &b, settled, d);
        assert_eq!(far, again.glyph, "unmoved at {d}");
        assert!(again.marks.iter().flatten().all(|m| !m.meets(&far, d)), "none meets at {d}: {:?}", again.marks);
        assert_eq!(Some(marks[1].ink), again.marks[1], "the bottom left as it was at {d}");
    }
}

#[test]
fn nothing_moves_while_nothing_meets() {
    for d in DENSITIES {
        let k = Key::round(30.0 * d, 40.0 * d, d, 4.0);
        let glyph = k.glyph(10.0 * d, 10.0 * d);
        let marks = vec![k.mark_drop(Slot::TopRight, DROP_SYMBOL), k.mark(Slot::BottomLeft)];
        let s = key(glyph, marks.clone(), &k, d);
        assert_eq!(glyph, s.glyph, "at {d}");
        assert_eq!(inks(&marks), s.marks, "at {d}");
    }
}

#[test]
fn a_mark_is_never_in_another_corner() {
    for d in DENSITIES {
        for r in [0.0, 4.0] {
            for slot in CORNERS {
                let k = Key::round(30.0 * d, 24.0 * d, d, r);
                for i in 0..32 {
                    let over = i as f64 * 0.25;
                    let glyph = k.glyph(
                        k.room.width() - 2.0 * k.size + 2.0 * over * d,
                        k.room.height() - 2.0 * k.size + 2.0 * over * d,
                    );
                    let s = key(glyph, vec![k.mark(slot)], &k, d);
                    let at = format!("at {d}, r {r}, {slot:?}, {over} dp over");
                    if let Some(m) = s.marks[0] {
                        assert!(
                            m.width() <= k.size + 1e-6 && m.width() >= k.size * MIN_MARK_SCALE - 1e-6,
                            "its width {at}: {}",
                            m.width()
                        );
                        near(m.width(), m.height(), &format!("square {at}"));
                        assert_eq!(slot.left(), m.left + m.right < k.w, "its side {at}: {m:?}");
                        assert_eq!(slot.bottom(), m.top + m.bottom > k.h, "its edge {at}: {m:?}");
                        assert!(!m.meets(&s.glyph, d - FIT_SLACK), "clear of the glyph {at}");
                    }
                    assert!(
                        s.glyph.width() >= glyph.width() * LEAST - 1e-6,
                        "the glyph no smaller than the class's least {at}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_mark_eats_its_inset_before_the_glyph_is_smaller_and_is_left_out_past_the_cap() {
    // the icon moves sideways as far as it must; more, the glyph smaller within the cap; more still, the icon left out
    for d in DENSITIES {
        for r in [0.0, 4.0] {
            let k = Key::round(30.0 * d, 40.0 * d, d, r);
            let rp = r * d;
            let arc = if rp > d { rp - (rp * rp - (rp - d) * (rp - d)).sqrt() } else { 0.0 };
            let edge = k.w - (0.25 * d).max(arc);
            let mut gone = 0;
            for over in [0.5, 1.0, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0] {
                let glyph = tall(&k, over);
                let s = key(glyph, vec![k.mark(Slot::TopRight)], &k, d);
                let at = format!("at {d}, r {r}, {over} dp over");
                let m = s.marks[0];
                if k.room.right + over * d - FIT_SLACK <= edge + 1e-6 {
                    near(glyph.width(), s.glyph.width(), &format!("the glyph its size {at}"));
                    let m = m.unwrap_or_else(|| panic!("kept {at}"));
                    near(k.room.right + over * d - FIT_SLACK, m.right, &format!("out as far as it must {at}"));
                    near(k.room.top, m.top, &format!("its top inset kept {at}"));
                } else if let Some(m) = m {
                    assert!(!m.meets(&s.glyph, d - FIT_SLACK), "clear {at}");
                    assert!(m.right <= k.w - 0.25 * d + 1e-6, "no further than the edge {at}");
                } else {
                    near(glyph.width(), s.glyph.width(), &format!("left out, the glyph its size {at}"));
                    gone += 1;
                }
            }
            assert!(gone > 0, "left out past the cap at {d}, r {r}");
        }
    }
}

#[test]
fn a_class_is_one_size_the_most_any_key_needs_up_to_the_cap() {
    for d in DENSITIES {
        let k = Key::new(30.0 * d, 40.0 * d, d);
        let clear = k.letter(k.glyph(10.0 * d, 10.0 * d), vec![k.mark(Slot::TopRight)]);
        let lean = tall(&k, 2.5);
        let small = k.letter(lean, vec![k.mark(Slot::TopRight)]);
        let g = kmy::group(vec![clear.clone(), small], d);
        let at = format!("at {d}");
        assert!(g.scale < 1.0 && g.scale >= LEAST - 1e-9, "smaller, no more than the cap {at}: {}", g.scale);
        near(
            clear.glyph.width() * g.scale,
            g.keys[0].glyph.width(),
            &format!("the clear key's glyph as much smaller {at}"),
        );
        near(lean.width() * g.scale, g.keys[1].glyph.width(), &format!("the needing key's {at}"));
        assert!(g.keys[0].marks[0].is_some(), "the clear key's mark kept {at}");
        assert_eq!(1.0, kmy::group(vec![clear.clone()], d).scale, "{at}");
        let hopeless = k.letter(Ink::new(k.room.left, -k.h, k.room.right, 2.0 * k.h), vec![k.mark(Slot::TopRight)]);
        let h = kmy::group(vec![clear, hopeless], d);
        assert_eq!(1.0, h.scale, "none for it {at}");
        assert!(h.keys[1].marks[0].is_none(), "the hopeless key's mark left out {at}");
        assert!(h.keys[0].marks[0].is_some(), "the clear key's kept {at}");
    }
}

#[test]
fn a_class_needs_no_more_than_its_neediest_key_and_never_jumps() {
    // a letter growing a px at a time over its mark: the class never smaller by a step of more than a px's worth
    for d in DENSITIES {
        for r in [0.0, 4.0] {
            let k = Key::round(30.0 * d, 40.0 * d, d, r);
            let mut last: Option<Group> = None;
            let mut gone = false;
            let mut px = 0.0;
            while px < 12.0 * d {
                let t = tall(&k, 0.0);
                let glyph = Ink::new(t.left, t.top, t.right - d + px, t.bottom);
                let g = kmy::group(vec![k.letter(glyph, vec![k.mark(Slot::TopRight)])], d);
                let at = format!("at {d}, r {r}, {px} px");
                let m = g.keys[0].marks[0];
                if m.is_none() {
                    gone = true
                } else {
                    assert!(!gone, "left out, then kept again {at}");
                }
                let was = last.as_ref().map_or(g.scale, |l| l.scale);
                assert!(
                    (was - g.scale).abs() <= 2.0 / glyph.width() + 0.002,
                    "no jump in size {at}: {was} to {}",
                    g.scale
                );
                let om = last.as_ref().and_then(|l| l.keys[0].marks[0]);
                if let (Some(om), Some(m)) = (om, m) {
                    assert!(
                        (m.left - om.left).abs() <= 1.0 + 1e-6 && (m.top - om.top).abs() <= d,
                        "the mark a px out at most {at}: {om:?} to {m:?}"
                    );
                }
                last = Some(g);
                px += 1.0;
            }
            assert!(gone, "left out at last at {d}, r {r}");
        }
    }
}

#[test]
fn the_most_expendable_is_left_out_first() {
    for d in DENSITIES {
        let k = Key::new(30.0 * d, 24.0 * d, d);
        let marks = vec![
            k.mark_drop(Slot::TopRight, DROP_SYMBOL),
            k.mark_drop(Slot::TopLeft, DROP_SHORTCUT),
            k.mark_drop(Slot::BottomLeft, DROP_DOWN_SHORTCUT),
        ];
        let left = Ink::new(-k.w, -k.h, k.w / 2.0 - 2.0 * d, 2.0 * k.h);
        let s = key(left, marks.clone(), &k, d);
        assert!(s.marks[0].is_some(), "the symbol kept at {d}");
        assert!(s.marks[1].is_none(), "the shortcut left out at {d}");
        assert!(s.marks[2].is_none(), "the down shortcut left out at {d}");
        let all = key(Ink::new(-k.w, -k.h, 2.0 * k.w, 2.0 * k.h), marks, &k, d);
        assert_eq!(vec![None, None, None], all.marks, "at {d}");
    }
}

#[test]
fn two_marks_meeting_each_other_eat_their_insets_before_either_is_left_out() {
    // the small phone's ⌫: two icons half a px short of room eat half a px of their insets and both are kept
    let d = 2.75;
    let k = Key::new(54.0 * d, 2.0 * 8.0 * d + 2.0 * d - 0.5, d);
    let s =
        key(k.glyph(2.0, 2.0), vec![k.mark(Slot::TopLeft), k.mark_drop(Slot::BottomLeft, DROP_DOWN_SHORTCUT)], &k, d);
    let up = s.marks[0].unwrap();
    let down = s.marks[1].unwrap();
    assert!(up.bottom <= down.top + 1e-6, "apart: {up:?}, {down:?}");
    near(0.5, (k.room.top - up.top) + (down.bottom - k.room.bottom), "half a px out");
    assert!(up.top >= 0.25 * d - 1e-6 && down.bottom <= k.h - 0.25 * d + 1e-6, "within the edges: {up:?}, {down:?}");
}

fn within_arcs(k: &Key, s: &Settled, at: &str) {
    for m in s.marks.iter().flatten() {
        let cs = [(m.left, m.top), (m.right, m.top), (m.right, m.bottom), (m.left, m.bottom)];
        for (n, c) in cs.into_iter().enumerate() {
            let r = k.radii[n] * k.d;
            let cx = if n == 0 || n == 3 { r } else { k.w - r };
            let cy = if n < 2 { r } else { k.h - r };
            let out_x = if n == 0 || n == 3 { c.0 < cx } else { c.0 > cx };
            let out_y = if n < 2 { c.1 < cy } else { c.1 > cy };
            if out_x && out_y {
                assert!(
                    ((c.0 - cx) * (c.0 - cx) + (c.1 - cy) * (c.1 - cy)).sqrt() <= r + 1e-6,
                    "within the arc {at}: {m:?}"
                );
            }
        }
    }
}

#[test]
fn a_mark_in_a_rounded_corner_keeps_its_corners_within_the_arcs() {
    // a short key's top mark reaches its bottom arc: every mark's corners within the arcs, however it gave way
    for d in DENSITIES {
        for h in [10.0, 12.0, 14.5, 16.0, 20.0, 40.0] {
            for radii in [[4.0; 4], [6.0; 4], [0.0, 4.0, 0.0, 0.0]] {
                let k = Key::radii(30.0 * d, h * d, d, radii);
                for over in [0.0, 0.5, 1.0, 2.0, 3.0] {
                    for slot in CORNERS {
                        let glyph = k.glyph(
                            k.room.width() - 2.0 * k.size - 2.0 * d + 2.0 * over * d,
                            k.h - 2.0 * d - 2.0 * k.size + 2.0 * over * d,
                        );
                        let at = format!("at {d}, {h} dp, {radii:?}, {slot:?}, {over} dp over");
                        within_arcs(&k, &key(glyph, vec![k.mark(slot)], &k, d), &at);
                    }
                }
                let two = key(
                    k.glyph(2.0, 2.0),
                    vec![k.mark(Slot::TopLeft), k.mark_drop(Slot::BottomLeft, DROP_DOWN_SHORTCUT)],
                    &k,
                    d,
                );
                within_arcs(&k, &two, &format!("two, at {d}, {h} dp, {radii:?}"));
            }
        }
    }
}

#[test]
fn the_mark_most_expendable_is_left_out_first() {
    // a key so short its top and bottom icons meet: the bottom one left out, whichever its corner and comes first
    for d in DENSITIES {
        let k = Key::new(30.0 * d, 12.0 * d, d);
        let g = k.glyph(2.0, 2.0);
        for (top, bottom) in [(DROP_SYMBOL, DROP_SHORTCUT), (DROP_SHORTCUT, DROP_DOWN_SHORTCUT)] {
            for (a, b) in [(Slot::TopRight, Slot::BottomRight), (Slot::TopLeft, Slot::BottomLeft)] {
                let s = key(g, vec![k.mark_drop(a, top), k.mark_drop(b, bottom)], &k, d);
                assert!(s.marks[0].is_some(), "at {d}, {top} kept over {bottom}");
                assert!(s.marks[1].is_none(), "at {d}, {bottom} left out");
                let r = key(g, vec![k.mark_drop(b, bottom), k.mark_drop(a, top)], &k, d);
                assert!(r.marks[0].is_none(), "at {d}, {bottom} left out, first");
                assert!(r.marks[1].is_some(), "at {d}, {top} kept, second");
            }
        }
    }
}

#[test]
fn a_short_keys_top_mark_goes_aside_no_further_than_its_bottom_arc() {
    for d in DENSITIES {
        for over in [0.5, 1.0, 1.5] {
            let k = Key::round(30.0 * d, 10.0 * d, d, 4.0);
            let s = key(tall(&k, over), vec![k.mark(Slot::TopRight)], &k, d);
            let Some(m) = s.marks[0] else { continue };
            within_arcs(&k, &s, &format!("at {d}, {over} dp over"));
            assert!(
                !m.meets(&s.glyph, d - FIT_SLACK - 1e-6),
                "at {d}, {over} dp over: clear of the glyph: {m:?} {:?}",
                s.glyph
            );
        }
    }
}

#[test]
fn a_mark_placed_out_of_its_arc_is_moved_in_the_least() {
    let d = 2.0;
    let k = Key::round(56.0 * d, 19.0 * d, d, 8.0);
    let ink = Ink::new(4.0 * d, 2.0 * d, 20.0 * d, 18.0 * d);
    let s = key(k.glyph(2.0, 2.0), vec![Mark::new(ink, Slot::TopLeft)], &k, d);
    let m = s.marks[0].unwrap();
    within_arcs(&k, &s, "moved in");
    assert!(m != ink && (m.left - ink.left).abs().max((m.top - ink.top).abs()) < 0.5, "moved, a little: {m:?}");
}

#[test]
fn a_mark_still_meeting_the_glyph_goes_in_along_the_arc_before_it_is_left_out() {
    // the icon up, then in along the arc, never a jump, then the class smaller, then left out
    for d in DENSITIES {
        let k = Key::round(24.0 * d, 15.0 * d, d, 4.0);
        let gap = d;
        let mut last: Option<Ink> = None;
        let mut scale: Option<f64> = None;
        let mut along = 0;
        let mut gone = false;
        let mut top = k.room.top + k.size + gap;
        while top > k.room.top + k.size + gap - 4.0 * d {
            let glyph = Ink::new(k.room.left, top, k.room.right, k.room.bottom);
            let g = kmy::group(vec![k.letter(glyph, vec![k.mark(Slot::TopLeft)])], gap);
            let at = format!("at {d}, the glyph's top at {top}");
            if let Some(s) = scale {
                assert!(
                    (g.scale - s).abs() <= 0.1 / (glyph.bottom - glyph.top) * 1.25 + 1e-3,
                    "the class's step {at}: {s} to {}",
                    g.scale
                );
            }
            scale = Some(g.scale);
            match g.keys[0].marks[0] {
                None => {
                    assert!(
                        g.scale >= LEAST - 1e-9 && g.scale <= 1.0,
                        "left out, the class within its cap {at}: {}",
                        g.scale
                    );
                    gone = true;
                }
                Some(m) => {
                    assert!(!gone, "left out, then kept again {at}");
                    within_arcs(&k, &g.keys[0], &at);
                    if let Some(o) = last {
                        assert!(
                            (m.left - o.left).abs().max((m.top - o.top).abs()) <= 0.5,
                            "no jump {at}: {o:?} to {m:?}"
                        );
                    }
                    if m.left > k.room.left + 1e-6 {
                        assert!(m.top < k.room.top, "up as it goes in {at}: {m:?}");
                        along += 1;
                    }
                    last = Some(m);
                }
            }
            top -= 0.1;
        }
        assert!(along >= 2 && gone, "in along the arc ({along}), then left out, at {d}");
    }
}

fn stacked(d: f64, h_dp: f64) -> (Key, Member<'static>) {
    let k = Key::new(30.0 * d, h_dp * d, d);
    let glyph = k.glyph(2.0 * d, 2.0 * d);
    let marks = vec![k.mark(Slot::TopLeft), k.mark_drop(Slot::BottomLeft, DROP_DOWN_SHORTCUT)];
    let m = k.member(glyph, marks);
    (k, m)
}

#[test]
fn only_the_mark_class_that_meets_is_smaller() {
    for d in DENSITIES {
        let k = Key::new(30.0 * d, 15.0 * d, d);
        let glyph = k.glyph(2.0 * d, 2.0 * d);
        let marks = vec![
            k.mark_drop(Slot::TopRight, DROP_SYMBOL),
            k.mark_drop(Slot::BottomRight, DROP_SYMBOL),
            k.mark(Slot::TopLeft),
        ];
        let short = k.member(glyph, marks);
        let b = board(vec![short, stacked(d, 40.0).1], d);
        assert!(b.symbol < 1.0, "the symbols smaller at {d}: {}", b.symbol);
        assert_eq!(1.0, b.shortcut, "the shortcuts their size at {d}");
    }
}

#[test]
fn a_class_still_saved_alone_is_not_let_go_with_the_other() {
    // the symbols' class a little smaller each step, never a jump; the symbol left out only where it would be alone too
    let d = 2.0;
    let k = Key::new(60.0, 80.0, d);
    for r in [43.0, 44.0, 45.0, 46.0, 47.0] {
        let mut was: Option<f64> = None;
        let mut l = 19.0;
        while l >= 12.0 {
            let g = Ink::new(l, 2.0, r, 78.0);
            let symbol = k.mark_drop(Slot::TopRight, DROP_SYMBOL);
            let board_of = |marks: Vec<Mark<'static>>| {
                let m =
                    Member { edge: k.edge.clone(), moves: false, ..Member::new(g, (l + r) / 2.0, 78.0, marks, k.room) };
                board(vec![m], d)
            };
            let b = board_of(vec![symbol.clone(), k.mark(Slot::TopLeft)]);
            let at = format!("at R {r}, L {l}");
            if let Some(w) = was {
                assert!((b.symbol - w).abs() <= 0.01, "the symbols' step {at}: {w} to {}", b.symbol);
            }
            if b.keys[0].marks[0].is_none() {
                assert!(board_of(vec![symbol]).keys[0].marks[0].is_none(), "the symbol left out, alone kept {at}");
            }
            was = Some(b.symbol);
            l -= 0.05;
        }
    }
}

#[test]
fn a_mark_class_is_one_size_the_most_any_key_needs_up_to_its_cap() {
    // past the cap the class asks less of the short key the further past, so no jump where the key stops being saved
    for d in DENSITIES {
        let roomy = stacked(d, 40.0).1;
        let floor = MIN_MARK_SCALE;
        let band = HOPELESS_BAND;
        let asked = |n: f64| {
            if n >= floor { n } else { 1.0 - (1.0 - floor) * ((n - floor + band) / band).clamp(0.0, 1.0) }
        };
        for h_dp in [15.5, 14.75, 13.9, 13.0, 12.0] {
            let scale = asked((h_dp - 0.5) / 16.0);
            let short = stacked(d, h_dp).1;
            let b = board(vec![roomy.clone(), short], d);
            let at = format!("at {d}, {h_dp} dp");
            assert!((b.shortcut - scale).abs() < 0.002, "{at}: {} for {scale}", b.shortcut);
            assert_eq!(1.0, b.symbol, "{at}");
            assert_eq!(1.0, b.scale(0), "the glyphs their size {at}");
            let all: Vec<Ink> = b.keys.iter().flat_map(|k| k.marks.iter().flatten().copied()).collect();
            assert!(all.iter().all(|i| (i.height() - all[0].height()).abs() < 1e-9), "one size {at}: {all:?}");
            near(8.0 * d * b.shortcut, all[0].height(), &format!("the class's {at}"));
            let r = &b.keys[0].marks;
            near(roomy.marks[0].ink.left, r[0].unwrap().left, &format!("top's left {at}"));
            near(roomy.marks[0].ink.top, r[0].unwrap().top, &format!("top's top {at}"));
            near(roomy.marks[1].ink.bottom, r[1].unwrap().bottom, &format!("bottom's bottom {at}"));
            let kept = &b.keys[1].marks;
            if h_dp > 14.5 {
                assert!(
                    kept.iter().all(|x| x.is_some()) && kept[0].unwrap().bottom <= kept[1].unwrap().top + 1e-6,
                    "both, apart {at}: {kept:?}"
                );
            } else {
                assert!(kept[1].is_none(), "the down one left out {at}");
                assert!(kept[0].is_some(), "{at}");
            }
        }
    }
}

#[test]
fn a_glyph_class_gives_way_before_a_mark_class() {
    for d in DENSITIES {
        let k = Key::new(30.0 * d, 40.0 * d, d);
        let (mut within, mut past) = (0, 0);
        let mut over = 0.0;
        while over < 3.0 {
            let glyph = tall(&k, over);
            let b = board(vec![k.letter(glyph, vec![k.mark_drop(Slot::TopRight, DROP_SYMBOL)])], d);
            let g = b.scale(0);
            if g > LEAST + 1e-9 {
                assert_eq!(1.0, b.symbol, "at {d}, {over} dp over: the letters {g}");
                if g < 1.0 {
                    within += 1;
                }
            } else if b.symbol < 1.0 {
                past += 1;
            }
            over += 0.125;
        }
        assert!(within > 0 && past > 0, "at {d}: within {within}, past {past}");
    }
}

fn same_place(e: &Ink, g: &Ink) -> bool {
    [e.left - g.left, e.top - g.top, e.right - g.right, e.bottom - g.bottom].iter().all(|x| x.abs() < 1e-9)
}

fn off(m: &Member<'static>) -> Member<'static> {
    Member { marks: m.marks.iter().map(|x| Mark { ink: x.ink.moved(0.4, -0.3), ..x.clone() }).collect(), ..m.clone() }
}

#[test]
fn a_key_is_drawn_as_its_edges_before_their_rounding_settled() {
    // the same key a fraction of a px off (its edges on whole pixels): icons and glyph moved as far
    for d in DENSITIES {
        let was = stacked(d, 40.0).1;
        let k = off(&was);
        let b = board(vec![was.clone()], d);
        let unmoved = kmy::onto(&k, &was, &b, &b.keys[0]);
        assert_eq!(inks(&k.marks), unmoved.marks, "unmoved at {d}");
        assert!(same_place(&b.keys[0].glyph, &unmoved.glyph), "its glyph where it settled at {d}");
        let short = stacked(d, 15.0).1;
        let o = off(&short);
        let s = board(vec![short.clone()], d);
        let moved = kmy::onto(&o, &short, &s, &s.keys[0]);
        assert_eq!(s.keys[0].marks, moved.marks, "moved at {d}");
        assert!(same_place(&s.keys[0].glyph, &moved.glyph), "its glyph where it settled, moved at {d}");
    }
}

#[test]
fn whether_a_keys_marks_fit_whole_and_which_meet() {
    let k = Key::new(40.0, 40.0, 1.0);
    let roomy = k.letter(k.glyph(4.0, 4.0), vec![k.mark(Slot::TopRight), k.mark(Slot::BottomLeft)]);
    assert!(kmy::fits_whole(&roomy, 1.0), "a small glyph: room for both");
    assert!(kmy::crowded(&roomy, 1.0).is_empty());
    let over = k.letter(tall(&k, 2.0), vec![k.mark(Slot::TopRight), k.mark(Slot::BottomLeft)]);
    assert!(!kmy::fits_whole(&over, 1.0), "a glyph over the top right mark");
    assert!(kmy::crowded(&over, 1.0).contains(&0), "the top right one meets it");
}

fn mark(ink: Ink, slot: Slot, drop: i32, user: bool) -> Mark<'static> {
    Mark { drop, user, ..Mark::new(ink, slot) }
}

#[test]
fn a_mark_the_user_set_outlasts_every_built_in_one() {
    let ink = Ink::new(0.0, 0.0, 1.0, 1.0);
    let user = mark(ink, Slot::TopRight, DROP_DOWN_SHORTCUT, true);
    for drop in [DROP_SYMBOL, DROP_SHORTCUT, DROP_DOWN_SHORTCUT] {
        assert!(mark(ink, Slot::TopRight, drop, false).expendable() > user.expendable(), "built in, drop {drop}");
    }
    assert!(mark(ink, Slot::TopRight, DROP_SHORTCUT, true).expendable() < user.expendable(), "then by drop");
}

#[test]
fn a_shortened_key_asks_nothing_of_the_shortcuts() {
    let short = stacked(1.0, 15.5).1;
    let roomy = stacked(1.0, 40.0).1;
    assert!(board(vec![roomy.clone(), short.clone()], 1.0).shortcut < 1.0, "as it is: the shortcuts asked smaller");
    let b = board(vec![roomy, Member { shortened: true, ..short }], 1.0);
    assert_eq!(1.0, b.shortcut, "shortened: their size");
    assert!(b.keys[1].marks[1].is_none(), "what still meets left out");
}

fn still(glyph: Ink, x: f64, y: f64, marks: Vec<Mark<'static>>) -> Member<'static> {
    Member { moves: false, ..Member::new(glyph, x, y, marks, Ink::new(0.0, 0.0, 40.0, 40.0)) }
}

// a wide bottom mark the glyph meets whatever shrinks, and a small one beside it let go for it: drawn, per mark
#[test]
fn a_mark_let_go_comes_back_only_for_a_mark_of_the_users_left_out() {
    let rows = [
        (
            "a set way's name lets the built-in symbol go, then is itself left out by the glyph: the symbol comes back",
            vec![
                mark(Ink::new(25.0, 32.0, 35.0, 39.0), Slot::BottomRight, DROP_SYMBOL, false),
                mark(Ink::new(5.0, 25.0, 35.0, 39.0), Slot::Bottom, DROP_SHORTCUT, true),
            ],
            vec![true, false],
        ),
        (
            "the same with no mark of the user's: what gave way stays out, as built-in marks always did",
            vec![
                mark(Ink::new(5.0, 25.0, 35.0, 39.0), Slot::Bottom, DROP_SYMBOL, false),
                mark(Ink::new(25.0, 32.0, 35.0, 39.0), Slot::BottomRight, DROP_SHORTCUT, false),
            ],
            vec![false, false],
        ),
    ];
    for (why, marks, drawn) in rows {
        let key = still(Ink::new(10.0, 10.0, 30.0, 30.0), 20.0, 20.0, marks);
        let got: Vec<bool> = board(vec![key], 1.0).keys[0].marks.iter().map(|m| m.is_some()).collect();
        assert_eq!(drawn, got, "{why}");
    }
}

fn a_mark_clear_of_the_glyph<'a>() -> Member<'a> {
    still(
        Ink::new(10.0, 10.0, 30.0, 30.0),
        20.0,
        20.0,
        vec![mark(Ink::new(25.0, 32.0, 35.0, 39.0), Slot::BottomRight, DROP_SYMBOL, false)],
    )
}

// the settled marks are by the key's marks' places: a size of 0 would drop one and shift the rest
#[test]
#[should_panic(expected = "a mark is never sized 0")]
fn a_board_never_sizes_a_mark_nothing() {
    kmy::board(vec![a_mark_clear_of_the_glyph()], 1.0, 0.0);
}

#[test]
fn a_board_sizes_a_mark_anything_above_nothing() {
    assert!(
        kmy::board(vec![a_mark_clear_of_the_glyph()], 1.0, 0.01).keys[0].marks[0].is_some(),
        "clear of the glyph: drawn"
    );
}

// a glyph a theme moves after the board is settled (SceneBuilder: within) lets back what gave way, as the board does
#[test]
fn a_symbol_let_go_comes_back_when_a_moved_glyph_leaves_the_mark_out() {
    let symbol = mark(Ink::new(25.0, 32.0, 35.0, 39.0), Slot::BottomRight, DROP_SYMBOL, false);
    let name = mark(Ink::new(5.0, 25.0, 35.0, 39.0), Slot::Bottom, DROP_SHORTCUT, true);
    let key = still(Ink::new(10.0, 0.0, 30.0, 20.0), 20.0, 10.0, vec![symbol, name]);
    let b = board(vec![key.clone()], 1.0);
    assert!(b.keys[0].marks[0].is_none(), "the symbol gives way to the name");
    assert!(b.keys[0].marks[1].is_some());
    let moved = kmy::again(&key, Ink::new(10.0, 10.0, 30.0, 30.0), &b, &b.keys[0], 1.0);
    assert!(moved.marks[0].is_some(), "the symbol it let go comes back");
    assert!(moved.marks[1].is_none(), "the name meets the moved glyph");
}

#[test]
fn a_mark_at_a_sides_middle_never_moves_and_right_goes_before_left() {
    let d = 2.75;
    let side = |k: &Key, slot: Slot, drop: i32| {
        let x = if slot == Slot::Left { 2.0 * d } else { k.w - 2.0 * d - k.size };
        let y = (k.h - k.size) / 2.0;
        Mark { drop, ..Mark::new(Ink::new(x, y, x + k.size, y + k.size), slot) }
    };
    // a glyph across the middle: the sides are not moved up or in, only kept where they are or left out
    let k = Key::new(54.0 * d, 54.0 * d, d);
    let marks = vec![k.mark(Slot::TopLeft), side(&k, Slot::Left, DROP_LEFT), side(&k, Slot::Right, DROP_RIGHT)];
    let s = key(k.glyph(k.w - 12.0 * d, k.size), marks.clone(), &k, d);
    assert!(s.marks[0].is_some(), "{s:?}");
    for (i, m) in s.marks.iter().enumerate().skip(1) {
        assert!(m.is_none_or(|m| m == marks[i].ink), "{i}: {m:?}");
    }
    // a key too narrow for both: right left out, left kept
    let k = Key::new(18.0 * d, 54.0 * d, d);
    let tiny = Ink::new(k.w / 2.0 - 0.5, 0.5, k.w / 2.0 + 0.5, 1.5);
    let s = key(tiny, vec![side(&k, Slot::Left, DROP_LEFT), side(&k, Slot::Right, DROP_RIGHT)], &k, d);
    assert!(s.marks[0].is_some() && s.marks[1].is_none(), "{s:?}");
}

#[test]
fn a_mark_at_a_sides_middle_meeting_the_label_shrinks_at_its_side_before_it_goes() {
    let d = 2.75;
    let k = Key::new(54.0 * d, 54.0 * d, d);
    let (x, y) = (k.w - 2.0 * d - k.size, (k.h - k.size) / 2.0);
    let right = Mark::new(Ink::new(x, y, x + k.size, y + k.size), Slot::Right);
    // the label reaches a tenth into the mark: smaller, it clears it
    let reach = |into: f64| {
        let right_edge = x + into * k.size;
        Ink::new(k.w - right_edge, (k.h - k.size) / 2.0, right_edge, (k.h + k.size) / 2.0)
    };
    let glyph = reach(0.1);
    let b = board(vec![k.letter(glyph, vec![right.clone()])], d);
    assert_eq!(b.shortcut, 1.0, "the board's marks keep their size");
    let m = b.keys[0].marks[0].expect("shrunk, not left out");
    assert!(m.height() < right.ink.height() && m.height() >= right.ink.height() * (MIN_MARK_SCALE - HOPELESS_BAND));
    assert!(!m.meets(&b.keys[0].glyph, d - FIT_SLACK), "{m:?} clear of {glyph:?}");
    assert!((m.right - right.ink.right).abs() < 1e-6, "at its side: {m:?}");
    assert!(((m.top + m.bottom) - (right.ink.top + right.ink.bottom)).abs() < 1e-6, "as far down as up: {m:?}");
    assert!((kmy::drawn_scale(&right, &m, 1.0) * right.ink.height() - m.height()).abs() < 0.01 * k.size);
    // past its least: left out
    let b = board(vec![k.letter(reach(0.5), vec![right.clone()])], d);
    assert!(b.keys[0].marks[0].is_none(), "{:?}", b.keys[0]);
    // clear of the label: as it is, drawn at the board's size
    let b = board(vec![k.letter(reach(-0.5), vec![right.clone()])], d);
    assert_eq!(b.keys[0].marks[0], Some(right.ink));
    assert_eq!(kmy::drawn_scale(&right, &right.ink, 1.0), 1.0);
}
