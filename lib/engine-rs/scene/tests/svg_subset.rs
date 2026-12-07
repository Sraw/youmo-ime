//! Kotlin SvgSubsetTest: what an icon's SVG may be, and what is read of it.
use youmo_scene::parsed::Parsed;
use youmo_scene::shape::Rect;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::shape_path::Segment::{self, Close, Line, Move};
use youmo_scene::theme::svg_subset::{self, Fit, Icon, NOTHING_DRAWN, Path};

fn problems(svg: &str) -> Vec<String> {
    svg_subset::check(svg).into_iter().map(|p| p.message).collect()
}

fn icon(svg: &str) -> Icon {
    match svg_subset::read(svg) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => panic!("{svg}: {p:?}"),
    }
}

#[test]
fn filled_paths_are_an_icon() {
    let svg = r##"<?xml version="1.0" encoding="UTF-8"?>
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24px" height="24">
          <!-- a comment is fine -->
          <g fill="#333" fill-rule="evenodd" opacity="0.5">
            <path d="M12 2L2 22h20z m0 4 .5-1e1 A1,1 0 0 1 3 3 Z" fill="currentColor"/>
            <path id="b" d="m1 1 h2 v2 c1 1 2 2 3 3 s1 1 2 2 q1 1 2 2 t1 1 z" fill-opacity="1" fill="none"/>
          </g>
        </svg>"##;
    assert_eq!(Vec::<String>::new(), problems(svg));
}

#[test]
fn an_icon_is_read_as_its_filled_paths() {
    let svg = r#"<svg viewBox="0 0 48 32"><g fill-rule="evenodd" opacity="0.5"><path d="M0 0h1v1z" fill-opacity="0.5"/><path d="M2 2h1v1z" fill="none"/></g><path d="M4 4h1v1z"/></svg>"#;
    let square = |x: f64| -> Vec<Segment> { vec![Move(x, x), Line(x + 1.0, x), Line(x + 1.0, x + 1.0), Close] };
    let want = Icon {
        width: 48.0,
        height: 32.0,
        paths: vec![
            Path { segments: square(0.0), even_odd: true, alpha: 0.25, color: None },
            Path { segments: square(4.0), even_odd: false, alpha: 1.0, color: None },
        ],
        x: 0.0,
        y: 0.0,
    };
    assert_eq!(want, icon(svg));
    assert_eq!(24.0, icon(r#"<svg><path d="M0 0h1"/></svg>"#).width);
    assert_eq!(10.0, icon(r#"<svg width="10px" height="12"><path d="M0 0h1"/></svg>"#).width);
    assert!(matches!(svg_subset::read(r#"<svg><path d="M0 0h1" transform="scale(2)"/></svg>"#), Parsed::Failed(_)));
}

#[test]
fn a_paths_own_colour_is_read_alpha_last() {
    let color = |fill: &str| icon(&format!(r#"<svg><path d="M0 0h1" fill="{fill}"/></svg>"#)).paths[0].color;
    assert_eq!(Some(Argb::of(255, 0xff, 0, 0)), color("#f00"));
    assert_eq!(Some(Argb::of(0x88, 0xff, 0, 0)), color("#f008"));
    assert_eq!(Some(Argb::of(255, 0x12, 0x34, 0x56)), color("#123456"));
    assert_eq!(Some(Argb::of(0x80, 0x12, 0x34, 0x56)), color("#12345680"));
    assert_eq!(None, color("currentColor"));
    assert_eq!(
        Some(Argb::of(255, 0, 0xff, 0)),
        icon(r##"<svg fill="#0f0"><g><path d="M0 0h1"/></g></svg>"##).paths[0].color
    );
}

#[test]
fn an_icon_that_draws_nothing_is_refused() {
    for p in [
        r#"<path d="M0 0h1" fill="none"/>"#,
        r#"<g fill="none"><path d="M0 0h1"/></g>"#,
        r#"<path d="M0 0h1" opacity="0"/>"#,
        r#"<path d="M0 0h1" fill-opacity="0"/>"#,
        r##"<path d="M0 0h1" fill="#f000"/>"##,
        r#"<path d="M0 0 M5 5"/>"#,
        r#"<path d="M0 0 z"/>"#,
        r#"<path d="M0 0 a1 1 0 0 0 0 0"/>"#,
        "",
    ] {
        assert_eq!(vec![NOTHING_DRAWN.to_string()], problems(&format!("<svg>{p}</svg>")), "{p}");
    }
    assert_eq!(1, icon(r#"<svg><path d="M0 0" /><path d="M0 0L1 0Z"/></svg>"#).paths.len());
}

#[test]
fn an_icon_fits_its_box_centred_and_unstretched() {
    let i = |w: f64, h: f64, x: f64, y: f64| Icon { width: w, height: h, paths: Vec::new(), x, y };
    assert_eq!(Fit { scale: 0.5, dx: 10.0, dy: 26.0 }, i(48.0, 24.0, 0.0, 0.0).fit(&Rect::new(10.0, 20.0, 34.0, 44.0)));
    assert_eq!(Fit { scale: 1.0, dx: 2.0, dy: 10.0 }, i(10.0, 40.0, 5.0, -10.0).fit(&Rect::new(0.0, 0.0, 24.0, 40.0)));
    assert_eq!(Fit { scale: 2.0, dx: 0.0, dy: 0.0 }, i(24.0, 24.0, 0.0, 0.0).fit(&Rect::new(0.0, 0.0, 48.0, 48.0)));
}

#[test]
fn what_reaches_out_or_runs_is_refused() {
    let draws = r#"<path d="M0 0h1"/>"#;
    for svg in [
        format!("<svg>{draws}<script>alert(1)</script></svg>"),
        format!(r#"<svg>{draws}<image href="http://x/y.png"/></svg>"#),
        format!(r##"<svg>{draws}<use href="#a"/></svg>"##),
        r#"<svg><path d="M0 0h1" onclick="x()"/></svg>"#.into(),
        r#"<svg><path d="M0 0h1" style="fill:red"/></svg>"#.into(),
        r##"<svg><path d="M0 0h1" stroke="#000"/></svg>"##.into(),
        r##"<svg><path d="M0 0h1" fill="url(#g)"/></svg>"##.into(),
        format!("<svg>{draws}<svg/></svg>"),
        format!("<svg>{draws}<text>hi</text></svg>"),
        format!("<svg>{draws}words</svg>"),
        format!(r#"<svg xmlns="http://example.com/x">{draws}</svg>"#),
        format!("<html>{draws}</html>"),
        format!(r#"<!DOCTYPE svg [<!ENTITY a "aaaa">]><svg>{draws}&a;</svg>"#),
        format!(r#"<!DOCTYPE svg SYSTEM "file:///etc/passwd"><svg>{draws}</svg>"#),
        r#"<svg><path d="M0 0h1" xlink:href="x"/></svg>"#.into(),
    ] {
        let p = problems(&svg);
        assert!(p.iter().any(|m| m != NOTHING_DRAWN), "{svg}: {p:?}");
    }
}

fn single_starts(svg: &str, start: &str) {
    let p = problems(svg);
    assert!(p.len() == 1 && p[0].starts_with(start), "{svg}: {p:?}");
}

#[test]
fn path_data_is_commands_and_numbers_starting_with_a_move() {
    assert_eq!(vec!["d=: a path starts with M"], problems(r#"<svg><path d="L0 0"/></svg>"#));
    assert_eq!(vec!["d=: a path starts with M"], problems(r#"<svg><path d="0 0"/></svg>"#));
    assert_eq!(vec!["d=: empty"], problems(r#"<svg><path d=" "/></svg>"#));
    assert_eq!(vec!["<path> needs d="], problems(r#"<svg><path/></svg>"#));
    assert_eq!(vec!["d=: 'x' at 4 is no command or number"], problems(r#"<svg><path d="M0 x"/></svg>"#));
    single_starts(r#"<svg viewBox="0 0 0 24"/>"#, "viewBox=");
    single_starts(r#"<svg><path d="M0 0" opacity="2"/></svg>"#, "opacity=");
    single_starts(r#"<svg><path d="M0 0" fill-rule="odd"/></svg>"#, "fill-rule=");
    single_starts(r#"<svg width="1em"/>"#, "width=");
    // written as a number, read as Infinity: past what a drawing can scale by
    single_starts(r#"<svg viewBox="0 0 1e999 24"/>"#, "viewBox=");
    single_starts(r#"<svg width="1e999px"/>"#, "width=");
    assert_eq!(vec!["d=: 1e999 at 2 is past a number's range"], problems(r#"<svg><path d="M1e999 0"/></svg>"#));
    // a double's but a float's Infinity, or a side that scales by it: past it too
    assert_eq!(vec!["d=: 1e300 at 2 is past a number's range"], problems(r#"<svg><path d="M1e300 0"/></svg>"#));
    assert_eq!(vec!["d=: -2e6 at 4 is past a number's range"], problems(r#"<svg><path d="M0 -2e6"/></svg>"#));
    single_starts(r#"<svg viewBox="0 0 1e-300 24"/>"#, "viewBox=");
    single_starts(r#"<svg width="4e38"/>"#, "width=");
    // an icon's numbers as they come: none
    assert_eq!(
        Vec::<String>::new(),
        problems(r#"<svg viewBox="0 0 1024 0.5"><path d="M-1e6 0 L1e6 1" opacity="0.5"/></svg>"#)
    );
}

#[test]
fn a_traced_picture_is_no_icon() {
    let many = r#"<path d="M0 0"/>"#.repeat(svg_subset::MAX_PATHS + 1);
    assert_eq!(vec![format!("over {} paths", svg_subset::MAX_PATHS)], problems(&format!("<svg>{many}</svg>")));
    let long = format!("M{}", vec!["1"; svg_subset::MAX_NUMBERS as usize + 1].join(" "));
    assert_eq!(
        vec![format!("over {} numbers in the paths", svg_subset::MAX_NUMBERS)],
        problems(&format!(r#"<svg><path d="{long}"/></svg>"#))
    );
}

// a theme's own SVG icon as the maker's preview (and a later app) draws it: its sides, its origin, its opacity
#[test]
fn a_side_of_nothing_or_less_is_refused_as_a_view_boxs_is() {
    // with no viewBox width= and height= are the sides: 0 would scale by Infinity, -24 mirror the icon
    for side in ["0", "-24", "1e-300", "0px"] {
        single_starts(&format!(r#"<svg width="{side}"><path d="M0 0"/></svg>"#), "width=");
        single_starts(&format!(r#"<svg height="{side}"><path d="M0 0"/></svg>"#), "height=");
    }
    assert_eq!(Vec::<String>::new(), problems(r#"<svg width="0.001" height="1e6"><path d="M0 0h1"/></svg>"#));
}

#[test]
fn the_view_boxs_origin_is_kept_for_the_drawer() {
    // Material Symbols draw above y=0: without the origin the preview put the icon a whole key higher
    let i = icon(r#"<svg viewBox="0 -960 960 960"><path d="M0 -480 h960"/></svg>"#);
    assert_eq!((0.0, -960.0, 960.0, 960.0), (i.x, i.y, i.width, i.height));
    let i = icon(r#"<svg width="10"><path d="M0 0h1"/></svg>"#);
    assert_eq!((0.0, 0.0), (i.x, i.y));
}

#[test]
fn a_groups_fill_opacity_is_inherited_like_its_fill() {
    // fill-opacity is inherited in SVG: the nearest one's counts, opacity multiplies on top
    let i = icon(
        r#"<svg><g fill-opacity="0.5" opacity="0.5"><path d="M0 0h1"/><path d="M1 1h1" fill-opacity="1"/></g></svg>"#,
    );
    assert_eq!(vec![0.25, 0.5], i.paths.iter().map(|p| p.alpha).collect::<Vec<_>>());
}
