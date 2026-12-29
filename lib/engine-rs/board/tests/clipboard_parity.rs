//! The clipboard panel's pages, 切词 and search as Kotlin's ime-core has them (parity/panels/).

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use std::collections::HashMap;

use choices::list;
use keys::{or_null, said, same};
use youmo_board::clipboard_chunks::{self, SwipePick};
use youmo_board::clipboard_pages::{self, ClipboardAction, ClipboardPage};
use youmo_board::clipboard_search::{self, ClipboardSearch};
use youmo_engine::pinyin::syllables;

const PAGES: [ClipboardPage; 2] = [ClipboardPage::Recent, ClipboardPage::Favorites];

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn text(s: &[u16]) -> String {
    String::from_utf16(s).unwrap()
}

fn joined(of: impl IntoIterator<Item = impl ToString>, by: &str) -> String {
    of.into_iter().map(|i| i.to_string()).collect::<Vec<_>>().join(by)
}

fn numbers<T: std::str::FromStr<Err: std::fmt::Debug>>(s: &str) -> Vec<T> {
    list(s, ' ').iter().map(|n| n.parse().unwrap()).collect()
}

#[test]
fn pages_as_kotlin() {
    same("panels/clipboard-pages", |f| {
        let b: Vec<bool> = f[0].bytes().map(|c| c == b'1').collect();
        let page = PAGES[usize::from(b[0])];
        let limit = i32::from_str_radix(&f[0][6..], 2).unwrap();
        let back_from = b[2].then(|| PAGES[usize::from(b[3])]);
        let mut actions = clipboard_pages::actions(page, b[3], b[4], b[5], false);
        // the folders', which Kotlin's had not
        actions.retain(|a| !matches!(a, ClipboardAction::FavoriteTo | ClipboardAction::MoveTo));
        let read_out = actions.iter().filter(|a| a.read_out());
        said![
            format!("{:?}", clipboard_pages::opening(page, 2, limit.into(), b[1], back_from)),
            format!("{:?}", clipboard_pages::shows(page, b[1], b[2])),
            format!("{:?}", clipboard_pages::favorites_empty(b[1], limit)),
            clipboard_pages::returns_after_paste(b[1], b[2]),
            format!("{:?}", clipboard_pages::unfavorited(b[1], b[2])),
            joined(actions.iter().map(|a| format!("{a:?}")), " "),
            joined(read_out.map(|a| format!("{a:?}")), " "),
        ]
    });
    same("panels/clipboard-searched", |f| {
        let (recent, favorites) = (list(f[0], ' '), list(f[1], ' '));
        let n: usize = f[2].parse().unwrap();
        let masked = |e: &String| e.starts_with('*');
        said![joined(clipboard_pages::searched(PAGES[n / 2], n % 2 == 1, &recent, &favorites, masked, |e| e), " ")]
    });
    for name in ["panels/clipboard-excerpt", "panels/clipboard-excerpt-astral"] {
        same(name, |f| {
            let (lines, chars) = (f[2].parse().unwrap(), f[3].parse().unwrap());
            said![text(&clipboard_pages::excerpt(&utf16(f[0]), f[1] == "1", lines, chars))]
        });
    }
}

// @Uat("TB-44", "TB-46")
#[test]
fn chunks_as_kotlin() {
    // each code point on its own: a 汉字 is asked of the model, a Latin letter is kept apart from an a
    let none = HashMap::new();
    let is = |han: bool, c: u32| {
        let Some(c) = char::from_u32(c) else { return false };
        if han {
            return !clipboard_chunks::han_runs(&utf16(&c.to_string())).is_empty();
        }
        let t = utf16(&format!("a a {c}"));
        let all = clipboard_chunks::chunks(&t, &none);
        all.len() == 3 && clipboard_chunks::join(&t, &all, &[0, 2]).contains(&b' '.into()) && !c.is_numeric()
    };
    same("panels/clipboard-scripts", |f| {
        let has = |c| is(f[0] == "han", c);
        let edges = (0..0x33000).scan(false, |was, c| {
            let now = has(c);
            Some((std::mem::replace(was, now) != now).then_some(c))
        });
        said![joined(edges.flatten().map(|c| format!("{c:x}")), " ")]
    });
    same("panels/clipboard-chunks", |f| {
        let t = utf16(f[0]);
        let words =
            f[1].split('/').filter_map(|w| w.split_once(' ')).map(|(run, b)| (utf16(run), numbers(b))).collect();
        let all = clipboard_chunks::chunks(&t, &words);
        let picked: Vec<usize> = numbers(f[3]).into_iter().filter(|&i| i < all.len()).collect();
        said![
            joined(clipboard_chunks::han_runs(&t).iter().map(|r| text(r)), "/"),
            joined(all.iter().map(|c| format!("{}-{}", c.start, c.end)), " "),
            clipboard_chunks::cut(&t, f[2].parse().unwrap()).len(),
            text(&clipboard_chunks::join(&t, &all, &picked)),
        ]
    });
}

const READINGS: [(char, &str); 12] = [
    ('公', "gong"),
    ('园', "yuan"),
    ('行', "xing hang heng"),
    ('略', "lve"),
    ('虐', "nve"),
    ('長', "chang zhang"),
    ('安', "an"),
    ('西', "xi"),
    ('先', "xian"),
    ('𬭚', "chun"),
    ('嗯', "n ng"),
    ('Ａ', "A a"),
];

#[test]
fn search_as_kotlin() {
    let ids = |readings: &str| readings.split(' ').map(|r| syllables().id(r)).collect();
    let search = ClipboardSearch::of(&READINGS.map(|(c, r)| (c.into(), ids(r))).into());
    same("panels/clipboard-search", |f| {
        let texts: Vec<Vec<u16>> = f[0].split('|').map(utf16).collect();
        let hits = search.search(texts.iter().map(Vec::as_slice), f[1], f[2].parse().unwrap(), || true);
        let excerpt = |(i, at): &(usize, _)| {
            let (shown, at) = clipboard_search::excerpt(&texts[*i], at, f[3].parse().unwrap(), f[4].parse().unwrap());
            format!("{} {}-{}", text(&shown), at.start, at.end)
        };
        said![
            clipboard_search::letters(f[1]),
            joined(hits.iter().map(|(i, at)| format!("{i}:{}-{}", at.start, at.end)), " "),
            joined(hits.iter().map(excerpt), "|"),
        ]
    });
}

#[test]
fn a_stale_search_stops() {
    let texts = [utf16("a"), utf16("a"), utf16("a")];
    let mut asked = 0;
    let hits = ClipboardSearch::default().search(texts.iter().map(Vec::as_slice), "a", 9, || {
        asked += 1;
        asked < 3
    });
    assert_eq!((hits.len(), asked), (2, 3));
}

#[test]
fn a_reading_off_the_syllable_table_is_left_out() {
    let gong = syllables().id("gong");
    let search = ClipboardSearch::of(&[('公' as u32, vec![i32::MAX, -1, gong])].into());
    assert_eq!(search.find(&utf16("公园"), "gong"), Some(0..1));
}

// @Uat("TB-49")
#[test]
fn sweeps_as_kotlin() {
    same("panels/swipe-pick", |f| {
        let pick = SwipePick::new(f[0].parse().unwrap(), numbers(f[1]), f[2].parse().unwrap());
        said![joined(pick.to(f[3].parse().unwrap()), " ")]
    });
    same("panels/swipe-start", |f| {
        let n: Vec<i32> = f.iter().map(|s| s.parse().unwrap()).collect();
        let at = |i: usize| n[i] as f32;
        let slop = at(2).max(0.0);
        let scroll = clipboard_chunks::scroll_direction(at(5), (at(3) - 3.0, at(4) + 3.0), n[6], n[7], slop);
        said![or_null(clipboard_chunks::starts_swipe(at(0), at(1), slop)), scroll]
    });
}
