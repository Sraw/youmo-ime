//! The keyboard's sizes, its style and the 按键字符和快捷键 page's tabs as Kotlin's ime-core has them (parity/panels/). A fraction is told by its bits.

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use choices::{constant, named};
use keys::{or_null, said, same};
use youmo_board::code_row;
use youmo_board::im_keyboards::Layout as ImLayout;
use youmo_board::key_lists::KeyLists;
use youmo_board::keyboard_sizes::{self, KeyboardSizes, Room, Setting};
use youmo_board::keyboard_style::{self, KeyboardStyle, Split060, StyleState, Under};
use youmo_board::shortcut_pages::{self, APP, Page};
use youmo_board::swipe_slots::SwipeSlots;
use youmo_scene::engine::env::Env;
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{Fragment, Layout};
use youmo_scene::layout::reader;
use youmo_scene::theme::model::KeyboardSizes as ThemeSizes;
use youmo_scene::theme::values::Twin;

const LAYOUTS: [ImLayout; 12] = [
    ImLayout::Text,
    ImLayout::Pinyin14,
    ImLayout::Pinyin18,
    ImLayout::PinyinNine,
    ImLayout::Shuangpin18,
    ImLayout::Shuangpin14,
    ImLayout::ShuangpinNine,
    ImLayout::Shuangpin17,
    ImLayout::ZhuyinNine,
    ImLayout::ZhuyinFull,
    ImLayout::EnglishNine,
    ImLayout::Stroke,
];
const STYLES: [KeyboardStyle; 4] =
    [KeyboardStyle::Normal, KeyboardStyle::Split, KeyboardStyle::Floating, KeyboardStyle::OneHanded];
const UNDERS: [Under; 4] = [Under::Normal, Under::Split, Under::OneHandedOverNormal, Under::OneHandedOverSplit];

fn numbers<T: std::str::FromStr<Err: std::fmt::Debug>>(s: &str) -> Vec<T> {
    s.split(' ').filter(|n| !n.is_empty()).map(|n| n.parse().unwrap()).collect()
}

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn bits(v: f64) -> i64 {
    v.to_bits() as i64
}

fn bits32(v: f32) -> i32 {
    v.to_bits() as i32
}

// @Uat("SP-107")
#[test]
fn heights_as_kotlin() {
    same("panels/code-row-height", |f| {
        let layout = named(&LAYOUTS, f[0]).unwrap();
        said![code_row::keyboard_dp(layout, f[1] == "1"), code_row::strip_dp(layout)]
    });
    same("panels/height-levels", |f| {
        let (portrait, landscape) = (int(f[0]), int(f[1]));
        let level = f64::from(landscape) + f64::from(portrait) / 100.0;
        let [phone, large] = [false, true].map(|large| bits(keyboard_sizes::landscape_row_dp(level, large)));
        let nearest = keyboard_sizes::nearest_level(portrait, landscape);
        said![phone, large, nearest, keyboard_sizes::is_compact(portrait, landscape)]
    });
    same("panels/level-pick", |f| {
        let row = |s: &str| <[i32; 3]>::try_from(numbers(s)).unwrap();
        said![keyboard_sizes::nearest(row(f[0]), &f[1].split('/').map(row).collect::<Vec<_>>())]
    });
    same("panels/height-cap", |f| {
        let [available, bars, bottom_padding, handle] = [1, 2, 3, 4].map(|i| int(f[i]));
        let rows = keyboard_sizes::row_units(&numbers(f[5]));
        let room = Room { available, bars, bottom_padding, handle, rows, density: f[6].parse().unwrap() };
        let keys = keyboard_sizes::keys_height(int(f[0]), &room);
        said![bits(rows), keys, keyboard_sizes::ime_room(available, bars, bottom_padding, f[7] == "1")]
    });
}

#[test]
fn sizes_as_kotlin() {
    let setting = |s: &str| {
        let n = numbers(s);
        Setting { follow: n[0] == 1, portrait: n[1], landscape: n[2] }
    };
    let twin = |s: &str| (s != "null").then(|| numbers(s)).map(|n| Twin { portrait: n[0], landscape: n[1] });
    same("panels/keyboard-sizes", |f| {
        let s = KeyboardSizes {
            height: setting(f[0]),
            side_padding: setting(f[1]),
            bottom_padding: setting(f[2]),
            bottom_flush: f[3] == "1",
            bottom_over: [None; 2],
            theme: ThemeSizes { height: twin(f[4]), side_padding: twin(f[5]), bottom_padding: twin(f[6]) },
        };
        let (screen, width, density) = (int(f[7]), int(f[8]), f[9].parse().unwrap());
        let mut out = Vec::new();
        for turned in [false, true] {
            out.extend([false, true].map(|large| s.height_px(screen, turned, density, large).to_string()));
            out.extend(said![
                s.percent_height_px(screen, width, turned),
                bits(s.side_padding_dp(turned)),
                bits(s.bottom_padding_dp(turned))
            ]);
        }
        out.extend(said![s.flush(false), s.compact()]);
        out
    });
}

#[test]
fn style_as_kotlin() {
    same("panels/keyboard-style", |f| {
        let state = StyleState::of(named(&STYLES, f[0]), named(&UNDERS, f[1]), f[2] == "SPLIT");
        let after = STYLES.map(|to| state.set(to));
        let states = [&[state][..], &after, &[state.floating_off(), state.one_handed_off()]].concat();
        states.iter().map(|s| format!("{} {}", constant(s.style()), constant(s.under()))).collect()
    });
    same("panels/keyboard-style-default", |f| said![keyboard_style::default_splits(f[0] == "1", int(f[1]))]);
    same("panels/keyboard-style-060", |f| {
        let split = named(&[Split060::Auto, Split060::Always, Split060::Off], f[0]).unwrap();
        let shapes = keyboard_style::from_060(split, f[1] == "1", f[2] == "1");
        shapes.into_iter().flat_map(|(s, u)| [or_null(s.map(constant)), or_null(u.map(constant))]).collect()
    });
}

fn read(layout: &str, fragment: &str) -> Option<(Layout, OMap<String, Fragment>)> {
    let fragment = reader::fragment(fragment).or_null().map(|f| ("bottom".into(), f));
    Some((reader::layout(layout).or_null()?, fragment.into_iter().collect()))
}

#[test]
fn row_units_as_kotlin() {
    same("panels/row-units", |f| match read(f[0], f[1]) {
        Some((layout, fragments)) => {
            said![bits(keyboard_sizes::layout_row_units(&layout, &fragments, &Env::new(1080.0, 720.0, 2.625)))]
        }
        None => said!["failed"],
    });
}

fn told(p: &Page) -> Vec<String> {
    let row = |r: &Vec<shortcut_pages::Key>| {
        r.iter().map(|k| format!("{}={}", k.label, k.name)).collect::<Vec<_>>().join(" ")
    };
    said![
        p.form,
        p.rows.iter().map(row).collect::<Vec<_>>().join("/"),
        p.left_aligned,
        or_null(p.title.as_ref()),
        or_null(p.layout()),
        p.names().collect::<Vec<_>>().join(" "),
    ]
}

#[test]
fn shortcut_pages_as_kotlin() {
    same("panels/shortcut-pages", |f| told(&APP[f[0].parse::<usize>().unwrap()]));
    same("panels/shortcut-layout-page", |f| {
        let Some((layout, fragments)) = read(f[1], f[2]) else { return said!["failed"] };
        let page = shortcut_pages::of(f[0], "名", &layout, &fragments);
        let pages = shortcut_pages::all(&[page.clone(), Page { form: "layout:other".into(), ..page.clone() }]);
        let forms = pages.iter().map(|p| p.form.as_str()).collect::<Vec<_>>().join(" ");
        let shared = [&page, &APP[0]].map(|p| or_null(shortcut_pages::shared_with(p, f[3], &pages).map(|p| &p.form)));
        [told(&page), vec![forms], shared.into()].concat()
    });
    same("panels/shortcut-edited", |f| {
        let lists = KeyLists::parse(f[2], true).unwrap_or_default();
        said![shortcut_pages::edited(&APP[f[0].parse::<usize>().unwrap()], &SwipeSlots::parse(f[1]), &lists)]
    });
}

#[test]
fn page_places_as_kotlin() {
    same("panels/page-places", |f| {
        let place = |l: &str| {
            let (name, at) = l.split_once(' ').unwrap();
            let at = numbers(at);
            (name.to_owned(), (at[0], at[1]))
        };
        let places = f[1].lines().map(place).collect();
        let placed = shortcut_pages::place(&APP[f[0].parse::<usize>().unwrap()], &places);
        let row = |r: &Vec<(f32, f32)>| {
            let at: Vec<String> = r.iter().map(|p| format!("{}:{}", bits32(p.0), bits32(p.1))).collect();
            let pieces = shortcut_pages::pieces(r);
            let pieces: Vec<String> =
                pieces.iter().map(|p| format!("{}:{}", or_null(p.key), bits32(p.weight))).collect();
            format!("{}|{}", at.join(" "), pieces.join(" "))
        };
        let mut out = said![bits(placed.span)];
        out.extend(placed.rows.iter().map(|r| or_null(r.as_ref().map(row))));
        out
    });
}

// contract: the scene's layout check cannot read the board's sizes, so its copies of them are held here
#[test]
fn the_layout_check_measures_at_the_boards_heights() {
    use youmo_scene::layout::check::{self, Screen};
    let [compact, standard] = [keyboard_sizes::LEVELS[keyboard_sizes::COMPACT], keyboard_sizes::LEVELS[2]];
    let rows = keyboard_sizes::LANDSCAPE_ROWS;
    let turned =
        |large: bool, level: [i32; 2]| rows * keyboard_sizes::landscape_row_dp(f64::from(level[1]), large) as i32;
    let tall = Screen { width_dp: 412, turned: false, tall_dp: 915 };
    assert_eq!(check::keys_dp(&tall, false), 915 * standard[0] / 100);
    assert_eq!(check::keys_dp(&tall, true), 915 * compact[0] / 100);
    let phone = Screen { width_dp: 800, turned: true, tall_dp: 360 };
    assert_eq!(check::keys_dp(&phone, false), turned(false, standard));
    assert_eq!(check::keys_dp(&phone, true), turned(false, compact));
    let side = keyboard_sizes::LARGE_SHORT_SIDE_DP;
    let large = Screen { width_dp: side * 2, turned: true, tall_dp: side };
    assert!(large.large() && !Screen { tall_dp: side - 1, ..large }.large());
    assert_eq!(check::keys_dp(&large, false), turned(true, standard));
    assert_eq!(check::keys_dp(&large, true), turned(true, compact));
    assert_eq!(check::LOWEST_DP, rows * keyboard_sizes::MIN_ROW_DP);
}
