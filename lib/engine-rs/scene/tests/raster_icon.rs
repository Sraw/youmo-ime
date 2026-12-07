//! Kotlin ThemeRasterIconTest: a theme's PNG and still WebP icons, read by their header, and `content=` on an icon.
mod common;
use common::*;
use youmo_scene::engine::env::Shift;
use youmo_scene::engine::paint;
use youmo_scene::shape::Rect;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::features;
use youmo_scene::theme::raster_icon::{self, Header};
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::writer;

fn be32(v: u32) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn le(v: u32, n: usize) -> Vec<u8> {
    v.to_le_bytes()[..n].to_vec()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    [&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A][..], &be32(13), b"IHDR", &be32(w), &be32(h), &[8, 6, 0, 0, 0]]
        .concat()
}

fn riff(chunk: &str, data: &[u8]) -> Vec<u8> {
    [b"RIFF", &le(4 + 8 + data.len() as u32, 4)[..], b"WEBP", chunk.as_bytes(), &le(data.len() as u32, 4), data]
        .concat()
}

fn vp8(w: u32, h: u32) -> Vec<u8> {
    riff("VP8 ", &[&[0, 0, 0, 0x9D, 0x01, 0x2A][..], &le(w, 2), &le(h, 2)].concat())
}

fn vp8l(w: u32, h: u32) -> Vec<u8> {
    let bits = (w - 1) | ((h - 1) << 14);
    riff("VP8L", &[&[0x2F][..], &le(bits, 4)].concat())
}

fn vp8x(w: u32, h: u32, animated: bool) -> Vec<u8> {
    riff("VP8X", &[&[if animated { 0x02 } else { 0 }, 0, 0, 0][..], &le(w - 1, 3), &le(h - 1, 3)].concat())
}

fn side(h: Option<Header>) -> Option<(i32, i32)> {
    h.map(|h| (h.width, h.height))
}

fn reread(t: &youmo_scene::theme::Theme) -> youmo_scene::theme::Theme {
    ok(theme_plain(&writer::write(t).expect("writes")))
}

#[test]
fn png_and_still_webp_icons_are_read_and_tint_is_theirs() {
    let t = theme(&[r#"<icon name="backspace" src="b.png"/>"#, r#"<icon name="shift" src="s.WEBP" tint="true"/>"#]);
    assert_eq!(
        vec![("backspace".to_string(), "b.png".to_string()), ("shift".to_string(), "s.WEBP".to_string())],
        t.icons
    );
    assert_eq!(vec!["shift".to_string()], t.tinted_icons);
    let p = problems(&with_style(&[r#"<icon name="backspace" src="b.svg" tint="true"/>"#]));
    assert!(p.len() == 1 && p[0].contains("tint="), "{p:?}");
    // another suffix is SVG's, as 0.6.2 read it: its content is checked, not its name
    let back = theme(&[r#"<icon name="backspace" src="back.icon"/>"#]);
    assert_eq!(Some("back.icon"), back.icons.iter().find(|(k, _)| k == "backspace").map(|(_, v)| v.as_str()));
    let p = problems(&with_style(&[r#"<icon name="backspace" src="b.png" tint="yes"/>"#]));
    assert!(p.len() == 1 && p[0].contains("tint="), "{p:?}");
    // written back as read
    assert_eq!(t.tinted_icons, reread(&t).tinted_icons);
}

#[test]
fn the_header_is_read_not_the_pixels() {
    for s in [1, 64, 256, 300] {
        for b in [png(s, s), vp8(s, s), vp8l(s, s), vp8x(s, s, false)] {
            let h = raster_icon::header(&b);
            assert_eq!(Some((s as i32, s as i32)), side(h), "{s}");
            assert!(!h.unwrap().animated);
        }
    }
    assert_eq!(Some((300, 1)), side(raster_icon::header(&png(300, 1))));
    assert_eq!(Some((2, 257)), side(raster_icon::header(&vp8l(2, 257))));
    assert!(raster_icon::header(&vp8x(4, 4, true)).unwrap().animated);
    assert!(raster_icon::header(&png(4, 4)[..20]).is_none());
    assert!(raster_icon::header(&[b"GIF89a".to_vec(), vec![0; 40]].concat()).is_none());
    // a side not positive: no image, so no side to check
    assert!(raster_icon::header(&png(0x80000000, 1)).is_none());
    assert!(raster_icon::header(&png(1, 0)).is_none());
    assert!(raster_icon::header(&vp8(0, 0)).is_none());
    assert!(raster_icon::icon_problem(&png(u32::MAX, u32::MAX)).unwrap().contains("not a PNG"));
}

#[test]
fn a_png_with_an_ac_tl_chunk_still_reads_drawn_by_its_first_frame() {
    // an APNG is a PNG whose acTL follows IHDR: a decoder that knows no APNG shows its default image, the first frame
    let apng = [png(16, 16), be32(0), be32(8), b"acTL".to_vec(), be32(2), be32(0), be32(0)].concat();
    let h = raster_icon::header(&apng);
    assert_eq!(Some((16, 16)), side(h));
    assert!(!h.unwrap().animated);
    assert_eq!(None, raster_icon::icon_problem(&apng));
}

#[test]
fn an_icon_past_its_limits_is_told() {
    assert_eq!(None, raster_icon::icon_problem(&png(256, 256)));
    assert_eq!(None, raster_icon::icon_problem(&vp8(256, 10)));
    assert!(raster_icon::icon_problem(&png(257, 10)).unwrap().contains("over 256 px"));
    assert!(raster_icon::icon_problem(&vp8x(16, 16, true)).unwrap().contains("animated"));
    assert!(raster_icon::icon_problem(&[png(16, 16), vec![0; 129 * 1024]].concat()).unwrap().contains("over 128 KB"));
    assert_eq!(None, raster_icon::icon_problem(&[png(16, 16), vec![0; 128 * 1024 - png(16, 16).len()]].concat()));
    assert!(raster_icon::icon_problem(&[0; 64]).unwrap().contains("not a PNG"));
}

#[test]
fn content_is_an_icon_of_the_apps_or_the_themes() {
    let first = |s: &str| problems(&with_style(&[s])).first().cloned().unwrap_or_default();
    assert!(
        first(r#"<style select="key[role=backspace] icon" content="text(x)"/>"#).contains("is not a value of content")
    );
    assert!(first(r#"<style select="key[role=backspace] icon" content="icon(nope)"/>"#).contains("icon(nope)"));
    let unwarned = |w: Vec<String>| w.into_iter().filter(|m| !m.contains("min-app")).collect::<Vec<_>>();
    let own = with_style(&[
        r#"<style select="key[role=backspace]:pressed icon" content="icon(backspace-pressed)"/>"#,
        r#"<icon name="backspace-pressed" src="p.png"/>"#,
    ]);
    // named by content alone, it is drawn
    assert!(unwarned(warnings(&own)).is_empty());
    assert_eq!(
        vec!["content= on a key's label does nothing: it is read from its icon"],
        unwarned(warnings(&with_style(&[r#"<style select="key[role=backspace] label" content="icon(undo)"/>"#])))
    );
    assert_eq!(
        vec!["content= on a .letter key does nothing: it has no icon"],
        unwarned(warnings(&with_style(&[r#"<style select="key.letter icon" content="icon(undo)"/>"#])))
    );
}

#[test]
fn content_changes_the_icon_in_its_state_alone() {
    let t = theme(&[
        r#"<style select="key[role=backspace]:pressed icon" content="icon(undo)"/>"#,
        r#"<style select="key[role=shift]:shifted icon" content="icon(caps)"/>"#,
        r#"<icon name="caps" src="caps.png" tint="true"/>"#,
    ]);
    let s = scene(&portrait(), &t);
    assert_eq!("backspace", icons(&s, "backspace")[0].0);
    assert_eq!("undo", pressed_icons(&s, "backspace")[0].0);
    // the built-in shift-once is the theme's content, a raster drawn by its alpha
    let mut e = portrait();
    e.shift = Shift::Once;
    let once = scene(&e, &t);
    assert_eq!(vec![("caps".to_string(), true, true)], icons(&once, "shift"));
    assert_eq!(vec![("shift".to_string(), false, false)], icons(&s, "shift"));
}

#[test]
fn returns_own_icon_comes_before_content() {
    let both =
        theme(&[r#"<style select="key[role=enter] icon" content="icon(undo)" return-icon-newline="icon(redo)"/>"#]);
    let s = scene(&portrait(), &both);
    assert_eq!(vec!["redo"], names(&icons(&s, "enter")));
    assert_eq!(vec!["redo"], names(&pressed_icons(&s, "enter")));
    let content = theme(&[r#"<style select="key[role=enter]:pressed icon" content="icon(undo)"/>"#]);
    let s = scene(&portrait(), &content);
    assert_eq!(vec!["enter"], names(&icons(&s, "enter")));
    assert_eq!(vec!["undo"], names(&pressed_icons(&s, "enter")));
}

#[test]
fn content_on_the_spaces_icon_is_the_states_own() {
    let t = theme(&[
        r#"<style select="*/space" space-content="icon(language)"/>"#,
        r#"<style select="*/space:pressed icon" content="icon(undo)"/>"#,
    ]);
    let s = scene(&portrait(), &t);
    // its glyph's, not its marks'
    assert_eq!("language", icons(&s, "space")[0].0);
    assert_eq!("undo", pressed_icons(&s, "space")[0].0);
}

#[test]
fn an_icon_made_outside_the_scene_is_a_raster_as_in_it() {
    let t = theme(&[r#"<icon name="caps" src="caps.png" tint="true"/>"#, r#"<icon name="shift" src="s.webp"/>"#]);
    let bx = Rect::new(0.0, 0.0, 24.0, 24.0);
    let black = Argb(0xFF000000_u32 as i32);
    let made = |n: &str| icons_of(&[paint::icon(&t, n, bx, black, 0.0)]);
    assert_eq!(vec![("caps".to_string(), true, true)], made("caps"));
    assert_eq!(vec![("shift".to_string(), true, false)], made("shift"));
    assert!(!made("backspace")[0].1);
}

#[test]
fn content_is_written_back_as_read() {
    let t = theme(&[r#"<style select="key[role=backspace]:pressed icon" content="icon(undo)"/>"#]);
    let again = reread(&t);
    assert_eq!(
        t.styles.iter().map(|s| &s.values).collect::<Vec<_>>(),
        again.styles.iter().map(|s| &s.values).collect::<Vec<_>>()
    );
}

#[test]
fn a_raster_icon_or_content_is_of_063() {
    assert!(!features::since063(&material_light()));
    assert!(!features::since063(&theme(&[r#"<icon name="backspace" src="b.svg"/>"#])));
    assert!(features::since063(&theme(&[r#"<icon name="backspace" src="b.png"/>"#])));
    assert!(features::since063(&theme(&[r#"<style select="key[role=backspace] icon" content="icon(undo)"/>"#])));
}
