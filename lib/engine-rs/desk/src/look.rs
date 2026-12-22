//! The candidate window's look out of the theme the settings name, as the phone's candidate bar has it.

use crate::settings::Settings;
use std::rc::Rc;
use youmo_scene::engine::bar_look::{BarLook, CandidateLook, contrast, over};
use youmo_scene::engine::window_looks::WindowLooks;
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::selector::Set;
use youmo_scene::theme::values::Radius;
use youmo_scene::theme::{Theme, model::SystemColors, reader};
use youmo_themes as themes;
use youmo_wire::message::{Ink, Look};

// Windows 11's own Chinese input method's, where the user set none
const SIZE: u16 = 14;
// more would leave the corners no room for the first candidate
const ROUNDEST: f64 = 12.0;
const RADIUS: f64 = 8.0;
const FILL_RADIUS: u16 = 4;
const BLUR_PER_ELEVATION: f64 = 1.5;
const BLUR_MOST: f64 = 18.0;
const SHADOW: [i32; 2] = [0x38, 0x70];
// less is not read
const READ: f64 = 1.7;
// of the words' colour, where the theme parts nothing
const EDGE: i32 = 0x24;

/// `read(id, user)`: a theme's theme.xml, a user's or a built-in's; none where it is not there.
pub fn of(settings: &Settings, system_dark: bool, read: &dyn Fn(&str, bool) -> Option<String>) -> Look {
    let shown = themes::shown(&settings.theme, system_dark, |id, user| {
        theme(&read(id, user)?).map(|t| t.variants).filter(|v| v.0 || v.1)
    });
    let pixel = || read("pixel", false).and_then(|text| theme(&text)).map(|t| t.variant(shown.dark));
    let found = read(&shown.id, shown.user).and_then(|text| theme(&text)).map(|t| t.variant(shown.dark));
    let look = found.or_else(pixel).map(drawn).unwrap_or_default();
    Look { size: settings.font_size.unwrap_or(SIZE), reads: settings.reads, ..look }
}

fn theme(text: &str) -> Option<Theme> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    reader::theme(text, &SystemColors::default(), None, reader::PACK_MAX_STYLES).or_null()
}

fn drawn(theme: Theme) -> Look {
    let theme = Rc::new(theme);
    let mut scenes = Set::new();
    if theme.dark {
        scenes.insert("dark".into());
    }
    let bar = BarLook::of(&Cascades::new(theme.clone()), &scenes, false);
    let frame = WindowLooks::new(Cascades::new(theme.clone())).frame(&scenes);
    let (chosen, plain) = (bar.candidate(true, true), bar.candidate(false, false));
    let paper = bar.behind;
    let words = plain.color;
    let edge =
        bar.divider.filter(|d| !d.transparent()).unwrap_or(Argb::of(EDGE, words.red(), words.green(), words.blue()));
    // a theme made for a bar may leave the highlighted one no colour to be read in
    let on = chosen.fill.map_or(paper, |f| over(f, paper));
    let ink = |c: &CandidateLook| {
        let read =
            |color: Argb| argb(if contrast(color, on) < READ { most_read(on, [plain.color, paper]) } else { color });
        Ink { text: read(c.color), label: read(c.label_color), comment: read(c.comment_color) }
    };
    let blur = (frame.elevation_dp * BLUR_PER_ELEVATION).clamp(0.0, BLUR_MOST);
    let shadow = frame.shadow_color.unwrap_or(Argb::of(SHADOW[usize::from(theme.dark)], 0, 0, 0));
    let radius = if frame.round { ROUNDEST } else { frame.radius_dp.min(ROUNDEST) };
    let square = frame.radius_dp == 0.0 && !frame.round;
    Look {
        paper: argb(paper),
        edge: argb(frame.border.map_or(edge, |b| b.color)),
        radius: whole(if square { RADIUS } else { radius }),
        shadow: argb(shadow),
        shadow_blur: whole(blur),
        plain: Ink { text: argb(plain.color), label: argb(plain.label_color), comment: argb(plain.comment_color) },
        chosen: ink(chosen),
        fill: chosen.fill.map_or(0, argb),
        fill_radius: fill_radius(&bar.radius),
        head: argb(plain.color),
        arrow: argb(plain.color),
        size: SIZE,
        weight: plain.weight.and_then(|w| u16::try_from(w).ok()).unwrap_or(400),
        reads: false,
    }
}

fn argb(c: Argb) -> u32 {
    c.0 as u32
}

fn whole(v: f64) -> u16 {
    v.round() as u16
}

fn most_read(on: Argb, colors: [Argb; 2]) -> Argb {
    let [a, b] = colors;
    if contrast(a, on) >= contrast(b, on) { a } else { b }
}

// half of any height: as large as a radius gets
fn fill_radius(r: &Radius) -> u16 {
    let most = r.corners.iter().copied().fold(0.0, f64::max);
    if r.half {
        u16::from(u8::MAX)
    } else if most == 0.0 {
        FILL_RADIUS
    } else {
        whole(most)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::built_in;

    fn read(id: &str, user: bool) -> Option<String> {
        if user {
            return (id == "mine").then(|| built_in::theme("amoled-black").unwrap().replace("#000000", "#102030"));
        }
        built_in::theme(id).map(str::to_owned)
    }

    fn at(json: &str, dark: bool) -> Look {
        of(&Settings::read(json.as_bytes()).unwrap(), dark, &read)
    }

    #[test]
    fn with_no_theme_set_it_is_pixels_light_and_dark_with_the_system() {
        let (light, dark) = (at("{}", false), at("{}", true));
        assert_eq!((light.paper, dark.paper), (0xffeeeeee, 0xff2d2d2d));
        assert!(light.plain.text != dark.plain.text && light.size == 14 && light.fill != 0);
        assert_eq!(light, at(r#"{"follow_system_dark_mode": false, "normal_mode_theme": "pixel#light"}"#, true));
    }

    #[test]
    fn a_users_theme_gives_its_own_colours_and_one_not_there_the_default() {
        let mine = r#"{"light_mode_theme": "user:mine", "dark_mode_theme": "user:gone"}"#;
        assert_eq!(at(mine, false).paper, 0xff102030);
        assert_eq!(at(mine, true), at("{}", true));
    }

    #[test]
    fn every_built_in_is_read_and_its_words_can_be_told_from_the_paper() {
        for b in &themes::BUILT_IN {
            let pack = format!("{}/../../../app/src/main/res/raw", env!("CARGO_MANIFEST_DIR"));
            let text =
                built_in::theme(b.id).map(str::to_owned).or_else(|| crate::home::pack_theme(pack.as_ref(), b.id));
            let look = drawn(theme(&text.unwrap()).unwrap().variant(b.dark));
            let color = |c: u32| Argb(c as i32);
            let paper = color(look.paper);
            for (on, ink) in [(paper, look.plain), (over(color(look.fill), paper), look.chosen)] {
                assert!(contrast(color(ink.text), on) >= READ, "{} {look:x?}", b.id);
            }
            assert!(look.paper >> 24 == 0xff && look.edge >> 24 != 0 && look.radius <= 12, "{}", b.id);
        }
    }

    #[test]
    fn the_size_and_the_readings_are_the_settings() {
        let look = at(r#"{"candidates_window_font_size": 20, "CandidateReading": "Pinyin"}"#, false);
        assert_eq!((look.size, look.reads), (20, true));
    }
}
