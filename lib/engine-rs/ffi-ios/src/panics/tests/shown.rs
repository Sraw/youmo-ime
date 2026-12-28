//! The doors of the panels, the bar, the settings and what is drawn, for the table of [super::calls].

use super::{Door, ask, live_theme};
use crate::boards_door::*;
use crate::clock_door::*;
use crate::dictionaries_door::*;
use crate::fx_door::*;
use crate::kept_door::*;
use crate::key_lists_door::*;
use crate::last_commit_door::*;
use crate::layouts_door::*;
use crate::looks_door::*;
use crate::mark_offers_door::*;
use crate::menu_door::*;
use crate::methods_door::*;
use crate::nine_letters_door::*;
use crate::panels_door::*;
use crate::pet_door::*;
use crate::scene::*;
use crate::scheme_door::*;
use crate::settings_door::*;
use crate::sizes_door::*;
use crate::sticky_door::*;
use crate::style_door::*;
use crate::text_variables_door::*;
use crate::themes::*;
use crate::toggles_door::*;
use crate::unicode_door::*;
use crate::zones_door::*;
use std::collections::HashMap;
use std::sync::Arc;
use youmo_kept::clips::ClipCard;
use youmo_kept::panel::ClipChosen;

struct NoClock;

struct NoLogs;

impl crate::log_door::EngineLogs for NoLogs {
    fn log(&self, _: bool, _: String, _: String) {}
}

impl KeyClockPort for NoClock {
    fn now_ms(&self) -> i64 {
        0
    }
}

fn on<T: Send + Sync + 'static>(of: &Arc<T>, f: fn(&Arc<T>)) -> Box<dyn Fn()> {
    let of = of.clone();
    Box::new(move || f(&of))
}

fn text(t: &str) -> String {
    t.into()
}

fn style(name: &str) -> StoredStyle {
    StoredStyle { style: text(name), under: String::new() }
}

fn picks() -> RecentPicks {
    RecentPicks { texts: vec!["好".into()], times: vec![1] }
}

fn in_home() -> ClipChosen {
    ClipChosen { folder: "家".into(), kind: 0 }
}

fn of_the_panels(home: &str) -> Vec<Door> {
    let pieces = ClipPieces::new(text("好的"), 9, None);
    let clips = Clips::new(format!("{home}/clips"));
    let search = ClipSearch::new(clips.clone(), false, true, true, None).unwrap();
    let book = EmojiBook::new(String::new());
    let query = EmojiQuery::new();
    let fold = BarFold::new();
    let card = ClipCard { id: 1, shown: text("•"), time: 1, sensitive: true, masked: true, folder: text("") };
    vec![
        ("ClipPieces::new", Box::new(|| assert!(ClipPieces::new(text("好"), 9, None).texts().is_empty()))),
        ("ClipPieces::texts", on(&pieces, |p| assert!(p.texts().is_empty()))),
        ("ClipPieces::cut", on(&pieces, |p| assert!(!p.cut()))),
        ("ClipPieces::join", on(&pieces, |p| assert_eq!(p.join(vec![0]), ""))),
        ("ClipPieces::swept", on(&pieces, |p| assert_eq!(p.swept(vec![1], 0, 0), [1]))),
        ("starts_sweep", Box::new(|| assert!(starts_sweep(99.0, 0.0, 1.0).is_none()))),
        ("sweep_scrolls", Box::new(|| assert_eq!(sweep_scrolls(99.0, 0.0, 99.0, 99, 9, 1.0), 0))),
        ("ClipSearch::find", on(&search, |s| assert!(s.find(text("h"), 9, 99).is_empty()))),
        ("clip_actions", Box::new(move || assert!(clip_actions(false, card.clone(), false).is_empty()))),
        ("clip_chips", Box::new(|| assert!(clip_chips(true, vec![text("家")], 1).is_empty()))),
        ("clip_chosen_kept", Box::new(|| assert_eq!(clip_chosen_kept(in_home(), vec![text("家")], 1).folder, ""))),
        ("clip_targets", Box::new(|| assert!(clip_targets(vec![text("家")], None).is_empty()))),
        ("clip_folder_menu", Box::new(|| assert!(clip_folder_menu(vec![text("家")], text("家")).is_empty()))),
        (
            "clean_link",
            Box::new(|| assert_eq!(clean_link(text("https://a.com/?utm_source=x")), "https://a.com/?utm_source=x")),
        ),
        ("clip_page_shows", Box::new(|| assert_eq!(clip_page_shows(false, false, true), ""))),
        ("clip_shows_enter", Box::new(|| assert!(!clip_shows_enter(true, true)))),
        ("quick_list_opens", Box::new(|| assert!(!quick_list_opens(true, true, true)))),
        ("quick_list_closes", Box::new(|| assert!(!quick_list_closes(false, true)))),
        ("clip_favorites_empty", Box::new(|| assert_eq!(clip_favorites_empty(true, 1), ""))),
        ("Clips::restored", on(&clips, |c| assert!(!c.restored()))),
        ("Clips::lost", on(&clips, |c| assert!(!c.lost()))),
        ("EmojiBook::groups", on(&book, |b| assert!(b.groups().is_empty()))),
        ("EmojiBook::search", on(&book, |b| assert!(b.search(text("xiao")).is_empty()))),
        ("EmojiQuery::text", on(&query, |q| assert_eq!(q.text(), ""))),
        ("EmojiQuery::command", on(&query, |q| assert!(matches!(q.command("clear".into()), QueryOutcome::Swallowed)))),
        ("EmojiQuery::clear", on(&query, |q| q.clear())),
        ("EmojiQuery::letters", on(&query, |q| assert_eq!(q.letters(text("x")), QueryOutcome::Swallowed))),
        ("EmojiQuery::backspace", on(&query, |q| assert_eq!(q.backspace(false), QueryOutcome::Swallowed))),
        ("emoji_in_tone", Box::new(|| assert_eq!(emoji_in_tone(text("👍"), 2), "👍"))),
        ("emoji_tones", Box::new(|| assert!(emoji_tones(text("👍"), 0).is_empty()))),
        ("recent_shown", Box::new(|| assert!(recent_shown(picks(), 9, true).is_empty()))),
        ("recent_used", Box::new(|| assert!(recent_used(picks(), 9, text("的"), 2, true).is_none()))),
        ("recent_cleared", Box::new(|| assert!(recent_cleared(picks(), 5).texts.is_empty()))),
        (
            "bar_slots",
            Box::new(|| assert!(bar_slots(text(""), vec![text("emoji")], 390, 44, false, false).toolbar.is_empty())),
        ),
        ("bar_spread", Box::new(|| assert!(bar_spread(390.0, 44.0, 2, 1, 0.0, 0.0).is_empty()))),
        ("toolbar_fills", Box::new(|| assert!(!toolbar_fills(true, true, true, true)))),
        ("bar_menu_shown", Box::new(|| assert!(bar_menu_shown(false, false)))),
        ("bar_press_menu", Box::new(|| assert!(!bar_press_menu(text(""), text("emoji"))))),
        (
            "bar_menu",
            Box::new(|| assert!(bar_menu(text(""), vec![], text("emoji"), 390, 44, true, 0, false).is_none())),
        ),
        (
            "bar_moved",
            Box::new(|| {
                let moved = bar_moved(text(""), vec![], text("emoji"), text("hidden"), None, 390, 44, true, 0, false);
                assert!(moved.is_none());
            }),
        ),
        ("bar_swiped_across", Box::new(|| assert!(!bar_swiped_across(99.0, 0.0, 9.0)))),
        ("BarFold::open", on(&fold, |f| assert!(!f.open(false)))),
        ("BarFold::evenly", on(&fold, |f| f.evenly(true))),
        ("BarFold::addresses", on(&fold, |f| f.addresses(true))),
        ("BarFold::addresses_shown", on(&fold, |f| assert!(!f.addresses_shown()))),
        ("BarFold::menu_tapped", on(&fold, |f| f.menu_tapped(0))),
        ("BarFold::copied", on(&fold, |f| assert!(!f.copied(0, 0)))),
        ("BarFold::clip_wake_at", on(&fold, |f| assert_eq!(f.clip_wake_at(), None))),
        ("BarFold::drop_clip", on(&fold, |f| f.drop_clip())),
        ("BarFold::field_started", on(&fold, |f| f.field_started(false))),
        ("BarFold::layout_switched", on(&fold, |f| f.layout_switched(true))),
        ("BarFold::offers_number_row", on(&fold, |f| assert!(!f.offers_number_row()))),
        ("BarFold::ask_number_row", on(&fold, |f| f.ask_number_row(true))),
        ("BarFold::number_row_shown", on(&fold, |f| assert!(!f.number_row_shown()))),
        ("BarFold::swiped", on(&fold, |f| assert!(!f.swiped(0)))),
        ("theme_board_layout", Box::new(|| assert!(theme_board_layout(text("/"), text("Emoji")).is_none()))),
        ("panel_layout", Box::new(|| assert!(panel_layout(text("Emoji")).is_none()))),
        ("bar_icon", Box::new(|| assert_eq!(bar_icon(text("word_hint"), true), ""))),
        ("feedback_flipped", Box::new(|| assert_eq!(feedback_flipped(text("Enabled"), None), "Enabled"))),
        ("feedback_on", Box::new(|| assert!(!feedback_on(text("Enabled"), None)))),
        ("reading_flipped", Box::new(|| assert_eq!(reading_flipped(text("Off"), text("Pinyin")), "Off"))),
        ("chaizi_pick", Box::new(|| assert!(chaizi_pick(text("engine-pinyin"), text("Text"), true).is_none()))),
        ("expanded_spans", Box::new(|| assert_eq!(expanded_spans(5, vec![9.0, 1.0]), [1, 1]))),
        ("expanded_split", Box::new(|| assert!(!expanded_split(2, true, true, false)))),
        ("expanded_draws", Box::new(|| assert!(!expanded_draws(10.0, 100.0)))),
        ("expanded_line", Box::new(|| assert_eq!(expanded_line(text("Medium"), 50.0), f32::MAX))),
        ("expanded_drawn", Box::new(|| assert!(expanded_drawn(true, vec![0.0, 0.0, 60.0, 60.0]).is_none()))),
        ("zones_hint_due", Box::new(|| assert!(!zones_hint_due(text(""))))),
        ("zones_hint_shown", Box::new(|| assert_eq!(zones_hint_shown(text("1-early"), None), "1-early"))),
        ("zones_hint_colors", Box::new(|| assert!(zones_hint_colors(1, 2, 3).is_empty()))),
    ]
}

fn of_the_scene() -> Vec<Door> {
    let theme = live_theme();
    let layout = SceneLayout::new(text("<keyboard/>"), HashMap::new());
    let measurer = SceneMeasurer::new();
    fn lists() -> String {
        text("@1\nnine\tt|a\tt|b")
    }
    let fingers = ColumnTouch::new(8);
    let menu = column_menu(lists(), text("nine"), 1).unwrap();
    let change = menu.change(lists(), text("nine"), text("front")).unwrap();
    let live = Arc::new(LiveTexts::new());
    live.show(text("keys"), vec![text("$second")], 20_261_225_134_502);
    live.seen(true);
    vec![
        ("LiveTexts::new", Box::new(|| assert!(LiveTexts::new().wait(0).is_none()))),
        ("LiveTexts::show", on(&live, |l| l.show(text("bar"), vec![text("$minute")], 20_261_225_134_502))),
        ("LiveTexts::seen", on(&live, |l| l.seen(true))),
        ("LiveTexts::turn", on(&live, |l| assert!(l.turn(20_261_225_134_503).is_empty()))),
        ("LiveTexts::wait", on(&live, |l| assert!(l.wait(0).is_none()))),
        ("fill_in", Box::new(|| assert_eq!(fill_in(text("$year"), 20_261_225_134_502), ""))),
        (
            "SceneLayout::drawn_templates",
            on(&layout, |l| {
                assert!(l.drawn_templates(text(""), text(""), vec![true, true]).is_empty());
            }),
        ),
        ("ColumnTouch::down", on(&fingers, |t| assert_eq!(t.down(0, 0.0, 0.0, 0, 0, Some(text("a")), 300), -1))),
        ("ColumnTouch::moved", on(&fingers, |t| assert!(!t.moved(0.0, 0.0, 0)))),
        ("ColumnTouch::up", on(&fingers, |t| t.up())),
        ("ColumnTouch::wake", on(&fingers, |t| assert!(t.wake(300, vec![text("a")]).is_none()))),
        ("ColumnTouch::menu_opened", on(&fingers, |t| t.menu_opened())),
        ("ColumnTouch::crowded", on(&fingers, |t| assert!(!t.crowded(0)))),
        ("column_menu", Box::new(|| assert!(column_menu(lists(), text("nine"), 1).is_none()))),
        ("ColumnMenu::change", on(&menu, |m| assert!(m.change(lists(), text("nine"), text("front")).is_none()))),
        ("ColumnChange::undone", on(&change, |c| assert!(c.undone(c.lists()).is_none()))),
        ("SceneTheme::colors", on(&theme, |t| assert!(t.colors().is_empty()))),
        ("SceneTheme::fonts", on(&theme, |t| assert!(t.fonts().is_empty()))),
        ("SceneTheme::icons", on(&theme, |t| assert!(t.icons().is_empty()))),
        ("SceneTheme::picture", on(&theme, |t| assert!(t.picture().is_none()))),
        ("SceneTheme::bar_base", on(&theme, |t| assert!(t.bar_base(vec![]).is_none()))),
        ("window_scenes", on(&theme, |_| assert!(window_scenes(true, false, None).is_empty()))),
        ("bar_icon_sizes", on(&theme, |t| assert_eq!(bar_icon_sizes(t.clone(), vec![]).all, 100.0))),
        ("bar_icon_side", Box::new(|| assert_eq!(bar_icon_side(24.0, 140.0, 44.0, 44.0), 24))),
        ("scene_bar_look", on(&theme, |t| assert!(scene_bar_look(t.clone(), vec![], true).is_none()))),
        (
            "scene_shell_look",
            on(&theme, |t| assert_eq!(scene_shell_look(t.clone(), vec![]), SceneShellLook::default())),
        ),
        ("scene_picker_look", on(&theme, |t| assert!(scene_picker_look(t.clone(), vec![], false).is_none()))),
        ("theme_sounds", on(&theme, |t| assert!(theme_sounds(t.clone()).is_empty()))),
        ("keyboard_pet", on(&theme, |t| assert!(keyboard_pet(t.clone(), ask()).is_none()))),
        ("checked_sounds", Box::new(|| assert!(checked_sounds(vec![]).is_empty()))),
        ("scene_svg", Box::new(|| assert!(scene_svg(text("<svg/>")).is_none()))),
        (
            "SceneLayout::marks",
            on(&layout, |l| {
                let marks = l.marks(HashMap::new(), text(""), text(""), 0, false, vec![true; 4], vec![]);
                assert!(marks.is_none());
            }),
        ),
        (
            "SceneLayout::pressed",
            on(&layout, |l| {
                assert!(l.pressed("@1\tfirst-up\nfull/a.up\tpress_z".into(), String::new(), vec![true]).is_empty())
            }),
        ),
        ("SceneLayout::key_lists", on(&layout, |l| assert!(l.key_lists(false, false, false).is_empty()))),
        (
            "SceneLayout::user_key_lists",
            on(&layout, |l| assert!(l.user_key_lists(false, text(""), HashMap::new(), 0).is_empty())),
        ),
        ("SceneMeasurer::tell", on(&measurer, |m| m.tell(vec![]))),
        ("scene_typed", Box::new(|| assert!(scene_typed(text("engine-wubi"), None).is_empty()))),
        ("keys_speech", Box::new(|| assert!(keys_speech(vec![], false).is_empty()))),
        ("key_style", Box::new(|| assert!(key_style(text("Off"), text(""), text(""), text("")).is_none()))),
        ("bar_most", Box::new(|| assert_eq!(bar_most(text("Three")), 0))),
        ("bar_cut_at", Box::new(|| assert!(bar_cut_at(text("nihao"), 9.0, 0.0, 1.0, vec![9.0; 6]).is_none()))),
        ("bar_word_room", Box::new(|| assert_eq!(bar_word_room(90.0, 9.0), 90.0))),
        ("code_scroll_for", Box::new(|| assert!(code_scroll_for(500.0, 0.0, 90.0).is_none()))),
        ("notice_ms", Box::new(|| assert_eq!(notice_ms(true, false), 3000))),
        ("bar_english_widths", Box::new(|| assert_eq!(bar_english_widths(90, 1, 0, vec![5, 6]), [5, 6]))),
        ("code_tap_at", Box::new(|| assert_eq!(code_tap_at(5, 2, 1, text("ni'hao")), 4))),
        ("code_row_enlarged", Box::new(|| assert!(code_row_enlarged(true, false, true, -1)))),
        ("code_magnified", Box::new(|| assert_eq!(code_magnified(text("nihao"), 2), ["nihao", ""]))),
        (
            "code_magnifier_at",
            Box::new(|| assert_eq!(code_magnifier_at(9.0, vec![1.0; 2], vec![9.0; 2], 0.0, 99.0, 8.0), [0.0, 0.0])),
        ),
        ("column_list", Box::new(|| assert_eq!(column_list(None, text("text")), ""))),
        (
            "scroll_items",
            Box::new(|| assert!(scroll_items(None, text("text"), text(""), false, HashMap::new(), 0).is_empty())),
        ),
        ("nine_letters", Box::new(|| assert!(nine_letters(text("")).is_empty()))),
        ("function_long_press", Box::new(|| assert_eq!(function_long_press(text("fn/numbers")), ""))),
        ("one_handed", Box::new(|| assert!(!one_handed(style("ONE_HANDED"), false, 393)))),
        (
            "one_handed_toggled",
            Box::new(|| assert_eq!(one_handed_toggled(style("NORMAL"), false, 393).style, "NORMAL")),
        ),
        ("hand_move", Box::new(|| assert!(hand_move(text("full"), text("left"), false).is_none()))),
        ("symbol_popup", Box::new(|| assert!(symbol_popup(text("+")).is_empty()))),
        (
            "popup_moves",
            Box::new(|| {
                let moves = popup_moves(live_theme(), text("{}"), text("popup"), 0, true, false);
                assert!(moves.coming.is_none() && moves.going.is_none());
            }),
        ),
        ("board_splits", Box::new(|| assert!(!board_splits(style("SPLIT"), true, 852, text(""), text("qwerty"))))),
        ("board_id", Box::new(|| assert_eq!(board_id(text("Stroke")), "qwerty"))),
        (
            "split_showing",
            Box::new(|| assert_eq!(split_showing(text("Text"), None, false, false, false).window, "Other")),
        ),
        (
            "split_place",
            Box::new(|| {
                let nine = SplitShowing { window: text("OtherLayout"), letters: false, narrow: true };
                assert!(split_place(text("Right"), text("Pad"), nine, false, 852).is_none());
            }),
        ),
        ("one_handed_place", Box::new(|| assert!(one_handed_place(text("Left"), 393).is_none()))),
    ]
}

fn of_the_choices(home: &str) -> Vec<Door> {
    let stored = HashMap::new;
    let page = Arc::new(LayoutPage::new(home.into(), stored()).unwrap());
    let layouts = ChosenLayouts::new(home.into(), format!("{home}/own"));
    let themes = Themes::keyboard(home.into(), format!("{home}/own"));
    let guard = ThemeGuard::keyboard(home.into(), format!("{home}/own"));
    let methods = InputMethods::new();
    let pad = Arc::new(StickyPad::new());
    let last = Arc::new(LastCommit::new());
    let offers = Arc::new(MarkOffers::new());
    vec![
        ("LayoutPage::keyboards", on(&page, |p| assert!(p.keyboards(text("engine-pinyin")).is_none()))),
        ("LayoutPage::choose", on(&page, |p| assert!(p.choose(text("engine-pinyin"), text("Full")).is_empty()))),
        ("ChosenLayouts::choose", on(&layouts, |l| l.choose(HashMap::new()))),
        ("ChosenLayouts::nine", on(&layouts, |l| assert!(!l.nine()))),
        ("ChosenLayouts::letters", on(&layouts, |l| assert_eq!(l.letters(text("engine-t9"), false), "Text"))),
        (
            "ChosenLayouts::letter_keys",
            on(&layouts, |l| assert!(l.letter_keys(text("engine-pinyin"), false, text("Off")).is_none())),
        ),
        ("ChosenLayouts::drawn", on(&layouts, |l| assert!(l.drawn(text("Text"), text("engine-pinyin")).is_none()))),
        ("ChosenLayouts::begin", on(&layouts, |l| assert!(!l.begin(text("azerty@1"))))),
        ("ChosenLayouts::drew", on(&layouts, |l| l.drew())),
        ("ChosenLayouts::hidden", on(&layouts, |l| assert!(!l.hidden()))),
        (
            "Themes::shown",
            on(&themes, |t| {
                let slots = ThemeSlots {
                    follow: None,
                    light: None,
                    dark: None,
                    normal: None,
                    light_kept: false,
                    dark_kept: false,
                    normal_kept: false,
                };
                assert_eq!(t.shown(slots, true).id, "pixel");
            }),
        ),
        ("ThemeGuard::begin", on(&guard, |g| assert!(!g.begin(text("a@1"), false)))),
        ("ThemeGuard::drew", on(&guard, |g| g.drew())),
        ("ThemeGuard::hidden", on(&guard, |g| assert!(!g.hidden()))),
        ("theme_user_id", Box::new(|| assert!(theme_user_id(text("user:a")).is_none()))),
        ("built_in_theme_text", Box::new(|| assert!(built_in_theme_text(text("pixel")).is_none()))),
        ("InputMethods::set_listed", on(&methods, |m| m.set_listed(vec![]))),
        ("InputMethods::set_available", on(&methods, |m| m.set_available(vec![]))),
        ("InputMethods::restore_previous", on(&methods, |m| m.restore_previous(None))),
        ("LastCommit::told", on(&last, |l| l.told(text("好"), false))),
        ("LastCommit::repeat", on(&last, |l| assert!(l.repeat(false, false).is_none()))),
        ("LastCommit::forget", on(&last, |l| l.forget())),
        ("MarkOffers::typed", on(&offers, |o| o.typed(text("："), text(""), HashMap::new()))),
        ("MarkOffers::shown", on(&offers, |o| assert!(o.shown().is_empty()))),
        ("MarkOffers::pick", on(&offers, |o| assert!(o.pick(0).is_none()))),
        ("MarkOffers::end", on(&offers, |o| assert!(!o.end()))),
        ("StickyPad::locked", on(&pad, |p| assert!(!p.locked()))),
        ("StickyPad::same_field", on(&pad, |p| assert!(!p.same_field()))),
        ("StickyPad::field_started", on(&pad, |p| assert!(!p.field_started(true, true, None, text(""))))),
        ("StickyPad::shown", on(&pad, |p| p.shown(true, true))),
        ("StickyPad::hidden", on(&pad, |p| p.hidden())),
        ("StickyPad::toggle_lock", on(&pad, |p| p.toggle_lock())),
        ("StickyPad::host_left", on(&pad, |p| assert_eq!(p.host_left(), 0))),
        ("StickyPad::host_back", on(&pad, |p| p.host_back(1))),
        (
            "letter_keys",
            Box::new(|| assert!(letter_keys(text("EnglishNine"), text(""), text("Off"), text("")).is_none())),
        ),
        ("board_choices", Box::new(|| assert!(board_choices(text("engine-pinyin"), text("")).is_empty()))),
        ("scheme_in_use", Box::new(|| assert_eq!(scheme_in_use(text(""), text("Sogou")).scheme, "XIAOHE"))),
        ("scheme_key_hints", Box::new(|| assert!(scheme_key_hints(text("Xiaohe")).is_empty()))),
        ("nine_spells", Box::new(|| assert!(!nine_spells(text(""), true, false, false)))),
        ("setting_keys", Box::new(|| assert!(setting_keys(false).is_empty()))),
        ("engine_options", Box::new(|| assert!(engine_options(HashMap::new()).is_empty()))),
        ("merged_seen", Box::new(|| assert!(merged_seen(text("/nowhere"), text("/nowhere")).is_none()))),
        ("key_clock", Box::new(|| key_clock(Arc::new(NoClock)))),
        ("log_to", Box::new(|| crate::log_door::log_to(Arc::new(NoLogs)))),
        (
            "back_up_addresses",
            Box::new(|| crate::addresses_door::back_up_addresses(text("/nowhere"), text("/nowhere"))),
        ),
        ("pack_gate", Box::new(|| assert!(crate::pack_gate(text("/nowhere")).is_none()))),
    ]
}

fn of_the_engine(keyboard: &Arc<crate::Keyboard>, pet: &Arc<KeyboardPet>) -> Vec<Door> {
    vec![
        ("Keyboard::card_open", on(keyboard, |k| assert!(k.card_open().is_none()))),
        ("Keyboard::card_back", on(keyboard, |k| assert!(k.card_back().is_none()))),
        ("Keyboard::phrases_unread", on(keyboard, |k| assert!(!k.phrases_unread()))),
        ("Keyboard::used_phrases", on(keyboard, |k| assert!(k.used_phrases().is_none()))),
        ("Keyboard::let_go", on(keyboard, |k| assert!(!k.let_go(0)))),
        ("Keyboard::holds_store", on(keyboard, |k| assert!(k.holds_store()))),
        ("KeyboardPet::sheets", on(pet, |p| assert!(p.sheets().is_empty()))),
        ("KeyboardPet::plan", on(pet, |p| assert!(p.plan(vec![]).is_empty()))),
        ("KeyboardPet::start", on(pet, |p| assert!(!p.start(vec![], 0)))),
        ("KeyboardPet::set_cells", on(pet, |p| p.set_cells(vec![]))),
        ("KeyboardPet::field", on(pet, |p| p.field(false, false))),
        (
            "KeyboardPet::place",
            on(pet, |p| {
                let at = || PetRect { left: 0, top: 0, right: 9, bottom: 9 };
                assert_eq!(p.place(at(), at(), at(), 0, false).scale, 1.0);
            }),
        ),
        ("pet_hit", Box::new(|| assert!(pet_hit(vec![], 9, 1, true).is_empty()))),
    ]
}

pub(super) fn calls(home: &str, keyboard: &Arc<crate::Keyboard>, pet: &Arc<KeyboardPet>) -> Vec<Door> {
    let mut all = of_the_panels(home);
    all.extend(of_the_scene());
    all.extend(of_the_choices(home));
    all.extend(of_the_engine(keyboard, pet));
    all
}
