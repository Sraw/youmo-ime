//! The keyboard's notice, the words it offers, and where it, the code strip and the menus placed as it is go, as Kotlin's
//! ime-core has them (parity/panels/, written by ime-eval's NoticeParityTest).

#[path = "keys/choices.rs"]
#[allow(dead_code)]
mod choices;
mod keys;

use choices::named;
use keys::{or_null, said, same};
use youmo_board::code_row;
use youmo_board::finger_menu::{self, InputMethodMenu, MenuRow};
use youmo_board::notice::{ChipTyping, NoticeState};
use youmo_board::notice_place::{self, Chip, Docked, Frame, Place, Slide};
use youmo_board::view_rebuild::{InputViewShown, ViewRebuild};
use youmo_board::word_offer::WordOfferGate;
use youmo_engine::session::{OfferedWord, WordOffer};

fn int(s: &str) -> i32 {
    s.parse().unwrap()
}

fn ints<const N: usize>(f: &[&str]) -> [i32; N] {
    f.iter().map(|s| int(s)).collect::<Vec<_>>().try_into().unwrap()
}

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn notice_as_kotlin() {
    let mut state = NoticeState::default();
    let index = |u: Option<i32>| u.unwrap_or(-1).to_string();
    same("panels/notice", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let did = match op[0] {
            "new" => {
                state = NoticeState::default();
                String::new()
            }
            "show" => {
                let undo = Some(int(op[1])).filter(|u| *u >= 0);
                let shown = state.show(undo, op[2] == "1", op[3] == "1", op[4].parse().ok());
                format!("{} {}", index(shown.lapsed), shown.ms)
            }
            "dismiss" => index(state.dismiss()),
            "cover" => format!("{:?}", state.cover()),
            "uncover" => state.uncover().to_string(),
            "gone" => {
                state.gone();
                String::new()
            }
            _ => state.undo(&int(op[1])).to_string(),
        };
        said![did, state.holds_undo(), state.typed(), state.choose()]
    });
}

#[test]
fn chip_typing_as_kotlin() {
    let mut chip = ChipTyping::default();
    same("panels/chip-typing", |f| {
        let (op, text) = f[0].split_once(' ').unwrap_or((f[0], ""));
        let goes = match op {
            "new" => {
                chip = ChipTyping::default();
                return said![""];
            }
            "shown" => {
                chip.chip_shown();
                return said![""];
            }
            "typed" => chip.typed(),
            "up" => chip.key(true),
            "down" => chip.key(false),
            "editor" => chip.editor_preedit(text),
            _ => chip.bar_preedit(text),
        };
        said![goes]
    });
}

#[test]
fn word_offer_as_kotlin() {
    let mut gate = WordOfferGate::default();
    let mut clock = 0;
    same("panels/word-offer", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let word = |text: String| OfferedWord { text: utf16(&text), code: utf16("ab") };
        match op[0] {
            "new" => gate = WordOfferGate::default(),
            "offered" => {
                let words = choices::list(op[2], ',').into_iter().map(word).collect();
                return said![gate.offered(Some(WordOffer { id: int(op[1]), words }))];
            }
            "withdrawn" => return said![gate.offered(None)],
            "down" => gate.down(),
            "up" => return said![gate.up()],
            "released" => return said![gate.released()],
            "noticed" => gate.noticed(),
            "hidden" => gate.hidden(),
            "shown" => gate.shown(int(op[1]), clock),
            "seen" => {
                clock += i64::from(int(op[1]));
                return said![or_null(gate.seen(clock))];
            }
            _ => {
                let [notice, exploring, letters] = [0, 1, 2].map(|i| op[1].as_bytes()[i] == b'1');
                let due = gate.due(notice, exploring, letters, || (op[2] != "null").then(|| utf16(op[2])));
                return said![or_null(due.map(|d| {
                    let words = d.words.iter().map(|(i, w)| format!("{i}{}", String::from_utf16(&w.text).unwrap()));
                    format!("{} {}", d.id, words.collect::<Vec<_>>().join(","))
                }))];
            }
        }
        said![""]
    });
}

#[test]
fn views_as_kotlin() {
    let mut view = InputViewShown::default();
    same("panels/view-shown", |f| {
        match f[0] {
            "new" => view = InputViewShown::default(),
            "hidden" => view.hidden(),
            shown => return said![view.shown(shown.ends_with('1'))],
        }
        said![""]
    });
    same("panels/view-rebuild", |f| said![named(&ViewRebuild::ALL, f[0]).unwrap().ends_composition()]);
}

fn frame(s: &str) -> Frame {
    let [left, top, right, bottom] = ints(&s.split(' ').collect::<Vec<_>>());
    Frame { left, top, right, bottom }
}

fn told(p: &Place) -> Vec<String> {
    said![p.left, p.top, format!("{:?}", p.slide)]
}

#[test]
fn notice_places_as_kotlin() {
    same("panels/notice-docked", |f| {
        let [window_width, width, candidates, bar_top, above_top, height, gap] = ints(&f[..7]);
        let below = f[7].parse().ok().map(|bottom| (bottom, int(f[8])));
        let docked = Docked {
            window_width,
            candidates: candidates > 0,
            bar_top,
            above_top,
            below,
            strip_top: f[9].parse().ok(),
        };
        told(&docked.place(&Chip { width, height, gap }))
    });
    same("panels/notice-floating", |f| {
        let [width, height, gap] = ints(&f[2..5]);
        let strip = (f[5] != "null").then(|| frame(f[5]));
        told(&notice_place::floating(&frame(f[0]), &frame(f[1]), &Chip { width, height, gap }, strip.as_ref()))
    });
    same("panels/code-strip", |f| {
        let [width, height, pet, wide] = ints(&f[2..]);
        let board = frame(f[0]);
        let p = notice_place::strip(&board, &frame(f[1]), width, height);
        let (left, right) = notice_place::strip_beside(board.left, board.right, (pet, pet + wide));
        said![p.x, p.y, p.below, left, right]
    });
}

#[test]
fn code_row_as_kotlin() {
    same("panels/code-tap", |f| {
        said![code_row::tap_at(f[0].parse().unwrap_or(0), f[1].parse().ok(), f[2].parse().unwrap(), &utf16(f[3]))]
    });
    same("panels/code-scroll", |f| {
        let [x, margin, scroll, seen] = ints(f);
        said![or_null(code_row::scroll_for(x, margin, scroll, seen))]
    });
}

#[test]
fn finger_menus_as_kotlin() {
    same("panels/finger-menu", |f| {
        let [key_center, cell, from, to, count, start, slide, top, shift, room_top, middle] = ints(f);
        let slide = [Slide::Up, Slide::Down, Slide::Left, Slide::Right][slide as usize];
        let row = MenuRow { key_center, cell, outer: (from, to), count, start };
        let notice = Place { left: key_center / 2, top, slide };
        let (left, top) = row.place(&notice, room_top, middle + shift / 8);
        let password = matches!(slide, Slide::Left | Slide::Right);
        let disabled = finger_menu::CELLS.map(|c| finger_menu::disabled(c, password));
        said![left, top, format!("{:?}", finger_menu::CELLS), finger_menu::START, format!("{disabled:?}")]
    });
    same("panels/input-method-menu", |f| {
        let menu = InputMethodMenu::of(&choices::list(f[0], ' '), f[1], f[2].parse().unwrap());
        let cells = [menu.methods, vec!["more".into()]].concat();
        said![cells.join(" "), menu.start, or_null(menu.current)]
    });
}
