//! Kotlin `PetReader`: a theme's `<pet>` read; anything wrong with it is a warning and no pet.
use super::{Align, Name, Pet, PetState, Place, limits};
use crate::parsed::{Parsed, Problems};
use crate::scene_text::n;
use crate::shape::coerce_in;
use crate::theme::{raster_icon, values};
use crate::xml::{Attributes, XmlElement, attributes::whole};

pub fn read(els: &[&XmlElement], p: &mut Problems) -> Option<Pet> {
    let el = els.first()?;
    let mut own = Problems::new();
    if els.len() > 1 {
        own.add(els[1].line, "<pet> given twice");
    }
    let pet = pet(el, &mut own);
    match own.result(|| pet) {
        Parsed::Ok { value, warnings } => {
            for w in warnings {
                p.warn(w.line, w.message);
            }
            Some(value)
        }
        Parsed::Failed(problems) => {
            for e in problems {
                p.warn(e.line, format!("<pet> left out: {}", e.message));
            }
            None
        }
    }
}

fn pet(el: &XmlElement, p: &mut Problems) -> Pet {
    let mut a = Attributes::new(el, p);
    let ids: Vec<&str> = Place::ALL.iter().map(|x| x.id()).collect();
    let place =
        a.one_of("place", &ids).and_then(|id| Place::ALL.into_iter().find(|x| x.id() == id)).unwrap_or(Place::Keyboard);
    let ids: Vec<&str> = Align::ALL.iter().map(|x| x.id()).collect();
    let read = a.one_of("align", &ids).and_then(|id| Align::ALL.into_iter().find(|x| x.id() == id));
    let size = clamped(&mut a, "size", limits::MIN_SIZE_DP, limits::MAX_SIZE_DP).unwrap_or(limits::DEFAULT_SIZE_DP);
    let x = clamped(&mut a, "offset-x", -limits::MAX_OFFSET_DP, limits::MAX_OFFSET_DP).unwrap_or(0.0);
    let y = clamped(&mut a, "offset-y", -limits::MAX_OFFSET_DP, limits::MAX_OFFSET_DP).unwrap_or(0.0);
    let (align, ox, oy) = at(place, read, x, y, &mut a);
    a.done();
    drop(a);
    let mut states: Vec<(Name, PetState)> = Vec::new();
    for c in &el.children {
        let r = if c.name == "state" {
            state(c, p)
        } else {
            p.add(c.line, format!("<{}> is not allowed in <pet>", c.name));
            None
        };
        let Some((name, st)) = r else { continue };
        if states.iter().any(|(k, _)| *k == name) {
            p.add(c.line, format!("the state {} is given twice", name.id()));
        } else {
            states.push((name, st));
        }
    }
    if !states.iter().any(|(k, _)| *k == Name::Idle) {
        p.add(el.line, "<pet> needs a <state name=\"idle\">");
    }
    if place != Place::Above && states.iter().any(|(k, _)| *k == Name::Drag) {
        p.warn(el.line, "<pet>: the state drag plays only on a pet standing above (place=\"above\"), ignored here");
    }
    let pet =
        Pet { place, align: align.unwrap_or(Align::TopEnd), size_dp: size, offset_x_dp: ox, offset_y_dp: oy, states };
    if limits::total(&pet) > limits::MAX_TOTAL_FRAMES {
        p.add(el.line, format!("over {} frames in all", limits::MAX_TOTAL_FRAMES));
    }
    pet
}

fn at(place: Place, align: Option<Align>, x: f64, y: f64, a: &mut Attributes<'_>) -> (Option<Align>, f64, f64) {
    match place {
        Place::Keyboard => (align, x, y),
        // the bar's end has no corner to count from, and its slot is the pet's width
        Place::BarEnd => {
            for n in ["align", "offset-x", "offset-y"] {
                if a.string(n).is_some() {
                    a.warn(format!("{n}= does nothing at the bar's end"));
                }
            }
            (None, 0.0, 0.0)
        }
        // above, the keyboard's top edge is the one to stand on and offset-y sinks into the bar, never up into the app
        Place::Above => {
            if let Some(al) = align.filter(|al| !al.top()) {
                a.warn(format!(
                    "align=\"{}\" is taken as top-{}: above, the pet stands on the top edge",
                    al.id(),
                    if al.start() { "start" } else { "end" }
                ));
            }
            if x < 0.0 {
                let raw = a.string("offset-x").unwrap_or_default();
                a.warn(format!(
                    "offset-x=\"{raw}\" is taken as 0: above, the pet stays over the keyboard, 0–{}dp",
                    n(limits::MAX_OFFSET_DP)
                ));
            }
            if y < 0.0 {
                let raw = a.string("offset-y").unwrap_or_default();
                a.warn(format!(
                    "offset-y=\"{raw}\" is taken as 0: above, offset-y sinks the pet into the bar, 0–{}dp",
                    n(limits::MAX_SINK_DP)
                ));
            }
            (
                align.map(|al| if al.start() { Align::TopStart } else { Align::TopEnd }),
                crate::shape::kmax(x, 0.0),
                coerce_in(y, 0.0, limits::MAX_SINK_DP),
            )
        }
    }
}

fn clamped(a: &mut Attributes<'_>, name: &str, min: f64, max: f64) -> Option<f64> {
    let v = a.value(name, "a length in dp", |s| values::dp(s, f64::MAX, true))?;
    if v >= min && v <= max {
        return Some(v);
    }
    let taken = coerce_in(v, min, max);
    let raw = a.string(name).unwrap_or_default();
    a.warn(format!("{name}=\"{raw}\" is taken as {}dp: {}–{}dp", n(taken), n(min), n(max)));
    Some(taken)
}

const DEFAULT_FPS: i32 = 8;

fn state(el: &XmlElement, p: &mut Problems) -> Option<(Name, PetState)> {
    let mut a = Attributes::new(el, p);
    let id = a.required("name")?;
    // a later version's: not read, so its attributes are no error either
    let Some(name) = Name::of(&id) else {
        a.warn(format!("the state {id} is not one this version knows, ignored"));
        return None;
    };
    let sheet = a
        .matching("sheet", crate::pat::theme_file, "a file name in the pack, no folder")
        .or_else(|| a.required("sheet"));
    if let Some(s) = sheet.as_ref().filter(|s| !raster_icon::named(s)) {
        a.problem(format!("sheet=\"{s}\" is not a .png or .webp"));
    }
    let frames = a
        .value("frames", &format!("1–{}", limits::MAX_FRAMES), |s| {
            whole(s).filter(|n| (1..=limits::MAX_FRAMES).contains(n))
        })
        .unwrap_or(1);
    let columns =
        a.value("columns", &format!("1–{frames}"), |s| whole(s).filter(|n| (1..=frames).contains(n))).unwrap_or(frames);
    let fps = match a.value("fps", "a whole number", whole) {
        Some(f) => {
            let t = f.clamp(1, limits::MAX_FPS);
            if t != f {
                a.warn(format!("fps={f} is taken as {t}"));
            }
            t
        }
        None => DEFAULT_FPS,
    };
    let mut looped = a.one_of("loop", &["true", "false"]).map(|s| s == "true").unwrap_or(limits::resting(name));
    a.done();
    if name == Name::Idle && !looped {
        a.warn("loop=\"false\" on idle is taken as true: idle is what it shows between keys");
        looped = true;
    }
    sheet.map(|s| (name, PetState { sheet: s, frames, columns, fps, looped }))
}
