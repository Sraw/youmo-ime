//! The candidate bar for Android (the board crate's `bar_layout`, `expanded_layout`, `expanded_zones`, `bar_state`,
//! `idle_bar`, `hide_swipe`, `toolbar`, `calculation`): Kotlin's `RustBar` through plain JNI, as every key lays the bar
//! out, the rest through [crate::policy_door]. Only a word too long for the bar is asked of Kotlin from inside a call:
//! how wide its starts are, which calls nothing here.

use jni_sys::{
    JNIEnv, jboolean, jclass, jdouble, jfloat, jfloatArray, jint, jintArray, jmethodID, jobject, jsize, jstring, jvalue,
};
use std::ffi::c_void;
use std::sync::OnceLock;
use youmo_board::bar_layout::{self as bar, Fit, WordWidths};
use youmo_board::bar_state::{BarState, ExpandButton};
use youmo_board::calculation::{self, Worked};
use youmo_board::expanded_layout::{self as expanded, FilterBar, Spans};
use youmo_board::expanded_zones::{self as zones, Zone, ZonesHint};
use youmo_board::filter_kind::FilterKind;
use youmo_board::hide_swipe::{self, Does};
use youmo_board::idle_bar::{self, Display, IdleBar};
use youmo_board::im_keyboards::Layout;
use youmo_board::key_gesture::{Event, GestureType};
use youmo_board::letter_board::chaizi_key;
use youmo_board::stroke_lift::StrokeLift;
use youmo_board::toolbar::{self, Button, Moved, Place, Room, Situation, ToolbarConfig};
use youmo_engine::reading::ReadingStyle;
use youmo_scene::engine::bar_look::{ToolIconRule, icon_percent as percent_of};

use crate::board_door::units;
use crate::jni_door::method;
use crate::policy_door::{In, Out};
use crate::touch_door::{bind, guarded, ids, thrown};

/// RustBar's and RustBarRules' ops.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        40 => {
            let button = hide_swipe::Button {
                width: i.number() as i32,
                height: i.number() as i32,
                threshold_x: i.float(),
                threshold_y: i.float(),
            };
            let (offers, rtl) = (i.flag(), i.flag());
            let answer = hide_swipe::of(&gesture(i), button, offers, rtl);
            let does = answer.does.map_or(-1, |d| if d == Does::Hide { 0 } else { 1 });
            o.number(does).maybe(answer.turn.map(|t| t.to_string()).as_deref())
        }
        41 => o.flag(hide_swipe::hides(&gesture(i))),
        42 => o.flag(idle_bar::clip_recent(i.number(), i.number())),
        43 => o.text(&idle_bar::clip_preview(&i.text(), i.flag())),
        44 => {
            match calculation::of(&i.units().unwrap_or_default(), i.flag(), i.units().and_then(|a| a.first().copied()))
            {
                Some(w) => o.text(&w.result).units(Some(&w.sum)).text(&w.appended()),
                None => o.maybe(None),
            }
        }
        45 => {
            let config = ToolbarConfig::parse(&i.text());
            let layout = config.layout(&Situation {
                voice: i.flag(),
                trad_simp: i.flag(),
                one_handed: i.flag(),
                keyboards: i.flag(),
                handwriting: i.flag(),
                word_hint: i.flag(),
                full_width: i.flag(),
                punctuation: i.flag(),
                number_row: i.flag(),
                menu_hidden: i.flag(),
            });
            let o = o.buttons(&layout.toolbar).buttons(&layout.pinned).buttons(&layout.unavailable);
            o.buttons(&layout.left).flag(layout.menu).buttons(&layout.panel).flag(layout.arranged)
        }
        46 => o.flag(toolbar::word_hint_offered(&i.text(), i.number())),
        50 => o.text(toolbar::reading_flipped(&i.text(), &i.text())),
        51 => {
            let (im, kind) = (i.text(), Layout::ALL[i.number() as usize]);
            o.number(chaizi_key(&im, kind, i.flag(), i.flag()).unwrap_or(-1))
        }
        48 | 49 => {
            let (mode, system) = (i.text(), Some(i.flag()));
            if op == 48 {
                o.text(toolbar::feedback_flipped(&mode, system))
            } else {
                o.flag(toolbar::feedback_on(&mode, system))
            }
        }
        47 => {
            let (toolbar, pinned, left) = (i.buttons(), i.buttons(), i.buttons());
            let (row, preferred, reserved) = (i.number() as i32, i.number() as i32, i.number() as i32);
            let layout = toolbar::Layout {
                toolbar,
                pinned,
                left,
                unavailable: vec![],
                menu: i.flag(),
                arranged: i.flag(),
                panel: vec![],
                first: 0,
            };
            let slots = layout.slots(row, preferred, reserved);
            let o = o.number(slots.count).number(slots.cell_px).buttons(&slots.toolbar).buttons(&slots.overflow);
            o.flag(slots.menu).flag(slots.more_only).flag(slots.addresses).flag(slots.digits)
        }
        52 => {
            let config = ToolbarConfig::parse(&i.text());
            let p = config.page(i.room(), |_| true);
            let o = o.number(p.slots.count).number(p.slots.cell_px).buttons(&p.layout.left).buttons(&p.slots.toolbar);
            o.buttons(&p.layout.pinned).buttons(&p.slots.overflow).buttons(&p.layout.panel).buttons(&p.hidden)
        }
        53 => {
            let (raw, button) = (i.text(), Button::ALL[i.number() as usize]);
            let (to, at) = (Place::ALL[i.number() as usize], usize::try_from(i.number()).ok());
            let (config, room, here) = (ToolbarConfig::parse(&raw), i.room(), i.here());
            // room for it with every button on offer, those it sends away of the ones here
            let fits = config.moved(button, to, at, room, |_| true).is_some();
            o.moved(config.moved(button, to, at, room, here).filter(|_| fits), &raw)
        }
        54 => {
            let (raw, button, right) = (i.text(), Button::ALL[i.number() as usize], i.flag());
            o.moved(ToolbarConfig::parse(&raw).stepped(button, right, i.room(), |_| true), &raw)
        }
        55 => {
            let (config, button) = (ToolbarConfig::parse(&i.text()), Button::ALL[i.number() as usize]);
            let room = i.room();
            let Some(m) = config.menu(button, room, |_| true) else { return o.flag(false) };
            let here = config.menu(button, room, i.here()).and_then(|m| m.here);
            let o = o.flag(true).number(here.map_or(-1, |p| p as i32)).flag(m.steps[0]).flag(m.steps[1]);
            let o = o.number(m.places.len() as i32);
            o.all(m.places, |o, (place, fits)| o.number(place as i32).flag(fits)).flag(m.two_free)
        }
        58 => {
            let (config, button) = (ToolbarConfig::parse(&i.text()), Button::ALL[i.number() as usize]);
            o.flag(toolbar::long_press_is_menu(button, config.place(button)))
        }
        56 => {
            let (which, stored) = (i.number(), i.text());
            match which {
                0 => o.text(&ToolbarConfig::parse(&stored).with_handwriting_pinned().serialize()),
                1 => o.text(&ToolbarConfig::parse(&stored).with_handwriting_offered().serialize()),
                _ => o.flag(toolbar::handwriting_never_offered(&stored, i.flag())),
            }
        }
        57 => o.flag(idle_bar::swiped_across(i.float(), i.float(), i.float())),
        59 => o.flag(ToolbarConfig::parse(&i.text()).shows(Button::ALL[i.number() as usize])),
        _ => unreachable!("RustBarRules' op {op}"),
    }
}

/// RustExpandedZones' ops: 展开候选's two parts.
pub(crate) fn zones_answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        530 => o.flag(zones::split(FilterBar::of_code(i.number() as i32), i.flag(), i.flag(), i.flag())),
        531 => o.flag(zones::zone(i.float(), i.float()) == Zone::Draw),
        532 => o.text(&StrokeLift::of(&i.text()).px(i.float(), i.float()).to_string()),
        533 => {
            let kind = if i.flag() { FilterKind::Tones } else { FilterKind::Strokes };
            o.maybe(zones::drawn(kind, &i.many(|i| i.float())).as_deref())
        }
        // RustBarRules' last two, past where its own numbers end
        538 => {
            let (row, cell, left, right) = (i.float(), i.float(), i.number() as usize, i.number() as usize);
            // as many as Kotlin asked for
            o.all(toolbar::spread(row, cell, left, right, [i.float(), i.float()]), |o, s| {
                o.number(s.at.round() as i32).number(s.from.round() as i32).number(s.to.round() as i32)
            })
        }
        539 => {
            let (config, button) = (ToolbarConfig::parse(&i.text()), Button::ALL[i.number() as usize]);
            let (open, even, x) = (i.flag(), i.flag(), i.float());
            let (place, at) = config.held_over(button, open, even, x, i.room(), |_| true);
            o.number(place as i32).number(at as i32)
        }
        534 => o.flag(ZonesHint::parse(&i.text()).due()),
        535 => {
            let (stored, gone) = (i.text(), i.number());
            o.text(&ZonesHint::parse(&stored).shown((gone >= 0).then_some(gone)).serialize())
        }
        536 => o.all(zones::hint_colors(i.number() as u32, i.number() as u32, i.number() as u32), |o, c| {
            o.number(c as i32)
        }),
        537 => o
            .text(&zones::DRAW_SHARE.to_string())
            .number(zones::FADE_IN_MS as i32)
            .number(zones::STAY_MS as i32)
            .number(zones::FADE_OUT_MS as i32),
        _ => unreachable!("RustExpandedZones' op {op}"),
    }
}

fn gesture(i: &mut In) -> Event {
    Event {
        kind: [GestureType::Down, GestureType::Move, GestureType::Up][i.number() as usize],
        cancelled: i.flag(),
        x: i.float(),
        y: i.float(),
        total_x: i.number() as i32,
        total_y: i.number() as i32,
        swiped_x: false,
        consumed: false,
        count_x: 0,
        count_y: 0,
        swiped_y: false,
        count_cross_y: 0,
        tap_gone: false,
        last_finger: true,
    }
}

impl In<'_> {
    pub(crate) fn float(&mut self) -> f32 {
        self.text().parse().expect("a float")
    }

    fn room(&mut self) -> Room {
        Room {
            row_px: self.number() as i32,
            preferred_px: self.number() as i32,
            menu: self.flag(),
            reserved: self.number() as i32,
            digits: self.flag(),
        }
    }

    /// The buttons the keyboard shows somewhere now, told of; none, the settings page's: all.
    fn here(&mut self) -> impl Fn(Button) -> bool {
        let here = self.buttons();
        // ⋯ is never one of a moment
        move |b| here.is_empty() || here.contains(&b) || b == Button::More
    }

    // ToolbarButton's ordinals are Button::ALL's, held by RustBarTest
    fn buttons(&mut self) -> Vec<Button> {
        self.many(|i| Button::ALL[i.number() as usize])
    }
}

impl Out {
    fn moved(self, moved: Option<Moved>, raw: &str) -> Self {
        let stored = moved.as_ref().map(|m| m.stored(raw));
        self.maybe(stored.as_deref()).buttons(&moved.map_or(vec![], |m| m.displaced))
    }

    fn buttons(self, buttons: &[Button]) -> Self {
        let place = |b: &Button| Button::ALL.iter().position(|a| a == b).unwrap_or_default() as i32;
        self.number(buttons.len() as i32).all(buttons, |o, b| o.number(place(b)))
    }
}

/// What RustBarState.kt's classes keep here, told in numbers alone: every key tells the first two.
pub(crate) enum Kept {
    Face(BarState),
    Expand(ExpandButton),
    Idle(Box<IdleBar>),
}

impl Kept {
    pub(crate) fn new(kind: jint) -> Self {
        match kind {
            20 => Self::Face(BarState::default()),
            21 => Self::Expand(ExpandButton::default()),
            _ => Self::Idle(Box::default()),
        }
    }

    pub(crate) fn tell(&mut self, op: jint, a: i64, b: i64) -> i64 {
        let on = a != 0;
        match self {
            Self::Face(s) => {
                match op {
                    0 => s.preedit(on),
                    1 => s.candidates(on),
                    2 => s.panel_opened(),
                    _ => s.window_closed(),
                };
                s.face() as i64
            }
            Self::Expand(s) => {
                match op {
                    0 => s.updated(on),
                    1 => s.attached(),
                    _ => s.detached(on),
                };
                s.state() as i64
            }
            Self::Idle(s) => told(s, op, a, b),
        }
    }
}

fn told(s: &mut IdleBar, op: jint, a: i64, b: i64) -> i64 {
    let on = a != 0;
    let shown = |d: Option<Display>| d.map_or(-1, |d| d as i64);
    match op {
        0 => return shown(s.decide(on)),
        1 => return shown(s.menu_tapped(a)),
        2 => s.copied(on, b),
        3 => s.drop_clip(),
        4 => s.field_started(on, b != 0),
        5 => s.layout_switched(on),
        6 => s.keyboards_remade(),
        7 => s.ask_number_row(on),
        8 => s.inline_suggestions(on),
        // its words stay with Kotlin
        9 => s.offer(Worked { result: String::new(), sum: vec![] }, a as i32, b != 0),
        10 => return s.drop_calculation().into(),
        11 => return s.cursor_moved(a as i32, b as i32).into(),
        12 => return s.offers_number_row().into(),
        15 => s.evenly(on),
        16 => s.addresses(on),
        14 => return shown(s.swiped(a)),
        _ => return s.wake_at(),
    }
    0
}

ids! {
    start: c"start", c"(I)F";
}

static IDS: OnceLock<Ids> = OnceLock::new();

/// Kotlin's `RustBar.Word`, for one call.
struct Word {
    env: *mut JNIEnv,
    word: jobject,
    start: jmethodID,
    whole: usize,
    width: f32,
    aside: f32,
}

impl Word {
    fn ask(&self, end: i32) -> f32 {
        // SAFETY: the env is the calling thread's; the method is the class's, its signature the argument's
        unsafe {
            if thrown(self.env) {
                return 0.0;
            }
            ((**self.env).v1_6.CallFloatMethodA)(self.env, self.word, self.start, &jvalue { i: end })
        }
    }
}

impl WordWidths for Word {
    fn line(&self, _: usize, _: Option<usize>) -> f32 {
        unreachable!("Kotlin's view measures its line")
    }

    // most words fit: told with the call
    fn start(&self, _: usize, end: usize) -> f32 {
        if end == self.whole { self.width } else { self.ask(end as i32) }
    }

    fn aside(&self, _: usize) -> f32 {
        self.aside
    }

    fn ellipsis(&self) -> f32 {
        self.ask(-1)
    }
}

/// # Safety
/// [env] the calling thread's, [word] a live `RustBar.Word`, [text] a live String.
unsafe extern "system" fn cut(
    env: *mut JNIEnv,
    _: jclass,
    word: jobject,
    text: jstring,
    room: jint,
    width: jfloat,
    aside: jfloat,
) -> jint {
    // SAFETY: as above
    let text = unsafe { units(env, text) };
    let Some(ids) = IDS.get() else { return -1 };
    let widths = Word { env, word, start: ids.start, whole: text.len(), width, aside };
    // SAFETY: as above
    unsafe { guarded(env, -1, || bar::cut_at(0, &text, room, &widths).map_or(-1, |at| at as jint)) }
}

/// [sizes]' first [measured] are what the words want, up to the first past the room; left as what they get. How many show.
///
/// # Safety
/// [env] the calling thread's, [sizes] a live int array.
unsafe extern "system" fn fit(
    env: *mut JNIEnv,
    _: jclass,
    sizes: jintArray,
    measured: jint,
    listed: jint,
    total: jint,
    width: jint,
    trailing: jint,
    least: jint,
    english: jboolean,
    fills: jboolean,
    most: jint,
) -> jint {
    let fit = Fit {
        width,
        trailing,
        least,
        english,
        listed: listed as usize,
        total: usize::try_from(total).ok(),
        fills,
        most: usize::try_from(most).unwrap_or(0),
    };
    // SAFETY: as above; a region past the array throws
    unsafe {
        // a negative count read as none: the region below throws for it
        let mut wanted = vec![0; usize::try_from(measured).unwrap_or(0)];
        ((**env).v1_6.GetIntArrayRegion)(env, sizes, 0, measured, wanted.as_mut_ptr());
        if thrown(env) {
            return 0;
        }
        let shown = guarded(env, Vec::new(), || fit.sizes(|i| wanted[i]));
        if !thrown(env) {
            ((**env).v1_6.SetIntArrayRegion)(env, sizes, 0, shown.len() as jsize, shown.as_ptr());
        }
        shown.len() as jint
    }
}

/// How many columns each word of [ems] but the last takes from [at] on, into [spans]; the last is read for the one before it,
/// and laid out too where it is the list's own last ([ends]).
///
/// # Safety
/// [env] the calling thread's, the arrays live, [spans] as long as [n].
unsafe extern "system" fn spans(
    env: *mut JNIEnv,
    _: jclass,
    columns: jint,
    at: jint,
    ems: jfloatArray,
    n: jint,
    ends: jboolean,
    spans: jintArray,
) {
    // SAFETY: as above; a region past an array throws
    unsafe {
        let mut words = vec![0.0; n.max(0) as usize];
        // a negative n throws here, as a region past the array
        ((**env).v1_6.GetFloatArrayRegion)(env, ems, 0, n, words.as_mut_ptr());
        if thrown(env) {
            return;
        }
        let taken = guarded(env, Vec::new(), || {
            let mut grid = Spans { columns: columns as usize, at: at as usize, row: 0 };
            let laid = words.len() - usize::from(!ends);
            (0..laid).map(|i| grid.next(words[i], words.get(i + 1).copied()) as jint).collect()
        });
        if !thrown(env) {
            ((**env).v1_6.SetIntArrayRegion)(env, spans, 0, taken.len() as jsize, taken.as_ptr());
        }
    }
}

extern "system" fn height_dp(_: *mut JNIEnv, _: jclass, text_sp: jint, pinyin: jboolean, percent: jdouble) -> jint {
    bar::height_dp(text_sp, if pinyin { ReadingStyle::Pinyin } else { ReadingStyle::Off }, percent)
}

extern "system" fn padding_dp(_: *mut JNIEnv, _: jclass, text_sp: jint) -> jint {
    bar::padding_dp(text_sp)
}

extern "system" fn english_slot(_: *mut JNIEnv, _: jclass, width: jint, trailing: jint) -> jint {
    bar::english_slot(width, trailing)
}

extern "system" fn columns(_: *mut JNIEnv, _: jclass, landscape: jboolean) -> jint {
    expanded::columns(landscape) as jint
}

extern "system" fn filter_bar_height(_: *mut JNIEnv, _: jclass, row: jint) -> jint {
    expanded::filter_bar_height(row)
}

extern "system" fn icon_side(
    _: *mut JNIEnv,
    _: jclass,
    dp: jint,
    percent: jdouble,
    cell: jint,
    row: jint,
    density: jfloat,
) -> jint {
    youmo_scene::engine::bar_look::icon_side(dp.into(), percent, cell, row, density.into())
}

/// # Safety
/// [env] the calling thread's, [im] a live String.
unsafe extern "system" fn filter_bar(env: *mut JNIEnv, _: jclass, im: jstring) -> jint {
    // SAFETY: as above
    let im = unsafe { units(env, im) };
    expanded::FilterBar::of(&String::from_utf16_lossy(&im)).code()
}

/// The icon [name]'s % by [rules], a `name\tscenes\tpercent` line each, the winning one last; 0 where they set none.
/// # Safety
/// [env] the calling thread's, [name] and [rules] live Strings.
unsafe extern "system" fn icon_percent(env: *mut JNIEnv, _: jclass, name: jstring, rules: jstring) -> f64 {
    // SAFETY: as above
    let (name, rules) = unsafe { (units(env, name), units(env, rules)) };
    let rules: Vec<ToolIconRule> = String::from_utf16_lossy(&rules)
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let (name, scenes) = (f.next()?.into(), f.next()?.into());
            Some(ToolIconRule { name, scenes, percent: f.next()?.parse().ok()? })
        })
        .collect();
    percent_of(&String::from_utf16_lossy(&name), &rules).unwrap_or(0.0)
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let door = [
        method(
            b"cutAt\0",
            b"(Lorg/fcitx/fcitx5/android/engine/rs/RustBar$Word;Ljava/lang/String;IFF)I\0",
            cut as *mut c_void,
        ),
        method(b"fit\0", b"([IIIIIIIZZI)I\0", fit as *mut c_void),
        method(b"spans\0", b"(II[FIZ[I)V\0", spans as *mut c_void),
        method(b"height\0", b"(IZD)I\0", height_dp as *mut c_void),
        method(b"padding\0", b"(I)I\0", padding_dp as *mut c_void),
        method(b"slot\0", b"(II)I\0", english_slot as *mut c_void),
        method(b"columnsAcross\0", b"(Z)I\0", columns as *mut c_void),
        method(b"filterBarHeightOf\0", b"(I)I\0", filter_bar_height as *mut c_void),
        method(b"iconSideOf\0", b"(IDIIF)I\0", icon_side as *mut c_void),
        method(b"iconPercentOf\0", b"(Ljava/lang/String;Ljava/lang/String;)D\0", icon_percent as *mut c_void),
        method(b"filterBarOf\0", b"(Ljava/lang/String;)I\0", filter_bar as *mut c_void),
    ];
    // SAFETY: as above
    unsafe {
        let word = ((**env).v1_6.FindClass)(env, c"org/fcitx/fcitx5/android/engine/rs/RustBar$Word".as_ptr());
        if word.is_null() {
            return false;
        }
        let Some(ids) = Ids::of(env, word) else { return false };
        IDS.get_or_init(|| ids);
        bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustBar", &door).is_some()
    }
}
