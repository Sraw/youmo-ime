//! The candidate window's look as a theme of fcitx5's: the files of `themes/<name>`, for its own window to draw the
//! candidates, their menu and the tray's by. Images are drawn here, as 5.0.21 reads no colour with a round corner.

use youmo_scene::skin::pixels::Pixels;
use youmo_themes::png::png;
use youmo_wire::message::Look;

pub const CONF: &str = "theme.conf";
const PANEL: &str = "panel.png";
const CHOSEN: &str = "chosen.png";
const PREVIOUS: &str = "previous.png";
const NEXT: &str = "next.png";
const MENU: &str = "menu.png";
const CHECK: &str = "check.png";
const MORE: &str = "more.png";

// dp, as `youmo_board::candidate_window` lays the other desktops' out
const PAD: u16 = 4;
const CELL_SIDE: u16 = 12;
const CELL_TOP: u16 = 4;
const COMMENT: u16 = 86;
// a line of text in times its size: between the common fonts' for Chinese, 1.17 to 1.45
const LINE: f64 = 1.36;
const ARROW: (u16, f64, f64) = (20, 4.0, 1.5);

/// Each file by its name; `title` is what fcitx5's own settings call the theme.
pub fn files(look: &Look, title: &str) -> Vec<(&'static str, Vec<u8>)> {
    let images = images(look).into_iter().map(|(name, image)| (name, png(&image)));
    [(CONF, conf(look, title).into_bytes())].into_iter().chain(images).collect()
}

// the corners' tiles, which are not stretched
fn corner(l: &Look, blur: u16) -> u16 {
    blur + l.radius.max(1)
}

fn images(l: &Look) -> Vec<(&'static str, Pixels)> {
    let row = (f64::from(l.size) * LINE).round() as u16 + 2 * CELL_TOP;
    let arrow = |points: &[(f64, f64)], w: u16, h: u16| image(w, h, &[(l.arrow, &line(points, ARROW.2))]);
    let (wide, half) = (f64::from(ARROW.0) / 2.0, f64::from(row) / 2.0);
    let chevron = |x: f64, y: f64, to: f64| {
        let (a, b) = (ARROW.1, ARROW.1 / 2.0 * to);
        [(x - b, y - a), (x + b, y), (x - b, y + a)]
    };
    let more = (8, 14);
    vec![
        (PANEL, panel(l, l.shadow_blur)),
        (CHOSEN, chosen(l, row)),
        (PREVIOUS, arrow(&chevron(wide, half, -1.0), ARROW.0, row)),
        (NEXT, arrow(&chevron(wide, half, 1.0), ARROW.0, row)),
        (MENU, panel(l, 0)),
        (CHECK, arrow(&[(2.5, 7.5), (5.5, 10.5), (11.5, 4.0)], 14, 14)),
        (MORE, arrow(&chevron(4.0, 7.0, 1.0), more.0, more.1)),
    ]
}

/// fcitx5's font `was` in the look's size: its points are 1/72 of an inch, the look's 1/96.
pub fn font(was: &str, size: u16) -> String {
    let family = match was.trim().rsplit_once(' ') {
        Some((family, end)) if end.trim_end_matches("px").parse::<f64>().is_ok() => family,
        _ => was.trim(),
    };
    format!("{family} {}", f64::from(size) * 0.75).trim_start().to_owned()
}

fn conf(l: &Look, title: &str) -> String {
    let c = |c: u32| format!("#{:08x}", c.rotate_left(8));
    let (text, chosen) = (c(l.plain.text), c(l.chosen.text));
    let (label, comment) = (c(l.plain.label), c(l.plain.comment));
    let (on_label, on_comment) = (c(l.chosen.label), c(l.chosen.comment));
    let all =
        |name: &str, side: u16, top: u16| format!("[{name}]\nLeft={side}\nRight={side}\nTop={top}\nBottom={top}\n");
    // one that may be left out has a section of its own
    let own = |name: &str, color: String| format!("[InputPanel/{name}]\nValue={color}\n");
    let (blur, around) = (l.shadow_blur, l.shadow_blur + PAD);
    let (panel, menu) = (corner(l, blur), corner(l, 0));
    [
        format!("[Metadata]\nName={title}\nVersion=1\nAuthor=youmo-ime\nScaleWithDPI=True\n"),
        format!("[InputPanel]\nNormalColor={text}\nHighlightCandidateColor={chosen}\n"),
        format!("HighlightColor={chosen}\nHighlightBackgroundColor={}\n", c(l.fill)),
        format!("LabelTextSizeFactor=100\nCommentTextSizeFactor={COMMENT}\nFullWidthHighlight=True\n"),
        // not in 5.0.21, which has a candidate in one colour
        own("CandidateLabelColor", label),
        own("HighlightCandidateLabelColor", on_label),
        own("CandidateCommentColor", comment),
        own("HighlightCandidateCommentColor", on_comment),
        format!("[InputPanel/Background]\nImage={PANEL}\n"),
        all("InputPanel/Background/Margin", panel, panel),
        format!("[InputPanel/Highlight]\nImage={CHOSEN}\n"),
        all("InputPanel/Highlight/Margin", CELL_SIDE, CELL_TOP),
        all("InputPanel/ContentMargin", around, around),
        all("InputPanel/TextMargin", CELL_SIDE, CELL_TOP),
        all("InputPanel/ShadowMargin", blur, blur),
        format!("[InputPanel/PrevPage]\nImage={PREVIOUS}\n[InputPanel/NextPage]\nImage={NEXT}\n"),
        format!("[Menu]\nNormalColor={text}\nHighlightCandidateColor={chosen}\n"),
        format!("[Menu/Background]\nImage={MENU}\n"),
        all("Menu/Background/Margin", menu, menu),
        format!("[Menu/Highlight]\nImage={CHOSEN}\n"),
        all("Menu/Highlight/Margin", CELL_SIDE, CELL_TOP),
        all("Menu/ContentMargin", PAD, PAD),
        all("Menu/TextMargin", CELL_SIDE, CELL_TOP),
        format!("[Menu/Separator]\nColor={}\n", c(blended(&[(l.paper, 1.0), (l.edge, 1.0)]))),
        format!("[Menu/CheckBox]\nImage={CHECK}\n[Menu/SubMenu]\nImage={MORE}\n"),
    ]
    .concat()
}

type Coverage<'a> = &'a dyn Fn(f64, f64) -> f64;

fn panel(l: &Look, blur: u16) -> Pixels {
    let (side, inset, radius) = (2 * corner(l, blur) + 2, f64::from(blur), f64::from(l.radius));
    let far = |x, y| outside((x, y), (f64::from(side), f64::from(side)), inset, radius);
    let inside = |x: f64, y: f64, by: f64| covered(far(x, y) + by);
    image(
        side,
        side,
        &[
            (l.shadow, &|x, y| if inset > 0.0 { shaded(far(x, y), inset) } else { 0.0 }),
            (l.paper, &|x, y| inside(x, y, 0.0)),
            (l.edge, &|x, y| inside(x, y, 0.0) - inside(x, y, 1.0)),
        ],
    )
}

// As high as a row is about to be: fcitx5 keeps no more than a cell's top and bottom from being stretched, which is less
// than a corner.
fn chosen(l: &Look, row: u16) -> Pixels {
    let (width, height) = (2 * CELL_SIDE + 2, row);
    let size = (f64::from(width), f64::from(height));
    let radius = f64::from(l.fill_radius.min(CELL_SIDE)).min(size.1 / 2.0);
    image(width, height, &[(l.fill, &|x, y| covered(outside((x, y), size, 0.0, radius)))])
}

// from the edge of a round rectangle `inset` inside one of `size`, negative inside it
fn outside((x, y): (f64, f64), (w, h): (f64, f64), inset: f64, radius: f64) -> f64 {
    let past = |at: f64, whole: f64| (at - whole / 2.0).abs() - (whole / 2.0 - inset) + radius;
    let (dx, dy) = (past(x, w), past(y, h));
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

fn covered(far: f64) -> f64 {
    (0.5 - far).clamp(0.0, 1.0)
}

// a blur's: half of it at the edge, none `blur` past it
fn shaded(far: f64, blur: f64) -> f64 {
    let t = ((blur - far) / (2.0 * blur)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn line(points: &[(f64, f64)], width: f64) -> impl Fn(f64, f64) -> f64 {
    move |x, y| {
        let to = |p: &[(f64, f64)]| {
            let ((ax, ay), (bx, by)) = (p[0], p[1]);
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(y - ay - t * dy)
        };
        covered(points.windows(2).map(to).fold(f64::MAX, f64::min) - width / 2.0)
    }
}

fn image(width: u16, height: u16, layers: &[(u32, Coverage)]) -> Pixels {
    let at = |x: u16, y: u16| {
        let (x, y) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        blended(&layers.iter().map(|(color, on)| (*color, on(x, y))).collect::<Vec<_>>()) as i32
    };
    let argb = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
    Pixels { width: width.into(), height: height.into(), argb }
}

// each colour over those before it, as much of it as is told
fn blended(layers: &[(u32, f64)]) -> u32 {
    let (mut rgb, mut alpha) = ([0.0; 3], 0.0);
    for (color, on) in layers {
        let a = f64::from(color >> 24) / 255.0 * on;
        for (i, c) in rgb.iter_mut().enumerate() {
            *c = f64::from((color >> (16 - 8 * i)) & 0xff) * a + *c * (1.0 - a);
        }
        alpha = a + alpha * (1.0 - a);
    }
    if alpha == 0.0 {
        return 0;
    }
    let byte = |v: f64| v.round().clamp(0.0, 255.0) as u32;
    rgb.iter().fold(byte(alpha * 255.0), |all, c| all << 8 | byte(c / alpha))
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::Ink;

    fn look() -> Look {
        Look {
            paper: 0xfff4_ecd8,
            edge: 0x2446_3b2a,
            radius: 8,
            shadow: 0x3800_0000,
            shadow_blur: 6,
            plain: Ink { text: 0xff46_3b2a, label: 0xff72_654d, comment: 0xff72_654e },
            chosen: Ink { text: 0xff7a_5a1e, label: 0xff72_654f, comment: 0xff72_6550 },
            fill: 0x48a8_885a,
            fill_radius: 4,
            head: 0xff46_3b2a,
            arrow: 0xff46_3b2b,
            size: 14,
            weight: 400,
            reads: false,
        }
    }

    fn at(l: &Look, name: &str, x: i32, y: i32) -> u32 {
        let p = images(l).into_iter().find(|f| f.0 == name).unwrap().1;
        p.argb[(y * p.width + x) as usize] as u32
    }

    #[test]
    fn every_image_the_theme_names_is_there_and_no_other() {
        let mut named: Vec<_> =
            conf(&look(), "").lines().filter_map(|l| Some(l.strip_prefix("Image=")?.to_owned())).collect();
        named.sort();
        named.dedup();
        let mut there: Vec<_> =
            files(&look(), "").into_iter().filter(|f| f.1.starts_with(b"\x89PNG")).map(|f| f.0).collect();
        there.sort();
        assert_eq!(named, there);
    }

    fn value(conf: &str, group: &str, key: &str) -> String {
        let lines = conf.lines().skip_while(|l| *l != format!("[{group}]")).skip(1).take_while(|l| !l.starts_with('['));
        lines.filter_map(|l| l.strip_prefix(&format!("{key}="))).next().unwrap().to_owned()
    }

    #[test]
    fn the_colours_are_the_looks() {
        let conf = conf(&look(), "幽默");
        let panel = |key| value(&conf, "InputPanel", key);
        let own = |key| value(&conf, &format!("InputPanel/{key}"), "Value");
        assert_eq!((panel("NormalColor"), panel("HighlightCandidateColor")), ("#463b2aff".into(), "#7a5a1eff".into()));
        assert_eq!(
            (own("CandidateLabelColor"), own("CandidateCommentColor")),
            ("#72654dff".into(), "#72654eff".into())
        );
        assert_eq!(own("HighlightCandidateLabelColor"), "#72654fff");
        assert_eq!(own("HighlightCandidateCommentColor"), "#726550ff");
        assert_eq!(value(&conf, "Menu", "NormalColor"), "#463b2aff");
        // the edge as it is seen on the paper
        assert_eq!(value(&conf, "Menu/Separator", "Color"), "#dbd3bfff");
        assert_eq!((at(&look(), PANEL, 14, 14), at(&look(), PANEL, 14, 6)), (0xfff4_ecd8, 0xffdb_d3bf));
        assert_eq!(at(&look(), CHOSEN, 12, 12), 0x48a8_885a);
        assert_eq!((at(&look(), MENU, 8, 8), at(&look(), MENU, 0, 0) >> 24), (0xfff4_ecd8, 0));
    }

    #[test]
    fn the_panel_has_a_shadow_as_wide_as_told_which_no_layout_counts_as_the_window() {
        let l = look();
        let conf = conf(&l, "幽默");
        assert_eq!(value(&conf, "InputPanel/ShadowMargin", "Left"), "6");
        assert_eq!(value(&conf, "InputPanel/ContentMargin", "Top"), "10");
        assert_eq!(value(&conf, "InputPanel/Background/Margin", "Top"), "14");
        let down: Vec<_> = (0..6).map(|y| at(&l, PANEL, 14, y) >> 24).collect();
        assert!(down.is_sorted() && down[0] < 4 && (20..0x1d).contains(&down[5]), "{down:?}");
        assert_eq!(at(&Look { shadow_blur: 0, ..l }, PANEL, 8, 8), 0xfff4_ecd8);
    }

    #[test]
    fn a_fill_with_round_ends_is_round_and_none_is_nothing() {
        let round = Look { fill_radius: 255, ..look() };
        assert_eq!((at(&round, CHOSEN, 1, 2) >> 24, at(&round, CHOSEN, 0, 13) >> 24), (0, 0x48));
        assert_eq!(at(&Look { fill: 0, ..look() }, CHOSEN, 12, 12), 0);
    }

    #[test]
    fn the_font_keeps_its_family_and_takes_the_size() {
        assert_eq!(font("Sans 10", 14), "Sans 10.5");
        assert_eq!(font("Noto Sans CJK SC Bold 12.5", 20), "Noto Sans CJK SC Bold 15");
        assert_eq!((font("Sans", 16), font("Source Han 3 20px", 16)), ("Sans 12".into(), "Source Han 3 12".into()));
        assert_eq!(font("", 16), "12");
    }
}
