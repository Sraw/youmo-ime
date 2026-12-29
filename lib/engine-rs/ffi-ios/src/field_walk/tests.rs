//! The walks against a field as the simulator's was seen (field_walk.rs): what the proxy shows is a guess till the app
//! tells, late, cut to a few sentences, a page counting characters.

use super::*;
use std::collections::VecDeque;

/// Numbers from a seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) % n.max(1) as u64) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    /// The sentence after the cursor, some before it.
    Sentences,
    /// The cursor's own paragraph, not the break before it: what is before it is never known.
    Paragraph,
    /// So many characters each side.
    Window(usize),
}

enum Op {
    Move(i32),
    Insert(String),
    Delete,
}

/// An app's field and the keyboard's proxy to it.
struct Field {
    text: Vec<u16>,
    at: usize,
    selected: bool,
    page: bool,
    shows: Shows,
    /// From a write to its news; none: it never tells.
    late: Option<i64>,
    now: i64,
    ops: VecDeque<(i64, Op)>,
    news: VecDeque<(i64, Seen)>,
    guess: Seen,
    told: u32,
    /// What the keyboard's deletions took.
    deleted: String,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn string(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

impl Field {
    fn new(before: &str, after: &str, page: bool, shows: Shows, late: Option<i64>) -> Self {
        let mut f = Field {
            text: units(&format!("{before}{after}")),
            at: units(before).len(),
            selected: false,
            page,
            shows,
            late,
            now: 0,
            ops: VecDeque::new(),
            news: VecDeque::new(),
            guess: Seen::default(),
            told: 0,
            deleted: String::new(),
        };
        f.guess = f.shown();
        f
    }

    fn all(&self) -> String {
        string(&self.text)
    }

    fn shown(&self) -> Seen {
        let (before, after) = (string(&self.text[..self.at]), string(&self.text[self.at..]));
        match self.shows {
            Shows::Sentences => {
                let ends = |c: char| "。？\n".contains(c);
                let to = after.find(ends).map_or(after.len(), |i| {
                    let c = after[i..].chars().next().unwrap();
                    i + if c == '\n' { 0 } else { c.len_utf8() }
                });
                let breaks: Vec<usize> = before.char_indices().filter(|(_, c)| ends(*c)).map(|(i, _)| i).collect();
                let from =
                    breaks.iter().rev().nth(2).map_or(0, |i| i + before[*i..].chars().next().unwrap().len_utf8());
                Seen { before: before[from..].into(), after: after[..to].into() }
            }
            Shows::Paragraph => Seen {
                before: before.rsplit('\n').next().unwrap().into(),
                after: after.split('\n').next().unwrap().into(),
            },
            Shows::Window(n) => {
                let from = before.grapheme_indices(true).rev().nth(n - 1).map_or(0, |(i, _)| i);
                let to = after.grapheme_indices(true).nth(n).map_or(after.len(), |(i, _)| i);
                Seen { before: before[from..].into(), after: after[..to].into() }
            }
        }
    }

    fn write(&mut self, op: Op) {
        let g = &mut self.guess;
        match &op {
            Op::Move(by) => {
                let (b, a) = (units(&g.before), units(&g.after));
                let all = [&b[..], &a].concat();
                let to = (b.len() as i32 + by).clamp(0, all.len() as i32) as usize;
                *g = Seen { before: string(&all[..to]), after: string(&all[to..]) };
            }
            Op::Insert(t) => g.before.push_str(t),
            Op::Delete => {
                let n = g.before.graphemes(true).next_back().map_or(0, str::len);
                g.before.truncate(g.before.len() - n);
            }
        }
        // moves not taken yet are one
        if let (Op::Move(by), Some((_, Op::Move(sum)))) = (&op, self.ops.back_mut()) {
            *sum += by;
            return;
        }
        self.ops.push_back((self.now + self.late.unwrap_or(10) / 2, op));
    }

    fn tell(&mut self, old: bool) {
        let Some(late) = self.late else { return };
        let shown = self.shown();
        self.news.push_back((self.now + if old { 1 } else { late - late / 2 }, shown));
    }

    fn take(&mut self, op: Op) {
        match op {
            Op::Move(0) => {}
            Op::Move(by) => {
                if self.page {
                    self.tell(true);
                }
                let to = if self.page {
                    let (b, a) = (string(&self.text[..self.at]), string(&self.text[self.at..]));
                    let n = by.unsigned_abs() as usize;
                    let len = |g: &str| units(g).len();
                    let (each, way): (Vec<usize>, i64) = if by > 0 {
                        (a.graphemes(true).map(len).collect(), 1)
                    } else {
                        (b.graphemes(true).rev().map(len).collect(), -1)
                    };
                    (each.len() >= n).then(|| self.at as i64 + way * each[..n].iter().sum::<usize>() as i64)
                } else {
                    Some(self.at as i64 + by as i64).filter(|to| (0..=self.text.len() as i64).contains(to))
                };
                // one past the end is not made
                self.at = to.map_or(self.at, |t| t as usize);
                self.tell(false);
            }
            Op::Insert(t) => {
                let t = units(&t);
                self.text.splice(self.at..self.at, t.iter().copied());
                self.at += t.len();
            }
            Op::Delete => {
                let before = string(&self.text[..self.at]);
                let n = before.graphemes(true).next_back().map_or(0, |g| units(g).len());
                self.deleted.insert_str(0, &string(&self.text[self.at - n..self.at]));
                self.text.drain(self.at - n..self.at);
                self.at -= n;
            }
        }
    }

    /// The next news by [until], else the time over.
    fn wait(&mut self, until: i64) {
        loop {
            let op = self.ops.front().map_or(i64::MAX, |o| o.0);
            let news = self.news.front().map_or(i64::MAX, |n| n.0);
            if op.min(news) > until {
                self.now = until;
                return;
            }
            self.now = op.min(news).max(self.now);
            if op <= news {
                let (_, op) = self.ops.pop_front().unwrap();
                self.take(op);
            } else {
                self.guess = self.news.pop_front().unwrap().1;
                self.told += 1;
                return;
            }
        }
    }

    /// All it does and tells.
    fn settle(&mut self) {
        while !self.ops.is_empty() || !self.news.is_empty() {
            self.wait(self.now + 1000);
        }
    }

    fn around(&self) -> Around {
        let selected = if self.selected { "选".into() } else { String::new() };
        Around { before: self.guess.before.clone(), selected, after: self.guess.after.clone() }
    }

    /// [goal] walked as FieldGestures does, [meanwhile] before each look.
    fn walk(&mut self, goal: Goal, mut meanwhile: impl FnMut(&mut Field)) -> WalkFound {
        forget_stride();
        let mut w = Walk::new(goal, &self.around(), self.told, self.now);
        self.wait(self.now + 60);
        loop {
            meanwhile(self);
            match w.next(&self.around(), self.told, self.now) {
                WalkStep::Move { by } => self.write(Op::Move(by)),
                WalkStep::Wait => {}
                WalkStep::Done { found } => return found,
            }
            self.wait(self.now + 60);
        }
    }

    fn walked(&mut self, goal: Goal) -> WalkFound {
        let found = self.walk(goal, |_| {});
        self.settle();
        found
    }

    fn cut(&mut self) -> WalkFound {
        let found = self.walk(Goal::Whole { cut: true }, |_| {});
        (0..found.presses).for_each(|_| self.write(Op::Delete));
        self.settle();
        found
    }

    fn sides(&self) -> (String, String) {
        (string(&self.text[..self.at]), string(&self.text[self.at..]))
    }
}

const COPY: Goal = Goal::Whole { cut: false };
const LATE: Option<i64> = Some(12);

fn each(mut f: impl FnMut(bool, Shows)) {
    for page in [false, true] {
        for shows in [Shows::Sentences, Shows::Window(3), Shows::Window(500)] {
            f(page, shows);
        }
    }
}

// @Uat("KB-520")
#[test]
fn a_whole_field_is_known_over_its_paragraphs_and_the_cursor_put_back() {
    for (before, after) in [
        ("今天开会。明天呢？后天\n第二段", "还有\n\n第四段"),
        ("你好", ""),
        ("", "你好吗\n"),
        ("\n", "\n"),
        ("甲😀乙\n👨‍👩‍👧丙", "👍🏽\n🇨🇳❤️"),
        ("😀", ""),
        ("", "👨‍👩‍👧"),
    ] {
        each(|page, shows| {
            let of = |cut| {
                let mut f = Field::new(before, after, page, shows, LATE);
                (if cut { f.cut() } else { f.walked(COPY) }, f)
            };
            let what = format!("{before}|{after} {page} {shows:?}");
            let (copied, f) = of(false);
            assert!(copied.done, "{what}");
            assert_eq!(copied.text, format!("{before}{after}"), "{what}");
            assert_eq!(f.sides(), (before.to_string(), after.to_string()), "{what}");
            let (taken, f) = of(true);
            assert_eq!((taken.text, f.all()), (format!("{before}{after}"), String::new()), "{what}");
        });
    }
}

#[test]
fn a_blank_line_known_from_the_start_is_told_of_on_the_way() {
    let text = "第一句。第二句😀？\n第二段👨‍👩‍👧长\n\n末段";
    let (before, after) = (format!("{text}{text}。末句"), "。末句");
    for page in [false, true] {
        for shows in [Shows::Sentences, Shows::Window(20)] {
            let mut f = Field::new(&before, after, page, shows, LATE);
            assert_eq!(f.cut().text, format!("{before}{after}"), "{page} {shows:?}");
            assert_eq!(f.all(), "");
        }
    }
}

#[test]
fn what_cannot_be_known_whole_is_left_alone() {
    let mut f = Field::new("一\n二", "", false, Shows::Paragraph, LATE);
    assert!(!f.cut().done);
    assert_eq!(f.all(), "一\n二");
    // it tells nothing; a picture in it; so long that the keys would wait
    let long = "一句话。\n".repeat(400);
    for (text, late) in [("你好", None), ("你\u{fffc}好", LATE), (&long, LATE), ("你好", Some(700))] {
        each(|page, shows| {
            let mut f = Field::new(text, "后", page, shows, late);
            let whole = shows == Shows::Window(500) && text == long;
            let taken = f.cut();
            assert!(!taken.done || whole && page, "{late:?} {page} {shows:?}");
            assert_eq!(f.all(), format!("{text}后"));
        });
    }
}

// @Uat("KB-520")
#[test]
fn in_any_order_of_events_what_a_cut_takes_was_known() {
    let mut cut = 0;
    for seed in 0..20_000 {
        let mut dice = Dice(seed);
        // each character once: what was taken tells whether it was known. Else characters alike, and nobody touching the field
        let quiet = dice.roll(2) == 0;
        let alike = quiet && dice.roll(3) == 0;
        let mut text = Vec::new();
        for i in 0..dice.roll(40) {
            text.push(match dice.roll(9) {
                0 => "\n".to_string(),
                1 => "。".into(),
                2 if alike => "😀".into(),
                2 => char::from_u32(0x1F600 + i as u32).unwrap().into(),
                _ if alike => "哈".into(),
                _ => char::from_u32(0x4E00 + i as u32).unwrap().into(),
            });
        }
        let at = dice.roll(text.len() + 1);
        let shows =
            [Shows::Sentences, Shows::Paragraph, Shows::Window(2 + dice.roll(5)), Shows::Window(500)][dice.roll(4)];
        let late = [Some(6), Some(20), Some(100), Some(150), Some(400), None][dice.roll(6)];
        let mut f = Field::new(&text[..at].concat(), &text[at..].concat(), dice.roll(2) == 0, shows, late);
        let what = format!("seed {seed}: {text:?} at {at}, {shows:?} {late:?} {}", f.page);
        // typed just before, not told or told late
        for _ in 0..dice.roll(3) {
            f.write(Op::Insert("字".into()));
        }
        if dice.roll(4) == 0 {
            f.write(Op::Move(-1));
        }
        let moved_at = dice.roll(12);
        let mut looks = 0;
        let mut whole = None;
        let found = f.walk(Goal::Whole { cut: true }, |f| {
            looks += 1;
            if quiet || looks != moved_at {
                return;
            }
            match dice.roll(3) {
                // a tap, a selection, a message sent
                0 => {
                    f.at = 0;
                    f.at = [0, f.text.len()][dice.roll(2)];
                }
                1 => f.selected = true,
                _ => {
                    f.text.clear();
                    f.at = 0;
                }
            }
            f.tell(false);
        });
        if found.done {
            whole = Some(found.text.clone());
            cut += 1;
        }
        // the keys pressed meanwhile come right after
        (0..found.presses).for_each(|_| f.write(Op::Delete));
        f.write(Op::Insert("键".into()));
        let was = f.all();
        f.settle();
        let deleted = f.deleted.clone();
        match whole {
            None => assert_eq!(deleted, "", "{what}"),
            Some(t) if quiet => assert_eq!((t, f.all()), (was, "键".into()), "{what}"),
            Some(t) => assert!(t.contains(&deleted), "{what}: {deleted:?} of {t:?}"),
        }
        assert!(f.all().contains('键'), "{what}");
    }
    assert!(cut > 5000, "{cut} cut at all");
}

#[test]
fn what_follows_a_cursor_at_the_start_is_known_and_after_text_nothing() {
    each(|page, shows| {
        let mut f = Field::new("", "一句。😀两句\n三", page, shows, LATE);
        let found = f.walk(Goal::After, |_| {});
        assert_eq!((found.text.as_str(), found.presses), ("一句。😀两句\n三", 8), "{page} {shows:?}");
        f.settle();
        assert_eq!(f.sides().1, "");
    });
}

// @Uat("TB-07")
#[test]
fn a_picture_after_the_cursor_or_too_much_to_delete_at_once_stays() {
    // no two places alike, or the walk could not tell one from the other
    let long: String = (0..PRESSES / 4).map(|i| format!("第{i}句。\n")).collect();
    for text in ["一\u{fffc}二", "\u{fffc}", &long] {
        for shows in [Shows::Sentences, Shows::Window(500)] {
            let mut f = Field::new("", text, true, shows, Some(1));
            assert!(!f.walk(Goal::After, |_| {}).done, "{shows:?}");
            f.settle();
            assert!(f.all() == text, "{shows:?}");
            assert_eq!(f.at, 0, "{shows:?}");
        }
    }
    let most: String = (0..PRESSES as u32).filter_map(|i| char::from_u32(0x4e00 + i)).collect();
    let mut f = Field::new("", &most, true, Shows::Window(500), Some(1));
    assert_eq!(f.walk(Goal::After, |_| {}).presses, PRESSES as u32);
    let mut f = Field::new("", &most, true, Shows::Window(500), Some(1));
    assert_eq!(f.cut().text, most);
    let mut f = Field::new("", &long, true, Shows::Window(500), Some(1));
    assert!(!f.cut().done);
    assert!(f.all() == long && f.at == 0, "a cut too long goes nowhere");
    // a copy deletes nothing
    let mut f = Field::new("", &long, true, Shows::Window(500), Some(1));
    assert!(f.walk(Goal::Whole { cut: false }, |_| {}).done);
}

#[test]
fn the_fields_edges_are_past_what_is_shown() {
    each(|page, shows| {
        for start in [true, false] {
            let mut f = Field::new("一。二。三。四。\n五😀", "六\n七。八。\n\n九👨‍👩‍👧", page, shows, LATE);
            assert!(f.walked(Goal::Edge { start }).done, "{page} {shows:?}");
            let (before, after) = f.sides();
            assert!(if start { before.is_empty() } else { after.is_empty() }, "{page} {shows:?} {before}|{after}");
        }
    });
}

#[test]
fn the_cursor_goes_by_lines_keeping_its_column() {
    let lines = |lines, column, edge| Goal::Lines { lines, column, edge };
    let to = |f: &mut Field, goal| {
        let found = f.walked(goal);
        assert!(found.done);
        (f.sides().0, found.column)
    };
    each(|page, shows| {
        let new = |before: &str, after: &str| Field::new(before, after, page, shows, LATE);
        let mut f = new("第一行长。字\n二\n第三😀行", "长\n四四四四四四");
        assert_eq!(to(&mut f, lines(-1, None, true)), ("第一行长。字\n二".into(), 4), "{page} {shows:?}");
        assert_eq!(to(&mut f, lines(-1, Some(4), true)), ("第一行长".into(), 4));
        // the first line: to its start, or nowhere
        assert_eq!(to(&mut f, lines(-1, None, false)).0, "第一行长");
        assert_eq!(to(&mut f, lines(-1, None, true)).0, "");
        assert_eq!(to(&mut f, lines(2, Some(3), false)).0, "第一行长。字\n二\n第三😀");
        assert_eq!(to(&mut f, lines(1, None, false)).0, "第一行长。字\n二\n第三😀行长\n四四四");
        assert_eq!(to(&mut f, lines(1, None, false)).0, "第一行长。字\n二\n第三😀行长\n四四四");
        assert_eq!(to(&mut f, lines(1, None, true)).1, 3);
        assert_eq!(f.sides().1, "");
        // empty lines
        let mut f = new("甲乙\n\n", "丙丁");
        assert_eq!(to(&mut f, lines(-1, None, true)).0, "甲乙\n");
        assert_eq!(to(&mut f, lines(-1, None, true)).0, "");
    });
}

#[test]
fn a_swipe_takes_lines_as_the_text_shown_has_them() {
    let text = || "第一行\n二\n第三行".to_string();
    assert_eq!(swipe_lines(text(), 1, -1), 4);
    assert_eq!(swipe_lines(text(), 4, -1), 8);
    // no line above in what is shown: as it was
    assert_eq!(swipe_lines(text(), 8, -1), 8);
    assert_eq!(swipe_lines(text(), 8, 1), 4);
    assert_eq!(swipe_lines(text(), 5, 1), 3);
    assert_eq!(swipe_lines(text(), 2, 1), 0);
}
