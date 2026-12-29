//! Which of the user's layouts each keyboard choice lists and the two panels draw (the board crate's `offered_layouts`,
//! `panel_layouts`) for Android, over [crate::policy_door].

use jni_sys::jint;
use youmo_board::offered_layouts::OfferedLayouts;
use youmo_board::panel_layouts::{self as panels, Panel};

use crate::policy_door::{In, Out};

impl In<'_> {
    fn panel(&mut self) -> Panel {
        Panel::ALL[self.number() as usize]
    }

    fn panels(&mut self) -> Vec<(Panel, String)> {
        self.many(|i| (i.panel(), i.text()))
    }

    fn offered(&mut self) -> OfferedLayouts {
        OfferedLayouts::parse(&self.text()).unwrap_or_default()
    }
}

// OfferedLayouts.kt's and PanelLayouts.kt's ops
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        541 => o.maybe(OfferedLayouts::parse(&i.text()).map(|l| l.serialize()).as_deref()),
        542 => o.text(&OfferedLayouts::read(&i.text(), &i.chosen()).serialize()),
        543 => o.all(i.offered().of(&i.text()), |o, id| o.text(id)),
        // on for a slot, off for it, off for every one
        544 => {
            let mut offered = i.offered();
            match i.number() {
                0 => offered.add(&i.text(), &i.text()),
                1 => offered.remove(&i.text(), &i.text()),
                _ => offered.remove_anywhere(&i.text()),
            }
            o.text(&offered.serialize())
        }
        545 => {
            let (offered, im, chosen, all) = (i.offered(), i.text(), i.chosen(), i.customs());
            let listed = offered.listed(&im, &chosen, &all);
            let places = (0..all.len()).filter(|n| listed.iter().any(|l| std::ptr::eq(*l, &all[*n])));
            o.all(places, |o, n| o.number(n as i32))
        }
        546 => {
            let (offered, chosen, id, scheme, layout) = (i.offered(), i.chosen(), i.text(), i.text(), i.custom());
            o.all(offered.used_by(&chosen, &id, layout.as_ref(), &scheme), Out::text)
        }
        547 => {
            let (mut offered, chosen, scheme) = (i.offered(), i.chosen(), i.text());
            let layout = i.custom().expect("a layout");
            let (asked, ticked, ask) = (i.texts(), i.texts(), i.flag());
            let [asked, ticked] = [&asked, &ticked].map(|t| t.iter().map(String::as_str).collect::<Vec<_>>());
            let keyboards = offered.after_ticks(&chosen, &layout, &scheme, &asked, &ticked, ask);
            o.text(&offered.serialize()).all(keyboards, |o, (slot, k)| o.text(slot).number(k as i32))
        }
        548 => o.flag(panels::drawn(i.panel(), i.custom().as_ref()).is_some()),
        _ => panel(i),
    }
}

// what the panels chose: 0 those a layout deleted leaves, 1 the one it is listed under, 2 whether one's is gone
fn panel(i: &mut In) -> Out {
    let (kind, chosen, o) = (i.number(), i.panels(), Out::default());
    match kind {
        0 => o.all(panels::used_by(&chosen, &i.text()), |o, p| o.number(p as i32)),
        1 => o.all(panels::listed_under(i.maybe().as_deref(), &i.text(), &chosen), |o, p| o.number(p as i32)),
        _ => {
            let panel = i.panel();
            let listed = i.many(|i| (i.text(), i.number())).into_iter();
            let listed: Vec<_> = listed.map(|(id, p)| (id, Panel::ALL.get(p as usize).copied())).collect();
            o.flag(panels::missing(panel, &chosen, &listed))
        }
    }
}
