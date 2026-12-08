//! A scroll column's touches and the rules a user's layout is read, brought in and offered by as Kotlin's ime-core has
//! them (parity/keys/, written by ime-eval's LayoutChoiceParityTest).

#[path = "keys/choices.rs"]
mod choices;
mod keys;

use choices::{choice, chosen, constant};
use keys::{or_null, said, same};
use youmo_board::custom_layouts::{self, Installed, MAX_LAYOUTS, Verdict};
use youmo_board::im_keyboards::{self, CustomChoice, ImKeyboard, SLOTS};
use youmo_board::offered_layouts::OfferedLayouts;
use youmo_board::posted::NEVER;
use youmo_board::scroll_column::{ScrollColumnTouch, ScrollRefresh, item_at};
use youmo_board::theme_layout_switch::{self, Made};
use youmo_scene::built_in;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::scroll_lists::Shown;
use youmo_scene::layout::check::{self, Finding, Sources};

const VERSION: &str = "0.7.2";

#[test]
fn scroll_column_as_kotlin() {
    let mut touch = ScrollColumnTouch::new(0);
    let (mut items, mut item_size, mut scrolled, mut at) = (Vec::new(), 0, 0, (0.0, 0.0));
    let place = |i: Option<usize>| i.map_or("-1".into(), |i| i.to_string());
    same("scroll-column", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let n = |i: usize| op[i].parse::<i32>().unwrap();
        let px = |i: usize| op[i].parse::<f32>().unwrap();
        let mut answer = String::new();
        match op[0] {
            "new" => {
                touch = ScrollColumnTouch::new(n(1));
                items = op[2].chars().collect();
                item_size = n(3);
            }
            "down" => {
                scrolled = n(1);
                at = (px(2), px(3));
                let item = item_at(at.1 + scrolled as f32, item_size, items.len());
                touch.down(0, at.0, at.1, scrolled, item.map(|i| (i, items[i])), n(4).into());
                answer = place(item);
            }
            "move" => {
                scrolled += n(3);
                touch.moved(at.0 + px(1), at.1 + px(2), scrolled);
            }
            "wake" => {
                let due = touch.wake(n(1).into(), |i| items.get(i).copied());
                if due.is_some() {
                    touch.menu_opened();
                }
                answer = place(due);
            }
            "list" => items = op[1].chars().collect(),
            "crowded" => answer = touch.crowded(scrolled + n(1)).to_string(),
            "up" => touch.up(),
            _ => answer = touch.cancel().to_string(),
        }
        said![answer, touch.live(), or_null(Some(touch.wake_at()).filter(|w| *w != NEVER))]
    });
}

#[test]
fn scroll_refresh_as_kotlin() {
    let shown = |s: &str| if s.is_empty() { Shown::Syllables } else { Shown::Category(s.into()) };
    let item = |c: char| match c.is_uppercase() {
        true => ScrollItem::Command(c.into()),
        false => ScrollItem::Text { text: c.into(), as_is: false },
    };
    let items = |s: &str| s.chars().map(item).collect::<Vec<_>>();
    same("scroll-refresh", |f| {
        let r = ScrollRefresh::of(&shown(f[0]), &items(f[2]), &shown(f[1]), &items(f[3]));
        said![
            r.anew,
            r.typing,
            r.same_items,
            r.closes_menu,
            r.cancels_press(true),
            r.to_start(true),
            r.cancels_press(false),
            r.to_start(false),
        ]
    });
}

#[test]
fn custom_layouts_as_kotlin() {
    let app = built_in::LAYOUTS.iter().map(|&(id, text)| (id.to_owned(), text.to_owned()));
    let (fragments, boards) = app.partition(|(id, _)| id == "grouped-bottom");
    let sources = Sources::new(boards, fragments);
    let findings = |all: &[Finding]| all.iter().map(|f| format!("{} {}", f.line, f.key)).collect::<Vec<_>>().join(", ");
    let told = |i: &Installed| format!("{} {} {}", i.id, i.name, or_null(i.version.as_ref()));
    same("custom-layouts", |f| {
        let mut text = built_in::layout(f[0]).unwrap().to_owned();
        for edit in f[2..].chunks(2) {
            text = text.replacen(edit[0], edit[1], 1);
        }
        let (count, more) = f[1].split_once(' ').unwrap_or((f[1], ""));
        let mut installed: Vec<Installed> = (0..count.parse().unwrap())
            .map(|i: usize| Installed { id: format!("l{i}"), name: String::new(), version: None })
            .collect();
        if !more.is_empty() {
            installed.push(Installed { id: more.into(), name: "old".into(), version: Some("1".into()) });
        }
        let report = check::check(&text, &sources, VERSION, None, true);
        let judged = match custom_layouts::judge(&text, report, &installed) {
            Verdict::Refused { errors, more } => format!("refused {} +{more}", findings(&errors)),
            Verdict::TooMany => format!("too many {MAX_LAYOUTS}"),
            Verdict::Ok(i) => format!(
                "ok {} for {}: {} +{} {}",
                told(&custom_layouts::installed(&i.layout)),
                or_null(i.replaces.as_ref().map(told)),
                i.commits.join(", "),
                i.more_commits,
                i.report.min_app
            ),
        };
        let Some(layout) = custom_layouts::layout(&text) else { return vec![judged] };
        let read = custom_layouts::read(&layout, &sources, VERSION, "1-2");
        let c = read.choice;
        said![
            judged,
            c.id,
            c.name,
            c.family,
            or_null(c.based_on),
            c.groups.join(", "),
            c.drawn,
            c.table_extras,
            c.stamp,
            c.pads.join(", "),
            findings(&read.problems),
        ]
    });
}

#[test]
fn theme_layout_switch_as_kotlin() {
    let a = CustomChoice { based_on: Some("k18".into()), ..choice("a|letters|||1|0||") };
    same("theme-layout-switch", |f| {
        let made: Vec<Made> = f[6..]
            .iter()
            .map(|m| {
                let p: Vec<&str> = m.splitn(3, ' ').collect();
                Made { pack: p[0].into(), board: p[1].into(), choice: choice(p[2]) }
            })
            .collect();
        let chosen = chosen(f[1], f[2], std::slice::from_ref(&a));
        let panels = ["number", "symbols"].into_iter().zip(f[3].split(' ')).filter(|p| p.1 != "-");
        let panels = panels.map(|(panel, id)| (panel.into(), id.into())).collect();
        let packs: Vec<Option<&str>> = f[4].split(' ').map(|p| Some(p).filter(|p| *p != "-")).collect();
        let plan = theme_layout_switch::plan(&chosen, f[0], &panels, packs[0], packs[1], &made);
        let told = |m: &Made| format!("{}/{}", m.pack, m.choice.id);
        let each = |m: &[(&str, &str)]| m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(", ");
        let uses: Vec<String> = plan.uses.iter().map(|(m, at)| format!("{}:{}", told(m), at.join("+"))).collect();
        said![
            or_null(theme_layout_switch::board_of(f[5], &chosen, f[0])),
            each(&plan.slots),
            each(&plan.panels),
            uses.join(", "),
            plan.aside.into_iter().map(told).collect::<Vec<_>>().join(", "),
        ]
    });
}

#[test]
fn offered_layouts_as_kotlin() {
    same("offered-layouts", |f| {
        let scheme = f[1];
        let all: Vec<CustomChoice> = f[8..].iter().map(|s| choice(s)).collect();
        let look = &all[0];
        let chosen = chosen(f[2], f[3], &all);
        let slots = |s: &str| s.bytes().map(|b| SLOTS[usize::from(b - b'0')]).collect::<Vec<_>>();
        let offered = OfferedLayouts::read(f[0], &chosen);
        let mut after = offered.clone();
        let keyboards = after.after_ticks(&chosen, look, scheme, &slots(f[4]), &slots(f[5]), f[6] == "1");
        let set = |(slot, k): (&str, ImKeyboard)| format!("{slot}={}", constant(k));
        let mut nowhere = after.clone();
        nowhere.remove_anywhere(&look.id);
        said![
            or_null(OfferedLayouts::parse(f[0]).map(|o| o.serialize())),
            offered.serialize(),
            offered.of(im_keyboards::slot(f[7])).join(", "),
            offered.listed(f[7], &chosen, &all).iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", "),
            offered.used_by(&chosen, &look.id, Some(look), scheme).join(", "),
            offered.used_by(&chosen, &look.id, None, scheme).join(", "),
            after.serialize(),
            keyboards.into_iter().map(set).collect::<Vec<_>>().join(", "),
            after == offered,
            nowhere.serialize(),
            custom_layouts::valid_id(f[0].rsplit_once(' ').map_or(f[0], |(_, id)| id)),
        ]
    });
}
